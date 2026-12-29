mod commands;

use crate::drivers::{keyboard, terminal};
use crate::{print, println};

const PROMPT: &str = "kfs> ";
const MAX_LINE: usize = 256;

const CTRL_C: u8 = 0x03;
const BACKSPACE: u8 = 0x08;
const CTRL_L: u8 = 0x0C;
const CTRL_U: u8 = 0x15;
const CTRL_W: u8 = 0x17;

pub fn run() -> !
{
    println!("KFS  -  by mamaurai & xchalle  -  School 42");
    loop {
        print!("{PROMPT}");
        let mut line = [0; MAX_LINE];
        let len = read_line(&mut line);
        let line = core::str::from_utf8(&line[..len]).unwrap_or("").trim();
        if !line.is_empty() {
            let (cmd, args) = line.split_once(' ').unwrap_or((line, ""));
            commands::run(cmd, args.trim_start());
        }
    }
}

fn read_line(line: &mut [u8; MAX_LINE]) -> usize
{
    let mut len = 0;
    loop {
        let Some(c) = keyboard::read_char() else {
            continue;
        };
        let keep = match c {
            b'\n' => {
                println!();
                return len;
            }
            CTRL_C => {
                println!();
                return 0;
            }
            CTRL_L => {
                terminal::clear();
                return 0;
            }
            BACKSPACE => len.saturating_sub(1),
            CTRL_U => 0,
            CTRL_W => {
                let end = line[..len].trim_ascii_end().len();
                line[..end]
                    .iter()
                    .rposition(|&c| c == b' ')
                    .map_or(0, |i| i + 1)
            }
            b' '..=b'~' if len < MAX_LINE => {
                line[len] = c;
                len += 1;
                print!("{}", c as char);
                len
            }
            _ => len,
        };
        while len > keep {
            len -= 1;
            print!("\x08");
        }
    }
}
