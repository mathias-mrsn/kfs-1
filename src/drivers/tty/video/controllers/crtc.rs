use crate::instructions::io::{inb, outb};

const INDEX_PORT: u16 = 0x3D4;
const DATA_PORT: u16 = 0x3D5;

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
    Overflow                = 0x07,
    PresetRowScan           = 0x08,
    MaximumScanLine         = 0x09,
    CursorStart             = 0x0A,
    CursorEnd               = 0x0B,
    StartAddressHigh        = 0x0C,
    StartAddressLow         = 0x0D,
    CursorLocationHigh      = 0x0E,
    CursorLocationLow       = 0x0F,
    VerticalRetraceStart    = 0x10,
    VerticalRetraceEnd      = 0x11,
    VerticalDisplayEnd      = 0x12,
    Offset                  = 0x13,
    UnderlineLocation       = 0x14,
    VerticalBlankingStart   = 0x15,
    VerticalBlankingEnd     = 0x16,
    ModeControl             = 0x17,
    LineCompare             = 0x18,
}

#[inline(always)]
pub unsafe fn write(
    reg: Register,
    value: u8,
)
{
    outb(INDEX_PORT, reg as u8);
    outb(DATA_PORT, value);
}

#[inline(always)]
pub fn read(reg: Register) -> u8
{
    unsafe {
        outb(INDEX_PORT, reg as u8);
        inb(DATA_PORT)
    }
}
