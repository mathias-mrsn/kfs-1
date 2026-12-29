use core::arch::asm;

use crate::drivers::{keyboard, terminal};
use crate::io::outb;
use crate::{gdt, print, println, qemu};

const C_RESET: &str = "\x1b[0m";
const C_CMD: &str = "\x1b[96m";
const C_VAL: &str = "\x1b[93m";
const C_LABEL: &str = "\x1b[92m";
const C_ERR: &str = "\x1b[91m";

pub(super) fn run(
    cmd: &str,
    args: &str,
)
{
    match cmd {
        "exit" | "halt" | "shutdown" => halt(),
        "clear" | "cls" => terminal::clear(),
        "help" | "?" => help(),
        "echo" => println!("{args}"),
        "panic" => trigger_panic(args),
        "reboot" => reboot(),
        "regs" => regs(),
        "gdt" => gdt(),
        "stack" => stack(),
        "layout" => layout(args),
        "vt" | "tty" => vt(args),
        _ => {
            println!("{C_ERR}error:{C_RESET} unknown command: '{cmd}' -- type 'help' for the list")
        }
    }
}

fn help()
{
    println!("{C_LABEL}available commands:{C_RESET}");
    println!("  {C_CMD}help{C_RESET}               show this message");
    println!("  {C_CMD}exit | halt{C_RESET}        shut down the VM (qemu exit) or hlt loop");
    println!("  {C_CMD}clear{C_RESET}              clear the screen");
    println!("  {C_CMD}echo{C_RESET} <text>        print text back");
    println!("  {C_CMD}panic{C_RESET} [msg]        trigger a kernel panic");
    println!("  {C_CMD}reboot{C_RESET}             reset via the keyboard controller");
    println!("  {C_CMD}regs{C_RESET}               dump general purpose registers");
    println!("  {C_CMD}gdt{C_RESET}                show the GDT loaded in the CPU");
    println!("  {C_CMD}stack{C_RESET}              dump the top of the kernel stack");
    println!("  {C_CMD}layout{C_RESET} [name]      list or switch keyboard layout");
    println!("  {C_CMD}vt | tty{C_RESET} [n]       list or switch active virtual terminal");
}

fn trigger_panic(args: &str) -> !
{
    if args.is_empty() {
        panic!("user-triggered panic");
    } else {
        panic!("{args}");
    }
}

fn gdt()
{
    let gdt::Gdtr { limit, base } = gdt::current();
    println!("{C_LABEL}GDTR:{C_RESET} base={C_VAL}{base:#010x}{C_RESET} limit={limit:#x}");

    for (i, (entry, name)) in gdt::read().iter().zip(gdt::NAMES).enumerate() {
        println!(
            "  {C_CMD}{:#04x} {name:<12}{C_RESET} base={:#010x} limit={:#07x} access={:#04x} \
             ring={}",
            i * size_of::<gdt::Descriptor>(),
            entry.base(),
            entry.limit(),
            entry.access,
            entry.access >> 5 & 3,
        );
    }
    hexdump(gdt::GDT_ADDR, size_of::<gdt::Gdt>());
}

fn stack()
{
    const MAX_BYTES: usize = 16 * 16;

    let esp: usize;
    unsafe { asm!("mov {}, esp", out(reg) esp, options(nomem, nostack, preserves_flags)) };
    let top = crate::stack_top();
    let used = top - esp;

    println!(
        "{C_LABEL}stack:{C_RESET} esp={C_VAL}{esp:#010x}{C_RESET} top={top:#010x} used={used} \
         bytes"
    );
    hexdump(esp, used.min(MAX_BYTES));
}

fn hexdump(
    addr: usize,
    len: usize,
)
{
    for line in (addr..addr + len).step_by(16) {
        let bytes = line..(line + 16).min(addr + len);
        let read = |a: usize| unsafe { (a as *const u8).read_volatile() };

        print!("{C_CMD}{line:08x}{C_RESET} ");
        bytes.clone().for_each(|a| print!(" {:02x}", read(a)));
        print!("{:1$}", "", (16 - bytes.len()) * 3 + 2);
        bytes.for_each(|a| {
            print!(
                "{}",
                if read(a).is_ascii_graphic() {
                    read(a) as char
                } else {
                    '.'
                }
            )
        });
        println!();
    }
}

fn vt(args: &str)
{
    if args.is_empty() {
        let active = terminal::active();
        list((0..terminal::SCREENS).map(|i| (i, i == active)));
        return;
    }
    match args.parse() {
        Ok(n) if n < terminal::SCREENS => terminal::switch(n),
        _ => println!("{C_ERR}usage:{C_RESET} vt <0..{}>", terminal::SCREENS - 1),
    }
}

fn layout(args: &str)
{
    if args.is_empty() || !keyboard::set_layout(args) {
        let current = keyboard::layout();
        list(keyboard::layouts().map(|name| (name, name == current)));
    }
}

fn list<T: core::fmt::Display>(items: impl Iterator<Item = (T, bool)>)
{
    print!("{C_LABEL}available:{C_RESET}");
    for (item, active) in items {
        let color = if active { C_VAL } else { C_RESET };
        print!(" {color}{item}{C_RESET}");
    }
    println!();
}

fn regs()
{
    macro_rules! show {
        ($($name:literal)*) => {$({
            let value: u32;
            unsafe { asm!(concat!("mov {0:e}, ", $name), out(reg) value) };
            println!("{C_CMD}{}{C_RESET} = {C_VAL}{value:#010x}{C_RESET}", $name);
        })*};
    }
    show!("eax" "ebx" "ecx" "edx" "esi" "edi" "ebp" "esp");

    let eflags: u32;
    unsafe { asm!("pushfd; pop {0:e}", out(reg) eflags) };
    println!("{C_CMD}eflags{C_RESET} = {C_VAL}{eflags:#010x}{C_RESET}");
}

fn reboot() -> !
{
    outb(0x64, 0xFE);
    hang()
}

fn halt() -> !
{
    println!("{C_LABEL}system halted.{C_RESET}");
    qemu::exit(qemu::QemuExitCode::Success);
    hang()
}

fn hang() -> !
{
    loop {
        unsafe { asm!("cli; hlt") };
    }
}
