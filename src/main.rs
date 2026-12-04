#![no_main]
#![no_std]
#![allow(dead_code)]

mod gui;
mod loader;
mod print;
mod screen;
mod util;

use uefi::prelude::*;

#[entry]
fn main() -> Status {
    uefi_init();
    print::init_serial();
    gui::init();

    log_a9nloader_info();

    if let Err(e) = loader::run() {
        error!("Failed to run loader: {}", e);
        gui::fail();
        return Status::LOAD_ERROR;
    }

    Status::SUCCESS
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    let boot_services_active = uefi::table::system_table_raw()
        .is_some_and(|table| unsafe { !table.as_ref().boot_services.is_null() });
    if boot_services_active {
        print::_print(format_args!("[PANIC] {}\n", info));
        gui::fail();
    }
    loop {
        core::hint::spin_loop();
    }
}

fn uefi_init() {
    let _ = uefi::helpers::init();
    uefi::system::with_stdout(|stdout| {
        let _ = uefi::proto::console::text::Output::clear(stdout);
        let _ = uefi::proto::console::text::Output::reset(stdout, true);
    });
}

const A9NLOADER_LOGO: &str = r#"
    _   ___  _   _ _                    _           
   / \ / _ \| \ | | |    ___   __ _  __| | ___ _ __ 
  / _ \ (_) |  \| | |   / _ \ / _` |/ _` |/ _ \ '__|
 / ___ \__, | |\  | |__| (_) | (_| | (_| |  __/ |   
/_/   \_\/_/|_| \_|_____\___/ \__,_|\__,_|\___|_|   
"#;

fn log_a9nloader_info() {
    println!("{}", A9NLOADER_LOGO);
    info!(
        "A9NLoader-rs v{}, written by {}",
        env!("CARGO_PKG_VERSION"),
        env!("CARGO_PKG_AUTHORS"),
    );
}
