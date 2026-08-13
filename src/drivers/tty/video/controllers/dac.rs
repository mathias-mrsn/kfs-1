//! VGA DAC (palette) access through ports `0x3C6`-`0x3C9`.
//!
//! Components are 6-bit: after selecting a read or write address, consecutive
//! accesses to the data register transfer red, green then blue and
//! auto-increment the palette index, so accesses must not be interleaved.

use crate::instructions::io::{inb, outb};

/// VGA DAC register ports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Register
{
    /// Pixel mask applied to palette lookup results.
    PixelMask    = 0x3C6,
    /// Selects the palette index used by subsequent DAC data reads.
    ReadAddress  = 0x3C7,
    /// Selects the palette index used by subsequent DAC data writes.
    WriteAddress = 0x3C8,
    /// Transfers one 6-bit DAC component at a time.
    Data         = 0x3C9,
}

/// Writes `value` to the selected VGA DAC register.
///
/// # Safety
/// The value must be valid for the register and DAC accesses serialized.
#[inline(always)]
pub unsafe fn write(
    reg: Register,
    value: u8,
)
{
    outb(reg as u16, value);
}

/// Reads the value of the selected VGA DAC register.
#[inline(always)]
pub fn read(reg: Register) -> u8
{
    // SAFETY: the port comes from the fixed DAC register set, not arbitrary I/O.
    unsafe { inb(reg as u16) }
}

/// Programs the DAC pixel mask.
///
/// # Safety
/// DAC accesses must be serialized by the caller.
#[inline(always)]
pub unsafe fn set_mask(mask: u8)
{
    unsafe {
        write(Register::PixelMask, mask);
    }
}

/// Selects the DAC entry used by subsequent component writes.
///
/// # Safety
/// DAC accesses must be serialized by the caller.
#[inline(always)]
pub unsafe fn set_write_address(index: u8)
{
    unsafe {
        write(Register::WriteAddress, index);
    }
}

/// Selects the DAC entry used by subsequent component reads.
///
/// # Safety
/// DAC accesses must be serialized by the caller.
#[inline(always)]
pub unsafe fn set_read_address(index: u8)
{
    unsafe {
        write(Register::ReadAddress, index);
    }
}

/// Writes one RGB triplet of raw 6-bit DAC components, in red-green-blue order.
///
/// # Safety
/// DAC accesses must be serialized by the caller.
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

/// Reads one RGB triplet of raw 6-bit DAC components, in red-green-blue order.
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
