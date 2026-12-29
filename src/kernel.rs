#![no_std]
#![no_main]
#![allow(unsafe_op_in_unsafe_fn)]
#![feature(generic_const_exprs)]
#![feature(const_trait_impl)]
#![allow(incomplete_features)]
#![feature(format_args_nl)]
#![allow(dead_code)]
#![feature(custom_test_frameworks)]
#![test_runner(crate::test::test_runner)]
#![reexport_test_harness_main = "kernel_maintest"]
#![feature(abi_x86_interrupt)]

mod collections;
mod drivers;
mod gdt;
mod utils;
mod instructions;
mod multiboot;
mod panic;
mod qemu;
mod shell;
mod test;

use core::arch::global_asm;
use core::mem::MaybeUninit;

use multiboot::MultibootInfo;

use crate::multiboot::{MULTIBOOT_HEADER_MAGIC, MultibootHeader, MultibootHeaderFlags};

const STACK_SIZE: usize = 0x10000;

#[used]
#[unsafe(link_section = ".multiboot")]
pub static MULTIBOOT_HEADER: MultibootHeader = MultibootHeader {
    magic:         MULTIBOOT_HEADER_MAGIC,
    flags:         MultibootHeaderFlags::ALIGN_MODULES.bits()
        | MultibootHeaderFlags::MEMORY_INFO.bits(),
    checksum:      MULTIBOOT_HEADER_MAGIC
        .wrapping_add(
            MultibootHeaderFlags::ALIGN_MODULES.bits() | MultibootHeaderFlags::MEMORY_INFO.bits(),
        )
        .wrapping_neg(),
    header_addr:   0,
    load_addr:     0,
    load_end_addr: 0,
    bss_end_addr:  0,
    entry_addr:    0,
    mode_type:     0,
    width:         0,
    height:        0,
    depth:         0,
};

#[used]
#[unsafe(link_section = ".bss")]
static mut STACK: [MaybeUninit<u8>; STACK_SIZE] = [MaybeUninit::uninit(); STACK_SIZE];

/// Initial value of esp, aligned like in `_start`. The stack grows down from it.
pub fn stack_top() -> usize { (&raw const STACK as usize + STACK_SIZE) & !15 }

unsafe extern "C" {
    fn _start();
}

global_asm!(
r#"
.section .boot.text, "ax"
.global _start
_start:
    mov esp, offset {stack} + {stack_size}

    // i386 System V ABI: esp must be 16-byte aligned right before `call`.
    // -4 here plus the 8 bytes of args pushed below restores that alignment.
    and esp, -16
    sub esp, 4

    push ebx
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

#[unsafe(no_mangle)]
pub extern "C" fn kernel_main(
    multiboot_magic: u32,
    _mbi: &'static MultibootInfo,
) -> !
{
    if multiboot_magic != multiboot::BOOTLOADER_MAGIC {
        panic!("invalid magic number at ")
    }

    gdt::initialize();
    crate::drivers::serial::initialize();
    crate::drivers::tty::video::initialize();

    #[cfg(test)]
    {
        kernel_maintest();
        loop {}
    }

    #[cfg(not(test))]
    {
        run_virtual_terminal_smoke_tests();
        shell::run();
    }
}

fn run_virtual_terminal_smoke_tests()
{
    print!("\x1b[2J\x1b[H");
    println!("KFS Virtual Terminal smoke tests");
    println!("--------------------------------");
    println!("plain text, newline, carriage return");
    print!("0123456789\rCR rewrites the beginning");

    print!("\x1b[5;1H");
    println!(
        "\x1b[31mred\x1b[0m \x1b[32mgreen\x1b[0m \x1b[34mblue\x1b[0m \x1b[97mbright white\x1b[0m"
    );
    println!("\x1b[7mreverse video\x1b[0m then normal text");

    print!("\x1b[8;10Hcursor moved to row 8 col 10");
    print!("\x1b[s");
    print!("\x1b[10;1Hsaved cursor test: this line is temporary");
    print!("\x1b[u <- restored here");

    print!("\x1b[12;1Hclear line test: this suffix should disappear");
    print!("\x1b[12;18H\x1b[K");
    print!("OK");

    print!("\x1b[14;1HABCDE");
    print!("\x1b[14;3H\x1b[@X");
    print!("\x1b[15;1HABCDE");
    print!("\x1b[15;3H\x1b[P");

    print!("\x1b[17;24r\x1b[17;1H");
    for line in 0..12 {
        println!("scroll region line {line:02}");
    }
    print!("\x1b[r");

    print!("\x1b[24;1H\x1b[?25l");
    print!("cursor hidden for this write");
    print!("\x1b[?25h cursor visible again");
    print!("\x1b[25;1HVT tests done.");
}
