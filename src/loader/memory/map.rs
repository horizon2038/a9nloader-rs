const PAGE_SIZE: usize = 4096;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryMapType {
    Free,
    Device,
    Reserved,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryMapEntry {
    pub physical_address_start: usize,
    pub page_count: usize,
    pub memory_type: MemoryMapType,
}

impl MemoryMapEntry {
    pub const EMPTY: Self = Self {
        physical_address_start: 0,
        page_count: 0,
        memory_type: MemoryMapType::Reserved,
    };

    fn end(self) -> Result<usize, MapError> {
        if self.physical_address_start % PAGE_SIZE != 0 {
            return Err(MapError::InvalidRange);
        }
        self.page_count
            .checked_mul(PAGE_SIZE)
            .and_then(|bytes| self.physical_address_start.checked_add(bytes))
            .ok_or(MapError::InvalidRange)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapError {
    InvalidRange,
    Overlap,
    Capacity,
}

// Input must be sorted by physical address. Reject overlaps rather than publishing
// conflicting Free/Device capabilities for the same physical memory.
pub fn build_memory_map(
    entries: impl IntoIterator<Item = MemoryMapEntry>,
    output: &mut [MemoryMapEntry],
    gap_limit: usize,
) -> Result<usize, MapError> {
    build_memory_map_excluding(entries, &[], output, gap_limit)
}

/// Preserve explicit loader allocations even when firmware coalesces an EFI
/// Reserved descriptor with its own adjacent reservation. Never infer private
/// ownership from an EFI type or a particular machine's physical address.
pub fn build_memory_map_excluding(
    entries: impl IntoIterator<Item = MemoryMapEntry>,
    owned: &[MemoryMapEntry],
    output: &mut [MemoryMapEntry],
    gap_limit: usize,
) -> Result<usize, MapError> {
    if gap_limit % PAGE_SIZE != 0 {
        return Err(MapError::InvalidRange);
    }
    let mut last_owned_end = 0;
    for entry in owned {
        if entry.page_count == 0 || entry.physical_address_start < last_owned_end {
            return Err(MapError::InvalidRange);
        }
        last_owned_end = entry.end()?;
    }
    let mut count = 0;
    let mut previous_end = None;
    for entry in entries {
        if entry.page_count == 0 {
            continue;
        }
        let end = entry.end()?;
        if let Some(start) = previous_end {
            if entry.physical_address_start < start {
                return Err(MapError::Overlap);
            }
            append_gap(
                output,
                &mut count,
                start,
                entry.physical_address_start,
                owned,
            )?;
        }
        append_excluding(output, &mut count, entry, owned)?;
        previous_end = Some(end);
    }
    let end = previous_end.ok_or(MapError::InvalidRange)?;
    if end < gap_limit {
        append_gap(output, &mut count, end, gap_limit, owned)?;
    }
    Ok(count)
}

/// Reserved entries carry no capabilities and the kernel skips them. Remove
/// them only AFTER gap construction; filtering EFI input first would turn
/// kernel/loader reservations into Device gaps. Never join across the holes.
/// The existing ABI has 128 Generic slots and at most eight pieces per entry.
/// Export one power-of-two range per slot: otherwise a coalesced firmware range
/// with more than eight set bits silently loses its tail in the kernel's bounded
/// split loop. Staging also prevents expanded output overwriting unread input.
pub fn export_memory_map(output: &mut [MemoryMapEntry], count: usize) -> Result<usize, MapError> {
    const GENERIC_SLOTS: usize = 128;
    if count > output.len() {
        return Err(MapError::InvalidRange);
    }
    let mut staged = [MemoryMapEntry::EMPTY; GENERIC_SLOTS];
    let mut used = 0;
    for index in 0..count {
        let entry = output[index];
        if entry.memory_type == MemoryMapType::Reserved || entry.page_count == 0 {
            continue;
        }
        entry.end()?;
        let pieces = entry.page_count.count_ones() as usize;
        if used + pieces > GENERIC_SLOTS.min(output.len()) {
            return Err(MapError::Capacity);
        }
        let mut start = entry.physical_address_start;
        let mut pages = entry.page_count;
        while pages != 0 {
            let piece = 1usize << (usize::BITS - 1 - pages.leading_zeros());
            staged[used] = MemoryMapEntry {
                physical_address_start: start,
                page_count: piece,
                memory_type: entry.memory_type,
            };
            used += 1;
            start += piece * PAGE_SIZE;
            pages -= piece;
        }
    }
    output[..used].copy_from_slice(&staged[..used]);
    output[used..count.max(used)].fill(MemoryMapEntry::EMPTY);
    Ok(used)
}

fn append_gap(
    output: &mut [MemoryMapEntry],
    count: &mut usize,
    start: usize,
    end: usize,
    owned: &[MemoryMapEntry],
) -> Result<(), MapError> {
    if start == end {
        return Ok(());
    }
    append_excluding(
        output,
        count,
        MemoryMapEntry {
            physical_address_start: start,
            page_count: (end - start) / PAGE_SIZE,
            memory_type: MemoryMapType::Device,
        },
        owned,
    )
}

fn append_excluding(
    output: &mut [MemoryMapEntry],
    count: &mut usize,
    entry: MemoryMapEntry,
    owned: &[MemoryMapEntry],
) -> Result<(), MapError> {
    let mut start = entry.physical_address_start;
    let end = entry.end()?;
    for reservation in owned {
        let reserved_end = reservation.end()?;
        if reserved_end <= start {
            continue;
        }
        if reservation.physical_address_start >= end {
            break;
        }
        if start < reservation.physical_address_start {
            append(
                output,
                count,
                MemoryMapEntry {
                    physical_address_start: start,
                    page_count: (reservation.physical_address_start - start) / PAGE_SIZE,
                    memory_type: entry.memory_type,
                },
            )?;
            start = reservation.physical_address_start;
        }
        let reserved_end = reserved_end.min(end);
        append(
            output,
            count,
            MemoryMapEntry {
                physical_address_start: start,
                page_count: (reserved_end - start) / PAGE_SIZE,
                memory_type: MemoryMapType::Reserved,
            },
        )?;
        start = reserved_end;
    }
    if start < end {
        append(
            output,
            count,
            MemoryMapEntry {
                physical_address_start: start,
                page_count: (end - start) / PAGE_SIZE,
                memory_type: entry.memory_type,
            },
        )?;
    }
    Ok(())
}

fn append(
    output: &mut [MemoryMapEntry],
    count: &mut usize,
    entry: MemoryMapEntry,
) -> Result<(), MapError> {
    if *count > 0 {
        let last = &mut output[*count - 1];
        if last.memory_type == entry.memory_type && last.end()? == entry.physical_address_start {
            last.page_count = last
                .page_count
                .checked_add(entry.page_count)
                .ok_or(MapError::InvalidRange)?;
            return Ok(());
        }
    }
    *output.get_mut(*count).ok_or(MapError::Capacity)? = entry;
    *count += 1;
    Ok(())
}
