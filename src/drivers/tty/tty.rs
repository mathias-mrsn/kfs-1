use super::ldisc::{self, EchoBuf, LineEditor};
use super::termios::{Termios, Winsize};
use crate::collections::{ArrayQueue, Queue};

const INPUT_SIZE: usize = 512;

type InputQueue = ArrayQueue<u8, INPUT_SIZE>;

pub(crate) struct Tty
{
    pub termios: Termios,
    pub winsize: Winsize,
    editor:      LineEditor,
    input:       InputQueue,
}

impl Tty
{
    pub(crate) const fn new() -> Self
    {
        Self {
            termios: Termios::cooked(),
            winsize: Winsize::new(0, 0),
            editor:  LineEditor::new(),
            input:   InputQueue::new(),
        }
    }

    pub(crate) fn winsize(&self) -> Winsize { self.winsize }

    pub(crate) fn set_winsize(
        &mut self,
        ws: Winsize,
    )
    {
        self.winsize = ws;
    }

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

    pub(crate) fn edit_buffer(&self) -> &[u8] { self.editor.as_slice() }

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

    pub(crate) fn inject_raw(
        &mut self,
        b: u8,
    ) -> bool
    {
        self.input.push(b)
    }

    pub(crate) fn has_input(&self) -> bool { !self.input.is_empty() }

    pub(crate) fn input_len(&self) -> usize { self.input.len() }
}

impl Default for Tty
{
    fn default() -> Self { Self::new() }
}

pub(crate) struct EchoOutput
{
    bytes:                        EchoBuf,
    pub(crate) needs_edit_redraw: bool,
}

impl EchoOutput
{
    pub(crate) fn as_slice(&self) -> &[u8] { self.bytes.as_slice() }

    pub(crate) fn is_empty(&self) -> bool { self.bytes.len == 0 }
}
