extern crate alloc;

use alloc::string::String;
use core::fmt;
use embedded_graphics::{
    mono_font::{MonoFont, MonoTextStyle},
    pixelcolor::Rgb888,
    prelude::*,
    primitives::Rectangle,
    text::{Baseline, Text},
};

pub const LOG_LINES: usize = 8;
const LINE_BYTES: usize = 256;

pub struct Console {
    lines: [String; LOG_LINES],
    next: usize,
    count: usize,
    current: String,
    escape: bool,
    pub failed: bool,
}

impl Console {
    pub fn new() -> Self {
        Self {
            lines: core::array::from_fn(|_| String::with_capacity(LINE_BYTES)),
            next: 0,
            count: 0,
            current: String::with_capacity(LINE_BYTES),
            escape: false,
            failed: false,
        }
    }

    pub fn draw<D: DrawTarget<Color = Rgb888>>(
        &self,
        screen: &mut D,
        bounds: Rectangle,
        font: &MonoFont<'_>,
    ) {
        let row_height = font.character_size.height + 4;
        let rows = bounds.size.height as usize / row_height as usize;
        let columns = bounds.size.width as usize / font.character_size.width as usize;
        let mut target = screen.clipped(&bounds);
        let rows = rows.min(self.count);
        for row in 0..rows {
            let index = (self.next + LOG_LINES - rows + row) % LOG_LINES;
            let line = &self.lines[index];
            let color = if line.starts_with("[ERROR]") || line.starts_with("[PANIC]") {
                super::ERROR
            } else if line.starts_with("[ WARN]") {
                Rgb888::new(223, 190, 128)
            } else {
                super::MUTED
            };
            let end = line
                .char_indices()
                .nth(columns)
                .map_or(line.len(), |(index, _)| index);
            let _ = Text::with_baseline(
                &line[..end],
                bounds.top_left + Point::new(0, row as i32 * row_height as i32),
                MonoTextStyle::new(font, color),
                Baseline::Top,
            )
            .draw(&mut target);
        }
    }
}

impl fmt::Write for Console {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for character in text.chars() {
            // Logger colors are serial ANSI sequences, not visible text.
            if character == '\x1b' {
                self.escape = true;
            } else if self.escape {
                if character == 'm' {
                    self.escape = false;
                }
            } else if character == '\n' {
                self.failed |=
                    self.current.starts_with("[ERROR]") || self.current.starts_with("[PANIC]");
                core::mem::swap(&mut self.current, &mut self.lines[self.next]);
                self.current.clear();
                self.next = (self.next + 1) % LOG_LINES;
                self.count = (self.count + 1).min(LOG_LINES);
            } else if character != '\r' && self.current.len() + character.len_utf8() <= LINE_BYTES {
                self.current.push(character);
            }
        }
        Ok(())
    }
}
