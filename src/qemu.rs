use crate::io::outl;

const EXIT_PORT: u16 = 0xF4;

#[repr(u32)]
pub enum QemuExitCode
{
    Success = 0x10,
    #[cfg(test)]
    Failed  = 0x11,
}

pub fn exit(code: QemuExitCode) { outl(EXIT_PORT, code as u32); }
