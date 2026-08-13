//! VGA text-mode console driver: cursor, colors, hardware scroll and palette.
//!
//! Simplified port of Linux's VGA console: no font loading, no VESA/DPMS
//! blanking, and hardware blink is forced off so attribute bit 7 acts as the
//! high background-color bit.

use core::ptr;

use super::cell::Cell;
use super::console::{ScreenBuffer, ScrollDirection, ScrollResult};
use super::controllers::{attrc, crtc, dac, gfxc};

pub type VGAAddr = usize;

const CURSOR_ENABLE_MASK: u8 = 0xdf;
const CURSOR_DISABLE_MASK: u8 = 0x20;
const MAX_SCANLINE_MASK: u8 = 0x1f;
const SCROLLBACK_MARGIN_LINES: usize = 4;
const VGA_TEXT_COLORS: usize = 16;
const RGB_COMPONENTS: usize = 3;
const PALETTE_BYTES: usize = VGA_TEXT_COLORS * RGB_COMPONENTS;
const ATTRIBUTE_BLINK_ENABLE: u8 = 0x08;
const TEXT_PALETTE_MAP: [u8; VGA_TEXT_COLORS] =
    [0, 4, 2, 6, 1, 5, 3, 7, 8, 12, 10, 14, 9, 13, 11, 15];

const BLANK_PALETTE: [u8; PALETTE_BYTES] = [0; PALETTE_BYTES];

/// VGA text cursor shape: the scanline span lit by the hardware in a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CursorType
{
    /// Full block spanning the whole cell height.
    Full,
    /// Lower half block.
    LowerHalf,
    /// Lower third block.
    LowerThird,
    /// Thin underline (last scanline only). The BIOS default.
    Underline,
    /// No cursor (disabled).
    None,
}

impl Default for CursorType
{
    fn default() -> Self { Self::Underline }
}

impl CursorType
{
    /// Returns the `(start, end)` scanlines to program for this shape, given the
    /// cell's `max_scanline`.
    fn sizes(
        self,
        max_scanline: u8,
    ) -> (u8, u8)
    {
        match self {
            CursorType::Full => (0, max_scanline),
            CursorType::LowerHalf => (max_scanline.div_ceil(2), max_scanline),
            CursorType::LowerThird => ((((max_scanline + 1) * 2) / 3), max_scanline),
            CursorType::Underline => (max_scanline, max_scanline),
            CursorType::None => (0, 0),
        }
    }
}

/// VGA text-mode VRAM window: A0000h..BFFFFh = 128 KiB.
pub(crate) const VRAM_BASE: usize = 0xa0000;
pub(crate) const VRAM_SIZE: usize = 0x20000;
/// Selector bits for the GFXC Miscellaneous register (memory map = Large).
const GFXC_MEMMAP_LARGE: u8 = 0;

#[derive(Debug)]
pub enum VGAError
{
    InvalidAddress,
    InvalidArgument,
    InvalidGeometry,
    OutOfBounds,
    HardwareError,
    ScreenAlreadyBlanked,
    ScreenNotBlanked,
}

pub(crate) struct VGAConsole
{
    /// Base address of the selected VGA memory window.
    vram_base:       usize,
    /// End address of the scrollable VGA memory region.
    vram_end:        usize,
    /// Current position in VGA memory where next character will be written.
    index:           usize,
    /// Total size of the scrollable VGA memory region in bytes.
    vram_size:       usize,
    /// Total size of the visible VGA window in bytes.
    size_window:     usize,
    /// Address of the first visible character on screen.
    visible_origin:  usize,
    /// Starting address of the current text buffer (the live screen).
    origin:          usize,
    /// Last pre-wrap origin offset, relative to `vram_base`.
    rolled_over:     usize,
    /// Number of rows in the display.
    pub(crate) rows: usize,
    /// Number of columns in the display.
    pub(crate) cols: usize,
    /// Size of one row in bytes.
    size_row:        usize,
    /// State of the palette.
    palette_state:   [u8; PALETTE_BYTES],
    /// Whether the palette is blanked.
    palette_blanked: bool,
}

/// Fills `count` cells from `addr` with `word`, using u32 stores when aligned.
///
/// # Safety
/// `[addr, addr + count*2)` must be a valid VRAM range and `addr` must be
/// 2-aligned.
#[inline]
unsafe fn vram_fill(
    mut addr: usize,
    mut count: usize,
    word: u16,
)
{
    let dword = (word as u32) | ((word as u32) << 16);
    if count > 0 && !addr.is_multiple_of(4) {
        // SAFETY: 2-aligned cell within the caller's range.
        unsafe { ptr::write_volatile(addr as *mut u16, word) };
        addr += size_of::<Cell>();
        count -= 1;
    }
    while count >= 2 {
        // SAFETY: addr is now 4-aligned and within the caller's range.
        unsafe { ptr::write_volatile(addr as *mut u32, dword) };
        addr += size_of::<u32>();
        count -= 2;
    }
    if count == 1 {
        // SAFETY: trailing 2-aligned cell within the caller's range.
        unsafe { ptr::write_volatile(addr as *mut u16, word) };
    }
}

/// Volatile memmove of `count` VRAM cells; picks the copy direction itself so
/// callers never reason about overlap.
///
/// # Safety
/// Valid 2-aligned VRAM ranges with `src % 4 == dst % 4`.
#[inline]
unsafe fn vram_copy(
    src: usize,
    dst: usize,
    mut count: usize,
)
{
    if dst <= src {
        let mut s = src;
        let mut d = dst;
        if count > 0 && !d.is_multiple_of(4) {
            // SAFETY: 2-aligned cells within the caller's ranges.
            let v = unsafe { ptr::read_volatile(s as *const u16) };
            unsafe { ptr::write_volatile(d as *mut u16, v) };
            s += size_of::<Cell>();
            d += size_of::<Cell>();
            count -= 1;
        }
        while count >= 2 {
            // SAFETY: s/d are now 4-aligned and within the caller's ranges.
            let v = unsafe { ptr::read_volatile(s as *const u32) };
            unsafe { ptr::write_volatile(d as *mut u32, v) };
            s += size_of::<u32>();
            d += size_of::<u32>();
            count -= 2;
        }
        if count == 1 {
            // SAFETY: trailing 2-aligned cells within the caller's ranges.
            let v = unsafe { ptr::read_volatile(s as *const u16) };
            unsafe { ptr::write_volatile(d as *mut u16, v) };
        }
    } else {
        while count > 0 && !(dst + count * size_of::<Cell>()).is_multiple_of(4) {
            let off = (count - 1) * size_of::<Cell>();
            // SAFETY: 2-aligned cells within the caller's ranges.
            let v = unsafe { ptr::read_volatile((src + off) as *const u16) };
            unsafe { ptr::write_volatile((dst + off) as *mut u16, v) };
            count -= 1;
        }
        while count >= 2 {
            let off = (count - 2) * size_of::<Cell>();
            // SAFETY: 4-aligned cells within the caller's ranges.
            let v = unsafe { ptr::read_volatile((src + off) as *const u32) };
            unsafe { ptr::write_volatile((dst + off) as *mut u32, v) };
            count -= 2;
        }
        if count == 1 {
            // SAFETY: leading 2-aligned cells within the caller's ranges.
            let v = unsafe { ptr::read_volatile(src as *const u16) };
            unsafe { ptr::write_volatile(dst as *mut u16, v) };
        }
    }
}

impl VGAConsole
{
    pub(crate) fn new() -> Self
    {
        let vram_base = VRAM_BASE;
        let vram_size = VRAM_SIZE;
        let (cols, rows) = (80, 25);
        let size_row = cols * size_of::<Cell>();
        let size_window = size_row * rows;

        let misc = gfxc::read(gfxc::Register::Miscellaneous) & !0x0c;
        // SAFETY: GFXC_MEMMAP_LARGE is a valid value for the Miscellaneous reg.
        unsafe {
            gfxc::write(
                gfxc::Register::Miscellaneous,
                misc | (GFXC_MEMMAP_LARGE << 2),
            );
        }

        let attr_mode = attrc::read(attrc::Register::ModeControl);
        // SAFETY: clearing blink-enable is a valid ModeControl write.
        unsafe {
            attrc::write(
                attrc::Register::ModeControl,
                attr_mode & !ATTRIBUTE_BLINK_ENABLE,
            );
        }

        let mut console = Self {
            vram_base,
            vram_end: vram_base + vram_size,
            index: vram_base,
            vram_size,
            size_window,
            visible_origin: vram_base,
            origin: vram_base,
            rolled_over: 0,
            rows,
            cols,
            size_row,
            palette_state: [0; PALETTE_BYTES],
            palette_blanked: false,
        };

        let _ = console.cursor_shape(CursorType::default());

        console
    }

    /// Returns the VRAM byte address of cell (x, y) in the current visible
    /// window, or an error if out of bounds.
    #[inline]
    fn addr_at(
        &self,
        x: usize,
        y: usize,
    ) -> Result<usize, VGAError>
    {
        if x >= self.cols || y >= self.rows {
            return Err(VGAError::OutOfBounds);
        }

        let addr = self
            .origin
            .checked_add(y.checked_mul(self.size_row).ok_or(VGAError::OutOfBounds)?)
            .and_then(|base| base.checked_add(x * size_of::<Cell>()))
            .ok_or(VGAError::OutOfBounds)?;

        if addr >= self.vram_end {
            return Err(VGAError::OutOfBounds);
        }
        Ok(addr)
    }

    /// Programs the hardware cursor shape (scanline span) for `shape`; fully
    /// disables the cursor for `CursorType::None`.
    pub(crate) fn cursor_shape(
        &mut self,
        shape: CursorType,
    ) -> Result<(), VGAError>
    {
        let max_scanline = crtc::read(crtc::Register::MaximumScanLine) & MAX_SCANLINE_MASK;
        let (start, end) = shape.sizes(max_scanline);

        if matches!(shape, CursorType::None) {
            self.cursor(false)?;
        } else {
            self.cursor(true)?;
            self.cursor_size(start, end);
        }
        Ok(())
    }

    /// Programs the cursor start/end scanlines, preserving the high control
    /// bits of both registers.
    fn cursor_size(
        &mut self,
        start_scanline: u8,
        end_scanline: u8,
    )
    {
        let mut cursor_start = crtc::read(crtc::Register::CursorStart);
        let mut cursor_end = crtc::read(crtc::Register::CursorEnd);
        cursor_start = (cursor_start & 0xc0) | start_scanline;
        cursor_end = (cursor_end & 0xe0) | end_scanline;

        // SAFETY: written values fit the useful bits; high bits were preserved.
        unsafe {
            crtc::write(crtc::Register::CursorStart, cursor_start);
            crtc::write(crtc::Register::CursorEnd, cursor_end);
        }
    }

    /// Programs the 16 VGA text DAC entries from 8-bit RGB triplets, laid out as
    /// `[r0, g0, b0, ..., r15, g15, b15]`.
    ///
    /// # Safety
    /// The caller must guarantee serialized access to the VGA DAC.
    pub(crate) unsafe fn set_palette(vc_palette: &[u8; PALETTE_BYTES])
    {
        // SAFETY: caller guarantees serialized DAC access for the whole loop.
        unsafe {
            dac::set_mask(0xff);

            for (&dac_index, rgb) in TEXT_PALETTE_MAP
                .iter()
                .zip(vc_palette.chunks_exact(RGB_COMPONENTS))
            {
                dac::set_write_address(dac_index);
                dac::write_rgb(
                    dac::rgb8_to_dac6(rgb[0]),
                    dac::rgb8_to_dac6(rgb[1]),
                    dac::rgb8_to_dac6(rgb[2]),
                );
            }
        }
    }

    /// Reads the current 16-color text palette back from the DAC into
    /// `palette_state`.
    pub(crate) fn palette_save(&mut self)
    {
        // SAFETY: the console serializes DAC access while reading it back.
        unsafe {
            dac::set_mask(0xff);

            for (&dac_index, rgb) in TEXT_PALETTE_MAP
                .iter()
                .zip(self.palette_state.chunks_exact_mut(RGB_COMPONENTS))
            {
                dac::set_read_address(dac_index);
                let (red, green, blue) = dac::read_rgb();
                rgb[0] = dac::dac6_to_rgb8(red);
                rgb[1] = dac::dac6_to_rgb8(green);
                rgb[2] = dac::dac6_to_rgb8(blue);
            }
        }
    }

    /// Saves the palette then loads an all-black one (blanking). Errors if the
    /// screen is already blanked.
    pub(crate) fn palette_blank(&mut self) -> Result<(), VGAError>
    {
        if self.palette_blanked {
            return Err(VGAError::ScreenAlreadyBlanked);
        }

        self.palette_save();

        // SAFETY: the console serializes DAC access while blanking the palette.
        unsafe {
            Self::set_palette(&BLANK_PALETTE);
        }

        self.palette_blanked = true;
        Ok(())
    }

    /// Restores the saved palette. Errors if the screen is not blanked.
    pub(crate) fn palette_unblank(&mut self) -> Result<(), VGAError>
    {
        if !self.palette_blanked {
            return Err(VGAError::ScreenNotBlanked);
        }

        // SAFETY: the console serializes DAC access while restoring the palette.
        unsafe {
            Self::set_palette(&self.palette_state);
        }

        self.palette_blanked = false;
        Ok(())
    }

    /// Writes a single cell at (x, y) in the visible window.
    pub(crate) fn put_cell(
        &mut self,
        x: usize,
        y: usize,
        cell: Cell,
    ) -> Result<(), VGAError>
    {
        let addr = self.addr_at(x, y)?;
        // SAFETY: addr_at guarantees a valid 2-aligned cell in the window.
        unsafe {
            ptr::write_volatile(addr as *mut u16, cell.to_word());
        }
        Ok(())
    }

    /// Reads a single cell at (x, y) from the visible window.
    pub(crate) fn read_cell(
        &self,
        x: usize,
        y: usize,
    ) -> Result<Cell, VGAError>
    {
        let addr = self.addr_at(x, y)?;
        // SAFETY: addr_at guarantees a valid 2-aligned cell in the window.
        let word = unsafe { ptr::read_volatile(addr as *const u16) };
        Ok(Cell::from(word))
    }

    /// Writes a contiguous slice of cells on row `y` starting at column `x`.
    pub(crate) fn put_cells(
        &mut self,
        x: usize,
        y: usize,
        cells: &[Cell],
    ) -> Result<(), VGAError>
    {
        if cells.is_empty() {
            return Ok(());
        }
        if x >= self.cols || y >= self.rows || x + cells.len() > self.cols {
            return Err(VGAError::OutOfBounds);
        }

        for (index, cell) in cells.iter().copied().enumerate() {
            self.put_cell(x + index, y, cell)?;
        }

        Ok(())
    }

    /// Fills `count` contiguous cells starting at (x, y) with `fill`.
    pub(crate) fn clear(
        &mut self,
        x: usize,
        y: usize,
        count: usize,
        fill: Cell,
    ) -> Result<(), VGAError>
    {
        if count == 0 {
            return Ok(());
        }
        if x >= self.cols || y >= self.rows {
            return Err(VGAError::OutOfBounds);
        }

        let start = y
            .checked_mul(self.cols)
            .and_then(|base| base.checked_add(x))
            .ok_or(VGAError::OutOfBounds)?;
        let end = start.checked_add(count).ok_or(VGAError::OutOfBounds)?;
        if end > self.cols * self.rows {
            return Err(VGAError::OutOfBounds);
        }

        let base = self.origin + start * size_of::<Cell>();
        // SAFETY: bounds checked above, so the range stays below `vram_end`.
        unsafe { vram_fill(base, count, fill.to_word()) };

        Ok(())
    }

    /// Reprograms the CRTC start address so the hardware scans out from
    /// `visible_origin`.
    pub(crate) fn set_mem_top(
        &mut self,
        visible_origin: VGAAddr,
    ) -> Result<(), VGAError>
    {
        debug_assert!(self.size_window <= self.vram_size);

        let visible_offset_bytes = visible_origin
            .checked_sub(self.vram_base)
            .ok_or(VGAError::InvalidAddress)?;
        if visible_origin < self.vram_base {
            return Err(VGAError::InvalidAddress);
        }
        if visible_origin >= self.vram_end {
            return Err(VGAError::OutOfBounds);
        }
        if !visible_offset_bytes.is_multiple_of(size_of::<Cell>()) {
            return Err(VGAError::InvalidAddress);
        }

        let start_words = visible_offset_bytes / size_of::<Cell>();
        let start = u16::try_from(start_words).map_err(|_| VGAError::HardwareError)?;

        // SAFETY: start is a validated VGA word offset; CRTC access is serialized.
        unsafe {
            crtc::write(crtc::Register::StartAddressLow, start as u8);
            crtc::write(crtc::Register::StartAddressHigh, (start >> 8) as u8);
        }

        self.visible_origin = visible_origin;
        Ok(())
    }

    /// Resets the window to the start of VRAM (origin = visible_origin =
    /// vram_base, no rollover).
    pub(crate) fn set_origin(&mut self) -> Result<(), VGAError>
    {
        self.origin = self.vram_base;
        self.visible_origin = self.vram_base;
        self.rolled_over = 0;
        self.set_mem_top(self.vram_base)
    }

    /// Moves the scrollback view by `lines` (negative = Page Up, 0 = snap to
    /// live); only `visible_origin` changes. See `vgac_scroll.md`.
    pub(crate) fn visual_scroll(
        &mut self,
        lines: isize,
    ) -> Result<(), VGAError>
    {
        let scr_end = self
            .origin
            .checked_add(self.size_window)
            .expect("VGA invariant violated: origin end overflow")
            .checked_sub(self.vram_base)
            .expect("VGA invariant violated: screen end is below vram_base");
        let vorigin = self
            .visible_origin
            .checked_sub(self.vram_base)
            .expect("VGA invariant violated: visible_origin is below vram_base");
        let origin = self
            .origin
            .checked_sub(self.vram_base)
            .expect("VGA invariant violated: origin is below vram_base");
        let line_stride = self.size_row;

        if lines == 0 {
            return self.set_mem_top(self.origin);
        }

        let mut margin = SCROLLBACK_MARGIN_LINES
            .checked_mul(line_stride)
            .ok_or(VGAError::OutOfBounds)?;

        let (from, wrap) =
            if self.rolled_over > scr_end.checked_add(margin).ok_or(VGAError::OutOfBounds)? {
                (
                    scr_end,
                    self.rolled_over
                        .checked_add(line_stride)
                        .ok_or(VGAError::OutOfBounds)?,
                )
            } else {
                (0, self.vram_size)
            };

        let relative_visible = (vorigin + wrap - from) % wrap;
        let line_stride = isize::try_from(line_stride).map_err(|_| VGAError::OutOfBounds)?;
        let mut from_off = isize::try_from(relative_visible)
            .map_err(|_| VGAError::OutOfBounds)?
            .checked_add(
                lines
                    .checked_mul(line_stride)
                    .ok_or(VGAError::OutOfBounds)?,
            )
            .ok_or(VGAError::OutOfBounds)?;
        let avail = (origin + wrap - from) % wrap;

        if avail < 2 * margin {
            margin = 0;
        }

        if from_off < isize::try_from(margin).map_err(|_| VGAError::OutOfBounds)? {
            from_off = 0;
        }

        let max_from_off = avail.checked_sub(margin).ok_or(VGAError::OutOfBounds)?;
        if from_off > isize::try_from(max_from_off).map_err(|_| VGAError::OutOfBounds)? {
            from_off = isize::try_from(avail).map_err(|_| VGAError::OutOfBounds)?;
        }

        let from_off = usize::try_from(from_off).map_err(|_| VGAError::OutOfBounds)?;
        let visible_origin = self
            .vram_base
            .checked_add((from + from_off) % wrap)
            .ok_or(VGAError::OutOfBounds)?;

        self.set_mem_top(visible_origin)?;
        Ok(())
    }

    /// Blits a full saved screen (visible + scrollback) back into VRAM and
    /// resets the scroll state. Used when restoring an inactive VT on switch.
    pub(crate) fn restore_screen(
        &mut self,
        src: &ScreenBuffer,
    ) -> Result<(), VGAError>
    {
        let total_cells = (self.vram_end - self.vram_base) / size_of::<Cell>();
        let mut i = 0;
        while i + 1 < total_cells {
            let lo = src.cells[i].to_word() as u32;
            let hi = src.cells[i + 1].to_word() as u32;
            let dword = lo | (hi << 16);
            let addr = self.vram_base + i * size_of::<Cell>();
            // SAFETY: addr is 4-aligned within [vram_base, vram_end).
            unsafe { ptr::write_volatile(addr as *mut u32, dword) };
            i += 2;
        }
        if i < total_cells {
            let addr = self.vram_base + i * size_of::<Cell>();
            // SAFETY: trailing 2-aligned cell within the bounds.
            unsafe { ptr::write_volatile(addr as *mut u16, src.cells[i].to_word()) };
        }
        self.origin = self.vram_base;
        self.visible_origin = self.vram_base;
        self.rolled_over = 0;
        self.set_mem_top(self.origin)?;
        Ok(())
    }

    /// Moves the hardware cursor to (x, y) and records its VRAM address in
    /// `index`.
    pub(crate) fn cursor_position(
        &mut self,
        x: usize,
        y: usize,
    ) -> Result<(), VGAError>
    {
        if x >= self.cols || y >= self.rows {
            return Err(VGAError::OutOfBounds);
        }

        let offset = y
            .checked_mul(self.size_row)
            .and_then(|base| base.checked_add(x * size_of::<Cell>()))
            .ok_or(VGAError::OutOfBounds)?;
        let addr = self
            .origin
            .checked_add(offset)
            .ok_or(VGAError::OutOfBounds)?;
        if addr >= self.vram_end {
            return Err(VGAError::OutOfBounds);
        }

        let cursor = u16::try_from((addr - self.vram_base) / size_of::<Cell>())
            .map_err(|_| VGAError::HardwareError)?;

        // SAFETY: cursor is a validated VGA word offset inside the window.
        unsafe {
            crtc::write(crtc::Register::CursorLocationLow, cursor as u8);
            crtc::write(crtc::Register::CursorLocationHigh, (cursor >> 8) as u8);
        }

        self.index = addr;
        Ok(())
    }

    /// Enables or disables the hardware cursor via the CRTC CursorStart disable
    /// bit, preserving the other bits.
    pub(crate) fn cursor(
        &mut self,
        enabled: bool,
    ) -> Result<(), VGAError>
    {
        let c = crtc::read(crtc::Register::CursorStart);
        let new = if enabled {
            c & CURSOR_ENABLE_MASK
        } else {
            c | CURSOR_DISABLE_MASK
        };
        // SAFETY: valid CursorStart value; only the disable bit is touched.
        unsafe {
            crtc::write(crtc::Register::CursorStart, new);
        }
        Ok(())
    }

    /// Full-screen hardware scroll by `lines`, compacting VRAM when the window
    /// would pass `vram_end`. Returns `Fallback` past half a screen.
    pub(crate) fn scroll(
        &mut self,
        direction: ScrollDirection,
        lines: usize,
        fill: Cell,
    ) -> Result<ScrollResult, VGAError>
    {
        if lines == 0 {
            return Ok(ScrollResult::Handled);
        }

        if lines >= (self.rows / 2) {
            return Ok(ScrollResult::Fallback);
        }

        if self.visible_origin != self.origin {
            self.visual_scroll(0)?;
        }

        let old_origin = self.origin;
        let delta = lines
            .checked_mul(self.size_row)
            .ok_or(VGAError::OutOfBounds)?;
        let fill_word = fill.to_word();

        match direction {
            ScrollDirection::Up => {
                let old_origin_end = old_origin
                    .checked_add(self.size_window)
                    .expect("VGA invariant violated: origin end overflow");

                if old_origin_end
                    .checked_add(delta)
                    .ok_or(VGAError::OutOfBounds)?
                    >= self.vram_end
                {
                    let words_to_copy = self
                        .size_window
                        .checked_sub(delta)
                        .ok_or(VGAError::OutOfBounds)?
                        / size_of::<Cell>();

                    let src_addr = old_origin + delta;
                    // SAFETY: valid ranges, same alignment mod 4, dst <= src.
                    unsafe { vram_copy(src_addr, self.vram_base, words_to_copy) };

                    self.origin = self.vram_base;
                    self.rolled_over = old_origin
                        .checked_sub(self.vram_base)
                        .expect("VGA invariant violated: origin is below vram_base");
                } else {
                    self.origin = self
                        .origin
                        .checked_add(delta)
                        .ok_or(VGAError::OutOfBounds)?;
                }

                let blank_start = self
                    .origin
                    .checked_add(
                        self.size_window
                            .checked_sub(delta)
                            .ok_or(VGAError::OutOfBounds)?,
                    )
                    .ok_or(VGAError::OutOfBounds)?;
                // SAFETY: freshly exposed bottom rows, 4-aligned, within bounds.
                unsafe { vram_fill(blank_start, delta / size_of::<Cell>(), fill_word) };
            }
            ScrollDirection::Down => {
                if old_origin
                    < self
                        .vram_base
                        .checked_add(delta)
                        .ok_or(VGAError::OutOfBounds)?
                {
                    let copy_words = self
                        .size_window
                        .checked_sub(delta)
                        .ok_or(VGAError::OutOfBounds)?
                        / size_of::<Cell>();
                    let new_origin = self
                        .vram_end
                        .checked_sub(self.size_window)
                        .ok_or(VGAError::OutOfBounds)?;
                    let copy_dst = new_origin.checked_add(delta).ok_or(VGAError::OutOfBounds)?;

                    // SAFETY: valid ranges, same alignment mod 4, dst >= src.
                    unsafe { vram_copy(old_origin, copy_dst, copy_words) };

                    self.origin = new_origin;
                    self.rolled_over = 0;
                } else {
                    self.origin = old_origin.checked_sub(delta).ok_or(VGAError::OutOfBounds)?;
                }

                // SAFETY: freshly exposed top rows, 4-aligned, within bounds.
                unsafe { vram_fill(self.origin, delta / size_of::<Cell>(), fill_word) };
            }
        }

        self.visible_origin = self.origin;
        self.set_mem_top(self.origin)?;

        let cursor_offset = self
            .index
            .checked_sub(old_origin)
            .expect("VGA invariant violated: index is below origin");
        self.index = self
            .origin
            .checked_add(cursor_offset)
            .ok_or(VGAError::OutOfBounds)?;

        Ok(ScrollResult::Handled)
    }

    /// Scrolls the sub-region `[top, bottom)` by `lines` via per-row VRAM copies,
    /// in the row order that handles overlap; freed rows are filled with `fill`.
    pub(crate) fn scroll_region(
        &mut self,
        top: usize,
        bottom: usize,
        direction: ScrollDirection,
        lines: usize,
        fill: Cell,
    ) -> Result<(), VGAError>
    {
        if top >= bottom || bottom > self.rows || lines == 0 {
            return Ok(());
        }
        let lines = lines.min(bottom - top - 1).max(1);
        let region_rows = bottom - top;
        let move_rows = region_rows - lines;
        let row_addr = |y: usize| -> usize { self.origin + y * self.size_row };
        let fill_word = fill.to_word();

        match direction {
            ScrollDirection::Up => {
                for r in 0..move_rows {
                    let src = row_addr(top + lines + r);
                    let dst = row_addr(top + r);
                    // SAFETY: disjoint valid rows, 4-aligned.
                    unsafe { vram_copy(src, dst, self.cols) };
                }
                for r in (bottom - lines)..bottom {
                    // SAFETY: valid row, 4-aligned.
                    unsafe { vram_fill(row_addr(r), self.cols, fill_word) };
                }
            }
            ScrollDirection::Down => {
                for r in (0..move_rows).rev() {
                    let src = row_addr(top + r);
                    let dst = row_addr(top + lines + r);
                    // SAFETY: disjoint valid rows, 4-aligned.
                    unsafe { vram_copy(src, dst, self.cols) };
                }
                for r in top..(top + lines) {
                    // SAFETY: valid row, 4-aligned.
                    unsafe { vram_fill(row_addr(r), self.cols, fill_word) };
                }
            }
        }
        Ok(())
    }

    /// Copies the whole usable VRAM (visible + scrollback) into `dst`. Returns
    /// the number of cells copied.
    pub(crate) fn save_screen(
        &self,
        dst: &mut ScreenBuffer,
    ) -> Result<usize, VGAError>
    {
        let total_cells = (self.vram_end - self.vram_base) / size_of::<Cell>();
        let mut i = 0;
        while i + 1 < total_cells {
            let addr = self.vram_base + i * size_of::<Cell>();
            // SAFETY: addr is 4-aligned within [vram_base, vram_end).
            let dword = unsafe { ptr::read_volatile(addr as *const u32) };
            dst.cells[i] = Cell::from((dword & 0xffff) as u16);
            dst.cells[i + 1] = Cell::from((dword >> 16) as u16);
            i += 2;
        }
        if i < total_cells {
            let addr = self.vram_base + i * size_of::<Cell>();
            // SAFETY: trailing 2-aligned cell within the bounds.
            let word = unsafe { ptr::read_volatile(addr as *const u16) };
            dst.cells[i] = Cell::from(word);
        }
        Ok(total_cells)
    }

    /// Reprograms the CRTC geometry for `cols x rows` and resets the window to
    /// VRAM start; unlocks CRTC 00h-07h (VerticalRetraceEnd bit 7) while doing so.
    pub(crate) fn resize(
        &mut self,
        cols: usize,
        rows: usize,
    ) -> Result<(), VGAError>
    {
        assert!(cols > 5, "VGA Error: width must be greater than 5");
        assert!(rows > 5, "VGA Error: height must be greater than 5");

        let size_row = cols
            .checked_mul(size_of::<Cell>())
            .expect("VGA Error: line stride overflow");
        let size_window = size_row
            .checked_mul(rows)
            .expect("VGA Error: window size overflow");

        if size_window > self.vram_size {
            return Err(VGAError::InvalidGeometry);
        }

        if cols % 2 != 0 {
            return Err(VGAError::InvalidGeometry);
        }

        let char_height = ((crtc::read(crtc::Register::MaximumScanLine) & 0x1f) as usize) + 1;
        let total_scanlines = rows
            .checked_mul(char_height)
            .expect("VGA Error: vertical display end overflow");

        if total_scanlines > 1024 {
            return Err(VGAError::InvalidGeometry);
        }

        let vertical_display_end = total_scanlines - 1;

        let vertical_display_end_lo = (vertical_display_end & 0xff) as u8;
        let mut overflow = crtc::read(crtc::Register::Overflow) & !0x42;
        if (vertical_display_end & 0x100) != 0 {
            overflow |= 0x02;
        }
        if (vertical_display_end & 0x200) != 0 {
            overflow |= 0x40;
        }

        let horizontal_display_end =
            u8::try_from(cols - 1).expect("VGA Error: width must be between 1 and 256");

        let offset = u8::try_from(cols >> 1).expect("VGA Error: width must be between 1 and 256");
        let vertical_retrace_end = crtc::read(crtc::Register::VerticalRetraceEnd);

        // SAFETY: CRTC access is serialized; values fit the register widths.
        unsafe {
            crtc::write(
                crtc::Register::VerticalRetraceEnd,
                vertical_retrace_end & !0x80,
            );
            crtc::write(crtc::Register::HorizontalDisplayEnd, horizontal_display_end);
            crtc::write(crtc::Register::VerticalDisplayEnd, vertical_display_end_lo);
            crtc::write(crtc::Register::Offset, offset);
            crtc::write(crtc::Register::Overflow, overflow);
            crtc::write(crtc::Register::VerticalRetraceEnd, vertical_retrace_end);
        }

        self.cols = cols;
        self.rows = rows;
        self.size_window = size_window;
        self.size_row = size_row;

        self.index = self.vram_base;
        self.set_origin()?;
        Ok(())
    }

    /// Inverts fg/bg of every visible cell directly in VRAM (DECSCNM reverse
    /// video), handling the hardware-scroll wraparound.
    pub(crate) fn invert_region(&mut self) -> Result<(), VGAError>
    {
        let cells = self.size_window / size_of::<Cell>();

        for index in 0..cells {
            let offset = index
                .checked_mul(size_of::<Cell>())
                .ok_or(VGAError::OutOfBounds)?;
            let addr = self
                .visible_origin
                .checked_add(offset)
                .ok_or(VGAError::OutOfBounds)?;
            let addr = if addr >= self.vram_end {
                self.vram_base
                    .checked_add(addr - self.vram_end)
                    .ok_or(VGAError::OutOfBounds)?
            } else {
                addr
            };

            // SAFETY: valid cell address in the window (wraparound resolved).
            let word = unsafe { ptr::read_volatile(addr as *const u16) };
            let cell = Cell::from(word);
            let inverted = Cell::new(cell.ch(), cell.bg(), cell.fg()).to_word();

            // SAFETY: same validated address as the read above.
            unsafe {
                ptr::write_volatile(addr as *mut u16, inverted);
            }
        }

        Ok(())
    }

    /// Puts the screen to sleep: blank palette + hidden cursor (VRAM content
    /// preserved; use `clear` to actually erase cells).
    pub(crate) fn blank(&mut self) -> Result<(), VGAError>
    {
        self.cursor(false)?;
        self.palette_blank()?;
        Ok(())
    }

    /// Wakes the screen: restores the palette and shows the cursor.
    pub(crate) fn unblank(&mut self) -> Result<(), VGAError>
    {
        self.palette_unblank()?;
        self.cursor(true)?;
        Ok(())
    }
}
