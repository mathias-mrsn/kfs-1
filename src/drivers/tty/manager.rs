use core::ptr::{NonNull, addr_of_mut};

use super::Tty;
use super::port::{TtyDriver, TtyPort};

pub(crate) struct TtyManager<const N: usize>
{
    pub(crate) ttys: [Tty; N],
}

impl<const N: usize> TtyManager<N>
{
    pub(crate) unsafe fn init_in_place(ptr: *mut Self)
    {
        let ttys = addr_of_mut!((*ptr).ttys) as *mut Tty;
        for i in 0..N {
            ttys.add(i).write(Tty::new());
        }
    }

    pub(crate) fn get(
        &self,
        i: usize,
    ) -> &Tty
    {
        &self.ttys[i]
    }

    pub(crate) fn get_mut(
        &mut self,
        i: usize,
    ) -> &mut Tty
    {
        &mut self.ttys[i]
    }

    pub(crate) fn tty_ptr(
        &mut self,
        i: usize,
    ) -> NonNull<Tty>
    {
        NonNull::from(&mut self.ttys[i])
    }

    pub(crate) fn read(
        &mut self,
        i: usize,
        buf: &mut [u8],
    ) -> usize
    {
        self.ttys[i].read(buf)
    }

    pub(crate) fn has_input(
        &self,
        i: usize,
    ) -> bool
    {
        self.ttys[i].has_input()
    }

    pub(crate) fn winsize(
        &self,
        i: usize,
    ) -> super::termios::Winsize
    {
        self.ttys[i].winsize()
    }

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
