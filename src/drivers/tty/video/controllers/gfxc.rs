//! VGA Graphics Controller access (VRAM memory map, read/write modes, masks).
//!
//! Indexed I/O through `0x3CE` (index) / `0x3CF` (data): the index must be
//! written first, so accesses must not be interleaved with other VGA register
//! accesses. Reference: http://www.osdever.net/FreeVGA/vga/graphreg.htm

use crate::instructions::io::{inb, outb};

const INDEX_PORT: u16 = 0x3CE;
const DATA_PORT: u16 = 0x3CF;

/// VGA Graphics Controller register indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Register
{
    SetResetValue     = 0x00,
    SetResetEnable    = 0x01,
    ColorCompareValue = 0x02,
    DataRotate        = 0x03,
    ReadMapSelect     = 0x04,
    GraphicsMode      = 0x05,
    /// Selects the VGA memory map and related addressing behavior.
    Miscellaneous     = 0x06,
    ColorDontCareMask = 0x07,
    /// Selects which bits are affected during writes to VGA memory.
    BitMask           = 0x08,
}

/// Indexed register write primitive.
///
/// # Safety
/// Access must be valid and serialized.
#[inline(always)]
pub unsafe fn write(
    reg: Register,
    value: u8,
)
{
    outb(INDEX_PORT, reg as u8);
    outb(DATA_PORT, value);
}

/// Indexed register read primitive.
#[inline(always)]
pub fn read(reg: Register) -> u8
{
    // SAFETY: the index comes from the fixed `Register` set, not arbitrary I/O.
    unsafe {
        outb(INDEX_PORT, reg as u8);
        inb(DATA_PORT)
    }
}
