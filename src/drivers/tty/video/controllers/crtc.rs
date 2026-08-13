//! VGA CRT Controller access: display start address, cursor, text geometry.
//!
//! Indexed I/O through `0x3D4` (index) / `0x3D5` (data): the index must be
//! written first, so CRTC accesses must not be interleaved with other VGA
//! register accesses. Reference: http://www.osdever.net/FreeVGA/vga/crtcreg.htm

use crate::instructions::io::{inb, outb};

const INDEX_PORT: u16 = 0x3D4;
const DATA_PORT: u16 = 0x3D5;

/// VGA CRTC register indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Register
{
    HorizontalTotal         = 0x00,
    HorizontalDisplayEnd    = 0x01,
    HorizontalBlankingStart = 0x02,
    HorizontalBlankingEnd   = 0x03,
    HorizontalRetraceStart  = 0x04,
    HorizontalRetraceEnd    = 0x05,
    VerticalTotal           = 0x06,
    /// Carries high bits for several vertical timing registers.
    Overflow                = 0x07,
    /// Controls row scan offset within a character cell.
    PresetRowScan           = 0x08,
    /// Controls character height and scanline-related mode bits.
    MaximumScanLine         = 0x09,
    /// Cursor and start address registers are indexed in words, not bytes.
    CursorStart             = 0x0A,
    CursorEnd               = 0x0B,
    StartAddressHigh        = 0x0C,
    StartAddressLow         = 0x0D,
    CursorLocationHigh      = 0x0E,
    CursorLocationLow       = 0x0F,
    VerticalRetraceStart    = 0x10,
    /// Bit 7 is the write lock for CRTC registers 00h-07h.
    VerticalRetraceEnd      = 0x11,
    VerticalDisplayEnd      = 0x12,
    /// Logical line stride in words.
    Offset                  = 0x13,
    UnderlineLocation       = 0x14,
    VerticalBlankingStart   = 0x15,
    VerticalBlankingEnd     = 0x16,
    ModeControl             = 0x17,
    /// Compares the current scanline against this value.
    LineCompare             = 0x18,
}

/// Writes `value` to the selected VGA controller register.
///
/// # Safety
/// An invalid value for the selected register can misprogram the VGA hardware.
#[inline(always)]
pub unsafe fn write(
    reg: Register,
    value: u8,
)
{
    outb(INDEX_PORT, reg as u8);
    outb(DATA_PORT, value);
}

/// Reads the value of the selected VGA controller register.
#[inline(always)]
pub fn read(reg: Register) -> u8
{
    // SAFETY: the index comes from the fixed `Register` set, not arbitrary I/O.
    unsafe {
        outb(INDEX_PORT, reg as u8);
        inb(DATA_PORT)
    }
}
