//! `TtyPort` + `TtyDriver` — bridge between a TTY source (VC, serial, pty) and
//! a `Tty` instance. Today a single driver (`VC_DRIVER`), bound at boot and
//! never detached.
//!
//! Linux refs: `include/linux/tty_port.h`, `include/linux/tty_driver.h`
//! (`struct tty_driver`, `struct tty_operations`).

use core::ptr::NonNull;

use super::Tty;

/// Bridge between a device (VC, UART, pty, ...) and the `Tty` using it.
/// Linux equivalent: `struct tty_port`, heavily simplified.
///
/// # Safety
///
/// The `NonNull<Tty>` is only usable while holding the owning `TtyManager`
/// lock; the `driver` ops table is `'static`.
#[derive(Clone, Copy)]
pub(crate) struct TtyPort
{
    /// Bound `Tty`, `None` if not open yet. The address is stable: the `Tty`
    /// lives in a static `[Tty; N]` that is never reallocated.
    tty:    Option<NonNull<Tty>>,
    /// Ops table of the driver managing this port.
    driver: Option<&'static dyn TtyDriver>,
}

// SAFETY: `tty` is dereferenced only while holding the `TtyManager` lock.
unsafe impl Send for TtyPort {}
unsafe impl Sync for TtyPort {}

impl TtyPort
{
    /// Empty port, not installed yet (Linux: before `tty_port_init`).
    pub(crate) const fn empty() -> Self
    {
        Self {
            tty:    None,
            driver: None,
        }
    }

    /// Binds this port to a `Tty` and a driver (Linux: `tty_port_install`).
    ///
    /// # Safety
    ///
    /// `tty` must point to a valid `Tty` that is never moved or freed while
    /// this port uses it.
    pub(crate) unsafe fn install(
        &mut self,
        tty: NonNull<Tty>,
        driver: &'static dyn TtyDriver,
    )
    {
        self.tty = Some(tty);
        self.driver = Some(driver);
    }

    /// True if the port has been bound (= `install` was called).
    pub(crate) fn is_installed(&self) -> bool { self.tty.is_some() && self.driver.is_some() }

    /// Immutable access to the bound Tty, if installed.
    ///
    /// # Safety
    ///
    /// The caller must hold the owning `TtyManager` lock, so that no mutable
    /// alias exists.
    pub(crate) unsafe fn tty(&self) -> Option<&Tty>
    {
        self.tty.map(|p| unsafe { p.as_ref() })
    }

    /// Mutable access to the bound Tty, if installed.
    ///
    /// # Safety
    ///
    /// Same as `tty()` but exclusive: no other reference to that `Tty` may
    /// exist for the duration of the borrow.
    pub(crate) unsafe fn tty_mut(&mut self) -> Option<&mut Tty>
    {
        self.tty.map(|mut p| unsafe { p.as_mut() })
    }

    /// The bound driver's ops table, if installed.
    pub(crate) fn driver(&self) -> Option<&'static dyn TtyDriver> { self.driver }
}

/// How one kind of TTY behaves; implemented by each TTY source via a ZST
/// struct + a `static`. Linux equivalent: `struct tty_operations`.
pub(crate) trait TtyDriver: Sync
{
    /// Human-readable identifier. Linux: `tty_driver.name`.
    fn name(&self) -> &'static str;

    /// Called once at the initial binding, to fill in driver-dependent `Tty`
    /// fields (Linux: `con_install` / `uart_install` / `pty_install`).
    fn install(
        &self,
        _port: &mut TtyPort,
    )
    {
    }

    /// Called on every userspace `open()` (Linux: `con_open` / `uart_open`).
    fn open(
        &self,
        _port: &mut TtyPort,
    )
    {
    }

    /// Called on the last userspace `close()` (Linux: `con_close`).
    fn close(
        &self,
        _port: &mut TtyPort,
    )
    {
    }
}

/// TTY driver for the VGA virtual consoles (Linux: `con_ops` in
/// `drivers/tty/vt/vt.c`). ZST; its ops are no-ops while dispatch stays direct.
pub(crate) struct VcDriver;

impl TtyDriver for VcDriver
{
    fn name(&self) -> &'static str { "vc" }
}

/// Global `VcDriver` instance, shared by all the VC ports.
pub(crate) static VC_DRIVER: VcDriver = VcDriver;
