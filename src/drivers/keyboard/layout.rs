//! Keyboard layouts: 3 [scancode → ASCII] tables (`normal`, `shift`, `altgr`).
//!
//! A 0 slot means "no useful ASCII mapping"; `altgr` zeros fall back to `shift`
//! or `normal` (handled in `process_scancode`). Accented characters are mapped
//! down to unaccented ASCII for the VGA/CP437 pipeline.

pub(crate) struct Layout
{
    /// Short name (used by the `layout <name>` shell command).
    pub name:   &'static str,
    /// Key-alone table.
    pub normal: [u8; 128],
    /// Key + Shift table.
    pub shift:  [u8; 128],
    /// Key + AltGr table. Use 0 when there is no AltGr mapping.
    pub altgr:  [u8; 128],
}

// US QWERTY

#[rustfmt::skip]
const US_NORMAL: [u8; 128] = [
    0,    0x1B, b'1', b'2', b'3', b'4', b'5', b'6',  // 00-07
    b'7', b'8', b'9', b'0', b'-', b'=', 0x08, b'\t', // 08-0F
    b'q', b'w', b'e', b'r', b't', b'y', b'u', b'i',  // 10-17
    b'o', b'p', b'[', b']', b'\n', 0,   b'a', b's',  // 18-1F
    b'd', b'f', b'g', b'h', b'j', b'k', b'l', b';',  // 20-27
    b'\'',b'`', 0,   b'\\',b'z', b'x', b'c', b'v',   // 28-2F
    b'b', b'n', b'm', b',', b'.', b'/', 0,   b'*',   // 30-37
    0,    b' ', 0,   0,    0,    0,    0,    0,     // 38-3F
    0,    0,    0,    0,    0,    0,    0,    0,    // 40-47
    0,    0,    0,    0,    0,    0,    0,    0,    // 48-4F
    0,    0,    0,    0,    0,    0,    0,    0,    // 50-57
    0,    0,    0,    0,    0,    0,    0,    0,    // 58-5F
    0,    0,    0,    0,    0,    0,    0,    0,    // 60-67
    0,    0,    0,    0,    0,    0,    0,    0,    // 68-6F
    0,    0,    0,    0,    0,    0,    0,    0,    // 70-77
    0,    0,    0,    0,    0,    0,    0,    0,    // 78-7F
];

#[rustfmt::skip]
const US_SHIFT: [u8; 128] = [
    0,    0x1B, b'!', b'@', b'#', b'$', b'%', b'^',  // 00-07
    b'&', b'*', b'(', b')', b'_', b'+', 0x08, b'\t', // 08-0F
    b'Q', b'W', b'E', b'R', b'T', b'Y', b'U', b'I',  // 10-17
    b'O', b'P', b'{', b'}', b'\n', 0,   b'A', b'S',  // 18-1F
    b'D', b'F', b'G', b'H', b'J', b'K', b'L', b':',  // 20-27
    b'"', b'~', 0,   b'|', b'Z', b'X', b'C', b'V',   // 28-2F
    b'B', b'N', b'M', b'<', b'>', b'?', 0,   b'*',   // 30-37
    0,    b' ', 0,   0,    0,    0,    0,    0,     // 38-3F
    0,    0,    0,    0,    0,    0,    0,    0,    // 40-47
    0,    0,    0,    0,    0,    0,    0,    0,    // 48-4F
    0,    0,    0,    0,    0,    0,    0,    0,    // 50-57
    0,    0,    0,    0,    0,    0,    0,    0,    // 58-5F
    0,    0,    0,    0,    0,    0,    0,    0,    // 60-67
    0,    0,    0,    0,    0,    0,    0,    0,    // 68-6F
    0,    0,    0,    0,    0,    0,    0,    0,    // 70-77
    0,    0,    0,    0,    0,    0,    0,    0,    // 78-7F
];

pub(crate) const US: Layout = Layout {
    name:   "us",
    normal: US_NORMAL,
    shift:  US_SHIFT,
    altgr:  [0; 128],
};

// FR AZERTY (simplified "fr-latin1" variant, accents → unaccented ASCII)

#[rustfmt::skip]
const FR_NORMAL: [u8; 128] = [
    0,    0x1B, b'&', b'e', b'"', b'\'',b'(', b'-',  // 00-07 (& é " ' ( -)
    b'e', b'_', b'c', b'a', b')', b'=', 0x08, b'\t', // 08-0F (è _ ç à ) =)
    b'a', b'z', b'e', b'r', b't', b'y', b'u', b'i',  // 10-17 (a z e r t y u i)
    b'o', b'p', b'^', b'$', b'\n', 0,   b'q', b's',  // 18-1F (o p ^ $)
    b'd', b'f', b'g', b'h', b'j', b'k', b'l', b'm',  // 20-27 (q s d f g h j k l m)
    b'u', b'`', 0,   b'*', b'w', b'x', b'c', b'v',   // 28-2F (ù `_super w x c v)
    b'b', b'n', b',', b';', b':', b'!', 0,   b'*',   // 30-37 (b n , ; : !)
    0,    b' ', 0,   0,    0,    0,    0,    0,     // 38-3F
    0,    0,    0,    0,    0,    0,    0,    0,    // 40-47
    0,    0,    0,    0,    0,    0,    0,    0,    // 48-4F
    0,    0,    0,    0,    0,    0,    b'<', 0,    // 50-57 (0x56 = < ISO key)
    0,    0,    0,    0,    0,    0,    0,    0,    // 58-5F
    0,    0,    0,    0,    0,    0,    0,    0,    // 60-67
    0,    0,    0,    0,    0,    0,    0,    0,    // 68-6F
    0,    0,    0,    0,    0,    0,    0,    0,    // 70-77
    0,    0,    0,    0,    0,    0,    0,    0,    // 78-7F
];

#[rustfmt::skip]
const FR_SHIFT: [u8; 128] = [
    0,    0x1B, b'1', b'2', b'3', b'4', b'5', b'6',  // 00-07
    b'7', b'8', b'9', b'0', 0,    b'+', 0x08, b'\t', // 08-0F (° → 0)
    b'A', b'Z', b'E', b'R', b'T', b'Y', b'U', b'I',  // 10-17
    b'O', b'P', 0,    0,    b'\n', 0,   b'Q', b'S',  // 18-1F (¨ £ → 0)
    b'D', b'F', b'G', b'H', b'J', b'K', b'L', b'M',  // 20-27
    b'%', 0,    0,    b'*', b'W', b'X', b'C', b'V',  // 28-2F
    b'B', b'N', b'?', b'.', b'/', 0,    0,   b'*',   // 30-37 (§ → 0)
    0,    b' ', 0,   0,    0,    0,    0,    0,     // 38-3F
    0,    0,    0,    0,    0,    0,    0,    0,    // 40-47
    0,    0,    0,    0,    0,    0,    0,    0,    // 48-4F
    0,    0,    0,    0,    0,    0,    b'>', 0,    // 50-57
    0,    0,    0,    0,    0,    0,    0,    0,    // 58-5F
    0,    0,    0,    0,    0,    0,    0,    0,    // 60-67
    0,    0,    0,    0,    0,    0,    0,    0,    // 68-6F
    0,    0,    0,    0,    0,    0,    0,    0,    // 70-77
    0,    0,    0,    0,    0,    0,    0,    0,    // 78-7F
];

#[rustfmt::skip]
const FR_ALTGR: [u8; 128] = [
    0,    0,    0,    b'~', b'#', b'{', b'[', b'|',  // 00-07 (azerty altgr 2-7)
    b'`', b'\\',b'^', b'@', b']', b'}', 0,    0,    // 08-0F (8-=)
    0,    0,    0,    0,    0,    0,    0,    0,    // 10-17
    0,    0,    0,    b'$', 0,    0,    0,    0,    // 18-1F
    0,    0,    0,    0,    0,    0,    0,    0,    // 20-27
    0,    0,    0,    0,    0,    0,    0,    0,    // 28-2F
    0,    0,    0,    0,    0,    0,    0,    0,    // 30-37
    0,    b' ', 0,   0,    0,    0,    0,    0,     // 38-3F
    0,    0,    0,    0,    0,    0,    0,    0,    // 40-47
    0,    0,    0,    0,    0,    0,    0,    0,    // 48-4F
    0,    0,    0,    0,    0,    0,    b'|', 0,    // 50-57 (ISO < altgr → |)
    0,    0,    0,    0,    0,    0,    0,    0,    // 58-5F
    0,    0,    0,    0,    0,    0,    0,    0,    // 60-67
    0,    0,    0,    0,    0,    0,    0,    0,    // 68-6F
    0,    0,    0,    0,    0,    0,    0,    0,    // 70-77
    0,    0,    0,    0,    0,    0,    0,    0,    // 78-7F
];

pub(crate) const FR: Layout = Layout {
    name:   "fr",
    normal: FR_NORMAL,
    shift:  FR_SHIFT,
    altgr:  FR_ALTGR,
};

pub(crate) const LAYOUTS: &[&Layout] = &[&US, &FR];
