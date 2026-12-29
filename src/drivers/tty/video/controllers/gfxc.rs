use crate::instructions::io::{inb, outb};

const INDEX_PORT: u16 = 0x3CE;
const DATA_PORT: u16 = 0x3CF;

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
    Miscellaneous     = 0x06,
    ColorDontCareMask = 0x07,
    BitMask           = 0x08,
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
