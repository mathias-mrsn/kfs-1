//! Minimal serial driver for the 8250 / 16550 UART (COM1), used by the test
//! harness to emit logs outside QEMU via `-serial stdio`.
//!
//! Pure polling, one-way: no interrupts, no error handling, no reception.
//!
//! Ref: https://wiki.osdev.org/Serial_Ports

use core::fmt;

use crate::instructions::io::{inb, outb};
use crate::instructions::sync::MutexIrq;

/// COM1 base port (IBM PC standard). COM2=0x2F8, COM3=0x3E8, COM4=0x2E8.
const COM1: u16 = 0x3F8;

/// Register offsets (DLAB=0 unless noted).
const REG_DATA: u16 = 0; // RX/TX
const REG_INT_ENABLE: u16 = 1; // Interrupt enable (DLAB=0) / divisor high (DLAB=1)
const REG_FIFO_CTRL: u16 = 2; // FIFO control
const REG_LINE_CTRL: u16 = 3; // Line control (DLAB bit in MSB)
const REG_MODEM_CTRL: u16 = 4; // Modem control
const REG_LINE_STATUS: u16 = 5; // Line status (RO)

/// Line Status Register bit: when set, a new byte can be pushed into REG_DATA.
const LSR_THR_EMPTY: u8 = 1 << 5;

/// Serial-port wrapper, globally accessible and thread-safe via `MutexIrq`.
pub(crate) struct Serial
{
    port: u16,
}

impl Serial
{
    const fn new(port: u16) -> Self { Self { port } }

    /// Initializes the UART at 38400 8N1, FIFO enabled, IRQs off.
    /// Register order matters: DLAB on, divisor lo/hi, then DLAB off.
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

    /// Blocks until the TX holding register is empty.
    #[inline]
    fn wait_tx_ready(&self)
    {
        // SAFETY: pure read of a standard register, no side effects.
        while unsafe { inb(self.port + REG_LINE_STATUS) } & LSR_THR_EMPTY == 0 {}
    }

    /// Sends one byte, blocking while the TX is not ready.
    pub(crate) fn write_byte(
        &self,
        b: u8,
    )
    {
        self.wait_tx_ready();
        // SAFETY: standard DATA-port write after waiting for the THRE flag.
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

/// Global COM1 instance, guarded by `MutexIrq` for safe logging from an ISR.
static SERIAL: MutexIrq<Serial> = MutexIrq::new(Serial::new(COM1));

/// Initializes the COM1 port. Idempotent — call early in `kernel_main`.
pub(crate) fn initialize() { SERIAL.lock().initialize(); }

/// Writes formatted output to COM1, blocking on the lock.
#[doc(hidden)]
pub(crate) fn _print(args: fmt::Arguments)
{
    use core::fmt::Write;
    let mut guard = SERIAL.lock();
    let _ = guard.write_fmt(args);
}

/// Non-blocking variant for the panic handler: `try_lock` avoids deadlocking
/// if we were already logging when the panic hit.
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
