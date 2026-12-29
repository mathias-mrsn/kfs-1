use core::arch::asm;

use crate::drivers::keyboard;
use crate::drivers::tty::video;
use crate::gdt;
use crate::instructions::io::outb;
use crate::qemu;
use crate::{print, println};

const C_RESET: &str = "\x1b[0m";
const C_CMD: &str = "\x1b[96m";
const C_VAL: &str = "\x1b[93m";
const C_LABEL: &str = "\x1b[92m";
const C_ERR: &str = "\x1b[91m";
const C_DIM: &str = "\x1b[37m";

pub(super) fn run(
    cmd: &str,
    args: &str,
)
{
    match cmd {
        "exit" | "halt" | "shutdown" => halt(),
        "clear" | "cls" => clear(),
        "help" | "?" => help(),
        "echo" => echo(args),
        "panic" => trigger_panic(args),
        "reboot" => reboot(),
        "regs" => regs(),
        "gdt" => gdt(),
        "stack" => stack(),
        "layout" => layout(args),
        "vt" | "tty" => vt(args),
        "resize" => resize(args),
        "winsize" => winsize(args),
        "cursor" => cursor(args),
        "vram" => vram(args),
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
    println!("  {C_CMD}resize{C_RESET} <c> <r>     reprogram VGA display geometry (CRTC)");
    println!(
        "  {C_CMD}winsize{C_RESET} [c r]      show or set the TTY winsize (TIOCGWINSZ/SWINSZ)"
    );
    println!("  {C_CMD}cursor{C_RESET} <on|off>   toggle hardware cursor visibility");
    println!("  {C_CMD}vram{C_RESET} <x> <y>      dump raw VRAM cell at (x, y) for diagnostics");
}

fn vt(args: &str)
{
    let total = video::vt_count();
    if args.is_empty() {
        let cur = video::active_vt_index();
        print!(
            "{C_LABEL}current:{C_RESET} {C_VAL}vt{cur}{C_RESET}    {C_LABEL}available:{C_RESET}"
        );
        for i in 0..total {
            if i == cur {
                print!(" {C_VAL}vt{i}{C_RESET}");
            } else {
                print!(" {C_DIM}vt{i}{C_RESET}");
            }
        }
        println!();
        return;
    }
    match args.parse::<usize>() {
        Ok(n) if n < total => video::switch_console(n),
        Ok(n) => println!(
            "{C_ERR}error:{C_RESET} invalid vt: {n} (must be 0..{})",
            total - 1
        ),
        Err(_) => println!("{C_ERR}usage:{C_RESET} vt <number>"),
    }
}

fn vram(args: &str)
{
    let mut it = args.split_whitespace();
    let x = it.next();
    let y = it.next();
    let extra = it.next();

    if x.is_none() || y.is_none() || extra.is_some() {
        println!("{C_ERR}usage:{C_RESET} vram <x> <y>");
        return;
    }
    let x = match x.unwrap().parse::<usize>() {
        Ok(n) => n,
        Err(_) => {
            println!("{C_ERR}error:{C_RESET} x must be a number");
            return;
        }
    };
    let y = match y.unwrap().parse::<usize>() {
        Ok(n) => n,
        Err(_) => {
            println!("{C_ERR}error:{C_RESET} y must be a number");
            return;
        }
    };

    match video::vram_read(x, y) {
        Some((ch, fg, bg, raw)) => {
            let printable = if (0x20..0x7f).contains(&ch) {
                ch as char
            } else {
                '.'
            };
            println!(
                "{C_LABEL}vram[{x},{y}]{C_RESET} = {C_VAL}{raw:#06x}{C_RESET}  \
                 {C_CMD}ch{C_RESET}={C_VAL}{ch:#04x}{C_RESET}({printable:?})  \
                 {C_CMD}fg{C_RESET}={C_VAL}{fg:#03x}{C_RESET}  \
                 {C_CMD}bg{C_RESET}={C_VAL}{bg:#03x}{C_RESET}"
            );
        }
        None => println!("{C_ERR}error:{C_RESET} ({x}, {y}) out of bounds"),
    }
}

fn cursor(args: &str)
{
    match args.trim() {
        "on" => print!("\x1b[?25h"),
        "off" => print!("\x1b[?25l"),
        "" => println!("{C_ERR}usage:{C_RESET} cursor <on|off>"),
        other => println!("{C_ERR}error:{C_RESET} unknown option '{other}' (use on|off)"),
    }
}

fn resize(args: &str)
{
    let mut it = args.split_whitespace();
    let cols = it.next();
    let rows = it.next();
    let extra = it.next();

    if cols.is_none() || rows.is_none() || extra.is_some() {
        println!("{C_ERR}usage:{C_RESET} resize <cols> <rows>");
        return;
    }

    let cols = match cols.unwrap().parse::<usize>() {
        Ok(n) => n,
        Err(_) => {
            println!("{C_ERR}error:{C_RESET} cols must be a number");
            return;
        }
    };
    let rows = match rows.unwrap().parse::<usize>() {
        Ok(n) => n,
        Err(_) => {
            println!("{C_ERR}error:{C_RESET} rows must be a number");
            return;
        }
    };

    match video::resize(cols, rows) {
        Ok(()) => println!("resized to {C_VAL}{cols}x{rows}{C_RESET}"),
        Err(msg) => println!("{C_ERR}error:{C_RESET} {msg}"),
    }
}

fn winsize(args: &str)
{
    if args.is_empty() {
        let (cols, rows) = video::tty_get_winsize();
        println!(
            "{C_LABEL}winsize:{C_RESET} {C_VAL}{cols}{C_RESET}x{C_VAL}{rows}{C_RESET} \
             {C_DIM}(cols x rows){C_RESET}"
        );
        return;
    }

    let mut it = args.split_whitespace();
    let cols = it.next();
    let rows = it.next();
    let extra = it.next();

    if cols.is_none() || rows.is_none() || extra.is_some() {
        println!("{C_ERR}usage:{C_RESET} winsize [<cols> <rows>]");
        return;
    }

    let cols = match cols.unwrap().parse::<u16>() {
        Ok(n) => n,
        Err(_) => {
            println!("{C_ERR}error:{C_RESET} cols must be a u16");
            return;
        }
    };
    let rows = match rows.unwrap().parse::<u16>() {
        Ok(n) => n,
        Err(_) => {
            println!("{C_ERR}error:{C_RESET} rows must be a u16");
            return;
        }
    };

    video::tty_set_winsize(cols, rows);
    println!("winsize set to {C_VAL}{cols}x{rows}{C_RESET}");
}

fn layout(args: &str)
{
    if args.is_empty() {
        let current = keyboard::current_layout().name;
        print!(
            "{C_LABEL}current:{C_RESET} {C_VAL}{current}{C_RESET}    {C_LABEL}available:{C_RESET}"
        );
        for layout in keyboard::available_layouts() {
            if layout.name == current {
                print!(" {C_VAL}{}{C_RESET}", layout.name);
            } else {
                print!(" {C_DIM}{}{C_RESET}", layout.name);
            }
        }
        println!();
        return;
    }
    if keyboard::set_layout(args) {
        println!("layout switched to: {C_VAL}{args}{C_RESET}");
    } else {
        print!("{C_ERR}error:{C_RESET} unknown layout '{args}'    {C_LABEL}available:{C_RESET}");
        for layout in keyboard::available_layouts() {
            print!(" {C_DIM}{}{C_RESET}", layout.name);
        }
        println!();
    }
}

fn halt() -> !
{
    println!("{C_LABEL}system halted.{C_RESET} it is now safe to turn off the computer.");
    qemu::exit(qemu::QemuExitCode::Success);
    loop {
        unsafe {
            asm!("cli; hlt", options(nomem, nostack, preserves_flags));
        }
    }
}

fn clear()
{
    print!("\x1b[2J\x1b[H");
}

fn echo(args: &str)
{
    println!("{args}");
}

fn trigger_panic(args: &str) -> !
{
    if args.is_empty() {
        panic!("user-triggered panic");
    } else {
        panic!("{args}");
    }
}

fn reboot() -> !
{
    println!("{C_VAL}rebooting...{C_RESET}");
    unsafe {
        for _ in 0..100_000 {
            if crate::instructions::io::inb(0x64) & 0x02 == 0 {
                break;
            }
        }
        outb(0x64, 0xFE);
        loop {
            asm!("cli; hlt", options(nomem, nostack, preserves_flags));
        }
    }
}

fn regs()
{
    macro_rules! cap {
        ($name:literal) => {{
            let v: u32;
            unsafe {
                asm!(concat!("mov {0:e}, ", $name), out(reg) v, options(nomem, nostack, preserves_flags));
            }
            v
        }};
    }
    let eax = cap!("eax");
    let ebx = cap!("ebx");
    let ecx = cap!("ecx");
    let edx = cap!("edx");
    let esi = cap!("esi");
    let edi = cap!("edi");
    let ebp = cap!("ebp");
    let esp = cap!("esp");
    let eflags: u32;
    unsafe {
        asm!("pushfd; pop {0:e}", out(reg) eflags, options(nomem, preserves_flags));
    }
    println!(
        "{C_CMD}eax{C_RESET}    = {C_VAL}{eax:#010x}{C_RESET}    {C_CMD}ebx{C_RESET} = \
         {C_VAL}{ebx:#010x}{C_RESET}"
    );
    println!(
        "{C_CMD}ecx{C_RESET}    = {C_VAL}{ecx:#010x}{C_RESET}    {C_CMD}edx{C_RESET} = \
         {C_VAL}{edx:#010x}{C_RESET}"
    );
    println!(
        "{C_CMD}esi{C_RESET}    = {C_VAL}{esi:#010x}{C_RESET}    {C_CMD}edi{C_RESET} = \
         {C_VAL}{edi:#010x}{C_RESET}"
    );
    println!(
        "{C_CMD}ebp{C_RESET}    = {C_VAL}{ebp:#010x}{C_RESET}    {C_CMD}esp{C_RESET} = \
         {C_VAL}{esp:#010x}{C_RESET}"
    );
    println!("{C_CMD}eflags{C_RESET} = {C_VAL}{eflags:#010x}{C_RESET}");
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
