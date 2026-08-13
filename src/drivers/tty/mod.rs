// Simplified TTY core: one hardwired N_TTY-like line discipline, non-blocking
// ring-buffer input, termios reduced to ICANON/ECHO/ECHOCTL/ECHOE/ONLCR, paired
// with a VirtualTerminal for echo and output.
//
// Linux refs: drivers/tty/tty_io.c, drivers/tty/n_tty.c,
// drivers/tty/tty_buffer.c, include/uapi/asm-generic/termbits.h

mod ldisc;
pub(crate) mod manager;
pub(crate) mod port;
mod termios;
mod tty;
pub(crate) mod video;

pub(crate) use tty::Tty;
