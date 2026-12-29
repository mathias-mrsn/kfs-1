#![cfg(test)]

use crate::qemu;
use crate::{serial_print, serial_println};

pub trait Testable
{
    fn run(&self);
}

impl<T: Fn()> Testable for T
{
    fn run(&self)
    {
        serial_print!("test {:.<70} ", core::any::type_name::<T>());
        self();
        serial_println!("[ok]");
    }
}

pub fn test_runner(tests: &[&dyn Testable])
{
    serial_println!();
    serial_println!("running {} test(s)", tests.len());
    for test in tests {
        test.run();
    }
    serial_println!();
    serial_println!("test result: ok. {} passed", tests.len());
    qemu::exit(qemu::QemuExitCode::Success);
}

pub fn panic_handler(info: &core::panic::PanicInfo) -> !
{
    serial_println!("[FAILED]");
    serial_println!("Error: {}", info.message());
    if let Some(loc) = info.location() {
        serial_println!("  at {}:{}:{}", loc.file(), loc.line(), loc.column());
    }
    qemu::exit(qemu::QemuExitCode::Failed);
    loop {}
}

#[macro_export]
macro_rules! assert_eq_msg {
    ($left:expr, $right:expr $(,)?) => {{
        let l = $left;
        let r = $right;
        if l != r {
            panic!(
                "assertion failed: `{} == {}`\n   left: `{:?}`\n  right: `{:?}`",
                stringify!($left),
                stringify!($right),
                l,
                r,
            );
        }
    }};
}
