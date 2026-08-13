use super::cell::Cell;
use super::vgacon::VRAM_SIZE;

/// Capacity of a `ScreenBuffer` in cells: the whole usable VRAM (65536 cells).
pub(crate) const SCREEN_BUFFER_CELLS: usize = VRAM_SIZE / size_of::<Cell>();

/// VRAM-sized snapshot buffer used by `save_screen` / `restore_screen`.
pub(crate) struct ScreenBuffer
{
    pub(crate) cells: [Cell; SCREEN_BUFFER_CELLS],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollDirection
{
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollResult
{
    /// The backend handled the scroll itself.
    Handled,

    /// The backend cannot optimize this scroll; the VT must redraw in software.
    Fallback,
}
