use core::fmt;
use core::mem::MaybeUninit;
use core::sync::atomic::{AtomicBool, Ordering};

use vgacon::VGAConsole;
use vt::{VtConsoles, VtTtyWriter};

use super::manager::TtyManager;
use super::port::VC_DRIVER;
use crate::instructions::sync::MutexIrq;

mod cell;
pub(crate) mod console;
mod controllers;
mod vgacon;
mod vt;

/// Dimensions of the virtual terminal wired behind `print!`/`println!`.
const VT_COLS: usize = 80;
const VT_ROWS: usize = 25;
/// Rows of logical buffer per VT: full VGA VRAM capacity (65536 cells / 80
/// columns), of which `VT_ROWS` are visible and the rest is scrollback.
const VT_BUFFER_ROWS: usize = 819;
/// Number of VTs handled by the manager.
const VT_COUNT: usize = 4;

type Vt = VtConsoles<VT_COUNT>;
type TtyMgr = TtyManager<VT_COUNT>;

// LOCK ORDER: always lock `TTY_MANAGER` before `VT_SUBSYSTEM`, never the opposite.

/// Static slot for the `Vt` (VC + backups), kept in BSS to spare the stack.
static VT_SUBSYSTEM: MutexIrq<MaybeUninit<Vt>> = MutexIrq::new(MaybeUninit::uninit());

/// Static slot for the `TtyMgr` (the N `Tty`s).
static TTY_MANAGER: MutexIrq<MaybeUninit<TtyMgr>> = MutexIrq::new(MaybeUninit::uninit());

/// Set to `true` once both statics above are initialized.
static INIT_DONE: AtomicBool = AtomicBool::new(false);

pub(crate) fn initialize()
{
    // SAFETY: the atomic `swap` guarantees only one call passes the test.
    if INIT_DONE.swap(true, Ordering::AcqRel) {
        return;
    }

    let c = VGAConsole::new();

    let mut tty_guard = TTY_MANAGER.lock();
    let mut vt_guard = VT_SUBSYSTEM.lock();

    // SAFETY: first and only initialization; slots are `uninit`.
    unsafe {
        TtyManager::init_in_place((*tty_guard).as_mut_ptr());
        VtConsoles::init_in_place(
            (*vt_guard).as_mut_ptr(),
            c,
            VT_COLS,
            VT_ROWS,
            VT_BUFFER_ROWS,
        );

        let tty_mgr = (*tty_guard).assume_init_mut();
        let vt = (*vt_guard).assume_init_mut();

        tty_mgr.set_winsize_all(VT_COLS as u16, VT_ROWS as u16);

        vt.install_all_ports(tty_mgr, &VC_DRIVER);
    }
}

/// Locked access to the VT subsystem (single lock).
fn with_vt<R>(f: impl FnOnce(&mut Vt) -> R) -> R
{
    let mut guard = VT_SUBSYSTEM.lock();
    // SAFETY: `initialize()` has already been called.
    let vt = unsafe { (*guard).assume_init_mut() };
    f(vt)
}

/// Locked access to the TTY manager (single lock).
fn with_tty<R>(f: impl FnOnce(&mut TtyMgr) -> R) -> R
{
    let mut guard = TTY_MANAGER.lock();
    // SAFETY: `initialize()` has already been called.
    let mgr = unsafe { (*guard).assume_init_mut() };
    f(mgr)
}

/// Locked access to both subsystems, taking the locks in the required
/// `TTY_MANAGER` then `VT_SUBSYSTEM` order.
fn with_both<R>(f: impl FnOnce(&mut Vt, &mut TtyMgr) -> R) -> R
{
    let mut tty_guard = TTY_MANAGER.lock();
    let mut vt_guard = VT_SUBSYSTEM.lock();
    let vt = unsafe { (*vt_guard).assume_init_mut() };
    let tty = unsafe { (*tty_guard).assume_init_mut() };
    f(vt, tty)
}

/// Switches to VT `i` (0..VT_COUNT).
pub(crate) fn switch_console(i: usize)
{
    with_both(|vt, ttys| {
        let _ = vt.set_console(i, ttys);
    });
}

/// Total number of allocated VTs.
pub(crate) const fn vt_count() -> usize { VT_COUNT }

/// Index of the currently displayed/active VT (0..VT_COUNT).
pub(crate) fn active_vt_index() -> usize { with_vt(|vt| vt.active_index()) }

/// Moves back `n` lines in the active VT's scrollback.
pub(crate) fn scroll_back(n: usize)
{
    with_vt(|vt| {
        let _ = vt.scroll_back(n);
    });
}

/// Moves `n` lines toward the present in the active VT's scrollback.
pub(crate) fn scroll_forward(n: usize)
{
    with_vt(|vt| {
        let _ = vt.scroll_forward(n);
    });
}

/// Forces the cursor to be shown on the backend.
pub(crate) fn show_cursor()
{
    with_vt(|vt| {
        let _ = vt.show_cursor();
    });
}

/// Forces the cursor to be hidden on the backend.
pub(crate) fn hide_cursor()
{
    with_vt(|vt| {
        let _ = vt.hide_cursor();
    });
}

/// Reprograms the VGA display geometry (CRTC) of the active VT.
pub(crate) fn resize(
    cols: usize,
    rows: usize,
) -> Result<(), &'static str>
{
    if cols < 6 {
        return Err("cols must be >= 6");
    }
    if rows < 6 {
        return Err("rows must be >= 6");
    }
    if cols % 2 != 0 {
        return Err("cols must be even (CRTC Offset register limitation)");
    }
    if cols.saturating_mul(rows).saturating_mul(2) > vgacon::VRAM_SIZE {
        return Err("geometry exceeds VRAM capacity");
    }
    if rows.saturating_mul(16) > 1024 {
        return Err("rows too large for default font (max ~64 with 16-px cells)");
    }
    with_both(|vt, ttys| {
        vt.resize(cols, rows, ttys)
            .map_err(|_| "backend resize failed (likely invalid CRTC geometry)")
    })
}

// TTY API exposed to the keyboard driver and the shell.

/// Pushes a byte received from the keyboard to the active VT's TTY.
/// To be called from the keyboard ISR.
pub(crate) fn tty_receive_byte(c: u8)
{
    with_both(|vt, ttys| {
        let _ = vt.tty_receive_byte(c, ttys);
    });
}

/// Reads the active TTY's winsize (Linux: `ioctl TIOCGWINSZ`).
pub(crate) fn tty_get_winsize() -> (u16, u16)
{
    with_both(|vt, ttys| {
        let i = vt.active_tty_index();
        let ws = ttys.winsize(i);
        (ws.ws_col, ws.ws_row)
    })
}

/// Forces the winsize of ALL TTYs (Linux: `ioctl TIOCSWINSZ`).
pub(crate) fn tty_set_winsize(
    cols: u16,
    rows: u16,
)
{
    with_tty(|ttys| {
        ttys.set_winsize_all(cols, rows);
    });
}

/// Reads up to `buf.len()` bytes from the active VT's TTY. Non-blocking.
pub(crate) fn tty_read(buf: &mut [u8]) -> usize
{
    with_both(|vt, ttys| {
        let i = vt.active_tty_index();
        ttys.read(i, buf)
    })
}

/// Writes `src` to the active VT's TTY (applies ONLCR, etc.).
pub(crate) fn tty_write(src: &[u8])
{
    with_both(|vt, ttys| {
        let _ = vt.tty_write(src, ttys);
    });
}

/// Diagnostic: reads the cell at (x, y) directly from the HW VRAM.
pub(crate) fn vram_read(
    x: usize,
    y: usize,
) -> Option<(u8, u8, u8, u16)>
{
    with_vt(|vt| {
        vt.vram_read(x, y).ok().map(|cell| {
            let w = cell.to_word();
            (cell.ch(), cell.fg() as u8, cell.bg() as u8, w)
        })
    })
}

/// True if the active TTY has bytes ready to be read. Uses `try_lock`: returns
/// `false` if init has not run or if either lock is held.
pub(crate) fn tty_has_input() -> bool
{
    if !INIT_DONE.load(Ordering::Acquire) {
        return false;
    }
    let Some(vt_guard) = VT_SUBSYSTEM.try_lock() else {
        return false;
    };
    let Some(tty_guard) = TTY_MANAGER.try_lock() else {
        return false;
    };
    let vt = unsafe { (*vt_guard).assume_init_ref() };
    let tty = unsafe { (*tty_guard).assume_init_ref() };
    tty.has_input(vt.active_index())
}

#[doc(hidden)]
pub(crate) fn _print(args: fmt::Arguments)
{
    with_both(|vt, ttys| {
        let mut writer = VtTtyWriter { vt, ttys };
        fmt::write(&mut writer, args).ok();
    });
}

pub(crate) fn _panic_print(args: fmt::Arguments)
{
    if !INIT_DONE.load(Ordering::Acquire) {
        return;
    }
    let Some(mut vt_guard) = VT_SUBSYSTEM.try_lock() else {
        return;
    };
    let Some(mut tty_guard) = TTY_MANAGER.try_lock() else {
        return;
    };
    let vt = unsafe { (*vt_guard).assume_init_mut() };
    let ttys = unsafe { (*tty_guard).assume_init_mut() };
    let mut writer = VtTtyWriter { vt, ttys };
    fmt::write(&mut writer, args).ok();
}

#[macro_export]
macro_rules! print {
	($($arg:tt)*) => {{
		$crate::drivers::tty::video::_print(format_args!($($arg)*));
	}};
}

#[macro_export]
macro_rules! println {
	() => ($crate::print!("\n"));
	($($arg:tt)*) => {{
		$crate::drivers::tty::video::_print(format_args_nl!($($arg)*));
	}};
}
