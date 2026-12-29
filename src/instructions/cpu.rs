use core::arch::asm;

const EFLAGS_INTERRUPT_FLAG: u32 = 1 << 9;

#[inline]
fn read_eflags() -> u32
{
    let flags: u32;

    unsafe {
        asm!("pushfd", "pop {flags:e}", flags = out(reg) flags, options(nomem, preserves_flags));
    }

    flags
}

#[inline]
pub fn interrupts_enabled() -> bool { (read_eflags() & EFLAGS_INTERRUPT_FLAG) != 0 }

#[inline]
pub fn without_interrupts<R>(f: impl FnOnce() -> R) -> R
{
    let were_enabled = interrupts_enabled();

    if were_enabled {
        unsafe {
            cli();
        }
    }

    let result = f();

    if were_enabled {
        unsafe {
            sti();
        }
    }

    result
}

#[inline]
pub unsafe fn cli()
{
    asm!("cli", options(readonly, nostack, preserves_flags));
}

#[inline]
pub unsafe fn sti()
{
    asm!("sti", options(readonly, nostack, preserves_flags));
}

const CR0_PE: u32 = 1 << 0;
const CR0_PG: u32 = 1 << 31;
const CPUID_EXT_FEATURES: u32 = 0x8000_0001;
const CPUID_EDX_LONG_MODE: u32 = 1 << 29;

#[inline]
pub fn read_cr0() -> u32
{
    let cr0: u32;
    unsafe {
        asm!("mov {0:e}, cr0", out(reg) cr0, options(nomem, nostack, preserves_flags));
    }
    cr0
}

#[inline]
pub fn protected_mode_enabled() -> bool { (read_cr0() & CR0_PE) != 0 }

#[inline]
pub fn paging_enabled() -> bool { (read_cr0() & CR0_PG) != 0 }

pub fn long_mode_available() -> bool
{
    let edx: u32;
    unsafe {
        asm!(
            "push ebx",
            "cpuid",
            "pop ebx",
            inout("eax") CPUID_EXT_FEATURES => _,
            out("ecx") _,
            out("edx") edx,
            options(nomem, preserves_flags),
        );
    }
    (edx & CPUID_EDX_LONG_MODE) != 0
}
