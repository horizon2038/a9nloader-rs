use core::fmt::Write;
use uefi::{boot, proto::console::serial::Serial};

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
    crate::gui::log(args);
    // GOP is owned exclusively; never use firmware ConOut after GUI initialization.
    unsafe {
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
        $crate::print::_print(core::format_args!($($arg)*));
    }};
}

#[macro_export]
macro_rules! println {
    () => {{ $crate::print::_print(core::format_args!("\n")); }};
    ($($arg:tt)*) => {{
        $crate::print::_print(core::format_args!("{}\n", core::format_args!($($arg)*)));
    }};
}

#[macro_export]
macro_rules! info {
    ($($arg:tt)*) => {{
        $crate::print::_print(core::format_args!("[\x1b[32m INFO\x1b[37m] {}\n", core::format_args!($($arg)*)));
    }};
}

#[macro_export]
macro_rules! warn {
    ($($arg:tt)*) => {{
        $crate::print::_print(core::format_args!("[\x1b[33m WARN\x1b[37m] {}\n", core::format_args!($($arg)*)));
    }};
}

#[macro_export]
macro_rules! error {
    ($($arg:tt)*) => {{
        $crate::print::_print(core::format_args!("[\x1b[31mERROR\x1b[37m] {}\n", core::format_args!($($arg)*)));
    }};
}

#[cfg(debug_assertions)]
#[macro_export]
macro_rules! debug {
    ($($arg:tt)*) => {{
        $crate::print::_print(core::format_args!("[\x1b[34mDEBUG\x1b[37m] {}\n", core::format_args!($($arg)*)));
    }};
}

#[cfg(not(debug_assertions))]
#[macro_export]
macro_rules! debug {
    ($($arg:tt)*) => {{}};
}
