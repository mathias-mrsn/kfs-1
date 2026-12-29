#![cfg(test)]

use core::fmt::{self, Write};
use core::panic::PanicInfo;

use crate::io::outb;
use crate::qemu;

const COM1: u16 = 0x3F8;

struct Serial;

impl Write for Serial
{
    fn write_str(
        &mut self,
        s: &str,
    ) -> fmt::Result
    {
        s.bytes().for_each(|byte| outb(COM1, byte));
        Ok(())
    }
}

pub trait Testable
{
    fn run(&self);
}

impl<T: Fn()> Testable for T
{
    fn run(&self)
    {
        let _ = write!(Serial, "test {} ... ", core::any::type_name::<T>());
        self();
        let _ = writeln!(Serial, "ok");
    }
}

pub fn test_runner(tests: &[&dyn Testable])
{
    tests.iter().for_each(|test| test.run());
    let _ = writeln!(Serial, "test result: ok. {} passed", tests.len());
    qemu::exit(qemu::QemuExitCode::Success);
}

pub fn fail(info: &PanicInfo)
{
    let _ = writeln!(Serial, "FAILED\n{info}");
    qemu::exit(qemu::QemuExitCode::Failed);
}
