pub struct Layout
{
    pub name:   &'static str,
    pub normal: [u8; 88],
    pub shift:  [u8; 88],
    pub altgr:  [u8; 88],
}

#[rustfmt::skip]
const US_NORMAL: [u8; 88] = [
    0,    0x1B, b'1', b'2', b'3', b'4', b'5', b'6',
    b'7', b'8', b'9', b'0', b'-', b'=', 0x08, b'\t',
    b'q', b'w', b'e', b'r', b't', b'y', b'u', b'i',
    b'o', b'p', b'[', b']', b'\n', 0,   b'a', b's',
    b'd', b'f', b'g', b'h', b'j', b'k', b'l', b';',
    b'\'',b'`', 0,   b'\\',b'z', b'x', b'c', b'v',
    b'b', b'n', b'm', b',', b'.', b'/', 0,   b'*',
    0,    b' ', 0,   0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
];

#[rustfmt::skip]
const US_SHIFT: [u8; 88] = [
    0,    0x1B, b'!', b'@', b'#', b'$', b'%', b'^',
    b'&', b'*', b'(', b')', b'_', b'+', 0x08, b'\t',
    b'Q', b'W', b'E', b'R', b'T', b'Y', b'U', b'I',
    b'O', b'P', b'{', b'}', b'\n', 0,   b'A', b'S',
    b'D', b'F', b'G', b'H', b'J', b'K', b'L', b':',
    b'"', b'~', 0,   b'|', b'Z', b'X', b'C', b'V',
    b'B', b'N', b'M', b'<', b'>', b'?', 0,   b'*',
    0,    b' ', 0,   0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
];

const US: Layout = Layout {
    name:   "us",
    normal: US_NORMAL,
    shift:  US_SHIFT,
    altgr:  [0; 88],
};

#[rustfmt::skip]
const FR_NORMAL: [u8; 88] = [
    0,    0x1B, b'&', b'e', b'"', b'\'',b'(', b'-',
    b'e', b'_', b'c', b'a', b')', b'=', 0x08, b'\t',
    b'a', b'z', b'e', b'r', b't', b'y', b'u', b'i',
    b'o', b'p', b'^', b'$', b'\n', 0,   b'q', b's',
    b'd', b'f', b'g', b'h', b'j', b'k', b'l', b'm',
    b'u', b'`', 0,   b'*', b'w', b'x', b'c', b'v',
    b'b', b'n', b',', b';', b':', b'!', 0,   b'*',
    0,    b' ', 0,   0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    b'<', 0,
];

#[rustfmt::skip]
const FR_SHIFT: [u8; 88] = [
    0,    0x1B, b'1', b'2', b'3', b'4', b'5', b'6',
    b'7', b'8', b'9', b'0', 0,    b'+', 0x08, b'\t',
    b'A', b'Z', b'E', b'R', b'T', b'Y', b'U', b'I',
    b'O', b'P', 0,    0,    b'\n', 0,   b'Q', b'S',
    b'D', b'F', b'G', b'H', b'J', b'K', b'L', b'M',
    b'%', 0,    0,    b'*', b'W', b'X', b'C', b'V',
    b'B', b'N', b'?', b'.', b'/', 0,    0,   b'*',
    0,    b' ', 0,   0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    b'>', 0,
];

#[rustfmt::skip]
const FR_ALTGR: [u8; 88] = [
    0,    0,    0,    b'~', b'#', b'{', b'[', b'|',
    b'`', b'\\',b'^', b'@', b']', b'}', 0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
    0,    0,    0,    b'$', 0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
    0,    b' ', 0,   0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    0,    0,
    0,    0,    0,    0,    0,    0,    b'|', 0,
];

const FR: Layout = Layout {
    name:   "fr",
    normal: FR_NORMAL,
    shift:  FR_SHIFT,
    altgr:  FR_ALTGR,
};

pub static LAYOUTS: [Layout; 2] = [US, FR];
