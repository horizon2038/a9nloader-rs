//! Allocations made by this loader are private, regardless of their EFI type.
//! Firmware Reserved memory is not evidence of loader/kernel ownership.
use super::map::{MapError, MemoryMapEntry, MemoryMapType};

pub struct Reservations {
    entries: [MemoryMapEntry; 64],
    count: usize,
}

impl Reservations {
    pub const fn new() -> Self {
        Self {
            entries: [MemoryMapEntry::EMPTY; 64],
            count: 0,
        }
    }

    pub fn record(&mut self, start: usize, pages: usize) -> Result<(), MapError> {
        if start & 4095 != 0 || pages == 0 {
            return Err(MapError::InvalidRange);
        }
        let end = pages
            .checked_mul(4096)
            .and_then(|bytes| start.checked_add(bytes))
            .ok_or(MapError::InvalidRange)?;
        let mut index = 0;
        while index < self.count {
            let entry = self.entries[index];
            let entry_end = entry.physical_address_start + entry.page_count * 4096;
            if start < entry_end && entry.physical_address_start < end {
                return Err(MapError::Overlap);
            }
            if entry.physical_address_start >= end {
                break;
            }
            index += 1;
        }
        if self.count == self.entries.len() {
            return Err(MapError::Capacity);
        }
        self.entries.copy_within(index..self.count, index + 1);
        self.entries[index] = MemoryMapEntry {
            physical_address_start: start,
            page_count: pages,
            memory_type: MemoryMapType::Reserved,
        };
        self.count += 1;
        Ok(())
    }

    pub fn entries(&self) -> &[MemoryMapEntry] {
        &self.entries[..self.count]
    }
}
