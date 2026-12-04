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

#[path = "../../src/gui.rs"]
mod gui;

mod screen {
    use embedded_graphics::{pixelcolor::Rgb888, prelude::*};

    pub struct VgaScreen {
        pub pixels: Vec<Rgb888>,
        pub size: Size,
        pub flushes: usize,
        pub out_of_bounds: bool,
    }

    impl VgaScreen {
        pub fn new(size: Size) -> Self {
            Self {
                pixels: vec![Rgb888::BLACK; (size.width * size.height) as usize],
                size,
                flushes: 0,
                out_of_bounds: false,
            }
        }
    }

    pub trait Screen {
        fn flush_all(&mut self);
        fn flush_rect(&mut self, x: usize, y: usize, width: usize, height: usize);
    }

    impl Screen for VgaScreen {
        fn flush_all(&mut self) {
            self.flushes += 1;
        }
        fn flush_rect(&mut self, x: usize, y: usize, width: usize, height: usize) {
            assert!(x + width <= self.size.width as usize);
            assert!(y + height <= self.size.height as usize);
            self.flushes += 1;
        }
    }

    impl OriginDimensions for VgaScreen {
        fn size(&self) -> Size {
            self.size
        }
    }

    impl DrawTarget for VgaScreen {
        type Color = Rgb888;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Self::Color>>,
        {
            for Pixel(point, color) in pixels {
                if point.x < 0
                    || point.y < 0
                    || point.x as u32 >= self.size.width
                    || point.y as u32 >= self.size.height
                {
                    self.out_of_bounds = true;
                    continue;
                }
                self.pixels[point.y as usize * self.size.width as usize + point.x as usize] = color;
            }
            Ok(())
        }
    }

    pub static mut SCREEN: Option<VgaScreen> = None;
    pub fn init_screen() {
        unsafe {
            SCREEN = Some(VgaScreen::new(Size::new(800, 600)));
        }
    }
    pub fn current_screen() -> &'static mut VgaScreen {
        unsafe { (&mut *(&raw mut SCREEN)).as_mut().unwrap() }
    }
}

#[test]
fn graphical_output_does_not_require_firmware_stdout() {
    // No UEFI system table is installed: any firmware console call will panic.
    gui::init();

    print::_print(format_args!("A9NLoader\n"));
    print::_print(format_args!(
        "[\x1b[32m INFO\x1b[37m] Starting load a kernel...\n"
    ));

    assert_eq!(
        screen::current_screen().flushes,
        1,
        "hidden logs must not transfer the screen"
    );
    error!("Failed to load {}: {}", "kernel.elf", "not found");
    let screen = screen::current_screen();
    assert!(screen.pixels.contains(&gui::FOREGROUND));
    assert!(
        screen.pixels.contains(&gui::ERROR),
        "errors reveal the retained diagnostics"
    );
    assert!(!screen.out_of_bounds);
}

#[test]
fn layouts_and_all_progress_stages_fit_the_screen() {
    use embedded_graphics::prelude::*;
    for (width, height) in [
        (320, 240),
        (640, 480),
        (800, 600),
        (1280, 720),
        (1920, 1080),
        (2560, 1440),
    ] {
        let mut screen = screen::VgaScreen::new(Size::new(width, height));
        let mut gui = gui::BootScreen::new(screen.size);
        gui.draw(&mut screen);
        for step in [
            gui::Step::ReadKernel,
            gui::Step::ParseKernel,
            gui::Step::LoadKernel,
            gui::Step::ReserveTrampoline,
            gui::Step::ReadInit,
            gui::Step::ParseInit,
            gui::Step::LoadInit,
            gui::Step::BuildMemoryMap,
            gui::Step::FindAcpi,
            gui::Step::ExitFirmware,
        ] {
            gui.set_step(step);
            gui.draw_status(&mut screen);
        }
        let splash = screen.pixels.clone();
        for index in 0..24 {
            assert!(!gui.log(format_args!(
                "[ INFO] Test line {}: {}\n",
                index,
                "x".repeat(300)
            )));
        }
        gui.toggle_details();
        gui.draw_details(&mut screen);
        gui.toggle_details();
        gui.draw_details(&mut screen);
        assert_eq!(
            screen.pixels, splash,
            "hiding details preserves the logo and progress"
        );
        assert!(gui.log(format_args!("[\x1b[31mERROR\x1b[37m] File not found\n")));
        gui.draw_status(&mut screen);
        gui.draw_details(&mut screen);
        assert!(screen.pixels.contains(&gui::ERROR));
        assert!(!screen.out_of_bounds, "layout must fit {width}x{height}");
    }
}

#[test]
fn bmp_rejects_invalid_headers_and_honors_row_padding_and_orientation() {
    use embedded_graphics::{pixelcolor::Rgb888, prelude::*};
    #[path = "../../src/gui/bmp.rs"]
    mod bmp;

    for length in 0..54 {
        assert!(bmp::Bmp::new(&vec![0; length]).is_none());
    }
    let mut bytes = vec![0; 62];
    bytes[..2].copy_from_slice(b"BM");
    bytes[10] = 54;
    bytes[14] = 40;
    bytes[18] = 1;
    bytes[22] = 2;
    bytes[26] = 1;
    bytes[28] = 24;
    bytes[54..].copy_from_slice(&[255, 0, 0, 0, 0, 0, 255, 0]);
    let mut screen = screen::VgaScreen::new(Size::new(1, 2));
    bmp::Bmp::new(&bytes)
        .unwrap()
        .draw(&mut screen, Point::zero(), 2);
    assert_eq!(screen.pixels, [Rgb888::RED, Rgb888::BLUE]);
    bytes[22..26].copy_from_slice(&(-2i32).to_le_bytes());
    bmp::Bmp::new(&bytes)
        .unwrap()
        .draw(&mut screen, Point::zero(), 2);
    assert_eq!(screen.pixels, [Rgb888::BLUE, Rgb888::RED]);
    bytes.pop();
    assert!(bmp::Bmp::new(&bytes).is_none());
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
