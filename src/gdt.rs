use core::arch::asm;

// Copied at boot: a linker section at 0x800 breaks `qemu -kernel` (black screen).
pub const GDT_ADDR: usize = 0x800;

const KERNEL_CODE: u16 = 0x08;
const KERNEL_DATA: u16 = 0x10;
const KERNEL_STACK: u16 = 0x18;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Descriptor
{
    limit_low:  u16,
    base_low:   u16,
    base_mid:   u8,
    pub access: u8,
    flags:      u8,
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

static GDT: Gdt = [
    Descriptor::NULL,
    Descriptor::flat(0x9B),
    Descriptor::flat(0x93),
    Descriptor::flat(0x93),
    Descriptor::flat(0xFB),
    Descriptor::flat(0xF3),
    Descriptor::flat(0xF3),
];

#[repr(C, packed)]
#[derive(Clone, Copy, Default)]
pub struct Gdtr
{
    pub limit: u16,
    pub base:  u32,
}

pub fn initialize()
{
    let gdtr = Gdtr {
        limit: size_of::<Gdt>() as u16 - 1,
        base:  GDT_ADDR as u32,
    };

    unsafe {
        (GDT_ADDR as *mut Gdt).write_volatile(GDT);
        asm!(
            "lgdt [{gdtr}]",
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

pub fn current() -> Gdtr
{
    let mut gdtr = Gdtr::default();
    unsafe { asm!("sgdt [{}]", in(reg) &mut gdtr, options(nostack, preserves_flags)) };
    gdtr
}

pub fn read() -> Gdt
{
    unsafe { (GDT_ADDR as *const Gdt).read_volatile() }
}

#[test_case]
fn gdt_is_loaded_at_0x800()
{
    let Gdtr { limit, base } = current();
    assert_eq!((base, limit), (0x800, 55));
    assert_eq!(read(), GDT);
}
