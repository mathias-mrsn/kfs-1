//! Port-Mapped I/O: the x86 `in`/`out` instructions over a dedicated 16-bit
//! I/O address space, separate from memory. Used by legacy devices such as
//! the PIC, PIT, serial ports, keyboard controller and some VGA registers.
//!
//! https://c9x.me/x86/html/file_module_x86_id_139.html
use core::arch::asm;

/// Reads one byte from the given I/O port.
///
/// # Safety
/// `port` must be valid for an 8-bit read in the current hardware state.
#[inline(always)]
pub unsafe fn inb(port: u16) -> u8
{
    let output: u8;
    unsafe {
        asm!("in al, dx", out("al") output, in("dx") port);
    }
    output
}

/// Writes one byte to the given I/O port.
///
/// # Safety
/// `port` must be valid for an 8-bit write in the current hardware state.
#[inline(always)]
pub unsafe fn outb(
    port: u16,
    value: u8,
)
{
    asm!("out dx, al", in("dx") port, in("al") value);
}

/// Reads one 16-bit word from the given I/O port.
///
/// # Safety
/// `port` must be valid for a 16-bit read in the current hardware state.
#[inline(always)]
pub unsafe fn inw(port: u16) -> u16
{
    let output: u16;
    unsafe {
        asm!("in ax, dx", out("ax") output, in("dx") port);
    }
    output
}

/// Writes one 16-bit word to the given I/O port.
///
/// # Safety
/// `port` must be valid for a 16-bit write in the current hardware state.
#[inline(always)]
pub unsafe fn outw(
    port: u16,
    value: u16,
)
{
    asm!("out dx, ax", in("dx") port, in("ax") value);
}

/// Reads one 32-bit double word from the given I/O port.
///
/// # Safety
/// `port` must be valid for a 32-bit read in the current hardware state.
#[inline(always)]
pub unsafe fn indw(port: u16) -> u32
{
    let output: u32;
    unsafe {
        asm!("in eax, dx", out("eax") output, in("dx") port);
    }
    output
}

/// Writes one 32-bit double word to the given I/O port.
///
/// # Safety
/// `port` must be valid for a 32-bit write in the current hardware state.
#[inline(always)]
pub unsafe fn outdw(
    port: u16,
    value: u32,
)
{
    asm!("out dx, eax", in("dx") port, in("eax") value);
}
