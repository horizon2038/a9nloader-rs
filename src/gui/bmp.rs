use embedded_graphics::{pixelcolor::Rgb888, prelude::*, primitives::Rectangle};

pub struct Bmp<'a> {
    width: usize,
    height: usize,
    stride: usize,
    top_down: bool,
    pixels: &'a [u8],
}

impl<'a> Bmp<'a> {
    /// Read an uncompressed, 24-bit BMP, including row padding and orientation.
    pub fn new(bytes: &'a [u8]) -> Option<Self> {
        let header = bytes.get(..54)?;
        let word = |offset| {
            u32::from_le_bytes([
                header[offset],
                header[offset + 1],
                header[offset + 2],
                header[offset + 3],
            ])
        };
        if &header[..2] != b"BM"
            || word(14) < 40
            || header[26..28] != [1, 0]
            || header[28..30] != [24, 0]
            || word(30) != 0
        {
            return None;
        }
        let width = word(18) as i32;
        let height = word(22) as i32;
        if width <= 0 || height == 0 || height == i32::MIN {
            return None;
        }
        let width = width as usize;
        let stride = width.checked_mul(3)?.checked_add(3)? & !3;
        let offset = word(10) as usize;
        if offset < 14usize.checked_add(word(14) as usize)? {
            return None;
        }
        let length = stride.checked_mul(height.unsigned_abs() as usize)?;
        Some(Self {
            width,
            height: height.unsigned_abs() as usize,
            stride,
            top_down: height < 0,
            pixels: bytes.get(offset..offset.checked_add(length)?)?,
        })
    }

    pub fn draw<D: DrawTarget<Color = Rgb888>>(
        &self,
        screen: &mut D,
        top_center: Point,
        height: u32,
    ) {
        if height == 0 {
            return;
        }
        let width = (self.width * height as usize / self.height).max(1) as u32;
        let bounds = Rectangle::new(
            top_center - Point::new(width as i32 / 2, 0),
            Size::new(width, height),
        );
        let colors = (0..height).flat_map(|y| {
            let source_y = y as usize * (self.height - 1) * 256 / (height - 1).max(1) as usize;
            (0..width).map(move |x| {
                let source_x = x as usize * (self.width - 1) * 256 / (width - 1).max(1) as usize;
                self.sample(source_x, source_y)
            })
        });
        let _ = screen.fill_contiguous(&bounds, colors);
    }

    // Bilinear sampling keeps antialiased SVG edges smooth at each screen size.
    fn sample(&self, x: usize, y: usize) -> Rgb888 {
        let pixel = |x, mut y| {
            if !self.top_down {
                y = self.height - y - 1;
            }
            let offset = y * self.stride + x * 3;
            &self.pixels[offset..offset + 3]
        };
        let left = x / 256;
        let top = y / 256;
        let right = (left + 1).min(self.width - 1);
        let bottom = (top + 1).min(self.height - 1);
        let blend = |channel| {
            let upper = pixel(left, top)[channel] as usize * (256 - x % 256)
                + pixel(right, top)[channel] as usize * (x % 256);
            let lower = pixel(left, bottom)[channel] as usize * (256 - x % 256)
                + pixel(right, bottom)[channel] as usize * (x % 256);
            ((upper * (256 - y % 256) + lower * (y % 256)) / (256 * 256)) as u8
        };
        Rgb888::new(blend(2), blend(1), blend(0))
    }
}
