pub const BOOTLOADER_MAGIC: u32 = 0x2BADB002;

const HEADER_MAGIC: u32 = 0x1BADB002;

#[used]
#[unsafe(link_section = ".multiboot")]
static HEADER: [u32; 3] = [HEADER_MAGIC, 0, HEADER_MAGIC.wrapping_neg()];
