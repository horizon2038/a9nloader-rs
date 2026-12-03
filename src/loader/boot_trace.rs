//! Opt-in physical-machine diagnostics. No allocation or UEFI calls are used.
use super::FramebufferInfo;
use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::FONT_10X20},
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::{Baseline, Text},
};

const PANEL_HEIGHT: usize = 96;
const HEADER_HEIGHT: usize = 32;
const ROW_HEIGHT: usize = 28;
const MARKER_X: usize = 16;
const MARKER_SIZE: usize = 16;
const LABELS: [&str; 2] = [
    "1  Before ExitBootServices",
    "2  ExitBootServices returned",
];

pub struct BootTrace {
    framebuffer: FramebufferInfo,
}

impl BootTrace {
    pub fn new(framebuffer: FramebufferInfo) -> Option<Self> {
        if framebuffer.address == 0
            || framebuffer.address % core::mem::align_of::<u32>() != 0
            || framebuffer.bits_per_pixel != 32
            || framebuffer.width < 640
            || framebuffer.width > i32::MAX as u32
            || framebuffer.height < PANEL_HEIGHT as u32
            || framebuffer.height > i32::MAX as u32
            || framebuffer.stride < framebuffer.width
        {
            return None;
        }
        let bytes = (framebuffer.stride as usize)
            .checked_mul(framebuffer.height as usize)?
            .checked_mul(core::mem::size_of::<u32>())?;
        framebuffer.address.checked_add(bytes)?;
        Some(Self { framebuffer })
    }

    pub fn prepare(&mut self) {
        let top = self.framebuffer.height as usize - PANEL_HEIGHT;
        let _ = Rectangle::new(
            Point::new(0, top as i32),
            Size::new(self.framebuffer.width, PANEL_HEIGHT as u32),
        )
        .into_styled(PrimitiveStyle::with_fill(BinaryColor::Off))
        .draw(self);
        let style = MonoTextStyle::new(&FONT_10X20, BinaryColor::On);
        let _ = Text::with_baseline(
            "BOOT TRACE: filled square = reached",
            Point::new(MARKER_X as i32, top as i32),
            style,
            Baseline::Top,
        )
        .draw(self);
        for (index, label) in LABELS.iter().enumerate() {
            let y = top + HEADER_HEIGHT + index * ROW_HEIGHT;
            let _ = Rectangle::new(
                Point::new(MARKER_X as i32, y as i32),
                Size::new(MARKER_SIZE as u32, MARKER_SIZE as u32),
            )
            .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 1))
            .draw(self);
            let _ = Text::with_baseline(
                label,
                Point::new((MARKER_X + MARKER_SIZE + 16) as i32, y as i32),
                style,
                Baseline::Top,
            )
            .draw(self);
        }
    }

    pub fn mark(&mut self, stage: usize) {
        if !(1..=LABELS.len()).contains(&stage) {
            return;
        }
        let y = self.framebuffer.height as usize - PANEL_HEIGHT
            + HEADER_HEIGHT
            + (stage - 1) * ROW_HEIGHT;
        let _ = Rectangle::new(
            Point::new(MARKER_X as i32, y as i32),
            Size::new(MARKER_SIZE as u32, MARKER_SIZE as u32),
        )
        .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
        .draw(self);
    }
}

impl OriginDimensions for BootTrace {
    fn size(&self) -> Size {
        Size::new(self.framebuffer.width, self.framebuffer.height)
    }
}

impl DrawTarget for BootTrace {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(point, color) in pixels {
            if point.x < 0
                || point.y < 0
                || point.x as u32 >= self.framebuffer.width
                || point.y as u32 >= self.framebuffer.height
            {
                continue;
            }
            let offset = point.y as usize * self.framebuffer.stride as usize + point.x as usize;
            let pixel = match color {
                BinaryColor::On => u32::MAX,
                BinaryColor::Off => 0,
            };
            unsafe {
                (self.framebuffer.address as *mut u32)
                    .add(offset)
                    .write_volatile(pixel);
            }
        }
        Ok(())
    }
}
