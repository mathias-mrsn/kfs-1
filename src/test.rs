//! Kernel integration test harness.
//!
//! `custom_test_frameworks` (see `kernel.rs`) makes `cargo test` build a
//! kernel that runs `test_runner` instead of the shell, under QEMU via
//! `qemu.sh`. Tests are `#[test_case]` fns collected anywhere in the crate.

#![cfg(test)]

use crate::qemu;
use crate::{serial_print, serial_println};

/// Contract of a test case; the blanket impl lets any `Fn()` be a test.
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

/// Entry point called by `kernel_main` in test mode.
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

/// Test panic handler: prints the error on serial, then exits QEMU `Failed`.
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

/// Asserts equality, panicking with both formatted operands on failure.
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
