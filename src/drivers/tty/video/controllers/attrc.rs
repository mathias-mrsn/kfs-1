//! VGA Attribute Controller access (attribute bit 7 = blink or background
//! intensity).
//!
//! Stateful `0x3C0` port: reading `0x3DA` first resets the flip-flop so the
//! next `0x3C0` write is taken as an index.

use crate::instructions::io::{inb, outb};

const INDEX_DATA_PORT: u16 = 0x3C0;
const DATA_READ_PORT: u16 = 0x3C1;
const INPUT_STATUS_1_PORT: u16 = 0x3DA;
const PALETTE_ADDRESS_SOURCE: u8 = 0x20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Register
{
    /// Attribute interpretation and text blink/background intensity.
    ModeControl = 0x10,
}

/// Reads an Attribute Controller register.
#[inline(always)]
pub fn read(reg: Register) -> u8
{
    // SAFETY: The ports are the fixed VGA Attribute Controller ports.
    unsafe {
        inb(INPUT_STATUS_1_PORT);
        outb(INDEX_DATA_PORT, (reg as u8) | PALETTE_ADDRESS_SOURCE);
        inb(DATA_READ_PORT)
    }
}

/// Writes an Attribute Controller register: flip-flop reset, then index and
/// value on the same `0x3C0` port.
///
/// # Safety
/// The value must be valid for the register and accesses must be serialized.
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
