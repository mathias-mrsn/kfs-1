// Minimal custom shell for kfs: prompt, read a line, parse "cmd args...",
// dispatch. No fork/exec, no pipes, no redirections.
// Commands are Rust code in `commands.rs`.

mod commands;

use core::arch::asm;

use crate::drivers::keyboard;
use crate::drivers::tty::video::{self, tty_read};
use crate::print;

const PROMPT: &str = "kfs> ";
const MAX_LINE: usize = 256;

/// Starts the REPL. Never returns — each iteration reads a line and then
/// dispatches a command.
pub fn run() -> !
{
    print_banner();
    loop {
        print!("{PROMPT}");
        let mut line = [0u8; MAX_LINE];
        let n = read_line(&mut line);
        dispatch(&line[..n]);
    }
}

fn print_banner()
{
    use crate::instructions::cpu;

    print!("\x1b[2J\x1b[H");
    crate::println!("KFS  -  by mamaurai & xchalle  -  School 42");

    let mode = if cpu::protected_mode_enabled() {
        "\x1b[96m32-bit Protected\x1b[0m"
    } else {
        "\x1b[37mReal\x1b[0m"
    };
    let paging = if cpu::paging_enabled() {
        "\x1b[96mon\x1b[0m"
    } else {
        "\x1b[91moff\x1b[0m"
    };
    let long = if cpu::long_mode_available() {
        "\x1b[93mavailable\x1b[0m"
    } else {
        "\x1b[33munavailable\x1b[0m"
    };
    crate::println!("mode: {mode}  |  paging: {paging}  |  long mode: {long}");
}

/// Reads a line terminated by `\n`. The Tty in cooked mode already handles
/// Backspace/echo and cursor placement; we just accumulate until the LF.
fn read_line(buf: &mut [u8]) -> usize
{
    let mut total = 0;
    loop {
        while !video::tty_has_input() {
            keyboard::poll();
            unsafe {
                asm!("pause", options(nomem, nostack, preserves_flags));
            }
        }

        let mut chunk = [0u8; 64];
        let n = tty_read(&mut chunk);
        for &c in &chunk[..n] {
            if c == b'\n' {
                return total;
            }
            if total < buf.len() {
                buf[total] = c;
                total += 1;
            }
        }
    }
}

/// Dispatches a raw line to the appropriate handler.
fn dispatch(line: &[u8])
{
    let line = match core::str::from_utf8(line) {
        Ok(s) => s.trim(),
        Err(_) => {
            crate::println!("input non-ascii ignore");
            return;
        }
    };
    if line.is_empty() {
        return;
    }
    let (cmd, args) = split_command(line);
    commands::run(cmd, args);
}

/// Splits the line into "first word" + "rest".
fn split_command(line: &str) -> (&str, &str)
{
    match line.find(char::is_whitespace) {
        Some(i) => (&line[..i], line[i..].trim_start()),
        None => (line, ""),
    }
}
