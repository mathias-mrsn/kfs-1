#![no_std]
#![no_main]
#![feature(format_args_nl)]
#![feature(custom_test_frameworks)]
#![test_runner(crate::test::test_runner)]
#![reexport_test_harness_main = "kernel_maintest"]

mod drivers;
mod gdt;
mod io;
mod multiboot;
mod panic;
mod qemu;
mod shell;
mod test;

use core::arch::global_asm;
use core::mem::MaybeUninit;

const STACK_SIZE: usize = 0x10000;

#[used]
#[unsafe(link_section = ".bss")]
static mut STACK: [MaybeUninit<u8>; STACK_SIZE] = [MaybeUninit::uninit(); STACK_SIZE];

pub fn stack_top() -> usize { (&raw const STACK as usize + STACK_SIZE) & !15 }

global_asm!(
r#"
.section .boot.text, "ax"
.global _start
_start:
    mov esp, offset {stack} + {stack_size}

    // i386 System V ABI: esp must be 16-byte aligned right before `call`.
    and esp, -16
    sub esp, 12
    push eax

    call {kernel_main}

    cli
    2:
    hlt
    jmp 2b
"#,
    stack = sym STACK,
    stack_size = const STACK_SIZE,
    kernel_main = sym kernel_main,
);

extern "C" fn kernel_main(multiboot_magic: u32) -> !
{
    gdt::initialize();
    drivers::terminal::initialize();
    assert_eq!(multiboot_magic, multiboot::BOOTLOADER_MAGIC);

    #[cfg(test)]
    kernel_maintest();

    shell::run();
}
