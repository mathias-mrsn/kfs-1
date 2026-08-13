use super::ldisc::{self, EchoBuf, LineEditor};
use super::termios::{Termios, Winsize};
use crate::collections::{ArrayQueue, Queue};

/// Per-TTY input queue size. Linux: N_TTY_BUF_SIZE = 4096.
const INPUT_SIZE: usize = 512;

/// Concrete type of the input queue; swappable for any other `Queue<u8>`.
type InputQueue = ArrayQueue<u8, INPUT_SIZE>;

/// TTY reduced to a single line discipline: termios, line editor and input
/// queue. Does not own the VT — write operations return bytes for the caller.
pub(crate) struct Tty
{
    pub termios: Termios,
    /// Logical window dimensions (Linux: `tty_struct.winsize`), kept up to
    /// date by `VtConsoles`.
    pub winsize: Winsize,
    editor:      LineEditor,
    input:       InputQueue,
}

impl Tty
{
    /// Builds a Tty with cooked termios and a zeroed winsize; the caller must
    /// then call `set_winsize` with the current geometry.
    pub(crate) const fn new() -> Self
    {
        Self {
            termios: Termios::cooked(),
            winsize: Winsize::new(0, 0),
            editor:  LineEditor::new(),
            input:   InputQueue::new(),
        }
    }

    /// Reads the current winsize (TIOCGWINSZ-like).
    pub(crate) fn winsize(&self) -> Winsize { self.winsize }

    /// Updates the winsize (TIOCSWINSZ-like). No SIGWINCH: we have no signals.
    pub(crate) fn set_winsize(
        &mut self,
        ws: Winsize,
    )
    {
        self.winsize = ws;
    }

    /// Feeds a keyboard byte to the line discipline and returns the bytes to
    /// echo on the associated VT (Linux: `n_tty_receive_buf`).
    #[must_use = "the echo bytes need to be written to the associated VT"]
    pub(crate) fn receive_byte(
        &mut self,
        c: u8,
    ) -> EchoOutput
    {
        let r = ldisc::receive_char(&self.termios, &mut self.editor, &mut self.input, c);
        EchoOutput {
            bytes:             r.echo,
            needs_edit_redraw: r.redraw_editor,
        }
    }

    /// Current contents of the edit buffer, to be redisplayed by the caller
    /// when `receive_byte` sets `needs_edit_redraw`.
    pub(crate) fn edit_buffer(&self) -> &[u8] { self.editor.as_slice() }

    /// Non-blocking read of the available input bytes into `buf`; returns how
    /// many were copied (Linux: `tty_read`).
    pub(crate) fn read(
        &mut self,
        buf: &mut [u8],
    ) -> usize
    {
        let mut n = 0;
        while n < buf.len() {
            match self.input.pop() {
                Some(c) => {
                    buf[n] = c;
                    n += 1;
                }
                None => break,
            }
        }
        n
    }

    /// Applies `c_oflag` to `src` into `out_buf`, returning the byte count.
    /// ONLCR turns a `\n` into 2 bytes, so `out_buf` must be twice `src`.
    pub(crate) fn process_output(
        &self,
        src: &[u8],
        out_buf: &mut [u8],
    ) -> usize
    {
        let mut n = 0;
        for &c in src {
            let mut buf = EchoBuf::new();
            ldisc::process_output(&self.termios, c, &mut buf);
            for &b in buf.as_slice() {
                if n >= out_buf.len() {
                    return n;
                }
                out_buf[n] = b;
                n += 1;
            }
        }
        n
    }

    /// Pushes a byte straight into the input queue, bypassing the line
    /// discipline (used for DSR/CPR replies). `false` if the queue is full.
    pub(crate) fn inject_raw(
        &mut self,
        b: u8,
    ) -> bool
    {
        self.input.push(b)
    }

    /// True if bytes are ready to be `read()`.
    pub(crate) fn has_input(&self) -> bool { !self.input.is_empty() }

    pub(crate) fn input_len(&self) -> usize { self.input.len() }
}

impl Default for Tty
{
    fn default() -> Self { Self::new() }
}

/// Echo bytes returned by `receive_byte`, plus the VREPRINT flag asking the
/// caller to re-emit `Tty::edit_buffer()` afterwards.
pub(crate) struct EchoOutput
{
    bytes:                       EchoBuf,
    pub(crate) needs_edit_redraw: bool,
}

impl EchoOutput
{
    pub(crate) fn as_slice(&self) -> &[u8] { self.bytes.as_slice() }

    pub(crate) fn is_empty(&self) -> bool { self.bytes.len == 0 }
}
