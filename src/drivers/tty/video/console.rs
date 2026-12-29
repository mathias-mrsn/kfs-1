use super::cell::Cell;
use super::vgacon::VRAM_SIZE;

pub(crate) const SCREEN_BUFFER_CELLS: usize = VRAM_SIZE / size_of::<Cell>();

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
    Handled,

    Fallback,
}
