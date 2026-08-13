//! `TtyManager` — statically allocated container for the system `Tty`s, kept
//! decoupled from `VtSubsystem` since a TTY need not be tied to a VC.
//!
//! # Lock ordering
//!
//! Always take the `TtyManager` lock BEFORE the `VtSubsystem` lock.

use core::ptr::{NonNull, addr_of_mut};

use super::Tty;
use super::port::{TtyDriver, TtyPort};

/// Static container for `N` system `Tty`s, all installed at boot by
/// `init_in_place`.
pub(crate) struct TtyManager<const N: usize>
{
    pub(crate) ttys: [Tty; N],
}

impl<const N: usize> TtyManager<N>
{
    /// In-place init through a raw pointer, to avoid materializing N Ttys
    /// (~770 bytes each) on the stack.
    ///
    /// # Safety
    ///
    /// `ptr` must point to an uninitialized region correctly sized and aligned
    /// for `Self`, untouched by anyone else during init.
    pub(crate) unsafe fn init_in_place(ptr: *mut Self)
    {
        let ttys = addr_of_mut!((*ptr).ttys) as *mut Tty;
        for i in 0..N {
            ttys.add(i).write(Tty::new());
        }
    }

    /// Direct access to slot `i`. Panics if out of bounds.
    pub(crate) fn get(
        &self,
        i: usize,
    ) -> &Tty
    {
        &self.ttys[i]
    }

    /// Mutable access to slot `i`. Panics if out of bounds.
    pub(crate) fn get_mut(
        &mut self,
        i: usize,
    ) -> &mut Tty
    {
        &mut self.ttys[i]
    }

    /// Pointer to slot `i`, to bind a `TtyPort` through `TtyPort::install`.
    /// Stable as long as `self` does not move, i.e. stays in its static slot.
    pub(crate) fn tty_ptr(
        &mut self,
        i: usize,
    ) -> NonNull<Tty>
    {
        // SAFETY: `&mut self.ttys[i]` is a valid, non-null borrow.
        NonNull::from(&mut self.ttys[i])
    }

    /// Reads up to `buf.len()` bytes from Tty `i`. Non-blocking.
    pub(crate) fn read(
        &mut self,
        i: usize,
        buf: &mut [u8],
    ) -> usize
    {
        self.ttys[i].read(buf)
    }

    /// True if Tty `i` has bytes ready to be read.
    pub(crate) fn has_input(
        &self,
        i: usize,
    ) -> bool
    {
        self.ttys[i].has_input()
    }

    /// Winsize of Tty `i` (Linux: `tty->winsize`, `ioctl TIOCGWINSZ`).
    pub(crate) fn winsize(
        &self,
        i: usize,
    ) -> super::termios::Winsize
    {
        self.ttys[i].winsize()
    }

    /// Forces the winsize of every Tty, as after a screen mode change.
    pub(crate) fn set_winsize_all(
        &mut self,
        cols: u16,
        rows: u16,
    )
    {
        let ws = super::termios::Winsize::new(cols, rows);
        for tty in self.ttys.iter_mut() {
            tty.set_winsize(ws);
        }
    }

    /// Binds each VtSubsystem port `[i]` to `ttys[i]` through `driver`.
    ///
    /// # Safety
    ///
    /// `for_each_port` must call the closure exactly once per VT with the
    /// matching port, and the Ttys must stay in place (static `TtyManager`).
    pub(crate) unsafe fn install_all<F>(
        &mut self,
        driver: &'static dyn TtyDriver,
        mut for_each_port: F,
    ) where
        F: FnMut(usize, &mut dyn FnMut(&mut TtyPort)),
    {
        for i in 0..N {
            let tty_ptr = self.tty_ptr(i);
            for_each_port(i, &mut |port: &mut TtyPort| {
                unsafe { port.install(tty_ptr, driver) };
                driver.install(port);
            });
        }
    }
}
