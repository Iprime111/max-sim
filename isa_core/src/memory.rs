use std::{borrow::Borrow, cmp::Ordering, collections::BTreeSet, ops::Range};

use thiserror::Error;

use crate::{Address, Hart, RawInstruction, SizeType};

/// The slice returned by `data()` can be shorter than `size()`.
pub trait Section {
    type Data;
    fn vaddr(&self) -> Address;
    fn size(&self) -> SizeType;
    fn data(&self) -> &[Self::Data];
}

impl<S: Section + ?Sized> Section for &S {
    type Data = S::Data;

    fn vaddr(&self) -> Address {
        S::vaddr(self)
    }

    fn size(&self) -> SizeType {
        S::size(self)
    }

    fn data(&self) -> &[Self::Data] {
        S::data(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Permissions {
    pub read: bool,
    pub write: bool,
    pub execute: bool,
}

impl Permissions {
    fn allows(self, access: MemoryAccess) -> bool {
        match access {
            MemoryAccess::Read => self.read,
            MemoryAccess::Write => self.write,
            MemoryAccess::Execute => self.execute,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryAccess {
    Read,
    Write,
    Execute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MemoryError {
    #[error("invalid memory section start at {0:#06x}")]
    InvalidSectionStart(Address),
    #[error("section at {address:#06x} has {size} bytes for a {capacity}-byte range")]
    SectionTooLarge {
        address: Address,
        size: usize,
        capacity: usize,
    },
    #[error("section at {0:#06x} overlaps mapped memory")]
    OverlappingSection(Address),
    #[error("{access:?} access denied at {address:#06x}")]
    AccessDenied {
        address: Address,
        access: MemoryAccess,
    },
    #[error("peripheral memory is unavailable at {0:#06x}")]
    PeripheralUnavailable(Address),
    #[error("unaligned instruction address {0:#06x}")]
    UnalignedInstruction(Address),
}

struct Region {
    range: Range<usize>,
    permissions: Permissions,
}

impl Borrow<usize> for Region {
    fn borrow(&self) -> &usize {
        &self.range.start
    }
}

impl PartialEq for Region {
    fn eq(&self, other: &Self) -> bool {
        self.range.start == other.range.start
    }
}

impl Eq for Region {}

impl PartialOrd for Region {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Region {
    fn cmp(&self, other: &Self) -> Ordering {
        self.range.start.cmp(&other.range.start)
    }
}

pub struct Memory {
    bytes: Vec<u8>,
    regions: BTreeSet<Region>,
}

impl Default for Memory {
    fn default() -> Self {
        Self::new()
    }
}

impl Memory {
    pub const PERIPHERAL_START: Address = 0xf000;

    pub fn new() -> Self {
        Self {
            bytes: vec![0; Self::PERIPHERAL_START as usize],
            regions: BTreeSet::new(),
        }
    }

    pub fn load_section(
        &mut self,
        section: impl Section<Data = u8>,
        permissions: Permissions,
    ) -> Result<(), MemoryError> {
        let address = section.vaddr();
        let size = usize::from(section.size());
        let data = section.data();

        if !(Hart::ENTRY_POINT..Self::PERIPHERAL_START).contains(&address) {
            return Err(MemoryError::InvalidSectionStart(address));
        }

        let capacity = usize::from(Self::PERIPHERAL_START - address).min(size);
        let required = size.max(data.len());
        if required > capacity {
            return Err(MemoryError::SectionTooLarge {
                address,
                size: required,
                capacity,
            });
        }

        if size == 0 {
            return Ok(());
        }

        let start = usize::from(address);
        let range = start..start + size;
        let overlaps_previous = self
            .region_at_or_before(start)
            .is_some_and(|region| region.range.end > start);

        if overlaps_previous || self.regions.range(start..range.end).next().is_some() {
            return Err(MemoryError::OverlappingSection(address));
        }

        self.bytes[start..start + data.len()].copy_from_slice(data);
        self.regions.insert(Region { range, permissions });
        Ok(())
    }

    pub fn load_u16(&self, address: Address) -> Result<u16, MemoryError> {
        Ok(u16::from_be_bytes(
            self.read_bytes(address, MemoryAccess::Read)?,
        ))
    }

    pub fn store_u16(&mut self, address: Address, value: u16) -> Result<(), MemoryError> {
        let bytes = value.to_be_bytes();
        let range = self.check_access(address, bytes.len(), MemoryAccess::Write)?;
        self.bytes[range].copy_from_slice(&bytes);
        Ok(())
    }

    pub fn fetch_instruction(&self, pc: Address) -> Result<RawInstruction, MemoryError> {
        if !usize::from(pc).is_multiple_of(size_of::<RawInstruction>()) {
            return Err(MemoryError::UnalignedInstruction(pc));
        }

        Ok(RawInstruction::from_be_bytes(
            self.read_bytes(pc, MemoryAccess::Execute)?,
        ))
    }

    fn read_bytes<const N: usize>(
        &self,
        address: Address,
        access: MemoryAccess,
    ) -> Result<[u8; N], MemoryError> {
        let range = self.check_access(address, N, access)?;
        let mut bytes = [0; N];
        bytes.copy_from_slice(&self.bytes[range]);
        Ok(bytes)
    }

    fn check_access(
        &self,
        address: Address,
        width: usize,
        access: MemoryAccess,
    ) -> Result<Range<usize>, MemoryError> {
        let start = usize::from(address);
        let range = start..start + width;
        let first = self
            .region_at_or_before(start)
            .filter(|region| region.range.end > start)
            .map_or(start, |region| region.range.start);

        let mut covered = start;
        for region in self.regions.range(first..range.end) {
            if region.range.start > covered || !region.permissions.allows(access) {
                break;
            }
            covered = region.range.end;
        }

        if covered >= range.end {
            Ok(range)
        } else if covered >= usize::from(Self::PERIPHERAL_START) {
            Err(MemoryError::PeripheralUnavailable(covered as Address))
        } else {
            Err(MemoryError::AccessDenied {
                address: covered as Address,
                access,
            })
        }
    }

    fn region_at_or_before(&self, address: usize) -> Option<&Region> {
        self.regions.range(..=address).next_back()
    }
}
