use core::panic::PanicInfo;

#[cfg(not(test))]
use crate::drivers::tty::video;

#[panic_handler]
fn panic(info: &PanicInfo) -> !
{
    #[cfg(test)]
    crate::test::panic_handler(info);

    #[cfg(not(test))]
    {
        video::_panic_print(format_args_nl!("Fatal Error: {}", info.message()));
        video::_panic_print(format_args_nl!("Location: {:?}", info.location()));
        loop {}
    }
}
