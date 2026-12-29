mod layout;

use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

pub(crate) use layout::Layout;

use crate::drivers::tty::video::{scroll_back, scroll_forward, tty_receive_byte};
use crate::instructions::io::inb;

const PS2_DATA: u16 = 0x60;
const PS2_STATUS: u16 = 0x64;
const STATUS_OBF: u8 = 0x01;

const SC_LSHIFT: u8 = 0x2A;
const SC_RSHIFT: u8 = 0x36;
const SC_LCTRL: u8 = 0x1D;
const SC_LALT: u8 = 0x38;
const SC_EXTENDED: u8 = 0xE0;
const SC_RELEASE: u8 = 0x80;

const SC_EXT_PGUP: u8 = 0x49;
const SC_EXT_PGDOWN: u8 = 0x51;

const PAGE_LINES: usize = 12;

static SHIFT: AtomicBool = AtomicBool::new(false);
static CTRL: AtomicBool = AtomicBool::new(false);
static ALT: AtomicBool = AtomicBool::new(false);
static ALTGR: AtomicBool = AtomicBool::new(false);
static EXTENDED: AtomicBool = AtomicBool::new(false);

static LAYOUT_INDEX: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn current_layout() -> &'static Layout
{
    let i = LAYOUT_INDEX.load(Ordering::Relaxed);
    layout::LAYOUTS[i % layout::LAYOUTS.len()]
}

pub(crate) fn available_layouts() -> &'static [&'static Layout] { layout::LAYOUTS }

pub(crate) fn set_layout(name: &str) -> bool
{
    for (i, layout) in layout::LAYOUTS.iter().enumerate() {
        if layout.name.eq_ignore_ascii_case(name) {
            LAYOUT_INDEX.store(i, Ordering::Relaxed);
            return true;
        }
    }
    false
}

fn data_available() -> bool
{
    unsafe { inb(PS2_STATUS) & STATUS_OBF != 0 }
}

fn read_scancode() -> u8
{
    unsafe { inb(PS2_DATA) }
}

pub(crate) fn poll()
{
    while data_available() {
        process_scancode(read_scancode());
    }
}

fn process_scancode(sc: u8)
{
    if sc == SC_EXTENDED {
        EXTENDED.store(true, Ordering::Relaxed);
        return;
    }

    let extended = EXTENDED.swap(false, Ordering::Relaxed);
    let release = sc & SC_RELEASE != 0;
    let code = sc & !SC_RELEASE;

    if extended {
        match code {
            SC_LALT => {
                ALTGR.store(!release, Ordering::Relaxed);
            }
            SC_EXT_PGUP if !release => scroll_back(PAGE_LINES),
            SC_EXT_PGDOWN if !release => scroll_forward(PAGE_LINES),
            _ => {}
        }
        return;
    }

    match code {
        SC_LSHIFT | SC_RSHIFT => {
            SHIFT.store(!release, Ordering::Relaxed);
            return;
        }
        SC_LCTRL => {
            CTRL.store(!release, Ordering::Relaxed);
            return;
        }
        SC_LALT => {
            ALT.store(!release, Ordering::Relaxed);
            return;
        }
        _ => {}
    }

    if release {
        return;
    }

    let layout = current_layout();
    let shift = SHIFT.load(Ordering::Relaxed);
    let altgr = ALTGR.load(Ordering::Relaxed);

    let mut ascii = if altgr {
        layout.altgr[code as usize]
    } else if shift {
        layout.shift[code as usize]
    } else {
        layout.normal[code as usize]
    };
    if ascii == 0 && altgr {
        ascii = if shift {
            layout.shift[code as usize]
        } else {
            layout.normal[code as usize]
        };
    }
    if ascii == 0 {
        return;
    }

    let to_send = if CTRL.load(Ordering::Relaxed) && ascii.is_ascii_alphabetic() {
        ascii.to_ascii_uppercase() - b'@'
    } else {
        ascii
    };

    tty_receive_byte(to_send);
}
