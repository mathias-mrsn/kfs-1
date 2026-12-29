use core::arch::asm;

#[inline(always)]
pub unsafe fn inb(port: u16) -> u8
{
    let output: u8;
    unsafe {
        asm!("in al, dx", out("al") output, in("dx") port);
    }
    output
}

#[inline(always)]
pub unsafe fn outb(
    port: u16,
    value: u8,
)
{
    asm!("out dx, al", in("dx") port, in("al") value);
}

#[inline(always)]
pub unsafe fn inw(port: u16) -> u16
{
    let output: u16;
    unsafe {
        asm!("in ax, dx", out("ax") output, in("dx") port);
    }
    output
}

#[inline(always)]
pub unsafe fn outw(
    port: u16,
    value: u16,
)
{
    asm!("out dx, ax", in("dx") port, in("ax") value);
}

#[inline(always)]
pub unsafe fn indw(port: u16) -> u32
{
    let output: u32;
    unsafe {
        asm!("in eax, dx", out("eax") output, in("dx") port);
    }
    output
}

#[inline(always)]
pub unsafe fn outdw(
    port: u16,
    value: u32,
)
{
    asm!("out dx, eax", in("dx") port, in("eax") value);
}
