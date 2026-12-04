# Memory map regression tests

The map builder is independent of UEFI services and can be tested on the host
without the loader's UEFI allocator or target configuration:

```sh
test_dir=$(mktemp -d)
rustc --edition 2024 --test tests/memory-map.rs -o "$test_dir/memory-map"
"$test_dir/memory-map"
```

Production `make_memory_info` first sorts the firmware map in place using
`MemoryMapMut::sort`, then passes it to this builder. Tests cover the real-machine
ordering pattern (low Reserved entries after high RAM), preservation of Free RAM
starting at PA 0, type boundaries, gaps, overlapping/malformed ranges, capacity
limits and the unchanged C ABI layout. Explicitly conflicting firmware ranges
are rejected, not assigned competing Free and Device classifications.

The Nanami workspace also tests the production UEFI classification and ACPI
walker together (`tests/native-performance/acpi-tests.rs`), using `uefi` without
its firmware allocator/panic-handler features. ACPI reclaim and NVS are published
as Device capabilities, not ordinary Free RAM; general Reserved/runtime/boot
services remain excluded. This covers NVS tables, content preservation, mapping
failure diagnostics, checksums and RSDT/page-boundary cases.

## Graphical boot screen

From the Nanami workspace root:

```sh
CARGO_TARGET_DIR="$PWD/target" cargo test --manifest-path spencer/a9nloader-rs/tests/console/Cargo.toml --target "$(rustc -vV | sed -n 's/^host: //p')" --offline
```

This runs the production GUI against a memory-backed screen without installing
a UEFI system table, firmware ConOut, keyboard or serial sink. It checks all
loading stages at resolutions from 320x240 to 2560x1440, hidden logs without
framebuffer transfers, bounded diagnostics, automatic error display, and hiding
details without damaging the splash. BMP checks cover truncated headers, row
padding and both image orientations.

## Serial-free handoff diagnosis

Build the Loader with `--features boot-trace` (off by default) for two
Loader-only checkpoints. No Kernel instrumentation is required or included.
The Loader draws a numbered panel at the bottom of the existing 32-bit GOP
framebuffer. It uses direct volatile stores, not allocation or UEFI protocols,
including after ExitBootServices. Filled squares show completed checkpoints:

1. Before ExitBootServices.
2. ExitBootServices returned.

Stopping at stage 1 does not distinguish a firmware exit hang from a failure
inside the exit helper. The host console tests check clipping, padded strides,
bounds and unsupported geometry without any UEFI system table.

Nanami has a separate userland framebuffer console enabled by
`NANAMI_BOOT_TRACE=1`; see `nanami/docs/boot-trace.md` in the parent repository.
It begins before capability-space construction and heap initialization and
continues through Alpha startup without adding Kernel/HAL trace code.
