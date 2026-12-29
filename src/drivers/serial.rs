use core::fmt;

use crate::instructions::io::{inb, outb};
use crate::instructions::sync::MutexIrq;

const COM1: u16 = 0x3F8;

const REG_DATA: u16 = 0;
const REG_INT_ENABLE: u16 = 1;
const REG_FIFO_CTRL: u16 = 2;
const REG_LINE_CTRL: u16 = 3;
const REG_MODEM_CTRL: u16 = 4;
const REG_LINE_STATUS: u16 = 5;

const LSR_THR_EMPTY: u8 = 1 << 5;

pub(crate) struct Serial
{
    port: u16,
}

impl Serial
{
    const fn new(port: u16) -> Self { Self { port } }

    fn initialize(&self)
    {
        unsafe {
            outb(self.port + REG_INT_ENABLE, 0x00);
            outb(self.port + REG_LINE_CTRL, 0x80);
            outb(self.port + REG_DATA, 0x03);
            outb(self.port + REG_INT_ENABLE, 0x00);
            outb(self.port + REG_LINE_CTRL, 0x03);
            outb(self.port + REG_FIFO_CTRL, 0xC7);
            outb(self.port + REG_MODEM_CTRL, 0x0B);
        }
    }

    #[inline]
    fn wait_tx_ready(&self)
    {
        while unsafe { inb(self.port + REG_LINE_STATUS) } & LSR_THR_EMPTY == 0 {}
    }

    pub(crate) fn write_byte(
        &self,
        b: u8,
    )
    {
        self.wait_tx_ready();
        unsafe {
            outb(self.port + REG_DATA, b);
        }
    }
}

impl fmt::Write for Serial
{
    fn write_str(
        &mut self,
        s: &str,
    ) -> fmt::Result
    {
        for &b in s.as_bytes() {
            self.write_byte(b);
        }
        Ok(())
    }
}

static SERIAL: MutexIrq<Serial> = MutexIrq::new(Serial::new(COM1));

pub(crate) fn initialize() { SERIAL.lock().initialize(); }

#[doc(hidden)]
pub(crate) fn _print(args: fmt::Arguments)
{
    use core::fmt::Write;
    let mut guard = SERIAL.lock();
    let _ = guard.write_fmt(args);
}

pub(crate) fn _panic_print(args: fmt::Arguments)
{
    use core::fmt::Write;
    if let Some(mut guard) = SERIAL.try_lock() {
        let _ = guard.write_fmt(args);
    }
}

#[macro_export]
macro_rules! serial_print {
    ($($arg:tt)*) => {{
        $crate::drivers::serial::_print(format_args!($($arg)*));
    }};
}

#[macro_export]
macro_rules! serial_println {
    () => ($crate::serial_print!("\n"));
    ($($arg:tt)*) => {{
        $crate::drivers::serial::_print(format_args_nl!($($arg)*));
    }};
}
