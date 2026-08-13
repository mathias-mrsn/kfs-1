use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum VGAColor
{
    Black      = 0x00,
    Blue       = 0x01,
    Green      = 0x02,
    Cyan       = 0x03,
    Red        = 0x04,
    Magenta    = 0x05,
    Brown      = 0x06,
    LightGray  = 0x07,
    DarkGray   = 0x08,
    LightBlue  = 0x09,
    LightGreen = 0x0a,
    LightCyan  = 0x0b,
    LightRed   = 0x0c,
    Pink       = 0x0d,
    Yellow     = 0x0e,
    White      = 0x0f,
}

impl VGAColor
{
    pub const fn bits(self) -> u8 { self as u8 }

    pub const fn try_from_nibble(value: u8) -> Option<Self>
    {
        match value {
            0x0 => Some(Self::Black),
            0x1 => Some(Self::Blue),
            0x2 => Some(Self::Green),
            0x3 => Some(Self::Cyan),
            0x4 => Some(Self::Red),
            0x5 => Some(Self::Magenta),
            0x6 => Some(Self::Brown),
            0x7 => Some(Self::LightGray),
            0x8 => Some(Self::DarkGray),
            0x9 => Some(Self::LightBlue),
            0xA => Some(Self::LightGreen),
            0xB => Some(Self::LightCyan),
            0xC => Some(Self::LightRed),
            0xD => Some(Self::Pink),
            0xE => Some(Self::Yellow),
            0xF => Some(Self::White),
            _ => None,
        }
    }
}

/// VGA text-mode cell, laid out as the hardware expects it: character byte at
/// address N, attribute byte `(bg << 4) | fg` at N+1.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct Cell
{
    /// Character code (CP437 in VGA text mode).
    pub ch:   u8,
    /// Attribute byte: `(bg << 4) | fg`.
    pub attr: u8,
}

const _: () = assert!(core::mem::size_of::<Cell>() == 2);

impl fmt::Debug for Cell
{
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result
    {
        f.debug_struct("Cell")
            .field("ch", &format_args!("{:?}", char::from(self.ch)))
            .field("fg", &self.fg())
            .field("bg", &self.bg())
            .field("attr", &format_args!("{:#04x}", self.attr))
            .finish()
    }
}

impl Cell
{
    pub const fn new(
        ch: u8,
        fg: VGAColor,
        bg: VGAColor,
    ) -> Self
    {
        Self {
            ch,
            attr: ((bg as u8) << 4) | (fg as u8),
        }
    }

    /// Returns the raw VRAM word (little-endian `(attr << 8) | ch`).
    pub fn to_word(self) -> u16 { (self.ch as u16) | ((self.attr as u16) << 8) }

    pub fn ch(self) -> u8 { self.ch }

    pub fn fg(self) -> VGAColor
    {
        VGAColor::try_from_nibble(self.attr & 0x0f).unwrap_or(VGAColor::Black)
    }

    pub fn bg(self) -> VGAColor
    {
        VGAColor::try_from_nibble((self.attr >> 4) & 0x0f).unwrap_or(VGAColor::Black)
    }

    /// Swaps fg and bg in the attribute without changing the character.
    pub fn invert(self) -> Self
    {
        let fg = self.attr & 0x0f;
        let bg = (self.attr >> 4) & 0x0f;
        Self {
            ch:   self.ch,
            attr: (fg << 4) | bg,
        }
    }
}

impl Default for Cell
{
    fn default() -> Self { Self::new(b' ', VGAColor::LightGray, VGAColor::Black) }
}

impl From<u16> for Cell
{
    fn from(word: u16) -> Self
    {
        Self {
            ch:   (word & 0xff) as u8,
            attr: ((word >> 8) & 0xff) as u8,
        }
    }
}
