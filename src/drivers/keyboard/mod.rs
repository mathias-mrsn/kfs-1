// Minimal 8042/PS2 keyboard driver in POLLING mode (no IRQ, no IDT): the shell
// calls `poll()` regularly. Scancode set 1, layout selectable at runtime.
//
// - https://wiki.osdev.org/PS/2_Keyboard
// - https://wiki.osdev.org/Keyboard#Scan_Code_Set_1

mod layout;

use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

pub(crate) use layout::Layout;

use crate::drivers::tty::video::{scroll_back, scroll_forward, tty_receive_byte};
use crate::instructions::io::inb;

// 8042 keyboard controller ports.
const PS2_DATA: u16 = 0x60;
const PS2_STATUS: u16 = 0x64;
/// Status register, bit 0 — Output Buffer Full (data available to read).
const STATUS_OBF: u8 = 0x01;

// "Make" scancodes for the modifiers (set 1).
const SC_LSHIFT: u8 = 0x2A;
const SC_RSHIFT: u8 = 0x36;
const SC_LCTRL: u8 = 0x1D;
const SC_LALT: u8 = 0x38;
/// Prefix of extended scancodes (arrows, RAlt/AltGr, RCtrl, ...).
const SC_EXTENDED: u8 = 0xE0;
/// Bit set on a "break" (release) scancode.
const SC_RELEASE: u8 = 0x80;

// Useful extended scancodes (after the 0xE0 prefix).
const SC_EXT_PGUP: u8 = 0x49;
const SC_EXT_PGDOWN: u8 = 0x51;

/// Lines scrolled per Page Up / Page Down press (half a page, like Linux).
const PAGE_LINES: usize = 12;

// Modifier state. Atomic to stay safe without a global Mutex.
static SHIFT: AtomicBool = AtomicBool::new(false);
static CTRL: AtomicBool = AtomicBool::new(false);
static ALT: AtomicBool = AtomicBool::new(false);
/// RAlt on international keyboards. Aka AltGr. Extended scancode E0+0x38.
static ALTGR: AtomicBool = AtomicBool::new(false);
/// Marker: "the next scancode belongs to an extended sequence".
static EXTENDED: AtomicBool = AtomicBool::new(false);

/// Index of the current layout in `layout::LAYOUTS`. Default = 0 (US).
static LAYOUT_INDEX: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn current_layout() -> &'static Layout
{
    let i = LAYOUT_INDEX.load(Ordering::Relaxed);
    layout::LAYOUTS[i % layout::LAYOUTS.len()]
}

pub(crate) fn available_layouts() -> &'static [&'static Layout] { layout::LAYOUTS }

/// Changes the active layout. Returns `true` if `name` matches a known layout
/// (case-insensitive).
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

/// True if the keyboard controller's output buffer holds a byte.
fn data_available() -> bool
{
    // SAFETY: read of a legacy I/O port without side effects.
    unsafe { inb(PS2_STATUS) & STATUS_OBF != 0 }
}

/// Reads a raw scancode from the data port.
fn read_scancode() -> u8
{
    // SAFETY: read of a legacy I/O port.
    unsafe { inb(PS2_DATA) }
}

/// Drains all pending scancodes into the active Tty via `tty_receive_byte`.
/// Call regularly from the shell or any input wait loop.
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
