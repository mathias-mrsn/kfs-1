//! Global Descriptor Table, flat model: every segment covers 0..4 GiB, memory
//! protection is left to paging. The table is built at compile time, then
//! copied to `GDT_ADDR` at boot. A linker section at 0x800 is not used: with
//! `qemu -kernel`, the image would then span 0x800..kernel_end and overwrite
//! the video memory in between.

use core::arch::asm;

/// Address required by the subject (free RAM, right after the BIOS data area).
pub const GDT_ADDR: usize = 0x800;

// Selectors: byte offset of each entry in the table.
const KERNEL_CODE: u16 = 0x08;
const KERNEL_DATA: u16 = 0x10;
const KERNEL_STACK: u16 = 0x18;

/// One 8-byte segment descriptor, as laid out by the CPU.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Descriptor
{
    limit_low:  u16,
    base_low:   u16,
    base_mid:   u8,
    pub access: u8, // present | ring (2 bits) | code/data | type (4 bits)
    flags:      u8, // high nibble: 4 KiB pages + 32-bit, low nibble: limit 16..19
    base_high:  u8,
}

impl Descriptor
{
    const NULL: Self = Self {
        limit_low: 0,
        base_low:  0,
        base_mid:  0,
        access:    0,
        flags:     0,
        base_high: 0,
    };

    /// Segment with base 0 and limit 0xFFFFF pages (4 GiB).
    const fn flat(access: u8) -> Self
    {
        Self {
            limit_low: 0xFFFF,
            access,
            flags: 0xCF,
            ..Self::NULL
        }
    }

    pub fn base(&self) -> u32
    {
        (self.base_high as u32) << 24 | (self.base_mid as u32) << 16 | self.base_low as u32
    }

    pub fn limit(&self) -> u32 { (self.flags as u32 & 0xF) << 16 | self.limit_low as u32 }
}

pub type Gdt = [Descriptor; 7];

pub const NAMES: [&str; 7] = [
    "null",
    "kernel code",
    "kernel data",
    "kernel stack",
    "user code",
    "user data",
    "user stack",
];

// The CPU sets bit 0 of `access` ("accessed") when a segment is loaded, so it
// is already set here: the table in memory never changes.
static GDT: Gdt = [
    Descriptor::NULL,
    Descriptor::flat(0x9B), // ring 0, execute/read
    Descriptor::flat(0x93), // ring 0, read/write
    Descriptor::flat(0x93), // ring 0, read/write
    Descriptor::flat(0xFB), // ring 3, execute/read
    Descriptor::flat(0xF3), // ring 3, read/write
    Descriptor::flat(0xF3), // ring 3, read/write
];

/// Operand of `lgdt` / `sgdt`.
#[repr(C, packed)]
#[derive(Clone, Copy, Default)]
pub struct Gdtr
{
    pub limit: u16, // table size in bytes, minus 1
    pub base:  u32,
}

/// Copies the GDT to `GDT_ADDR`, loads it and reloads every segment register.
pub fn initialize()
{
    let gdtr = Gdtr {
        limit: size_of::<Gdt>() as u16 - 1,
        base:  GDT_ADDR as u32,
    };

    // SAFETY: GDT_ADDR is unused RAM, and the new segments are flat like the
    // bootloader's, so code, data and stack addresses stay valid.
    unsafe {
        (GDT_ADDR as *mut Gdt).write_volatile(GDT);
        asm!(
            "lgdt [{gdtr}]",
            // cs can only be changed by a far jump or a far return.
            "push {code}",
            "lea {tmp}, [2f]",
            "push {tmp}",
            "retf",
            "2:",
            "mov ds, {data:x}",
            "mov es, {data:x}",
            "mov fs, {data:x}",
            "mov gs, {data:x}",
            "mov ss, {stack:x}",
            gdtr = in(reg) &gdtr,
            tmp = out(reg) _,
            code = const KERNEL_CODE,
            data = in(reg) KERNEL_DATA,
            stack = in(reg) KERNEL_STACK,
        );
    }
}

/// Asks the CPU which GDT it is using.
pub fn current() -> Gdtr
{
    let mut gdtr = Gdtr::default();
    // SAFETY: sgdt only writes the 6 bytes of `gdtr`.
    unsafe { asm!("sgdt [{}]", in(reg) &mut gdtr, options(nostack, preserves_flags)) };
    gdtr
}

/// Reads the GDT back from memory at `GDT_ADDR`.
pub fn read() -> Gdt
{
    // SAFETY: `initialize` wrote a valid table there at boot.
    unsafe { (GDT_ADDR as *const Gdt).read_volatile() }
}

#[test_case]
fn gdt_is_loaded_at_0x800()
{
    let Gdtr { limit, base } = current();
    assert_eq!((base, limit), (0x800, 55));
    assert_eq!(read(), GDT);
}
