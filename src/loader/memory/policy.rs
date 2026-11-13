use uefi::boot::MemoryType;

use super::MemoryMapType;

pub fn classify(memory_type: MemoryType) -> MemoryMapType {
    match memory_type {
        MemoryType::CONVENTIONAL | MemoryType::PERSISTENT_MEMORY => MemoryMapType::Free,
        // ACPI tables may reside in either region. Device capabilities permit
        // user-space discovery without making firmware data allocator RAM.
        // In particular, NVS must retain its contents, not be reclaimed/cleared.
        MemoryType::ACPI_RECLAIM
        | MemoryType::ACPI_NON_VOLATILE
        // AML OperationRegion buffers can be firmware-allocated data rather
        // than ACPI tables. Retain their contents and mapping authority after
        // ExitBootServices, but NEVER put these pages in the RAM allocator.
        // Loader/kernel allocation ranges are tracked independently of type.
        | MemoryType::BOOT_SERVICES_DATA
        // Boot-service images are no longer executable firmware after EBS.
        // Retain (do not reclaim) them with adjacent boot data: EFI commonly
        // interleaves these allocations hundreds of times. Explicit private
        // allocations and runtime-service code remain excluded separately.
        | MemoryType::BOOT_SERVICES_CODE
        | MemoryType::RUNTIME_SERVICES_DATA
        // AML may access firmware Reserved memory through SystemMemory
        // OperationRegions. "Reserved" prohibits allocator reuse; it does not
        // mean that OSPM must discard all physical mapping authority. Explicit
        // loader-owned allocations are excluded separately by the map builder.
        | MemoryType::RESERVED => MemoryMapType::Device,
        MemoryType::RUNTIME_SERVICES_CODE
        | MemoryType::UNUSABLE
        | MemoryType::PAL_CODE => MemoryMapType::Reserved,
        // Preserve the existing policy for loader/MMIO/unknown types.
        _ => MemoryMapType::Device,
    }
}
