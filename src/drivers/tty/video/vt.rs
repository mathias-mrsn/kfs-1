use core::fmt;

use super::cell::{Cell, VGAColor};
use super::console::ScrollDirection;
use super::vgacon::{VGAConsole, VGAError};
use crate::drivers::tty::Tty;
use crate::drivers::tty::manager::TtyManager;
use crate::drivers::tty::port::TtyPort;
use crate::utils::write_usize;

const MAX_CSI_PARAMS: usize = 8;
const DEFAULT_CELL: Cell = Cell::new(b' ', VGAColor::LightGray, VGAColor::Black);
const DEFAULT_COLOR: VGAColor = VGAColor::LightGray;

/// Maps an ANSI color index (0-15) to a VGA color (Linux `color_table[]`).
const ANSI_COLOR_TABLE: [VGAColor; 16] = [
    VGAColor::Black,
    VGAColor::Red,
    VGAColor::Green,
    VGAColor::Brown,
    VGAColor::Blue,
    VGAColor::Magenta,
    VGAColor::Cyan,
    VGAColor::LightGray,
    VGAColor::DarkGray,
    VGAColor::LightRed,
    VGAColor::LightGreen,
    VGAColor::Yellow,
    VGAColor::LightBlue,
    VGAColor::Pink,
    VGAColor::LightCyan,
    VGAColor::White,
];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EraseInDisplay
{
    /// ESC [ 0 J — from the cursor to the end of the screen.
    Below      = 0,
    /// ESC [ 1 J — from the start of the screen to the cursor (inclusive).
    Above      = 1,
    /// ESC [ 2 J — the whole visible screen.
    All        = 2,
    /// ESC [ 3 J — scrollback (not implemented).
    Scrollback = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EraseInLine
{
    /// ESC [ 0 K — from the cursor to the end of the line.
    ToEnd   = 0,
    /// ESC [ 1 K — from the start of the line to the cursor (inclusive).
    ToStart = 1,
    /// ESC [ 2 K — the whole line.
    All     = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParserState
{
    /// Linux ESnormal: normal text, no sequence in progress.
    Normal,
    /// Linux ESesc: ESC just received, waiting for the next byte.
    Escape,
    /// Linux ESsquare/ESgetpars: ESC [ received, accumulating params.
    Csi,
    /// Linux ESosc: ESC ] received, consuming until ST (ESC \) or BEL (\x07).
    OscString,
}

#[derive(Debug, Clone, Copy)]
struct Parser
{
    state:       ParserState,
    params:      [usize; MAX_CSI_PARAMS],
    param_index: usize,
    private:     bool,
}

#[derive(Debug, Clone, Copy)]
struct TerminalState
{
    x:              usize,
    y:              usize,
    fg:             VGAColor,
    bg:             VGAColor,
    reverse:        bool,
    need_wrap:      bool,
    /// DECAWM (?7) — autowrap mode.
    autowrap:       bool,
    /// DECTCEM (?25) — cursor visibility.
    cursor_visible: bool,
    /// DECSCNM (?5) — reverse video screen.
    reverse_screen: bool,
}

/// Default `TerminalState`; `cursor_visible = true` as on Linux (DECTCEM on).
const fn default_state() -> TerminalState
{
    TerminalState {
        x:              0,
        y:              0,
        fg:             DEFAULT_COLOR,
        bg:             VGAColor::Black,
        reverse:        false,
        need_wrap:      false,
        autowrap:       true,
        cursor_visible: true,
        reverse_screen: false,
    }
}

const fn default_parser() -> Parser
{
    Parser {
        state:       ParserState::Normal,
        params:      [0; MAX_CSI_PARAMS],
        param_index: 0,
        private:     false,
    }
}

/// Maximum capacity of a VT's logical buffer, in cells (matches the VGA VRAM).
pub(crate) use super::console::SCREEN_BUFFER_CELLS as VT_BUFFER_CELLS;
use super::console::ScreenBuffer;

/// Simplified Virtual Terminal inspired by the Linux VT.
pub(crate) struct VirtualTerminal
{
    /// Console number, equivalent of `vc_num` on the Linux side.
    num:         usize,
    /// Physical backend, source of truth for the current geometry.
    c:           VGAConsole,
    /// Lines in the logical buffer; `cols * buffer_rows <= VT_BUFFER_CELLS`.
    buffer_rows: usize,
    /// Logical buffer, used only to save/restore on VT switches (stale
    /// otherwise: the VRAM is the source of truth).
    buffer:      ScreenBuffer,
    /// Current terminal state: cursor, colors and simple modes.
    state:       TerminalState,
    /// Snapshot of `state` taken on DECSC, restored by DECRC.
    saved_state: TerminalState,
    /// ESC/CSI parser state.
    parser:      Parser,
    /// First logical cell of the current screen.
    origin:      usize,
    /// Current logical position in `buffer`.
    pos:         usize,
    /// First line of the scrollable region.
    top:         usize,
    /// Line just past the scrollable region.
    bottom:      usize,
    /// DEC origin mode: absolute movements start from `top`.
    decom:       bool,
    /// First "live" line of the buffer, capped at `buffer_rows - rows`.
    visible_top: usize,
    /// Scrollback offset in lines back from the live position (0 = live).
    view_offset: usize,
    /// Cell used for erasing.
    erase:       Cell,

    /// Terminal-generated replies (DSR/CPR), drained into the Tty input queue.
    reply_buf: [u8; 32],
    reply_len: usize,

    /// Bridge to the associated Tty + driver (Linux `vc_data.port`).
    pub(crate) port: TtyPort,
}

impl VirtualTerminal
{
    /// Builds a `VirtualTerminal` in place at `ptr`, so the buffer never
    /// transits the stack.
    ///
    /// # Safety
    ///
    /// `ptr` must be uninitialized memory sized and aligned for `Self`, and
    /// exclusively owned by the caller during initialization.
    pub(crate) unsafe fn init_in_place(
        ptr: *mut Self,
        c: VGAConsole,
        cols: usize,
        rows: usize,
        buffer_rows: usize,
    )
    {
        use core::ptr::addr_of_mut;

        debug_assert!(
            cols * buffer_rows <= VT_BUFFER_CELLS,
            "VT geometry exceeds buffer capacity"
        );
        debug_assert!(rows <= buffer_rows, "rows must be <= buffer_rows");

        // SAFETY: each write targets an uninitialized field of matching size.
        addr_of_mut!((*ptr).num).write(0);
        addr_of_mut!((*ptr).c).write(c);
        addr_of_mut!((*ptr).buffer_rows).write(buffer_rows);

        let buf = addr_of_mut!((*ptr).buffer.cells) as *mut Cell;
        for i in 0..VT_BUFFER_CELLS {
            buf.add(i).write(DEFAULT_CELL);
        }

        addr_of_mut!((*ptr).state).write(default_state());
        addr_of_mut!((*ptr).saved_state).write(default_state());
        addr_of_mut!((*ptr).parser).write(default_parser());
        addr_of_mut!((*ptr).origin).write(0);
        addr_of_mut!((*ptr).pos).write(0);
        addr_of_mut!((*ptr).top).write(0);
        addr_of_mut!((*ptr).bottom).write(rows);
        addr_of_mut!((*ptr).decom).write(false);
        addr_of_mut!((*ptr).visible_top).write(0);
        addr_of_mut!((*ptr).view_offset).write(0);
        addr_of_mut!((*ptr).erase).write(DEFAULT_CELL);
        addr_of_mut!((*ptr).reply_buf).write([0u8; 32]);
        addr_of_mut!((*ptr).reply_len).write(0);
        addr_of_mut!((*ptr).port).write(TtyPort::empty());

        let this = &mut *ptr;
        this.pos = this.origin;
        this.reset_terminal(true);
    }

    /// Resets the terminal to its default state.
    fn reset_terminal(
        &mut self,
        do_clear: bool,
    )
    {
        self.top = 0;
        self.bottom = self.c.rows;
        self.parser = default_parser();
        self.state = default_state();
        self.default_attr();
        self.update_attr();
        self.gotoxy(0, 0);
        self.save_cur();
        if do_clear {
            let _ = self.csi_J(EraseInDisplay::All);
        }
    }

    fn default_attr(&mut self)
    {
        self.state.fg = DEFAULT_COLOR;
        self.state.bg = VGAColor::Black;
        self.state.reverse = false;
    }

    /// Update the erase cell with the current foreground and background colors.
    fn update_attr(&mut self) { self.erase = Cell::new(b' ', self.state.fg, self.state.bg); }

    /// Sends an already-built cell to the backend; does not move the cursor.
    fn putcell(
        &mut self,
        cell: Cell,
        y: usize,
        x: usize,
    ) -> Result<(), VGAError>
    {
        if x >= self.c.cols || y >= self.c.rows {
            return Err(VGAError::OutOfBounds);
        }

        self.c.put_cell(x, y, cell)
    }

    /// Advances the visible window one line, keeping the content above as
    /// scrollback until the buffer is full (then the oldest line is lost).
    fn advance_into_history(&mut self) -> Result<(), VGAError>
    {
        self.c
            .scroll(ScrollDirection::Up, 1, self.erase)?;

        if self.visible_top + self.c.rows < self.buffer_rows {
            self.visible_top += 1;
            self.origin = self.visible_top * self.c.cols;
            self.pos += self.c.cols;
        }
        self.view_offset = 0;
        Ok(())
    }

    /// Pending reply bytes; the caller must `clear_reply` once consumed.
    pub(crate) fn reply_bytes(&self) -> &[u8] { &self.reply_buf[..self.reply_len] }

    pub(crate) fn clear_reply(&mut self) { self.reply_len = 0; }

    /// Scrolls a region of lines and clears the released ones.
    fn scroll(
        &mut self,
        top: usize,
        bottom: usize,
        direction: ScrollDirection,
        mut lines: usize,
    ) -> Result<(), VGAError>
    {
        if top >= bottom || bottom > self.c.rows || lines == 0 {
            return Ok(());
        }

        let rows = bottom - top;
        if top
            .checked_add(lines)
            .is_none_or(|line_end| line_end >= bottom)
        {
            lines = rows - 1;
        }
        if lines == 0 {
            return Ok(());
        }

        self.c
            .scroll_region(top, bottom, direction, lines, self.erase)
    }

    /// Set the hardware cursor position to the current logical position and
    /// enable its display without modifying `state.cursor_visible`.
    pub(crate) fn set_cursor(&mut self) -> Result<(), VGAError>
    {
        self.c.cursor_position(self.state.x, self.state.y)?;
        self.c.cursor(true)
    }

    /// Hide the hardware cursor without modifying `state.cursor_visible`.
    pub(crate) fn hide_cursor(&mut self) -> Result<(), VGAError> { self.c.cursor(false) }

    /// Resize the logical and physical display.
    pub(crate) fn resize(
        &mut self,
        cols: usize,
        rows: usize,
    ) -> Result<(), VGAError>
    {
        let buffer_rows = (VT_BUFFER_CELLS / cols).max(rows);
        if cols.saturating_mul(buffer_rows) > VT_BUFFER_CELLS {
            return Err(VGAError::InvalidGeometry);
        }

        self.c.resize(cols, rows)?;

        self.buffer_rows = buffer_rows;

        self.c.clear(0, 0, rows * cols, self.erase)?;

        self.state.x = 0;
        self.state.y = 0;
        self.state.need_wrap = false;
        self.origin = 0;
        self.pos = 0;
        self.top = 0;
        self.bottom = rows;
        self.visible_top = 0;
        self.view_offset = 0;

        Ok(())
    }

    // Redraw / backend

    /// Linux `redraw_screen`. The VRAM already holds the content, so this
    /// only repositions the cursor.
    fn redraw_screen(&mut self) -> Result<(), VGAError>
    {
        if self.view_offset > 0 {
            self.hide_cursor()?;
        } else if self.state.cursor_visible {
            self.set_cursor()?;
        }
        Ok(())
    }

    // Scrollback (Page Up / Page Down)

    /// Scrolls back `n` lines, delegating to the backend's VRAM rolled_over.
    pub(crate) fn scroll_back(
        &mut self,
        n: usize,
    ) -> Result<(), VGAError>
    {
        self.c.visual_scroll(-(n as isize))?;
        self.view_offset = (self.view_offset + n).min(self.visible_top);
        Ok(())
    }

    /// Moves forward `n` lines in the scrollback (toward the present).
    pub(crate) fn scroll_forward(
        &mut self,
        n: usize,
    ) -> Result<(), VGAError>
    {
        self.c.visual_scroll(n as isize)?;
        self.view_offset = self.view_offset.saturating_sub(n);
        Ok(())
    }

    /// Jumps directly to the live position (default view).
    pub(crate) fn scroll_snap_live(&mut self) -> Result<(), VGAError>
    {
        if self.view_offset > 0 {
            self.c.visual_scroll(0)?;
            self.view_offset = 0;
        }
        Ok(())
    }

    /// Linux `con_flush`. No-op: every cell is already written directly.
    fn con_flush(&mut self) -> Result<(), VGAError> { Ok(()) }

    /// Linux `flush_scrollback`. Cancels an ongoing scrollback.
    fn flush_scrollback(&mut self) -> Result<(), VGAError>
    {
        if self.visible_top != 0 {
            self.visible_top = 0;
            self.redraw_screen()?;
        }
        Ok(())
    }

    /// Linux `scrolldelta`. Shifts the visible window by `lines` (negative =
    /// toward the past).
    fn scrolldelta(
        &mut self,
        lines: isize,
    ) -> Result<(), VGAError>
    {
        let max_top = self.buffer_rows.saturating_sub(self.c.rows);
        let new_top = if lines >= 0 {
            self.visible_top.saturating_add(lines as usize).min(max_top)
        } else {
            self.visible_top.saturating_sub((-lines) as usize)
        };

        if new_top != self.visible_top {
            self.visible_top = new_top;
            self.redraw_screen()?;
        }
        Ok(())
    }

    /// Linux `scrollback`. Moves the visible window back `lines` lines.
    fn scrollback(
        &mut self,
        lines: usize,
    ) -> Result<(), VGAError>
    {
        self.scrolldelta(-(lines as isize))
    }

    /// Linux `scrollfront`. Moves the visible window forward `lines` lines.
    fn scrollfront(
        &mut self,
        lines: usize,
    ) -> Result<(), VGAError>
    {
        self.scrolldelta(lines as isize)
    }

    // Screen access

    /// Linux `screen_pos`. Index into `buffer` for (x, y); `viewed` starts
    /// from `visible_top` instead of `origin`.
    fn screen_pos(
        &self,
        x: usize,
        y: usize,
        viewed: bool,
    ) -> usize
    {
        let base = if viewed {
            self.visible_top * self.c.cols
        } else {
            self.origin
        };
        base + y * self.c.cols + x
    }

    /// Linux `getconsxy`. Current cursor position.
    fn getconsxy(&self) -> (usize, usize) { (self.state.x, self.state.y) }

    /// Linux `putconsxy`. Moves the cursor to (x, y) and shows it.
    fn putconsxy(
        &mut self,
        x: usize,
        y: usize,
    ) -> Result<(), VGAError>
    {
        self.gotoxy(x, y);
        if self.state.cursor_visible {
            self.set_cursor()?;
        }
        Ok(())
    }

    // Switch / blank

    /// Linux `do_blank_screen`. Blanks the screen via the backend.
    fn do_blank_screen(&mut self) -> Result<(), VGAError> { self.c.blank() }

    /// Linux `do_unblank_screen`. Wakes from blanking and redraws.
    fn do_unblank_screen(&mut self) -> Result<(), VGAError>
    {
        self.c.unblank()?;
        self.redraw_screen()
    }

    /// Linux `poke_blanked_console`. Wakes the console if it was blanked.
    fn poke_blanked_console(&mut self) -> Result<(), VGAError> { self.do_unblank_screen() }

    // Snapshot / restore

    /// Snapshots the per-VT state into `dst` with a BSS-to-BSS copy, so the
    /// ~49 KiB buffer never transits the stack.
    fn snapshot_into(
        &self,
        dst: &mut VtBackup,
    )
    {
        use core::ptr::{addr_of, addr_of_mut, copy_nonoverlapping};

        // SAFETY: src and dst are distinct valid references, whole buffer copy.
        unsafe {
            copy_nonoverlapping(
                addr_of!(self.buffer.cells) as *const Cell,
                addr_of_mut!(dst.buffer.cells) as *mut Cell,
                VT_BUFFER_CELLS,
            );
        }

        dst.num = self.num;
        dst.buffer_rows = self.buffer_rows;
        dst.state = self.state;
        dst.saved_state = self.saved_state;
        dst.parser = self.parser;
        dst.origin = self.origin;
        dst.pos = self.pos;
        dst.top = self.top;
        dst.bottom = self.bottom;
        dst.decom = self.decom;
        dst.visible_top = self.visible_top;
        dst.view_offset = self.view_offset;
        dst.erase = self.erase;
        dst.port = self.port;
    }

    /// Restores the per-VT state from `src`. Counterpart of `snapshot_into`.
    fn restore_from(
        &mut self,
        src: &VtBackup,
    )
    {
        use core::ptr::{addr_of, addr_of_mut, copy_nonoverlapping};

        // SAFETY: cf. snapshot_into.
        unsafe {
            copy_nonoverlapping(
                addr_of!(src.buffer.cells) as *const Cell,
                addr_of_mut!(self.buffer.cells) as *mut Cell,
                VT_BUFFER_CELLS,
            );
        }

        self.num = src.num;
        self.buffer_rows = src.buffer_rows;
        self.state = src.state;
        self.saved_state = src.saved_state;
        self.parser = src.parser;
        self.origin = src.origin;
        self.pos = src.pos;
        self.top = src.top;
        self.bottom = src.bottom;
        self.decom = src.decom;
        self.visible_top = src.visible_top;
        self.view_offset = src.view_offset;
        self.erase = src.erase;
        self.port = src.port;
    }
    /// Inverts fg/bg of every visible cell (DECSCNM), through the backend.
    /// `start` and `count` are unused: only the full-screen case is needed.
    fn invert_screen(
        &mut self,
        _start: usize,
        _count: usize,
    ) -> Result<(), VGAError>
    {
        for y in 0..self.c.rows {
            for x in 0..self.c.cols {
                let cell = self.c.read_cell(x, y)?;
                self.c.put_cell(x, y, cell.invert())?;
            }
        }
        Ok(())
    }

    /// ESC [ <params> m — Select Graphic Rendition. Bold, italic, underline
    /// and blink are not handled.
    #[allow(non_snake_case)]
    fn csi_m(&mut self)
    {
        for i in 0..=self.parser.param_index {
            match self.parser.params[i] {
                0 => self.default_attr(),
                7 => self.state.reverse = true,
                27 => self.state.reverse = false,
                n @ 30..=37 => self.state.fg = ANSI_COLOR_TABLE[n - 30],
                39 => self.state.fg = DEFAULT_COLOR,
                n @ 40..=47 => self.state.bg = ANSI_COLOR_TABLE[n - 40],
                49 => self.state.bg = VGAColor::Black,
                n @ 90..=97 => self.state.fg = ANSI_COLOR_TABLE[n - 90 + 8],
                n @ 100..=107 => self.state.bg = ANSI_COLOR_TABLE[n - 100 + 8],
                _ => {}
            }
        }
        self.update_attr();
    }

    /// Moves the cursor using user-relative coordinates.
    fn gotoxy(
        &mut self,
        x: usize,
        y: usize,
    )
    {
        self.state.x = x.min(self.c.cols - 1);
        self.state.y = y.min(self.c.rows - 1);
        self.pos = self.origin + self.state.y * self.c.cols + self.state.x;
        self.state.need_wrap = false;
    }

    /// Moves the cursor in absolute screen coordinates, offsetting `y` by
    /// `self.top` when DECOM (origin mode) is active.
    fn gotoxay(
        &mut self,
        x: usize,
        y: usize,
    )
    {
        let y = if self.decom { self.top + y } else { y };
        self.gotoxy(x, y);
    }

    /// DECSC (ESC 7 or CSI s) — saves the full terminal state.
    fn save_cur(&mut self) { self.saved_state = self.state; }

    /// DECRC (ESC 8 or CSI u) — restores the state saved by `save_cur` and
    /// re-synchronizes `pos`, which is not part of `state`.
    fn restore_cur(&mut self)
    {
        self.state = self.saved_state;
        self.pos = self.origin + self.state.y * self.c.cols + self.state.x;
        self.update_attr();
    }

    /// Line Feed: moves the cursor down one line, or scrolls the active
    /// region if the cursor is already on its last line.
    // TODO: re-check `lf` against Linux (`bottom`, `need_wrap`, `pos`).
    fn lf(&mut self) -> Result<(), VGAError>
    {
        if self.state.y + 1 == self.bottom {
            if self.top == 0 && self.bottom == self.c.rows {
                self.advance_into_history()?;
            } else {
                self.scroll(self.top, self.bottom, ScrollDirection::Up, 1)?;
            }
        } else if self.state.y < self.c.rows - 1 {
            self.state.y += 1;
            self.pos += self.c.cols;
        }

        self.state.need_wrap = false;
        Ok(())
    }

    /// Reverse Index: moves the cursor up one line, or scrolls the active
    /// region down if the cursor is already on its first line.
    // TODO: re-check `ri` against Linux (`top`, scroll down, `pos`).
    fn ri(&mut self) -> Result<(), VGAError>
    {
        if self.state.y == self.top {
            self.scroll(self.top, self.bottom, ScrollDirection::Down, 1)?;
        } else if self.state.y > 0 {
            self.state.y -= 1;
            self.pos -= self.c.cols;
        }

        self.state.need_wrap = false;
        Ok(())
    }

    /// Carriage Return: moves the cursor back to column 0 of the same line.
    fn cr(&mut self)
    {
        self.pos -= self.state.x;
        self.state.x = 0;
        self.state.need_wrap = false;
    }

    /// Horizontal Tab: advances to the next 8-column stop, never past the
    /// last column. Custom tab stops (ESC H, CSI g) are not supported.
    fn ht(&mut self)
    {
        let next_stop = (self.state.x / 8 + 1) * 8;
        let new_x = next_stop.min(self.c.cols - 1);
        if new_x != self.state.x {
            self.pos += new_x - self.state.x;
            self.state.x = new_x;
            self.state.need_wrap = false;
        }
    }

    /// Appends bytes to the terminal reply buffer (DSR/CPR).
    /// Silently truncates if the buffer is full.
    fn push_reply(
        &mut self,
        s: &[u8],
    )
    {
        let room = self.reply_buf.len() - self.reply_len;
        let n = s.len().min(room);
        self.reply_buf[self.reply_len..self.reply_len + n].copy_from_slice(&s[..n]);
        self.reply_len += n;
    }

    /// Linux `bs`. Moves the cursor back one column without erasing.
    // TODO: re-check `bs` against Linux (behavior when `x == 0`).
    fn bs(&mut self)
    {
        if self.state.x > 0 {
            self.pos -= 1;
            self.state.x -= 1;
            self.state.need_wrap = false;
        }
    }

    /// ESC [ <mode> J — Erase in Display (Linux `csi_J`). Mode 3
    /// (scrollback) is not implemented and ignored.
    #[allow(non_snake_case)]
    fn csi_J(
        &mut self,
        mode: EraseInDisplay,
    ) -> Result<(), VGAError>
    {
        let (x, y, count) = match mode {
            EraseInDisplay::Below => {
                let remaining_line = self.c.cols - self.state.x;
                let remaining_lines = (self.c.rows - 1 - self.state.y) * self.c.cols;
                (self.state.x, self.state.y, remaining_line + remaining_lines)
            }
            EraseInDisplay::Above => {
                (0, 0, self.state.y * self.c.cols + self.state.x + 1)
            }
            EraseInDisplay::All => (0, 0, self.c.rows * self.c.cols),
            EraseInDisplay::Scrollback => return Ok(()),
        };

        self.c.clear(x, y, count, self.erase)?;
        self.state.need_wrap = false;
        Ok(())
    }

    /// ESC [ <mode> K — Erase in Line (Linux `csi_K`).
    #[allow(non_snake_case)]
    fn csi_K(
        &mut self,
        mode: EraseInLine,
    ) -> Result<(), VGAError>
    {
        let (x, count) = match mode {
            EraseInLine::ToEnd => (self.state.x, self.c.cols - self.state.x),
            EraseInLine::ToStart => (0, self.state.x + 1),
            EraseInLine::All => (0, self.c.cols),
        };

        self.c.clear(x, self.state.y, count, self.erase)?;
        self.state.need_wrap = false;
        Ok(())
    }

    /// ESC [ <n> X — Erase Character (Linux `csi_X`). Erases `n` cells from
    /// the cursor, clamped to the end of the line; does not move the cursor.
    #[allow(non_snake_case)]
    fn csi_X(
        &mut self,
        mut count: usize,
    ) -> Result<(), VGAError>
    {
        if count == 0 {
            return Err(VGAError::InvalidArgument);
        }
        count = count.min(self.c.cols - self.state.x);
        self.c
            .clear(self.state.x, self.state.y, count, self.erase)?;
        self.state.need_wrap = false;
        Ok(())
    }

    /// Inserts `nr` blanks at the cursor (Linux `insert_char`), pushing the
    /// rest of the line right; what falls off the end is lost.
    fn insert_char(
        &mut self,
        mut nr: usize,
    ) -> Result<(), VGAError>
    {
        if nr == 0 {
            return Err(VGAError::InvalidArgument);
        }

        let remaining = self.c.cols - self.state.x;
        nr = nr.min(remaining);
        let y = self.state.y;
        let start_x = self.state.x;

        for x in (start_x..self.c.cols - nr).rev() {
            let cell = self.c.read_cell(x, y)?;
            self.c.put_cell(x + nr, y, cell)?;
        }
        self.c.clear(start_x, y, nr, self.erase)?;
        self.state.need_wrap = false;
        Ok(())
    }

    /// Deletes `nr` characters at the cursor (Linux `delete_char`), pulling
    /// the rest of the line left and blanking the freed end.
    fn delete_char(
        &mut self,
        mut nr: usize,
    ) -> Result<(), VGAError>
    {
        if nr == 0 {
            return Err(VGAError::InvalidArgument);
        }

        let remaining = self.c.cols - self.state.x;
        nr = nr.min(remaining);
        let y = self.state.y;
        let start_x = self.state.x;

        for x in start_x..self.c.cols - nr {
            let cell = self.c.read_cell(x + nr, y)?;
            self.c.put_cell(x, y, cell)?;
        }
        self.c
            .clear(self.c.cols - nr, y, nr, self.erase)?;
        self.state.need_wrap = false;
        Ok(())
    }

    /// ESC [ <n> @ — Insert Character (Linux `csi_at`); 0 means 1.
    #[allow(non_snake_case)]
    fn csi_at(
        &mut self,
        mut nr: usize,
    ) -> Result<(), VGAError>
    {
        if nr == 0 {
            nr = 1;
        }
        nr = nr.min(self.c.cols - self.state.x);
        self.insert_char(nr)
    }

    /// ESC [ <n> L — Insert Line (Linux `csi_L`). Lines from the cursor down
    /// are pushed toward `bottom`; those past it are lost.
    #[allow(non_snake_case)]
    fn csi_L(
        &mut self,
        mut nr: usize,
    ) -> Result<(), VGAError>
    {
        if nr == 0 {
            nr = 1;
        }
        nr = nr.min(self.c.rows - self.state.y);
        self.scroll(self.state.y, self.bottom, ScrollDirection::Down, nr)?;
        self.state.need_wrap = false;
        Ok(())
    }

    /// ESC [ <n> P — Delete Character (Linux `csi_P`); 0 means 1.
    #[allow(non_snake_case)]
    fn csi_P(
        &mut self,
        mut nr: usize,
    ) -> Result<(), VGAError>
    {
        if nr == 0 {
            nr = 1;
        }
        nr = nr.min(self.c.cols - self.state.x);
        self.delete_char(nr)
    }

    /// ESC [ <n> M — Delete Line (Linux `csi_M`). Lines below move up and
    /// blank lines appear at the bottom.
    #[allow(non_snake_case)]
    fn csi_M(
        &mut self,
        mut nr: usize,
    ) -> Result<(), VGAError>
    {
        if nr == 0 {
            nr = 1;
        }
        nr = nr.min(self.c.rows - self.state.y);
        self.scroll(self.state.y, self.bottom, ScrollDirection::Up, nr)?;
        self.state.need_wrap = false;
        Ok(())
    }

    /// Linux `vc_reset_params`. Clears the accumulated CSI parameters.
    fn vc_reset_params(&mut self)
    {
        self.parser.params = [0; MAX_CSI_PARAMS];
        self.parser.param_index = 0;
        self.parser.private = false;
    }

    /// Linux `vc_is_control`. True for the C0 range and DEL.
    fn vc_is_control(c: u8) -> bool { c < 0x20 || c == 0x7f }

    /// Linux `vc_translate_ascii`. Returns printables as-is and `None` for
    /// controls; no G0/G1 charset or UTF-8 layer.
    fn vc_translate_ascii(c: u8) -> Option<u8>
    {
        if Self::vc_is_control(c) {
            None
        } else {
            Some(c)
        }
    }

    /// Linux `handle_ascii`. Writes a printable at the cursor then advances,
    /// wrapping first (cr + lf) when `need_wrap` and `autowrap` are both set.
    fn handle_ascii(
        &mut self,
        c: u8,
    ) -> Result<(), VGAError>
    {
        if self.state.need_wrap {
            if self.state.autowrap {
                self.cr();
                self.lf()?;
            } else {
                self.pos -= 1;
                self.state.need_wrap = false;
            }
        }

        let (fg, bg) = if self.state.reverse {
            (self.state.bg, self.state.fg)
        } else {
            (self.state.fg, self.state.bg)
        };
        let cell = Cell::new(c, fg, bg);

        self.putcell(cell, self.state.y, self.state.x)?;

        if self.state.x == self.c.cols - 1 {
            self.state.need_wrap = true;
        } else {
            self.state.x += 1;
            self.pos += 1;
        }
        Ok(())
    }

    /// Linux `vc_con_write_normal`. Writes one printable byte.
    fn vc_con_write_normal(
        &mut self,
        c: u8,
    ) -> Result<(), VGAError>
    {
        match Self::vc_translate_ascii(c) {
            Some(byte) => self.handle_ascii(byte),
            None => Ok(()),
        }
    }

    /// DECSET ?1049 / ?47 — alternate screen. Silent stub: no second buffer.
    // TODO: add an alternate buffer once the heap allocator is available.
    fn enter_alt_screen(&mut self)
    {
    }

    /// Linux `leave_alt_screen`. Silent stub, cf. `enter_alt_screen`.
    fn leave_alt_screen(&mut self)
    {
    }

    /// Linux `ansi_control_string`. Consumes one byte of an OSC/DCS/APC/PM
    /// string, ignoring the content until ST (ESC \, via `handle_esc`) or BEL.
    fn ansi_control_string(
        &mut self,
        c: u8,
    )
    {
        if c == 0x07 {
            self.parser.state = ParserState::Normal;
        }
    }

    /// ESC [ ? <n> h/l — DEC private modes set/reset (Linux `csi_DEC_hl`).
    /// Handles ?5, ?6, ?7, ?25 and ?47/?1047/?1049.
    #[allow(non_snake_case)]
    fn csi_DEC_hl(
        &mut self,
        on: bool,
    ) -> Result<(), VGAError>
    {
        for i in 0..=self.parser.param_index {
            match self.parser.params[i] {
                5 => {
                    if self.state.reverse_screen != on {
                        self.state.reverse_screen = on;
                        self.invert_screen(self.origin, self.c.rows * self.c.cols)?;
                    }
                }
                6 => {
                    self.decom = on;
                    self.gotoxay(0, 0);
                }
                7 => self.state.autowrap = on,
                25 => {
                    self.state.cursor_visible = on;
                    if on {
                        self.set_cursor()?;
                    } else {
                        self.hide_cursor()?;
                    }
                }
                47 | 1047 | 1049 => {
                    if on {
                        self.enter_alt_screen();
                    } else {
                        self.leave_alt_screen();
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// ESC [ <n> h/l — ANSI modes set/reset (Linux `csi_hl`). None
    /// implemented; IRM (4) would be the one to add with insert mode.
    fn csi_hl(
        &mut self,
        _on: bool,
    )
    {
    }

    /// Linux `csi_DEC`. Dispatches the final byte of an ESC [ ? ... sequence.
    #[allow(non_snake_case)]
    fn csi_DEC(
        &mut self,
        final_byte: u8,
    ) -> Result<(), VGAError>
    {
        match final_byte {
            b'h' => self.csi_DEC_hl(true)?,
            b'l' => self.csi_DEC_hl(false)?,
            _ => {}
        }
        Ok(())
    }

    /// Linux `csi_ECMA`. Dispatches the final byte of an ECMA-48 sequence,
    /// with params in `self.parser.params[0..=param_index]`.
    #[allow(non_snake_case)]
    fn csi_ECMA(
        &mut self,
        final_byte: u8,
    ) -> Result<(), VGAError>
    {
        let p0 = self.parser.params[0];
        let p0_default_1 = if p0 == 0 { 1 } else { p0 };

        match final_byte {
            b'@' => self.csi_at(p0)?,
            b'A' => {
                let y = self.state.y.saturating_sub(p0_default_1);
                self.gotoxy(self.state.x, y);
            }
            b'B' | b'e' => {
                let y = (self.state.y + p0_default_1).min(self.c.rows - 1);
                self.gotoxy(self.state.x, y);
            }
            b'C' | b'a' => {
                let x = (self.state.x + p0_default_1).min(self.c.cols - 1);
                self.gotoxy(x, self.state.y);
            }
            b'D' => {
                let x = self.state.x.saturating_sub(p0_default_1);
                self.gotoxy(x, self.state.y);
            }
            b'E' => {
                let y = (self.state.y + p0_default_1).min(self.c.rows - 1);
                self.gotoxy(0, y);
            }
            b'F' => {
                let y = self.state.y.saturating_sub(p0_default_1);
                self.gotoxy(0, y);
            }
            b'G' | b'`' => {
                let x = p0_default_1.saturating_sub(1).min(self.c.cols - 1);
                self.gotoxy(x, self.state.y);
            }
            b'H' | b'f' => {
                let row = if p0 == 0 { 1 } else { p0 };
                let col = if self.parser.params[1] == 0 {
                    1
                } else {
                    self.parser.params[1]
                };
                self.gotoxay(col - 1, row - 1);
            }
            b'J' => match p0 {
                0 => self.csi_J(EraseInDisplay::Below)?,
                1 => self.csi_J(EraseInDisplay::Above)?,
                2 => self.csi_J(EraseInDisplay::All)?,
                3 => self.csi_J(EraseInDisplay::Scrollback)?,
                _ => {}
            },
            b'K' => match p0 {
                0 => self.csi_K(EraseInLine::ToEnd)?,
                1 => self.csi_K(EraseInLine::ToStart)?,
                2 => self.csi_K(EraseInLine::All)?,
                _ => {}
            },
            b'L' => self.csi_L(p0)?,
            b'M' => self.csi_M(p0)?,
            b'P' => self.csi_P(p0)?,
            b'X' => self.csi_X(p0_default_1)?,
            b'd' => {
                let y = p0_default_1.saturating_sub(1).min(self.c.rows - 1);
                self.gotoxay(self.state.x, y);
            }
            b'm' => self.csi_m(),
            b'n' => match p0 {
                5 => self.push_reply(b"\x1b[0n"),
                6 => {
                    let mut buf = [0u8; 16];
                    let mut len = 0;
                    buf[len] = 0x1b;
                    len += 1;
                    buf[len] = b'[';
                    len += 1;
                    len += write_usize(&mut buf[len..], self.state.y + 1);
                    buf[len] = b';';
                    len += 1;
                    len += write_usize(&mut buf[len..], self.state.x + 1);
                    buf[len] = b'R';
                    len += 1;
                    self.push_reply(&buf[..len]);
                }
                _ => {}
            },
            b'r' => {
                let top = if p0 == 0 { 1 } else { p0 } - 1;
                let bottom = if self.parser.params[1] == 0 {
                    self.c.rows
                } else {
                    self.parser.params[1]
                };
                if top < bottom && bottom <= self.c.rows {
                    self.top = top;
                    self.bottom = bottom;
                    self.gotoxay(0, 0);
                }
            }
            b's' => self.save_cur(),
            b'u' => self.restore_cur(),
            _ => {}
        }
        Ok(())
    }

    /// Linux `handle_esc`. Dispatches the byte following ESC; charsets and
    /// line attrs (ESC ( ) % #) are swallowed instead of entering a sub-state.
    fn handle_esc(
        &mut self,
        c: u8,
    ) -> Result<(), VGAError>
    {
        self.parser.state = ParserState::Normal;
        match c {
            b'[' => {
                self.vc_reset_params();
                self.parser.state = ParserState::Csi;
            }
            b']' => {
                self.parser.state = ParserState::OscString;
            }
            b'\\' => {}
            b'D' => self.lf()?,
            b'E' => {
                self.cr();
                self.lf()?;
            }
            b'M' => self.ri()?,
            b'7' => self.save_cur(),
            b'8' => self.restore_cur(),
            b'c' => self.reset_terminal(true),
            _ => {}
        }
        Ok(())
    }

    /// Linux `do_con_trol`. Consumes one byte and advances the parser state;
    /// C0 controls are handled before the state switch, in every state.
    fn do_con_trol(
        &mut self,
        c: u8,
    ) -> Result<(), VGAError>
    {
        match c {
            0x08 => {
                self.bs();
                return Ok(());
            }
            0x09 => {
                self.ht();
                return Ok(());
            }
            0x0a | 0x0b | 0x0c => {
                self.lf()?;
                return Ok(());
            }
            0x0d => {
                self.cr();
                return Ok(());
            }
            0x7f => return Ok(()),
            0x1b => {
                self.parser.state = ParserState::Escape;
                return Ok(());
            }
            _ => {}
        }

        match self.parser.state {
            ParserState::Normal => {
            }
            ParserState::Escape => self.handle_esc(c)?,
            ParserState::Csi => {
                if c == b'?' && self.parser.param_index == 0 && self.parser.params[0] == 0 {
                    self.parser.private = true;
                    return Ok(());
                }
                if c == b';' {
                    if self.parser.param_index + 1 < MAX_CSI_PARAMS {
                        self.parser.param_index += 1;
                    }
                    return Ok(());
                }
                if c.is_ascii_digit() {
                    let digit = (c - b'0') as usize;
                    let p = &mut self.parser.params[self.parser.param_index];
                    *p = p.saturating_mul(10).saturating_add(digit);
                    return Ok(());
                }
                self.parser.state = ParserState::Normal;
                if self.parser.private {
                    self.csi_DEC(c)?;
                } else {
                    self.csi_ECMA(c)?;
                }
            }
            ParserState::OscString => self.ansi_control_string(c),
        }
        Ok(())
    }

    /// Linux `do_con_write`. Consumes a burst of bytes, routing printables to
    /// `handle_ascii` and the rest to `do_con_trol`; snaps the view to live.
    pub(crate) fn do_con_write(
        &mut self,
        bytes: &[u8],
    ) -> Result<(), VGAError>
    {
        self.scroll_snap_live()?;
        self.hide_cursor()?;
        for &c in bytes {
            let in_normal_printable =
                self.parser.state == ParserState::Normal && !Self::vc_is_control(c);
            if in_normal_printable {
                self.vc_con_write_normal(c)?;
            } else {
                self.do_con_trol(c)?;
            }
        }
        if self.state.cursor_visible {
            self.set_cursor()?;
        }
        Ok(())
    }
}

// Multi-VT: snapshots + manager

/// Snapshot of an inactive VT (everything but the backend). Not `Copy`: the
/// 128 KiB `ScreenBuffer` would blow our 64 KiB stack on any copy by value.
pub(crate) struct VtBackup
{
    num:             usize,
    /// No cols/rows: geometry is reprogrammed on switch from TTY.winsize.
    buffer_rows:     usize,
    buffer:          ScreenBuffer,
    state:           TerminalState,
    /// DECSC snapshot, preserved across a VT switch.
    saved_state:     TerminalState,
    parser:          Parser,
    origin:          usize,
    pos:             usize,
    top:             usize,
    bottom:          usize,
    decom:           bool,
    visible_top:     usize,
    view_offset:     usize,
    erase:           Cell,
    /// Pointer to the matching Tty, wired at boot by `video::initialize`.
    pub(crate) port: TtyPort,
}

impl VtBackup
{
    /// Builds a `VtBackup` in place at `ptr`, so the buffer never transits
    /// the stack.
    ///
    /// # Safety
    ///
    /// `ptr` must be uninitialized memory sized and aligned for `Self`.
    pub(crate) unsafe fn init_in_place(
        ptr: *mut Self,
        num: usize,
        rows: usize,
        buffer_rows: usize,
    )
    {
        use core::ptr::addr_of_mut;

        addr_of_mut!((*ptr).num).write(num);
        addr_of_mut!((*ptr).buffer_rows).write(buffer_rows);

        let buf = addr_of_mut!((*ptr).buffer.cells) as *mut Cell;
        for i in 0..VT_BUFFER_CELLS {
            buf.add(i).write(DEFAULT_CELL);
        }

        addr_of_mut!((*ptr).state).write(default_state());
        addr_of_mut!((*ptr).saved_state).write(default_state());
        addr_of_mut!((*ptr).parser).write(default_parser());
        addr_of_mut!((*ptr).origin).write(0);
        addr_of_mut!((*ptr).pos).write(0);
        addr_of_mut!((*ptr).top).write(0);
        addr_of_mut!((*ptr).bottom).write(rows);
        addr_of_mut!((*ptr).decom).write(false);
        addr_of_mut!((*ptr).visible_top).write(0);
        addr_of_mut!((*ptr).view_offset).write(0);
        addr_of_mut!((*ptr).erase).write(DEFAULT_CELL);
        addr_of_mut!((*ptr).port).write(TtyPort::empty());
    }
}

/// Multi-VT manager: owns the backend, the active VT and `N` snapshots.
/// Switching freezes the active VT into `backups`, restores the target, redraws.
pub(crate) struct VtConsoles<const N: usize>
{
    vt:      VirtualTerminal,
    backups: [VtBackup; N],
    active:  usize,
}

impl<const N: usize> VtConsoles<N>
{
    /// Builds `Self` in place at `ptr` (~640 KiB, must not transit the stack)
    /// with the initial geometry of the active VT and of every backup.
    ///
    /// # Safety
    ///
    /// `ptr` must be uninitialized memory sized and aligned for `Self`, and
    /// exclusively owned by the caller during initialization.
    pub(crate) unsafe fn init_in_place(
        ptr: *mut Self,
        c: VGAConsole,
        cols: usize,
        rows: usize,
        buffer_rows: usize,
    )
    {
        use core::ptr::addr_of_mut;

        VirtualTerminal::init_in_place(addr_of_mut!((*ptr).vt), c, cols, rows, buffer_rows);

        let backups = addr_of_mut!((*ptr).backups) as *mut VtBackup;
        for i in 0..N {
            VtBackup::init_in_place(backups.add(i), i, rows, buffer_rows);
        }

        addr_of_mut!((*ptr).active).write(0);
    }

    /// Mutable reference to the active VT, the one holding the backend.
    pub(crate) fn active(&mut self) -> &mut VirtualTerminal { &mut self.vt }

    pub(crate) fn active_index(&self) -> usize { self.active }

    // System-level switch / blank

    /// Linux equivalent: `vc_cons_allocated`.
    pub(crate) fn vc_cons_allocated(
        &self,
        i: usize,
    ) -> bool
    {
        i < N
    }

    /// Linux `set_console` + `change_console`. Switches the active VT to `i`:
    /// snapshot the active one, restore the target, redraw.
    pub(crate) fn set_console(
        &mut self,
        i: usize,
        ttys: &mut TtyManager<N>,
    ) -> Result<(), VGAError>
    {
        if i >= N {
            return Err(VGAError::InvalidArgument);
        }
        if i == self.active {
            return Ok(());
        }

        self.vt.hide_cursor()?;
        let active = self.active;
        self.vt.num = active;

        self.vt.c.save_screen(&mut self.vt.buffer)?;

        let Self { vt, backups, .. } = self;
        vt.snapshot_into(&mut backups[active]);

        backups[i].num = i;
        vt.restore_from(&backups[i]);

        self.vt.c.restore_screen(&self.vt.buffer)?;

        self.active = i;

        let target = ttys.winsize(i);
        if target.ws_col > 0 && target.ws_row > 0 {
            let _ = self
                .vt
                .resize(target.ws_col as usize, target.ws_row as usize);
        }

        self.complete_change_console()
    }

    /// Linux equivalent: `change_console`. A synonym for `set_console` here.
    pub(crate) fn change_console(
        &mut self,
        i: usize,
        ttys: &mut TtyManager<N>,
    ) -> Result<(), VGAError>
    {
        self.set_console(i, ttys)
    }

    /// Linux `complete_change_console`. Redraw + reposition the cursor.
    pub(crate) fn complete_change_console(&mut self) -> Result<(), VGAError>
    {
        self.vt.redraw_screen()
    }

    /// Linux `vt_waitactive`. No scheduler here: returns immediately if the
    /// VT is already active, errors otherwise.
    pub(crate) fn vt_waitactive(
        &self,
        i: usize,
    ) -> Result<(), VGAError>
    {
        if i == self.active {
            Ok(())
        } else {
            Err(VGAError::InvalidArgument)
        }
    }

    /// Linux `vt_move_to_console`. Switches to `i`, with a conditional redraw.
    pub(crate) fn vt_move_to_console(
        &mut self,
        i: usize,
        redraw: bool,
    ) -> Result<(), VGAError>
    {
        if i >= N {
            return Err(VGAError::InvalidArgument);
        }
        if i == self.active {
            return Ok(());
        }
        self.vt.hide_cursor()?;
        let active = self.active;
        self.vt.num = active;
        self.vt.c.save_screen(&mut self.vt.buffer)?;
        let Self { vt, backups, .. } = self;
        vt.snapshot_into(&mut backups[active]);
        backups[i].num = i;
        vt.restore_from(&backups[i]);
        self.vt.c.restore_screen(&self.vt.buffer)?;
        self.active = i;
        if redraw {
            self.vt.redraw_screen()?;
        }
        Ok(())
    }

    // TTY: compound ops — lock order is TTY_MANAGER then VT_SUBSYSTEM.

    /// Index of the TTY bound to the active VT (identity: 1 TTY per console).
    pub(crate) fn active_tty_index(&self) -> usize { self.active }

    /// Binds the `TtyPort` of the active VT and of every backup to `ttys[num]`
    /// and `driver`. Call exactly once at boot, after `init_in_place`.
    ///
    /// # Safety
    ///
    /// `ttys` must never move while the installed pointers are in use; in
    /// practice it must live in a static.
    pub(crate) unsafe fn install_all_ports(
        &mut self,
        ttys: &mut TtyManager<N>,
        driver: &'static dyn crate::drivers::tty::port::TtyDriver,
    )
    {
        let active_idx = self.active;
        let tty_ptr = ttys.tty_ptr(active_idx);
        unsafe { self.vt.port.install(tty_ptr, driver) };
        driver.install(&mut self.vt.port);

        for (i, backup) in self.backups.iter_mut().enumerate() {
            let tty_ptr = ttys.tty_ptr(i);
            unsafe { backup.port.install(tty_ptr, driver) };
            driver.install(&mut backup.port);
        }
    }

    /// Linux `tty_insert_flip_char`. Pushes one byte into the active VT's
    /// `Tty`, applies the line discipline and emits the echo.
    pub(crate) fn tty_receive_byte(
        &mut self,
        c: u8,
        ttys: &mut TtyManager<N>,
    ) -> Result<(), VGAError>
    {
        let tty = ttys.get_mut(self.active);
        let echo = tty.receive_byte(c);
        if !echo.is_empty() {
            self.vt.do_con_write(echo.as_slice())?;
        }
        if echo.needs_edit_redraw {
            let bytes = tty.edit_buffer();
            if !bytes.is_empty() {
                self.vt.do_con_write(bytes)?;
            }
        }
        Self::drain_vt_replies(&mut self.vt, tty);
        Ok(())
    }

    /// Drains `vt`'s reply buffer (DSR/CPR) into `tty`'s input queue. Call
    /// after every `do_con_write`.
    fn drain_vt_replies(
        vt: &mut VirtualTerminal,
        tty: &mut Tty,
    )
    {
        for &b in vt.reply_bytes() {
            if !tty.inject_raw(b) {
                break;
            }
        }
        vt.clear_reply();
    }

    /// Linux `tty_write` on the producer side. Applies `c_oflag` (ONLCR) to
    /// `src`, then emits to the active VT in 64-byte chunks (ONLCR doubles LFs).
    pub(crate) fn tty_write(
        &mut self,
        src: &[u8],
        ttys: &mut TtyManager<N>,
    ) -> Result<(), VGAError>
    {
        let mut chunk = [0u8; 128];
        let mut i = 0;
        while i < src.len() {
            let end = (i + 64).min(src.len());
            let tty = ttys.get_mut(self.active);
            let n = tty.process_output(&src[i..end], &mut chunk);
            self.vt.do_con_write(&chunk[..n])?;
            Self::drain_vt_replies(&mut self.vt, tty);
            i = end;
        }
        Ok(())
    }

    /// Diagnostic: reads the cell at (x, y) straight from the HW VRAM.
    pub(crate) fn vram_read(
        &self,
        x: usize,
        y: usize,
    ) -> Result<Cell, VGAError>
    {
        self.vt.c.read_cell(x, y)
    }

    /// Scrollback: goes back `n` lines into the active VT's history.
    pub(crate) fn scroll_back(
        &mut self,
        n: usize,
    ) -> Result<(), VGAError>
    {
        self.vt.scroll_back(n)
    }

    /// Scrollback: moves `n` lines toward the present on the active VT.
    pub(crate) fn scroll_forward(
        &mut self,
        n: usize,
    ) -> Result<(), VGAError>
    {
        self.vt.scroll_forward(n)
    }

    /// Reprograms the CRTC geometry of the active VT and propagates the new
    /// size to the ACTIVE TTY's winsize only (winsize is per-tty on Linux).
    pub(crate) fn resize(
        &mut self,
        cols: usize,
        rows: usize,
        ttys: &mut TtyManager<N>,
    ) -> Result<(), VGAError>
    {
        self.vt.resize(cols, rows)?;
        ttys.get_mut(self.active)
            .set_winsize(super::super::termios::Winsize::new(
                cols as u16,
                rows as u16,
            ));
        Ok(())
    }

    /// Show the hardware cursor on the active VT at the current logical position.
    pub(crate) fn show_cursor(&mut self) -> Result<(), VGAError> { self.vt.set_cursor() }

    /// Hide the hardware cursor on the active VT (independent of DECTCEM).
    pub(crate) fn hide_cursor(&mut self) -> Result<(), VGAError> { self.vt.hide_cursor() }
}

/// `fmt::Write` adapter holding both locks (VT + TTY) and delegating to
/// `VtConsoles::tty_write` so ONLCR is applied. Built in `video::_print`.
pub(crate) struct VtTtyWriter<'a, const N: usize>
{
    pub vt:   &'a mut VtConsoles<N>,
    pub ttys: &'a mut TtyManager<N>,
}

impl<const N: usize> fmt::Write for VtTtyWriter<'_, N>
{
    fn write_str(
        &mut self,
        s: &str,
    ) -> fmt::Result
    {
        self.vt
            .tty_write(s.as_bytes(), self.ttys)
            .map_err(|_| fmt::Error)
    }
}

/// Adapts `VirtualTerminal` to the `print!` / `println!` macros; backend
/// errors collapse into `fmt::Error`, which carries no payload.
impl fmt::Write for VirtualTerminal
{
    fn write_str(
        &mut self,
        s: &str,
    ) -> fmt::Result
    {
        self.do_con_write(s.as_bytes()).map_err(|_| fmt::Error)
    }
}
