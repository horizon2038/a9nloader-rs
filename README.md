# A9NLoader-rs

![A9NLoader-ScreenShot](./resources/screenshot.png)

A9NLoader-rs is a bootloader written entirely in Rust that satisfies the A9N Boot Protocol (x86_64) for the A9N Microkernel.
It's a complete rewrite of the original A9NLoader(C w/EDK2).

## Features

- **All in Rust**: The entire bootloader is written in Rust, leveraging the language's safety and modern features.
- **A9N Boot Protocol (x86_64)**: It correctly loads the kernel and initial executable files according to the A9N Boot Protocol, preparing the system to run.
- **Graphical boot progress**: A centered A9N logo and operation-based loading stages adapt to the display resolution. Press **Tab** during loading to show or hide the latest diagnostics. Errors reveal them automatically; full logs remain available over serial.

The stage counter follows kernel file reading, ELF parsing and loading; AP
trampoline reservation; init file reading, ELF parsing and loading; memory map
construction; ACPI discovery; and firmware exit / kernel handoff. It indicates
the current operation, not elapsed-time percentage. The final screen is drawn
before ExitBootServices; it does not claim that the kernel has started.

The boot logo is generated from `resources/a9n-logo.svg`. The checked-in BMP is
ready to embed; normal builds do not need image conversion tools. To regenerate
it with librsvg and ImageMagick:

```sh
sh tools/make_logo.sh
```

## Build
```bash
cargo build --release
```
## Run with QEMU (for testing)

To run the bootloader in the QEMU emulator, you will need to provide two executable files: kernel.elf and init.elf.

1. Place your `kernel.elf` and `init.elf` files in the `tools/` directory of the project.
1. Run the following command:
```bash
cargo run
```

## LICENSE

[MIT License](https://choosealicense.com/licenses/mit/)
