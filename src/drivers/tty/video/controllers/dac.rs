use crate::instructions::io::{inb, outb};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Register
{
    PixelMask    = 0x3C6,
    ReadAddress  = 0x3C7,
    WriteAddress = 0x3C8,
    Data         = 0x3C9,
}

#[inline(always)]
pub unsafe fn write(
    reg: Register,
    value: u8,
)
{
    outb(reg as u16, value);
}

#[inline(always)]
pub fn read(reg: Register) -> u8
{
    unsafe { inb(reg as u16) }
}

#[inline(always)]
pub unsafe fn set_mask(mask: u8)
{
    unsafe {
        write(Register::PixelMask, mask);
    }
}

#[inline(always)]
pub unsafe fn set_write_address(index: u8)
{
    unsafe {
        write(Register::WriteAddress, index);
    }
}

#[inline(always)]
pub unsafe fn set_read_address(index: u8)
{
    unsafe {
        write(Register::ReadAddress, index);
    }
}

#[inline(always)]
pub unsafe fn write_rgb(
    red: u8,
    green: u8,
    blue: u8,
)
{
    unsafe {
        write(Register::Data, red);
        write(Register::Data, green);
        write(Register::Data, blue);
    }
}

#[inline(always)]
pub fn read_rgb() -> (u8, u8, u8)
{
    (
        read(Register::Data),
        read(Register::Data),
        read(Register::Data),
    )
}

#[inline(always)]
pub const fn rgb8_to_dac6(value: u8) -> u8 { value >> 2 }

#[inline(always)]
pub const fn dac6_to_rgb8(value: u8) -> u8
{
    let value = value & 0x3f;
    (value << 2) | (value >> 4)
}
