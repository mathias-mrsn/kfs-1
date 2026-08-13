//! Near-literal port of the Linux `termios` struct and its constants. The shape
//! stays faithful even though most flags are unused by our line discipline.
//!
//! Linux refs: `include/uapi/asm-generic/termbits.h`, `termbits-common.h`,
//! `termios.h` (INIT_C_CC), `drivers/tty/tty_io.c` (`tty_std_termios`).

#![allow(dead_code)]

// Type aliases — POSIX equivalents

/// Type of the flag fields (Linux `tcflag_t`).
pub(crate) type Tcflag = u32;

/// Type of the `c_cc[]` table slots (Linux `cc_t`).
pub(crate) type Cc = u8;

/// Type of the baud rates (Linux `speed_t`).
pub(crate) type Speed = u32;

/// Size of the control-character table. Linux generic: 19.
pub(crate) const NCCS: usize = 19;

// c_iflag — input mode flags, applied to received bytes

pub(crate) const IGNBRK: Tcflag = 0o000001;
pub(crate) const BRKINT: Tcflag = 0o000002; // BREAK -> SIGINT
pub(crate) const IGNPAR: Tcflag = 0o000004;
pub(crate) const PARMRK: Tcflag = 0o000010; // mark parity errors (377 0 X)
pub(crate) const INPCK: Tcflag = 0o000020; // enable input parity checking
pub(crate) const ISTRIP: Tcflag = 0o000040; // strip 8th bit
pub(crate) const INLCR: Tcflag = 0o000100; // map NL -> CR on input
pub(crate) const IGNCR: Tcflag = 0o000200;
pub(crate) const ICRNL: Tcflag = 0o000400; // map CR -> NL on input
pub(crate) const IUCLC: Tcflag = 0o001000; // map uppercase -> lowercase
pub(crate) const IXON: Tcflag = 0o002000; // enable XON/XOFF flow control (output)
pub(crate) const IXANY: Tcflag = 0o004000; // any char restarts output
pub(crate) const IXOFF: Tcflag = 0o010000; // enable XON/XOFF flow control (input)
pub(crate) const IMAXBEL: Tcflag = 0o020000; // bell when queue is full
pub(crate) const IUTF8: Tcflag = 0o040000; // input is UTF-8 (counts bytes for erase)

// c_oflag — output mode flags, applied to bytes emitted to the terminal

pub(crate) const OPOST: Tcflag = 0o000001; // master switch: enable output processing
pub(crate) const OLCUC: Tcflag = 0o000002; // map lowercase -> uppercase
pub(crate) const ONLCR: Tcflag = 0o000004; // map NL -> CR-NL on output
pub(crate) const OCRNL: Tcflag = 0o000010; // map CR -> NL on output
pub(crate) const ONOCR: Tcflag = 0o000020; // no CR at column 0
pub(crate) const ONLRET: Tcflag = 0o000040; // NL also performs CR
pub(crate) const OFILL: Tcflag = 0o000100; // use fill chars for delays
pub(crate) const OFDEL: Tcflag = 0o000200; // fill char is DEL (otherwise NUL)

// Newline delay
pub(crate) const NLDLY: Tcflag = 0o000400;
pub(crate) const NL0: Tcflag = 0o000000;
pub(crate) const NL1: Tcflag = 0o000400;

// Carriage return delay
pub(crate) const CRDLY: Tcflag = 0o003000;
pub(crate) const CR0: Tcflag = 0o000000;
pub(crate) const CR1: Tcflag = 0o001000;
pub(crate) const CR2: Tcflag = 0o002000;
pub(crate) const CR3: Tcflag = 0o003000;

// Horizontal tab delay
pub(crate) const TABDLY: Tcflag = 0o014000;
pub(crate) const TAB0: Tcflag = 0o000000;
pub(crate) const TAB1: Tcflag = 0o004000;
pub(crate) const TAB2: Tcflag = 0o010000;
pub(crate) const TAB3: Tcflag = 0o014000;
pub(crate) const XTABS: Tcflag = 0o014000; // expand tabs to spaces

// Backspace delay
pub(crate) const BSDLY: Tcflag = 0o020000;
pub(crate) const BS0: Tcflag = 0o000000;
pub(crate) const BS1: Tcflag = 0o020000;

// Vertical tab delay
pub(crate) const VTDLY: Tcflag = 0o040000;
pub(crate) const VT0: Tcflag = 0o000000;
pub(crate) const VT1: Tcflag = 0o040000;

// Form feed delay
pub(crate) const FFDLY: Tcflag = 0o100000;
pub(crate) const FF0: Tcflag = 0o000000;
pub(crate) const FF1: Tcflag = 0o100000;

// c_cflag — control mode flags (serial line hardware), kept for POSIX fidelity

// Baud rate selector mask
pub(crate) const CBAUD: Tcflag = 0o010017;

// Character size mask
pub(crate) const CSIZE: Tcflag = 0o000060;
pub(crate) const CS5: Tcflag = 0o000000;
pub(crate) const CS6: Tcflag = 0o000020;
pub(crate) const CS7: Tcflag = 0o000040;
pub(crate) const CS8: Tcflag = 0o000060;

pub(crate) const CSTOPB: Tcflag = 0o000100; // 2 stop bits (otherwise 1)
pub(crate) const CREAD: Tcflag = 0o000200; // enable receiver
pub(crate) const PARENB: Tcflag = 0o000400;
pub(crate) const PARODD: Tcflag = 0o001000; // odd parity (otherwise even)
pub(crate) const HUPCL: Tcflag = 0o002000; // hangup on last close
pub(crate) const CLOCAL: Tcflag = 0o004000; // ignore modem control lines
pub(crate) const CBAUDEX: Tcflag = 0o010000; // extended baud rates
pub(crate) const CMSPAR: Tcflag = 0o010000000000; // mark/space parity
pub(crate) const CRTSCTS: Tcflag = 0o020000000000; // RTS/CTS flow control

// c_lflag — local mode flags (ICANON, ECHO and friends)

pub(crate) const ISIG: Tcflag = 0o000001; // enable signal chars (Ctrl+C, Ctrl+Z, ...)
pub(crate) const ICANON: Tcflag = 0o000002; // canonical mode (line buffered + editing)
pub(crate) const XCASE: Tcflag = 0o000004; // case mapping if ICANON + IUCLC
pub(crate) const ECHO: Tcflag = 0o000010;
pub(crate) const ECHOE: Tcflag = 0o000020; // visual erase character (BS-space-BS)
pub(crate) const ECHOK: Tcflag = 0o000040; // KILL char erases line (echo NL)
pub(crate) const ECHONL: Tcflag = 0o000100; // echo NL even if !ECHO
pub(crate) const NOFLSH: Tcflag = 0o000200; // no input flush after SIGINT/SIGQUIT
pub(crate) const TOSTOP: Tcflag = 0o000400; // SIGTTOU on background write
pub(crate) const ECHOCTL: Tcflag = 0o001000; // echo control chars as "^X"
pub(crate) const ECHOPRT: Tcflag = 0o002000; // hardcopy-printer-style erase
pub(crate) const ECHOKE: Tcflag = 0o004000; // KILL erases visually (vs ECHOK)
pub(crate) const FLUSHO: Tcflag = 0o010000; // output flushed (DISCARD char)
pub(crate) const PENDIN: Tcflag = 0o040000; // reprint pending input on next read
pub(crate) const IEXTEN: Tcflag = 0o100000; // enable extensions (VREPRINT, VLNEXT, ...)
pub(crate) const EXTPROC: Tcflag = 0o200000; // external processing (pseudo-tty hint)

// c_cc[] — indices of the byte triggering each control-character action

pub(crate) const VINTR: usize = 0; // SIGINT       (default ^C)
pub(crate) const VQUIT: usize = 1; // SIGQUIT      (default ^\)
pub(crate) const VERASE: usize = 2; // erase 1 char (default ^?)
pub(crate) const VKILL: usize = 3; // erase line   (default ^U)
pub(crate) const VEOF: usize = 4; // end of file  (default ^D)
pub(crate) const VTIME: usize = 5; // timeout 1/10s (non-canonical)
pub(crate) const VMIN: usize = 6; // min bytes    (non-canonical)
pub(crate) const VSWTC: usize = 7; // switch       (rarely used)
pub(crate) const VSTART: usize = 8; // resume out   (default ^Q)
pub(crate) const VSTOP: usize = 9; // pause out    (default ^S)
pub(crate) const VSUSP: usize = 10; // SIGTSTP      (default ^Z)
pub(crate) const VEOL: usize = 11; // additional EOL (default NUL)
pub(crate) const VREPRINT: usize = 12; // reprint line (default ^R)
pub(crate) const VDISCARD: usize = 13; // toggle output flush (default ^O)
pub(crate) const VWERASE: usize = 14; // erase word   (default ^W)
pub(crate) const VLNEXT: usize = 15; // literal next (default ^V)
pub(crate) const VEOL2: usize = 16; // additional EOL (default NUL)

// Baud rates (values for c_cflag & CBAUD or c_ispeed/c_ospeed)

pub(crate) const B0: Speed = 0o000000; // hang up
pub(crate) const B50: Speed = 0o000001;
pub(crate) const B75: Speed = 0o000002;
pub(crate) const B110: Speed = 0o000003;
pub(crate) const B134: Speed = 0o000004;
pub(crate) const B150: Speed = 0o000005;
pub(crate) const B200: Speed = 0o000006;
pub(crate) const B300: Speed = 0o000007;
pub(crate) const B600: Speed = 0o000010;
pub(crate) const B1200: Speed = 0o000011;
pub(crate) const B1800: Speed = 0o000012;
pub(crate) const B2400: Speed = 0o000013;
pub(crate) const B4800: Speed = 0o000014;
pub(crate) const B9600: Speed = 0o000015;
pub(crate) const B19200: Speed = 0o000016;
pub(crate) const B38400: Speed = 0o000017;
pub(crate) const EXTA: Speed = B19200;
pub(crate) const EXTB: Speed = B38400;
pub(crate) const B57600: Speed = 0o010001;
pub(crate) const B115200: Speed = 0o010002;
pub(crate) const B230400: Speed = 0o010003;
pub(crate) const B460800: Speed = 0o010004;
pub(crate) const B500000: Speed = 0o010005;
pub(crate) const B576000: Speed = 0o010006;
pub(crate) const B921600: Speed = 0o010007;
pub(crate) const B1000000: Speed = 0o010010;
pub(crate) const B1152000: Speed = 0o010011;
pub(crate) const B1500000: Speed = 0o010012;
pub(crate) const B2000000: Speed = 0o010013;
pub(crate) const B2500000: Speed = 0o010014;
pub(crate) const B3000000: Speed = 0o010015;
pub(crate) const B3500000: Speed = 0o010016;
pub(crate) const B4000000: Speed = 0o010017;

// tcsetattr() optional actions — the `when` argument

pub(crate) const TCSANOW: i32 = 0; // change immediately
pub(crate) const TCSADRAIN: i32 = 1; // wait until output is drained
pub(crate) const TCSAFLUSH: i32 = 2; // drain + flush input

// tcflush() queue selectors

pub(crate) const TCIFLUSH: i32 = 0; // flush input
pub(crate) const TCOFLUSH: i32 = 1; // flush output
pub(crate) const TCIOFLUSH: i32 = 2; // flush both

// tcflow() actions

pub(crate) const TCOOFF: i32 = 0; // suspend output
pub(crate) const TCOON: i32 = 1; // resume output
pub(crate) const TCIOFF: i32 = 2; // send STOP char (input pause)
pub(crate) const TCION: i32 = 3; // send START char (input resume)

/// TTY configuration structure. Field order and types match the Linux
/// `struct termios2` (= `struct ktermios`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Termios
{
    /// Input flags (see the `IGNBRK`, `ICRNL`, `IXON`, ... constants).
    pub c_iflag:  Tcflag,
    /// Output flags (see `OPOST`, `ONLCR`, `OCRNL`, ...).
    pub c_oflag:  Tcflag,
    /// Control flags (see `CS8`, `CREAD`, `PARENB`, ...).
    pub c_cflag:  Tcflag,
    /// Local flags (see `ISIG`, `ICANON`, `ECHO`, ...).
    pub c_lflag:  Tcflag,
    /// Line discipline index; always 0, we have a single implicit ldisc.
    pub c_line:   Cc,
    /// Control-character table (see `VINTR`, `VEOF`, ...).
    pub c_cc:     [Cc; NCCS],
    /// Input baud rate (`B9600`, ..., `B4000000`).
    pub c_ispeed: Speed,
    /// Output baud rate.
    pub c_ospeed: Speed,
}

impl Termios
{
    /// Cooked defaults, equivalent to the Linux `tty_std_termios`
    /// (`drivers/tty/tty_io.c`).
    pub(crate) const fn cooked() -> Self
    {
        Self {
            c_iflag:  ICRNL | IXON,
            c_oflag:  OPOST | ONLCR,
            c_cflag:  B38400 | CS8 | CREAD | HUPCL,
            c_lflag:  ISIG | ICANON | ECHO | ECHOE | ECHOK | ECHOCTL | ECHOKE | IEXTEN,
            c_line:   0,
            c_cc:     INIT_C_CC,
            c_ispeed: 38400,
            c_ospeed: 38400,
        }
    }

    /// Raw defaults, equivalent to `cfmakeraw(3)` applied to a zeroed termios.
    pub(crate) const fn raw() -> Self
    {
        Self {
            c_iflag:  0,
            c_oflag:  0,
            c_cflag:  CS8 | CREAD,
            c_lflag:  0,
            c_line:   0,
            c_cc:     [0; NCCS],
            c_ispeed: 38400,
            c_ospeed: 38400,
        }
    }

    /// True if the `flag` bit is set in `c_iflag`.
    #[inline]
    pub(crate) const fn iflag(
        &self,
        flag: Tcflag,
    ) -> bool
    {
        self.c_iflag & flag != 0
    }

    /// True if the `flag` bit is set in `c_oflag`.
    #[inline]
    pub(crate) const fn oflag(
        &self,
        flag: Tcflag,
    ) -> bool
    {
        self.c_oflag & flag != 0
    }

    /// True if the `flag` bit is set in `c_cflag`.
    #[inline]
    pub(crate) const fn cflag(
        &self,
        flag: Tcflag,
    ) -> bool
    {
        self.c_cflag & flag != 0
    }

    /// True if the `flag` bit is set in `c_lflag`.
    #[inline]
    pub(crate) const fn lflag(
        &self,
        flag: Tcflag,
    ) -> bool
    {
        self.c_lflag & flag != 0
    }
}

impl Default for Termios
{
    fn default() -> Self { Self::cooked() }
}

/// Logical dimensions of a terminal window (Linux `struct winsize`). Purely
/// declarative — no link to the hardware resolution.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Winsize
{
    pub ws_row:    u16,
    pub ws_col:    u16,
    pub ws_xpixel: u16,
    pub ws_ypixel: u16,
}

impl Winsize
{
    /// Builds from `(cols, rows)`, with both pixel fields set to 0.
    pub(crate) const fn new(
        cols: u16,
        rows: u16,
    ) -> Self
    {
        Self {
            ws_row:    rows,
            ws_col:    cols,
            ws_xpixel: 0,
            ws_ypixel: 0,
        }
    }
}

/// Defaults for `c_cc[]` — equivalent of the Linux `INIT_C_CC`.
pub(crate) const INIT_C_CC: [Cc; NCCS] = {
    let mut cc = [0u8; NCCS];
    cc[VINTR] = 0o003; // ^C
    cc[VQUIT] = 0o034; // ^\
    cc[VERASE] = 0o177; // ^? (DEL)
    cc[VKILL] = 0o025; // ^U
    cc[VEOF] = 0o004; // ^D
    cc[VTIME] = 0;
    cc[VMIN] = 1;
    cc[VSWTC] = 0;
    cc[VSTART] = 0o021; // ^Q
    cc[VSTOP] = 0o023; // ^S
    cc[VSUSP] = 0o032; // ^Z
    cc[VEOL] = 0;
    cc[VREPRINT] = 0o022; // ^R
    cc[VDISCARD] = 0o017; // ^O
    cc[VWERASE] = 0o027; // ^W
    cc[VLNEXT] = 0o026; // ^V
    cc[VEOL2] = 0;
    cc
};
