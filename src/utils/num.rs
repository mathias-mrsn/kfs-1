/// Writes `n` as decimal ASCII at the start of `buf` and returns the byte
/// count. Truncates if `buf` is too small (10 bytes cover any 32-bit `usize`).
pub(crate) fn write_usize(
    buf: &mut [u8],
    mut n: usize,
) -> usize
{
    if buf.is_empty() {
        return 0;
    }
    if n == 0 {
        buf[0] = b'0';
        return 1;
    }
    let start_room = buf.len();
    let mut tmp = [0u8; 20];
    let mut tlen = 0;
    while n > 0 && tlen < tmp.len() {
        tmp[tlen] = b'0' + (n % 10) as u8;
        tlen += 1;
        n /= 10;
    }
    let written = tlen.min(start_room);
    for i in 0..written {
        buf[i] = tmp[tlen - 1 - i];
    }
    written
}
