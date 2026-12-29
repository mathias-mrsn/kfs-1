mod layout;

use layout::{LAYOUTS, Layout};
use spin::Mutex;

use crate::drivers::terminal;
use crate::io::inb;

const DATA_PORT: u16 = 0x60;
const STATUS_PORT: u16 = 0x64;

const LSHIFT: u8 = 0x2A;
const RSHIFT: u8 = 0x36;
const CTRL: u8 = 0x1D;
const ALT: u8 = 0x38;
const PAGE_UP: u8 = 0x49;
const PAGE_DOWN: u8 = 0x51;
const EXTENDED: u8 = 0xE0;
const RELEASED: u8 = 0x80;

const PAGE_LINES: isize = 12;

struct Keyboard
{
    layout:   &'static Layout,
    shift:    bool,
    ctrl:     bool,
    altgr:    bool,
    extended: bool,
}

static KEYBOARD: Mutex<Keyboard> = Mutex::new(Keyboard {
    layout:   &LAYOUTS[0],
    shift:    false,
    ctrl:     false,
    altgr:    false,
    extended: false,
});

impl Keyboard
{
    fn decode(
        &mut self,
        scancode: u8,
    ) -> Option<u8>
    {
        if scancode == EXTENDED {
            self.extended = true;
            return None;
        }

        let extended = core::mem::take(&mut self.extended);
        let pressed = scancode & RELEASED == 0;
        let key = scancode & !RELEASED;

        match (extended, key) {
            (true, ALT) => self.altgr = pressed,
            (true, PAGE_UP) if pressed => terminal::scroll(PAGE_LINES),
            (true, PAGE_DOWN) if pressed => terminal::scroll(-PAGE_LINES),
            (false, LSHIFT | RSHIFT) => self.shift = pressed,
            (false, CTRL) => self.ctrl = pressed,
            (false, _) if pressed => return self.to_ascii(key as usize),
            _ => {}
        }
        None
    }

    fn to_ascii(
        &self,
        key: usize,
    ) -> Option<u8>
    {
        let lookup = |table: &[u8]| table.get(key).copied().filter(|&c| c != 0);
        let base = if self.shift {
            &self.layout.shift
        } else {
            &self.layout.normal
        };

        let c = lookup(&self.layout.altgr)
            .filter(|_| self.altgr)
            .or_else(|| lookup(base))?;
        Some(if self.ctrl && c.is_ascii_alphabetic() {
            c & 0x1F
        } else {
            c
        })
    }
}

pub fn read_char() -> Option<u8>
{
    if inb(STATUS_PORT) & 1 == 0 {
        return None;
    }
    KEYBOARD.lock().decode(inb(DATA_PORT))
}

pub fn layout() -> &'static str { KEYBOARD.lock().layout.name }

pub fn layouts() -> impl Iterator<Item = &'static str> { LAYOUTS.iter().map(|l| l.name) }

pub fn set_layout(name: &str) -> bool
{
    let layout = LAYOUTS.iter().find(|l| l.name == name);
    if let Some(layout) = layout {
        KEYBOARD.lock().layout = layout;
    }
    layout.is_some()
}
