use crate::instructions::io::{inb, outb};

const INDEX_DATA_PORT: u16 = 0x3C0;
const DATA_READ_PORT: u16 = 0x3C1;
const INPUT_STATUS_1_PORT: u16 = 0x3DA;
const PALETTE_ADDRESS_SOURCE: u8 = 0x20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Register
{
    ModeControl = 0x10,
}

#[inline(always)]
pub fn read(reg: Register) -> u8
{
    unsafe {
        inb(INPUT_STATUS_1_PORT);
        outb(INDEX_DATA_PORT, (reg as u8) | PALETTE_ADDRESS_SOURCE);
        inb(DATA_READ_PORT)
    }
}

#[inline(always)]
pub unsafe fn write(
    reg: Register,
    value: u8,
)
{
    unsafe {
        inb(INPUT_STATUS_1_PORT);
        outb(INDEX_DATA_PORT, (reg as u8) | PALETTE_ADDRESS_SOURCE);
        outb(INDEX_DATA_PORT, value);
    }
}
