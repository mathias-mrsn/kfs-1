use core::panic::PanicInfo;

use crate::println;

#[panic_handler]
fn panic(info: &PanicInfo) -> !
{
    #[cfg(test)]
    crate::test::fail(info);

    println!("Fatal Error: {info}");
    loop {}
}
