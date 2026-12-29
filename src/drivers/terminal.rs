use core::fmt::{self, Write};

use spin::Mutex;

use crate::io::outb;

pub const SCREENS: usize = 4;

const COLS: usize = 80;
const ROWS: usize = 25;
const HISTORY: usize = 200;

const VRAM: *mut u16 = 0xB8000 as *mut u16;
const CRTC_INDEX: u16 = 0x3D4;
const CRTC_DATA: u16 = 0x3D5;

const DEFAULT_COLOR: u8 = 0x07;
const BLANK: u16 = (DEFAULT_COLOR as u16) << 8 | b' ' as u16;
const ANSI_TO_VGA: [u8; 8] = [0, 4, 2, 6, 1, 5, 3, 7];

struct Screen
{
    cells:  [[u16; COLS]; HISTORY],
    row:    usize,
    col:    usize,
    scroll: usize,
    color:  u8,
    escape: Option<u8>,
}

impl Screen
{
    const EMPTY: Self = Self {
        cells:  [[0; COLS]; HISTORY],
        row:    0,
        col:    0,
        scroll: 0,
        color:  0,
        escape: None,
    };

    fn clear(&mut self)
    {
        self.cells.as_flattened_mut().fill(BLANK);
        self.row = 0;
        self.col = 0;
        self.scroll = 0;
        self.color = DEFAULT_COLOR;
    }

    fn put(
        &mut self,
        byte: u8,
    )
    {
        if let Some(code) = self.escape {
            self.escape = self.parse_escape(code, byte);
            return;
        }
        match byte {
            0x1B => self.escape = Some(0),
            b'\n' => self.newline(),
            0x08 => self.backspace(),
            _ => {
                self.cells[self.row][self.col] = (self.color as u16) << 8 | byte as u16;
                self.col += 1;
                if self.col == COLS {
                    self.newline();
                }
            }
        }
    }

    fn parse_escape(
        &mut self,
        code: u8,
        byte: u8,
    ) -> Option<u8>
    {
        match byte {
            b'[' => return Some(code),
            b'0'..=b'9' => return Some(code.saturating_mul(10).saturating_add(byte - b'0')),
            b'm' => match code {
                30..=37 => self.color = ANSI_TO_VGA[code as usize - 30],
                90..=97 => self.color = ANSI_TO_VGA[code as usize - 90] + 8,
                _ => self.color = DEFAULT_COLOR,
            },
            _ => {}
        }
        None
    }

    fn newline(&mut self)
    {
        self.col = 0;
        if self.row + 1 < HISTORY {
            self.row += 1;
        } else {
            self.cells.copy_within(1.., 0);
            self.cells[self.row].fill(BLANK);
        }
    }

    fn backspace(&mut self)
    {
        if self.col > 0 {
            self.col -= 1;
        } else if self.row > 0 {
            self.row -= 1;
            self.col = COLS - 1;
        }
        self.cells[self.row][self.col] = BLANK;
    }

    fn live_top(&self) -> usize { self.row.saturating_sub(ROWS - 1) }

    fn draw(&self)
    {
        let top = self.live_top() - self.scroll;
        let visible = self.cells[top..top + ROWS].as_flattened();
        for (i, &cell) in visible.iter().enumerate() {
            unsafe { VRAM.add(i).write_volatile(cell) };
        }

        let cursor = (self.row - top) * COLS + self.col;
        write_crtc(0x0E, (cursor >> 8) as u8);
        write_crtc(0x0F, cursor as u8);
    }
}

struct Terminal
{
    screens: [Screen; SCREENS],
    active:  usize,
}

impl Terminal
{
    fn screen(&mut self) -> &mut Screen { &mut self.screens[self.active] }
}

impl Write for Terminal
{
    fn write_str(
        &mut self,
        s: &str,
    ) -> fmt::Result
    {
        let screen = self.screen();
        screen.scroll = 0;
        s.bytes().for_each(|byte| screen.put(byte));
        Ok(())
    }
}

static TERMINAL: Mutex<Terminal> = Mutex::new(Terminal {
    screens: [Screen::EMPTY; SCREENS],
    active:  0,
});

fn write_crtc(
    register: u8,
    value: u8,
)
{
    outb(CRTC_INDEX, register);
    outb(CRTC_DATA, value);
}

pub fn initialize()
{
    write_crtc(0x0A, 14);
    write_crtc(0x0B, 15);
    TERMINAL.lock().screens.iter_mut().for_each(Screen::clear);
}

pub fn clear()
{
    let mut terminal = TERMINAL.lock();
    terminal.screen().clear();
    terminal.screen().draw();
}

pub fn scroll(lines: isize)
{
    let mut terminal = TERMINAL.lock();
    let screen = terminal.screen();
    screen.scroll = screen
        .scroll
        .saturating_add_signed(lines)
        .min(screen.live_top());
    screen.draw();
}

pub fn active() -> usize { TERMINAL.lock().active }

pub fn switch(screen: usize)
{
    let mut terminal = TERMINAL.lock();
    terminal.active = screen;
    terminal.screen().draw();
}

pub fn _print(args: fmt::Arguments)
{
    if let Some(mut terminal) = TERMINAL.try_lock() {
        let _ = terminal.write_fmt(args);
        terminal.screen().draw();
    }
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => { $crate::drivers::terminal::_print(format_args!($($arg)*)) };
}

#[macro_export]
macro_rules! println {
    () => { $crate::print!("\n") };
    ($($arg:tt)*) => { $crate::drivers::terminal::_print(format_args_nl!($($arg)*)) };
}
