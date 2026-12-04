#[path = "gui/bmp.rs"]
mod bmp;
#[path = "gui/boot_screen.rs"]
mod boot_screen;
#[path = "gui/console.rs"]
mod console;
pub use boot_screen::*;

use crate::screen::{self, Screen};
use embedded_graphics::prelude::*;
use uefi::proto::console::text::Key;

static mut BOOT_SCREEN: Option<BootScreen> = None;

// UEFI runs the Loader on a single CPU. Keep firmware access outside the renderer.
fn with_screen(action: impl FnOnce(&mut BootScreen, &mut screen::VgaScreen)) {
    unsafe {
        if let (Some(gui), Some(screen)) = (
            (&mut *(&raw mut BOOT_SCREEN)).as_mut(),
            (&mut *(&raw mut screen::SCREEN)).as_mut(),
        ) {
            action(gui, screen);
        }
    }
}

pub fn init() {
    screen::init_screen();
    let screen = screen::current_screen();
    let gui = BootScreen::new(screen.size());
    gui.draw(screen);
    screen.flush_all();
    unsafe {
        BOOT_SCREEN = Some(gui);
    }
}

fn flush(screen: &mut screen::VgaScreen, bounds: embedded_graphics::primitives::Rectangle) {
    if bounds.size.width != 0 && bounds.size.height != 0 {
        screen.flush_rect(
            bounds.top_left.x as usize,
            bounds.top_left.y as usize,
            bounds.size.width as usize,
            bounds.size.height as usize,
        );
    }
}

fn draw_details(gui: &BootScreen, screen: &mut screen::VgaScreen) {
    gui.draw_details(screen);
    flush(screen, gui.details_bounds());
    flush(screen, gui.footer_bounds());
}

fn poll_keyboard() {
    let input_available = uefi::table::system_table_raw().is_some_and(|table| unsafe {
        !table.as_ref().boot_services.is_null() && !table.as_ref().stdin.is_null()
    });
    if !input_available {
        return;
    }
    let toggle = uefi::system::with_stdin(|stdin| {
        let mut toggle = false;
        for _ in 0..16 {
            let Ok(Some(key)) = stdin.read_key() else {
                break;
            };
            if let Key::Printable(character) = key {
                if char::from(character) == '\t' {
                    toggle = !toggle;
                }
            }
        }
        toggle
    });
    if toggle {
        with_screen(|gui, screen| {
            gui.toggle_details();
            draw_details(gui, screen);
        });
    }
}

pub fn progress(step: Step) {
    poll_keyboard();
    with_screen(|gui, screen| {
        gui.set_step(step);
        gui.draw_status(screen);
        flush(screen, gui.status_bounds());
    });
}

pub fn log(args: core::fmt::Arguments) {
    poll_keyboard();
    with_screen(|gui, screen| {
        if gui.log(args) {
            gui.draw_status(screen);
            flush(screen, gui.status_bounds());
            draw_details(gui, screen);
        }
    });
}

pub fn fail() {
    with_screen(|gui, screen| {
        gui.fail();
        gui.draw_status(screen);
        flush(screen, gui.status_bounds());
        draw_details(gui, screen);
    });
}
