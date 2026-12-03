//! The real renderer must work without a firmware text console or serial port.
#![allow(dead_code)]

extern crate alloc;

#[path = "../../src/print.rs"]
mod print;

#[path = "../../src/loader/frame_buffer_info.rs"]
mod framebuffer;
pub use framebuffer::FramebufferInfo;
#[path = "../../src/loader/boot_trace.rs"]
mod boot_trace;

mod gui {
    pub const A9N_LOADER_SPLASH_BMP: &[u8] = &[];

    pub fn get_bmp_dimensions(_: &[u8]) -> Option<(usize, usize)> {
        Some((800, 83))
    }

    pub fn draw_bmp(_: &[u8], _: usize, _: usize) {}
}

mod screen {
    use embedded_graphics::{pixelcolor::Rgb888, prelude::*};

    #[derive(Default)]
    pub struct VgaScreen {
        pub pixels: Vec<Pixel<Rgb888>>,
        pub flushes: usize,
    }

    pub trait Screen {
        fn flush_all(&mut self);
    }

    impl Screen for VgaScreen {
        fn flush_all(&mut self) {
            self.flushes += 1;
        }
    }

    impl OriginDimensions for VgaScreen {
        fn size(&self) -> Size {
            Size::new(640, 240)
        }
    }

    impl DrawTarget for VgaScreen {
        type Color = Rgb888;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Self::Color>>,
        {
            self.pixels.extend(pixels);
            Ok(())
        }
    }

    pub static mut SCREEN: Option<VgaScreen> = None;
}

#[test]
fn graphical_output_does_not_require_firmware_stdout() {
    use embedded_graphics::{pixelcolor::Rgb888, prelude::*};

    // No UEFI system table is installed: any firmware console call will panic.
    unsafe {
        screen::SCREEN = Some(screen::VgaScreen::default());
    }

    print::_print(format_args!("A9NLoader\n"));
    print::_print(format_args!(
        "[\x1b[32m INFO\x1b[37m] Starting load a kernel...\n"
    ));

    #[allow(static_mut_refs)]
    let screen = unsafe { screen::SCREEN.take().unwrap() };
    assert_eq!(screen.flushes, 2);
    assert!(screen.pixels.iter().any(|pixel| pixel.1 == Rgb888::GREEN));
    assert!(screen.pixels.iter().any(|pixel| pixel.1 == Rgb888::WHITE));
}

fn framebuffer_info(address: usize) -> FramebufferInfo {
    let field = framebuffer::ColorField {
        position: 0,
        size: 8,
    };
    FramebufferInfo {
        address,
        width: 800,
        height: 600,
        stride: 832,
        bits_per_pixel: 32,
        red: field,
        green: field,
        blue: field,
        alpha: field,
    }
}

#[test]
fn handoff_markers_use_only_the_framebuffer_and_preserve_stride_padding() {
    use embedded_graphics::{pixelcolor::BinaryColor, prelude::*};

    const GUARD: u32 = 0x12345678;
    let mut pixels = vec![GUARD; 832 * 600 + 2];
    let info = framebuffer_info(unsafe { pixels.as_mut_ptr().add(1) } as usize);
    let mut trace = boot_trace::BootTrace::new(info).unwrap();
    trace.prepare();
    for stage in 1..=2 {
        trace.mark(stage);
    }
    trace.mark(0);
    trace.mark(9);
    trace
        .draw_iter([
            Pixel(Point::new(-1, 0), BinaryColor::On),
            Pixel(Point::new(800, 0), BinaryColor::On),
            Pixel(Point::new(0, 600), BinaryColor::On),
        ])
        .unwrap();

    assert_eq!(pixels[0], GUARD);
    assert_eq!(*pixels.last().unwrap(), GUARD);
    for y in 0..600 {
        for x in 800..832 {
            assert_eq!(pixels[1 + y * 832 + x], GUARD);
        }
    }
    assert_eq!(pixels[1], GUARD);
    for stage in 1..=2 {
        let y = 600 - 96 + 32 + (stage - 1) * 28 + 8;
        assert_eq!(pixels[1 + y * 832 + 24], u32::MAX);
    }
}

#[test]
fn handoff_rejects_unsupported_framebuffer_geometry() {
    let mut info = framebuffer_info(4);
    assert!(boot_trace::BootTrace::new(info).is_some());
    info.stride = 799;
    assert!(boot_trace::BootTrace::new(info).is_none());
    info = framebuffer_info(4);
    info.bits_per_pixel = 24;
    assert!(boot_trace::BootTrace::new(info).is_none());
    info = framebuffer_info(4);
    info.height = 95;
    assert!(boot_trace::BootTrace::new(info).is_none());
    info = framebuffer_info(usize::MAX - 3);
    assert!(boot_trace::BootTrace::new(info).is_none());
}
