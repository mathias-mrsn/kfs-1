use core::ptr::NonNull;

use super::Tty;

#[derive(Clone, Copy)]
pub(crate) struct TtyPort
{
    tty:    Option<NonNull<Tty>>,
    driver: Option<&'static dyn TtyDriver>,
}

unsafe impl Send for TtyPort {}
unsafe impl Sync for TtyPort {}

impl TtyPort
{
    pub(crate) const fn empty() -> Self
    {
        Self {
            tty:    None,
            driver: None,
        }
    }

    pub(crate) unsafe fn install(
        &mut self,
        tty: NonNull<Tty>,
        driver: &'static dyn TtyDriver,
    )
    {
        self.tty = Some(tty);
        self.driver = Some(driver);
    }

    pub(crate) fn is_installed(&self) -> bool { self.tty.is_some() && self.driver.is_some() }

    pub(crate) unsafe fn tty(&self) -> Option<&Tty>
    {
        self.tty.map(|p| unsafe { p.as_ref() })
    }

    pub(crate) unsafe fn tty_mut(&mut self) -> Option<&mut Tty>
    {
        self.tty.map(|mut p| unsafe { p.as_mut() })
    }

    pub(crate) fn driver(&self) -> Option<&'static dyn TtyDriver> { self.driver }
}

pub(crate) trait TtyDriver: Sync
{
    fn name(&self) -> &'static str;

    fn install(
        &self,
        _port: &mut TtyPort,
    )
    {
    }

    fn open(
        &self,
        _port: &mut TtyPort,
    )
    {
    }

    fn close(
        &self,
        _port: &mut TtyPort,
    )
    {
    }
}

pub(crate) struct VcDriver;

impl TtyDriver for VcDriver
{
    fn name(&self) -> &'static str { "vc" }
}

pub(crate) static VC_DRIVER: VcDriver = VcDriver;
