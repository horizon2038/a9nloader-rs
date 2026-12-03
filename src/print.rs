use crate::screen;
use core::fmt::Write;
use uefi::{boot, proto::console::serial::Serial};

extern crate alloc;

use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::*},
    pixelcolor::Rgb888,
    prelude::*,
    primitives::Rectangle,
};
use embedded_text::{
    TextBox,
    style::{HeightMode, TextBoxStyle, TextBoxStyleBuilder},
};

struct VirtualConsole<'a> {
    textbox_style: TextBoxStyle,
    character_style: MonoTextStyle<'a, Rgb888>,
    cursor: Point,
}

const CONSOLE_WIDTH_OFFSET: i32 = 10;

fn calculate_console_height_offset() -> i32 {
    let (_w, h) =
        crate::gui::get_bmp_dimensions(crate::gui::A9N_LOADER_SPLASH_BMP).unwrap_or((0, 0));
    h as i32 + 10
}

impl core::fmt::Write for VirtualConsole<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        #[allow(static_mut_refs)]
        unsafe {
            if let Some(screen) = screen::SCREEN.as_mut() {
                let line_height = self.character_style.font.character_size.height as i32;
                let screen_height = screen.bounding_box().size.height as i32;

                // split lines
                for line in s.lines() {
                    // scroll
                    if self.cursor.y + line_height > screen_height {
                        screen.clear(Rgb888::BLACK).ok(); // エラーは無視
                        // clear lines

                        // reset cursor position
                        self.cursor.y = calculate_console_height_offset();

                        // redraw splash
                        crate::gui::draw_bmp(crate::gui::A9N_LOADER_SPLASH_BMP, 0, 0);
                    }

                    self.draw_ansi_line(screen, line);

                    self.cursor.y += line_height;
                }
                screen::Screen::flush_all(screen);
            }
        }

        Ok(())
    }
}

impl VirtualConsole<'_> {
    fn draw_ansi_line(&self, screen: &mut screen::VgaScreen, line: &str) {
        let mut x = self.cursor.x;
        let mut color = Rgb888::WHITE;
        let mut remaining = line;

        while !remaining.is_empty() {
            let Some(escape) = remaining.find("\x1b[") else {
                self.draw_text(screen, remaining, x, color);
                break;
            };

            let plain = &remaining[..escape];
            self.draw_text(screen, plain, x, color);
            x += self.text_width(plain);

            let sequence = &remaining[escape + 2..];
            let Some(end) = sequence.find('m') else {
                self.draw_text(screen, &remaining[escape..], x, color);
                break;
            };

            color = match &sequence[..end] {
                "0" | "37" | "39" => Rgb888::WHITE,
                "31" => Rgb888::RED,
                "32" => Rgb888::GREEN,
                "33" => Rgb888::YELLOW,
                "34" => Rgb888::BLUE,
                _ => color,
            };
            remaining = &sequence[end + 1..];
        }
    }

    fn draw_text(&self, screen: &mut screen::VgaScreen, text: &str, x: i32, color: Rgb888) {
        if text.is_empty() {
            return;
        }

        let bounds = Rectangle::new(
            Point::new(x, self.cursor.y),
            Size::new(
                screen.size().width.saturating_sub(x.max(0) as u32),
                self.character_style.font.character_size.height,
            ),
        );
        let character_style = MonoTextStyle::new(self.character_style.font, color);
        let textbox =
            TextBox::with_textbox_style(text, bounds, character_style, self.textbox_style);
        let _ = textbox.draw(screen);
    }

    fn text_width(&self, text: &str) -> i32 {
        let character_width = self.character_style.font.character_size.width as i32;
        text.chars().count() as i32 * character_width
    }
}

static mut VIRTUAL_CONSOLE: Option<VirtualConsole<'static>> = None;
static mut SERIAL: Option<boot::ScopedProtocol<Serial>> = None;

pub fn init_serial() {
    // A separate, optional serial sink must not depend on the graphics console.
    let serial = boot::get_handle_for_protocol::<Serial>()
        .and_then(boot::open_protocol_exclusive::<Serial>)
        .ok();
    unsafe {
        SERIAL = serial;
    }
}

#[doc(hidden)]
pub fn _print(args: core::fmt::Arguments) {
    unsafe {
        #[allow(static_mut_refs)]
        if VIRTUAL_CONSOLE.is_none() {
            let character_style = MonoTextStyle::new(&FONT_6X12, Rgb888::WHITE);
            let line_height = character_style.font.character_size.height as i32;
            let textbox_style = TextBoxStyleBuilder::new()
                .height_mode(HeightMode::Exact(
                    embedded_text::style::VerticalOverdraw::Hidden,
                ))
                .line_height(embedded_graphics::text::LineHeight::Pixels(
                    line_height as u32,
                ))
                .trailing_spaces(false)
                .paragraph_spacing(0)
                .build();

            VIRTUAL_CONSOLE = Some(VirtualConsole {
                textbox_style,
                character_style,
                cursor: Point::new(CONSOLE_WIDTH_OFFSET, calculate_console_height_offset()),
            });
        }

        #[allow(static_mut_refs)]
        let _ = VIRTUAL_CONSOLE.as_mut().map(|virtual_console| {
            let _ = virtual_console.write_fmt(args);
        });

        // GOP is owned exclusively. ConOut may have been disconnected, so never
        // call the firmware text console after graphics initialization.
        #[allow(static_mut_refs)]
        if let Some(serial) = SERIAL.as_mut() {
            if serial.write_fmt(args).is_err() {
                SERIAL = None;
            }
        }
    }
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {{
        extern crate alloc;
        let __line = alloc::format!($($arg)*);
        $crate::print::_print(core::format_args!("{}", __line.as_str()));
    }};
}

#[macro_export]
macro_rules! println {
    () => {{
        $crate::print::_print(core::format_args!("\n"));
    }};
    ($fmt:literal $(, $($arg:tt)+)?) => {{
        extern crate alloc;
        let __line = alloc::format!(concat!($fmt, "\n") $(, $($arg)+)?);
        $crate::print::_print(core::format_args!("{}", __line.as_str()));
    }};
    ($($arg:tt)*) => {{
        let __payload = alloc::format!($($arg)*);
        let __line = alloc::format!("{}\n", __payload);
        $crate::print::_print(core::format_args!("{}", __line.as_str()));
    }};
}

#[macro_export]
macro_rules! info {
    ($fmt:literal $(, $($arg:tt)+)?) => {{
        extern crate alloc;
        let __line = alloc::format!(concat!("[\x1b[32m INFO\x1b[37m] ", $fmt, "\n") $(, $($arg)+)?);
        $crate::print::_print(core::format_args!("{}", __line.as_str()));
    }};
    ($($arg:tt)*) => {{
        let __payload = alloc::format!($($arg)*);
        let __line = alloc::format!("[\x1b[32m INFO\x1b[37m] {}\n", __payload);
        $crate::print::_print(core::format_args!("{}", __line.as_str()));
    }};
}

#[macro_export]
macro_rules! warn {
    ($fmt:literal $(, $($arg:tt)+)?) => {{
        extern crate alloc;
        let __line = alloc::format!(concat!("[\x1b[33m WARN\x1b[37m] ", $fmt, "\n") $(, $($arg)+)?);
        $crate::print::_print(core::format_args!("{}", __line.as_str()));
    }};
    ($($arg:tt)*) => {{
        let __payload = alloc::format!($($arg)*);
        let __line = alloc::format!("[\x1b[33m WARN\x1b[37m] {}\n", __payload);
        $crate::print::_print(core::format_args!("{}", __line.as_str()));
    }};
}

#[macro_export]
macro_rules! error {
    ($fmt:literal $(, $($arg:tt)+)?) => {{
        extern crate alloc;
        let __line = alloc::format!(concat!("[\x1b[31mERROR\x1b[37m] ", $fmt, "\n") $(, $($arg)+)?);
        $crate::print::_print(core::format_args!("{}", __line.as_str()));
    }};
    ($($arg:tt)*) => {{
        let __payload = alloc::format!($($arg)*);
        let __line = alloc::format!("[\x1b[31mERROR\x1b[37m] {}\n", __payload);
        $crate::print::_print(core::format_args!("{}", __line.as_str()));
    }};
}

// debug build only
#[cfg(debug_assertions)]
#[macro_export]
macro_rules! debug {
    ($fmt:literal $(, $($arg:tt)+)?) => {{
        extern crate alloc;
        let __line = alloc::format!(concat!("[\x1b[34mDEBUG\x1b[37m] ", $fmt, "\n") $(, $($arg)+)?);
        $crate::print::_print(core::format_args!("{}", __line.as_str()));
    }};
    ($($arg:tt)*) => {{
        let __payload = alloc::format!($($arg)*);
        let __line = alloc::format!("[\x1b[34mDEBUG\x1b[37m] {}\n", __payload);
        $crate::print::_print(core::format_args!("{}", __line.as_str()));
    }};
}

#[cfg(not(debug_assertions))]
#[macro_export]
macro_rules! debug {
    ($fmt:literal $(, $($arg:tt)+)?) => {{}};
    ($($arg:tt)*) => {{}};
}
