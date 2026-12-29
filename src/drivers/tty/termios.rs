#![allow(dead_code)]

pub(crate) type Tcflag = u32;

pub(crate) type Cc = u8;

pub(crate) type Speed = u32;

pub(crate) const NCCS: usize = 19;

pub(crate) const IGNBRK: Tcflag = 0o000001;
pub(crate) const BRKINT: Tcflag = 0o000002;
pub(crate) const IGNPAR: Tcflag = 0o000004;
pub(crate) const PARMRK: Tcflag = 0o000010;
pub(crate) const INPCK: Tcflag = 0o000020;
pub(crate) const ISTRIP: Tcflag = 0o000040;
pub(crate) const INLCR: Tcflag = 0o000100;
pub(crate) const IGNCR: Tcflag = 0o000200;
pub(crate) const ICRNL: Tcflag = 0o000400;
pub(crate) const IUCLC: Tcflag = 0o001000;
pub(crate) const IXON: Tcflag = 0o002000;
pub(crate) const IXANY: Tcflag = 0o004000;
pub(crate) const IXOFF: Tcflag = 0o010000;
pub(crate) const IMAXBEL: Tcflag = 0o020000;
pub(crate) const IUTF8: Tcflag = 0o040000;

pub(crate) const OPOST: Tcflag = 0o000001;
pub(crate) const OLCUC: Tcflag = 0o000002;
pub(crate) const ONLCR: Tcflag = 0o000004;
pub(crate) const OCRNL: Tcflag = 0o000010;
pub(crate) const ONOCR: Tcflag = 0o000020;
pub(crate) const ONLRET: Tcflag = 0o000040;
pub(crate) const OFILL: Tcflag = 0o000100;
pub(crate) const OFDEL: Tcflag = 0o000200;

pub(crate) const NLDLY: Tcflag = 0o000400;
pub(crate) const NL0: Tcflag = 0o000000;
pub(crate) const NL1: Tcflag = 0o000400;

pub(crate) const CRDLY: Tcflag = 0o003000;
pub(crate) const CR0: Tcflag = 0o000000;
pub(crate) const CR1: Tcflag = 0o001000;
pub(crate) const CR2: Tcflag = 0o002000;
pub(crate) const CR3: Tcflag = 0o003000;

pub(crate) const TABDLY: Tcflag = 0o014000;
pub(crate) const TAB0: Tcflag = 0o000000;
pub(crate) const TAB1: Tcflag = 0o004000;
pub(crate) const TAB2: Tcflag = 0o010000;
pub(crate) const TAB3: Tcflag = 0o014000;
pub(crate) const XTABS: Tcflag = 0o014000;

pub(crate) const BSDLY: Tcflag = 0o020000;
pub(crate) const BS0: Tcflag = 0o000000;
pub(crate) const BS1: Tcflag = 0o020000;

pub(crate) const VTDLY: Tcflag = 0o040000;
pub(crate) const VT0: Tcflag = 0o000000;
pub(crate) const VT1: Tcflag = 0o040000;

pub(crate) const FFDLY: Tcflag = 0o100000;
pub(crate) const FF0: Tcflag = 0o000000;
pub(crate) const FF1: Tcflag = 0o100000;

pub(crate) const CBAUD: Tcflag = 0o010017;

pub(crate) const CSIZE: Tcflag = 0o000060;
pub(crate) const CS5: Tcflag = 0o000000;
pub(crate) const CS6: Tcflag = 0o000020;
pub(crate) const CS7: Tcflag = 0o000040;
pub(crate) const CS8: Tcflag = 0o000060;

pub(crate) const CSTOPB: Tcflag = 0o000100;
pub(crate) const CREAD: Tcflag = 0o000200;
pub(crate) const PARENB: Tcflag = 0o000400;
pub(crate) const PARODD: Tcflag = 0o001000;
pub(crate) const HUPCL: Tcflag = 0o002000;
pub(crate) const CLOCAL: Tcflag = 0o004000;
pub(crate) const CBAUDEX: Tcflag = 0o010000;
pub(crate) const CMSPAR: Tcflag = 0o010000000000;
pub(crate) const CRTSCTS: Tcflag = 0o020000000000;

pub(crate) const ISIG: Tcflag = 0o000001;
pub(crate) const ICANON: Tcflag = 0o000002;
pub(crate) const XCASE: Tcflag = 0o000004;
pub(crate) const ECHO: Tcflag = 0o000010;
pub(crate) const ECHOE: Tcflag = 0o000020;
pub(crate) const ECHOK: Tcflag = 0o000040;
pub(crate) const ECHONL: Tcflag = 0o000100;
pub(crate) const NOFLSH: Tcflag = 0o000200;
pub(crate) const TOSTOP: Tcflag = 0o000400;
pub(crate) const ECHOCTL: Tcflag = 0o001000;
pub(crate) const ECHOPRT: Tcflag = 0o002000;
pub(crate) const ECHOKE: Tcflag = 0o004000;
pub(crate) const FLUSHO: Tcflag = 0o010000;
pub(crate) const PENDIN: Tcflag = 0o040000;
pub(crate) const IEXTEN: Tcflag = 0o100000;
pub(crate) const EXTPROC: Tcflag = 0o200000;

pub(crate) const VINTR: usize = 0;
pub(crate) const VQUIT: usize = 1;
pub(crate) const VERASE: usize = 2;
pub(crate) const VKILL: usize = 3;
pub(crate) const VEOF: usize = 4;
pub(crate) const VTIME: usize = 5;
pub(crate) const VMIN: usize = 6;
pub(crate) const VSWTC: usize = 7;
pub(crate) const VSTART: usize = 8;
pub(crate) const VSTOP: usize = 9;
pub(crate) const VSUSP: usize = 10;
pub(crate) const VEOL: usize = 11;
pub(crate) const VREPRINT: usize = 12;
pub(crate) const VDISCARD: usize = 13;
pub(crate) const VWERASE: usize = 14;
pub(crate) const VLNEXT: usize = 15;
pub(crate) const VEOL2: usize = 16;

pub(crate) const B0: Speed = 0o000000;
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

pub(crate) const TCSANOW: i32 = 0;
pub(crate) const TCSADRAIN: i32 = 1;
pub(crate) const TCSAFLUSH: i32 = 2;

pub(crate) const TCIFLUSH: i32 = 0;
pub(crate) const TCOFLUSH: i32 = 1;
pub(crate) const TCIOFLUSH: i32 = 2;

pub(crate) const TCOOFF: i32 = 0;
pub(crate) const TCOON: i32 = 1;
pub(crate) const TCIOFF: i32 = 2;
pub(crate) const TCION: i32 = 3;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Termios
{
    pub c_iflag:  Tcflag,
    pub c_oflag:  Tcflag,
    pub c_cflag:  Tcflag,
    pub c_lflag:  Tcflag,
    pub c_line:   Cc,
    pub c_cc:     [Cc; NCCS],
    pub c_ispeed: Speed,
    pub c_ospeed: Speed,
}

impl Termios
{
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

    #[inline]
    pub(crate) const fn iflag(
        &self,
        flag: Tcflag,
    ) -> bool
    {
        self.c_iflag & flag != 0
    }

    #[inline]
    pub(crate) const fn oflag(
        &self,
        flag: Tcflag,
    ) -> bool
    {
        self.c_oflag & flag != 0
    }

    #[inline]
    pub(crate) const fn cflag(
        &self,
        flag: Tcflag,
    ) -> bool
    {
        self.c_cflag & flag != 0
    }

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

pub(crate) const INIT_C_CC: [Cc; NCCS] = {
    let mut cc = [0u8; NCCS];
    cc[VINTR] = 0o003;
    cc[VQUIT] = 0o034;
    cc[VERASE] = 0o177;
    cc[VKILL] = 0o025;
    cc[VEOF] = 0o004;
    cc[VTIME] = 0;
    cc[VMIN] = 1;
    cc[VSWTC] = 0;
    cc[VSTART] = 0o021;
    cc[VSTOP] = 0o023;
    cc[VSUSP] = 0o032;
    cc[VEOL] = 0;
    cc[VREPRINT] = 0o022;
    cc[VDISCARD] = 0o017;
    cc[VWERASE] = 0o027;
    cc[VLNEXT] = 0o026;
    cc[VEOL2] = 0;
    cc
};
