use super::{bmp::Bmp, console::Console};
extern crate alloc;

use alloc::string::String;
use core::fmt::{self, Write};
use embedded_graphics::{
    mono_font::{
        MonoFont, MonoTextStyle,
        ascii::{FONT_6X12, FONT_9X15, FONT_10X20},
    },
    pixelcolor::Rgb888,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::{Alignment, Baseline, Text, TextStyleBuilder},
};

pub const BACKGROUND: Rgb888 = Rgb888::new(20, 20, 20);
pub const FOREGROUND: Rgb888 = Rgb888::new(237, 237, 237);
pub const MUTED: Rgb888 = Rgb888::new(151, 151, 151);
pub const ERROR: Rgb888 = Rgb888::new(244, 139, 130);
const LOGO: &[u8] = include_bytes!("../../resources/a9n-logo.bmp");
const STATUS_CAPACITY: usize = 96;

#[derive(Clone, Copy)]
pub enum Step {
    ReadKernel = 1,
    ParseKernel,
    LoadKernel,
    ReserveTrampoline,
    ReadInit,
    ParseInit,
    LoadInit,
    BuildMemoryMap,
    FindAcpi,
    ExitFirmware,
}

impl Step {
    pub const COUNT: usize = Self::ExitFirmware as usize;

    fn label(self) -> &'static str {
        match self {
            Self::ReadKernel => "Reading kernel file ...",
            Self::ParseKernel => "Parsing kernel ELF ...",
            Self::LoadKernel => "Loading kernel image ...",
            Self::ReserveTrampoline => "Reserving AP trampoline ...",
            Self::ReadInit => "Reading init file ...",
            Self::ParseInit => "Parsing init ELF ...",
            Self::LoadInit => "Loading init image ...",
            Self::BuildMemoryMap => "Building memory map ...",
            Self::FindAcpi => "Locating ACPI ...",
            Self::ExitFirmware => "Leaving firmware / starting kernel ...",
        }
    }
}

pub struct BootScreen {
    size: Size,
    step: Step,
    status: String,
    details: bool,
    failed: bool,
    console: Console,
}

impl BootScreen {
    pub fn new(size: Size) -> Self {
        let mut screen = Self {
            size,
            step: Step::ReadKernel,
            status: String::with_capacity(STATUS_CAPACITY),
            details: false,
            failed: false,
            console: Console::new(),
        };
        screen.set_step(Step::ReadKernel);
        screen
    }

    fn font(&self) -> &'static MonoFont<'static> {
        if self.size.height >= 900 {
            &FONT_10X20
        } else if self.size.height >= 600 {
            &FONT_9X15
        } else {
            &FONT_6X12
        }
    }

    fn gap(&self) -> u32 {
        (self.size.height / 50).clamp(8, 24)
    }

    fn logo_height(&self) -> u32 {
        (self.size.height / 5).clamp(48, 256)
    }

    fn logo_top(&self) -> i32 {
        let group_height =
            self.logo_height() + self.gap() * 2 + 8 + self.font().character_size.height;
        self.size.height.saturating_sub(group_height) as i32 / 2
    }

    pub fn status_bounds(&self) -> Rectangle {
        Rectangle::new(
            Point::new(
                0,
                self.logo_top() + self.logo_height() as i32 + self.gap() as i32,
            ),
            Size::new(
                self.size.width,
                8 + self.gap() + self.font().character_size.height,
            ),
        )
    }

    pub fn details_bounds(&self) -> Rectangle {
        let status = self.status_bounds();
        let top = status.top_left.y + status.size.height as i32 + self.gap() as i32 * 2;
        let margin = (self.size.width / 20).clamp(16, 48);
        let width = self.size.width.saturating_sub(margin * 2).min(1100);
        Rectangle::new(
            Point::new((self.size.width - width) as i32 / 2, top),
            Size::new(
                width,
                self.size.height.saturating_sub(top as u32 + self.gap() * 3),
            ),
        )
    }

    pub fn footer_bounds(&self) -> Rectangle {
        Rectangle::new(
            Point::new(0, self.size.height.saturating_sub(self.gap() * 2) as i32),
            Size::new(self.size.width, self.gap() * 2),
        )
    }

    pub fn draw<D: DrawTarget<Color = Rgb888>>(&self, screen: &mut D) {
        let _ = screen.clear(BACKGROUND);
        let margin = self.gap() as i32;
        let _ = Text::with_baseline(
            concat!("A9NLoader-rs v", env!("CARGO_PKG_VERSION")),
            Point::new(margin, margin),
            MonoTextStyle::new(&FONT_9X15, FOREGROUND),
            Baseline::Top,
        )
        .draw(screen);
        if let Some(logo) = Bmp::new(LOGO) {
            logo.draw(
                screen,
                Point::new(self.size.width as i32 / 2, self.logo_top()),
                self.logo_height(),
            );
        }
        self.draw_status(screen);
        self.draw_details(screen);
    }

    fn centered<D: DrawTarget<Color = Rgb888>>(
        &self,
        screen: &mut D,
        text: &str,
        y: i32,
        color: Rgb888,
    ) {
        let style = TextStyleBuilder::new()
            .alignment(Alignment::Center)
            .baseline(Baseline::Top)
            .build();
        let _ = Text::with_text_style(
            text,
            Point::new(self.size.width as i32 / 2, y),
            MonoTextStyle::new(self.font(), color),
            style,
        )
        .draw(screen);
    }

    pub fn draw_status<D: DrawTarget<Color = Rgb888>>(&self, screen: &mut D) {
        let bounds = self.status_bounds();
        let _ = bounds
            .into_styled(PrimitiveStyle::with_fill(BACKGROUND))
            .draw(screen);
        let width = self.logo_height() * 4 / 5;
        let bar = Rectangle::new(
            Point::new((self.size.width - width) as i32 / 2, bounds.top_left.y),
            Size::new(width, 8),
        );
        let color = if self.failed { ERROR } else { FOREGROUND };
        let _ = bar
            .into_styled(PrimitiveStyle::with_stroke(color, 1))
            .draw(screen);
        let fill = Rectangle::new(
            bar.top_left + Point::new(2, 2),
            Size::new((width - 4) * self.step as u32 / Step::COUNT as u32, 4),
        );
        let _ = fill
            .into_styled(PrimitiveStyle::with_fill(color))
            .draw(screen);
        let label = if self.failed {
            "Boot failed"
        } else {
            self.status.as_str()
        };
        self.centered(
            screen,
            label,
            bounds.top_left.y + 8 + self.gap() as i32,
            color,
        );
    }

    pub fn draw_details<D: DrawTarget<Color = Rgb888>>(&self, screen: &mut D) {
        let bounds = self.details_bounds();
        let _ = bounds
            .into_styled(PrimitiveStyle::with_fill(BACKGROUND))
            .draw(screen);
        if self.details {
            self.console.draw(screen, bounds, &FONT_9X15);
        }
        let _ = self
            .footer_bounds()
            .into_styled(PrimitiveStyle::with_fill(BACKGROUND))
            .draw(screen);
        let hint = if self.details {
            "Tab  Hide details"
        } else {
            "Tab  Show details"
        };
        let y = self.footer_bounds().top_left.y;
        let style = TextStyleBuilder::new()
            .alignment(Alignment::Center)
            .baseline(Baseline::Top)
            .build();
        let _ = Text::with_text_style(
            hint,
            Point::new(self.size.width as i32 / 2, y),
            MonoTextStyle::new(&FONT_9X15, MUTED),
            style,
        )
        .draw(screen);
    }

    pub fn set_step(&mut self, step: Step) {
        self.step = step;
        self.status.clear();
        let _ = write!(
            self.status,
            "[{} / {}] {}",
            step as usize,
            Step::COUNT,
            step.label()
        );
    }

    pub fn toggle_details(&mut self) {
        self.details = !self.details;
    }

    pub fn fail(&mut self) {
        self.failed = true;
        self.details = true;
    }

    /// Hidden logs only update the bounded history; no framebuffer transfer is needed.
    pub fn log(&mut self, args: fmt::Arguments) -> bool {
        let _ = self.console.write_fmt(args);
        if self.console.failed && !self.failed {
            self.fail();
        }
        self.details
    }
}
