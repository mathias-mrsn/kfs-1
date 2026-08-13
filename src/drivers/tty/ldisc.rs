use super::termios::{
    ECHO, ECHOCTL, ECHOE, ICANON, IEXTEN, ISIG, ONLCR, OPOST, Termios, VEOF, VINTR, VKILL, VLNEXT,
    VREPRINT, VWERASE,
};
use crate::collections::Queue;

/// Maximum size of the line-editing buffer in canonical mode (Linux MAX_CANON).
pub(super) const EDIT_SIZE: usize = 256;

/// Result of "cooking" a received byte; returned rather than emitted directly
/// to avoid borrow conflicts on the caller side.
pub(super) struct ReceiveOutput
{
    /// Bytes to echo to the VT. Limited to `EchoBuf::CAP` bytes.
    pub echo:          EchoBuf,
    /// If Some(len), a line of `len` bytes was committed into the input ring.
    pub commit:        Option<usize>,
    /// VREPRINT: the caller must re-emit the edit buffer after the echo.
    pub redraw_editor: bool,
}

/// Small stack buffer for echoes. Enough for BS-space-BS, CRLF, `^X`.
pub(super) struct EchoBuf
{
    pub buf: [u8; Self::CAP],
    pub len: usize,
}

impl EchoBuf
{
    /// Fits the longest sequence we emit (`\x1b[<N>D\x1b[K`, 9 bytes).
    pub(super) const CAP: usize = 16;

    pub(super) const fn new() -> Self
    {
        Self {
            buf: [0; Self::CAP],
            len: 0,
        }
    }

    pub(super) fn push(
        &mut self,
        c: u8,
    )
    {
        if self.len < Self::CAP {
            self.buf[self.len] = c;
            self.len += 1;
        }
    }

    pub(super) fn extend(
        &mut self,
        bytes: &[u8],
    )
    {
        for &b in bytes {
            self.push(b);
        }
    }

    pub(super) fn as_slice(&self) -> &[u8] { &self.buf[..self.len] }
}

/// Line-editing state for canonical mode (Linux: `read_buf`/`canon_head` in
/// `n_tty.c`).
pub(super) struct LineEditor
{
    edit:          [u8; EDIT_SIZE],
    len:           usize,
    /// Armed by VLNEXT: the next byte is taken literally, then reset.
    lnext_pending: bool,
}

impl LineEditor
{
    pub(super) const fn new() -> Self
    {
        Self {
            edit:          [0; EDIT_SIZE],
            len:           0,
            lnext_pending: false,
        }
    }

    pub(super) fn is_empty(&self) -> bool { self.len == 0 }

    pub(super) fn clear(&mut self)
    {
        self.len = 0;
        self.lnext_pending = false;
    }

    pub(super) fn lnext_pending(&self) -> bool { self.lnext_pending }

    pub(super) fn set_lnext_pending(
        &mut self,
        v: bool,
    )
    {
        self.lnext_pending = v;
    }

    /// Pushes a character into the edit buffer. Returns false if full.
    pub(super) fn push(
        &mut self,
        c: u8,
    ) -> bool
    {
        if self.len >= EDIT_SIZE - 1 {
            return false;
        }
        self.edit[self.len] = c;
        self.len += 1;
        true
    }

    /// Removes and returns the last character, so the caller can compute its
    /// visual erase width. None if the editor is empty.
    pub(super) fn backspace(&mut self) -> Option<u8>
    {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        Some(self.edit[self.len])
    }

    pub(super) fn as_slice(&self) -> &[u8] { &self.edit[..self.len] }
}

/// Cooks a keyboard byte into echo bytes plus an optional line commit
/// (Linux: `n_tty_receive_buf`). VLNEXT is checked before VINTR.
pub(super) fn receive_char<Q: Queue<u8>>(
    termios: &Termios,
    editor: &mut LineEditor,
    input: &mut Q,
    c: u8,
) -> ReceiveOutput
{
    let mut echo = EchoBuf::new();
    let mut commit = None;

    if editor.lnext_pending() {
        editor.set_lnext_pending(false);
        if editor.push(c) && termios.lflag(ECHO) {
            if termios.lflag(ECHOCTL) && (c < 0x20 || c == 0x7f) {
                echo.push(b'^');
                echo.push(if c == 0x7f { b'?' } else { c | 0x40 });
            } else if c < 0x7f {
                echo.push(c);
            }
        }
        return ReceiveOutput {
            echo,
            commit,
            redraw_editor: false,
        };
    }

    if termios.lflag(ISIG) && c != 0 && c == termios.c_cc[VINTR] {
        echo.extend(b"\r\n");
        editor.clear();
        if input.push(b'\n') {
            commit = Some(1);
        }
        return ReceiveOutput { echo, commit, redraw_editor: false };
    }

    if !termios.lflag(ICANON) {
        if input.push(c) {
            commit = Some(1);
        }
        if termios.lflag(ECHO) {
            echo.push(c);
        }
        return ReceiveOutput { echo, commit, redraw_editor: false };
    }

    if c != 0 && c == termios.c_cc[VEOF] {
        let mut committed = 0;
        for &b in editor.as_slice() {
            if input.push(b) {
                committed += 1;
            } else {
                break;
            }
        }
        if committed > 0 {
            commit = Some(committed);
        }
        editor.clear();
        return ReceiveOutput { echo, commit, redraw_editor: false };
    }

    if c != 0 && c == termios.c_cc[VKILL] {
        if termios.lflag(ECHO) && termios.lflag(ECHOE) && !editor.is_empty() {
            let mut width = 0u32;
            for &b in editor.as_slice() {
                width += echo_width(b, termios) as u32;
            }
            push_csi_cub(&mut echo, width);
            echo.extend(b"\x1b[K");
        }
        editor.clear();
        return ReceiveOutput { echo, commit, redraw_editor: false };
    }

    if c != 0 && c == termios.c_cc[VWERASE] && termios.lflag(IEXTEN) {
        let mut total_width = 0u32;

        while editor
            .as_slice()
            .last()
            .is_some_and(|&b| b == b' ' || b == b'\t')
        {
            if let Some(removed) = editor.backspace() {
                total_width += echo_width(removed, termios) as u32;
            }
        }
        while editor
            .as_slice()
            .last()
            .is_some_and(|&b| b != b' ' && b != b'\t')
        {
            if let Some(removed) = editor.backspace() {
                total_width += echo_width(removed, termios) as u32;
            }
        }

        if total_width > 0 && termios.lflag(ECHO) && termios.lflag(ECHOE) {
            push_csi_cub(&mut echo, total_width);
            echo.extend(b"\x1b[K");
        }
        return ReceiveOutput {
            echo,
            commit,
            redraw_editor: false,
        };
    }

    if c != 0 && c == termios.c_cc[VLNEXT] && termios.lflag(IEXTEN) {
        editor.set_lnext_pending(true);
        if termios.lflag(ECHO) && termios.lflag(ECHOCTL) {
            echo.push(b'^');
            echo.push(0x08);
        }
        return ReceiveOutput {
            echo,
            commit,
            redraw_editor: false,
        };
    }

    if c != 0 && c == termios.c_cc[VREPRINT] && termios.lflag(IEXTEN) {
        if termios.lflag(ECHO) {
            if termios.lflag(ECHOCTL) {
                echo.push(b'^');
                echo.push(b'R');
            }
            echo.extend(b"\r\n");
        }
        return ReceiveOutput {
            echo,
            commit,
            redraw_editor: true,
        };
    }

    match c {
        b'\r' | b'\n' => {
            let mut committed = 0;
            for &b in editor.as_slice() {
                if input.push(b) {
                    committed += 1;
                } else {
                    break;
                }
            }
            if input.push(b'\n') {
                committed += 1;
            }
            commit = Some(committed);
            editor.clear();
            if termios.lflag(ECHO) {
                echo.extend(b"\r\n");
            }
        }

        0x08 | 0x7f => {
            if let Some(removed) = editor.backspace()
                && termios.lflag(ECHO)
                && termios.lflag(ECHOE)
            {
                let was_ctl_displayed =
                    termios.lflag(ECHOCTL) && (removed < 0x20 || removed == 0x7f);
                if was_ctl_displayed {
                    echo.extend(b"\x08 \x08\x08 \x08");
                } else {
                    echo.extend(b"\x08 \x08");
                }
            }
        }

        0x0C => {
            echo.extend(b"\x1b[2J\x1b[H");
            editor.clear();
            if input.push(b'\n') {
                commit = Some(1);
            }
        }

        c if c < 0x20 => {
            if editor.push(c) && termios.lflag(ECHO) && termios.lflag(ECHOCTL) {
                echo.push(b'^');
                echo.push(c | 0x40);
            }
        }

        c if c < 0x7f => {
            if editor.push(c) && termios.lflag(ECHO) {
                echo.push(c);
            }
        }

        _ => {}
    }

    ReceiveOutput { echo, commit, redraw_editor: false }
}

/// Applies `c_oflag` (OPOST/ONLCR) to an outgoing byte, pushing the result
/// into `out`.
pub(super) fn process_output(
    termios: &Termios,
    c: u8,
    out: &mut EchoBuf,
)
{
    if termios.oflag(OPOST) && c == b'\n' && termios.oflag(ONLCR) {
        out.extend(b"\r\n");
    } else {
        out.push(c);
    }
}

// Internal helpers for the VKILL / VWERASE actions.

/// Screen columns taken by a byte once echoed: 2 for a control char displayed
/// as `"^X"`, 1 otherwise.
fn echo_width(
    b: u8,
    termios: &Termios,
) -> u8
{
    if termios.lflag(ECHOCTL) && (b < 0x20 || b == 0x7f) {
        2
    } else {
        1
    }
}

/// Emits a CSI CUB sequence (`\x1b[<n>D`) moving the cursor back `n` columns.
/// `n == 0` is a no-op, since CSI would default to 1.
fn push_csi_cub(
    echo: &mut EchoBuf,
    n: u32,
)
{
    if n == 0 {
        return;
    }
    echo.push(0x1b);
    echo.push(b'[');
    let mut tmp = [0u8; 5];
    let mut len = 0usize;
    let mut x = n;
    while x > 0 {
        tmp[len] = b'0' + (x % 10) as u8;
        x /= 10;
        len += 1;
    }
    while len > 0 {
        len -= 1;
        echo.push(tmp[len]);
    }
    echo.push(b'D');
}
