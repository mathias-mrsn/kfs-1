use core::arch::asm;

const EFLAGS_INTERRUPT_FLAG: u32 = 1 << 9;

#[inline]
fn read_eflags() -> u32
{
    let flags: u32;

    // SAFETY: pushfd/pop only touches its own temporary stack slot.
    unsafe {
        asm!("pushfd", "pop {flags:e}", flags = out(reg) flags, options(nomem, preserves_flags));
    }

    flags
}

/// Returns whether maskable interrupts are currently enabled.
#[inline]
pub fn interrupts_enabled() -> bool { (read_eflags() & EFLAGS_INTERRUPT_FLAG) != 0 }

/// Runs `f` with maskable interrupts disabled, restoring their previous
/// state afterwards.
#[inline]
pub fn without_interrupts<R>(f: impl FnOnce() -> R) -> R
{
    let were_enabled = interrupts_enabled();

    if were_enabled {
        // SAFETY: the caller asked for an uninterruptible critical section.
        unsafe {
            cli();
        }
    }

    let result = f();

    if were_enabled {
        // SAFETY: interrupts were enabled on entry, so restoring them is sound.
        unsafe {
            sti();
        }
    }

    result
}

/// Disables maskable interrupts on the current CPU.
///
/// # Safety
/// Caller must ensure disabling interrupts here cannot break kernel
/// synchronization or forward progress.
#[inline]
pub unsafe fn cli()
{
    asm!("cli", options(readonly, nostack, preserves_flags));
}

/// Enables maskable interrupts on the current CPU.
///
/// # Safety
/// Caller must ensure interrupt handlers can safely run from this point on.
#[inline]
pub unsafe fn sti()
{
    asm!("sti", options(readonly, nostack, preserves_flags));
}

// CPU mode introspection

const CR0_PE: u32 = 1 << 0; // Protected mode Enable
const CR0_PG: u32 = 1 << 31; // PaGing
const CPUID_EXT_FEATURES: u32 = 0x8000_0001;
const CPUID_EDX_LONG_MODE: u32 = 1 << 29;

#[inline]
pub fn read_cr0() -> u32
{
    let cr0: u32;
    // SAFETY: pure read of a control register.
    unsafe {
        asm!("mov {0:e}, cr0", out(reg) cr0, options(nomem, nostack, preserves_flags));
    }
    cr0
}

/// True if the CR0 Protection Enable bit is set (= we are in protected mode).
#[inline]
pub fn protected_mode_enabled() -> bool { (read_cr0() & CR0_PE) != 0 }

/// True if the CR0 Paging bit is set.
#[inline]
pub fn paging_enabled() -> bool { (read_cr0() & CR0_PG) != 0 }

/// True if the CPU supports long mode (64-bit), active or not. EBX is
/// saved/restored by hand because the i386 PIC ABI reserves it.
pub fn long_mode_available() -> bool
{
    let edx: u32;
    // SAFETY: cpuid is a pure CPU read, no side effects, no memory access.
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
