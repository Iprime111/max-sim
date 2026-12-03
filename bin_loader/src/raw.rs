use isa_core::{Address, Hart, INSN_SIZE, Memory, SizeType};
use thiserror::Error;

use crate::{LoadedBinary, Section, binary::segment_capacities};

pub type Magic = [u8; 4];

#[derive(Debug, Clone)]
pub struct RawBinaryHeader {
    magic: Magic,
    pub code_sz: SizeType,
    pub cdata: Address,
    pub cdata_sz: SizeType,
    pub smc: Address,
    pub data: Address,
    pub data_sz: SizeType,
    pub mem: Address,
    pub dbg_sz: SizeType,
}

#[derive(Error, Debug)]
pub enum RawBinaryHeaderError {
    #[error("invalid magic: {0:?}")]
    InvalidMagic(Magic),
    #[error("invalid code size: {0:#06x}")]
    InvalidCodeSize(SizeType),
    #[error("empty cdata has non-zero size: {0:#06x}")]
    EmptyCdataHasNonZeroSize(SizeType),
    #[error("empty data has non-zero size: {0:#06x}")]
    EmptyDataHasNonZeroSize(SizeType),
    #[error(
        "segment start {address:#06x} must be greater than {previous:#06x} and below {limit:#06x}",
        limit = Memory::PERIPHERAL_START
    )]
    InvalidSegmentStart { address: Address, previous: Address },
    #[error("code_sz ({0:#06x}) exceeds code segment capacity ({1:#06x})")]
    CodeSizeTooBig(SizeType, SizeType),
    #[error("cdata_sz ({0:#06x}) exceeds CDATA segment capacity ({1:#06x})")]
    CdataSizeTooBig(SizeType, SizeType),
    #[error("data_sz ({0:#06x}) exceeds DATA segment capacity ({1:#06x})")]
    DataSizeTooBig(SizeType, SizeType),
}

impl RawBinaryHeader {
    // Toy1 magic followed by eight big-endian 16-bit fields.
    pub const HEADER_SIZE: usize = size_of::<Magic>() + 8 * size_of::<u16>();
    pub const VALID_MAGIC: Magic = *b"Toy1";

    pub fn from_binary(binary: &LoadedBinary) -> Result<Self, RawBinaryHeaderError> {
        let sections = binary.sections();
        Self {
            magic: Self::VALID_MAGIC,
            code_sz: sections.code().data().len() as SizeType,
            cdata: sections.cdata().vaddr(),
            cdata_sz: sections.cdata().data().len() as SizeType,
            smc: sections.smc().vaddr(),
            data: sections.data().vaddr(),
            data_sz: sections.data().data().len() as SizeType,
            mem: sections.mem().vaddr(),
            dbg_sz: sections.dbg().data().len() as SizeType,
        }
        .validate()
    }

    pub fn from_bytes(bytes: &[u8; Self::HEADER_SIZE]) -> Result<Self, RawBinaryHeaderError> {
        let [m0, m1, m2, m3, fields @ ..] = *bytes;
        let [code_sz, cdata, cdata_sz, smc, data, data_sz, mem, dbg_sz] =
            std::array::from_fn(|index| {
                let offset = index * 2;
                u16::from_be_bytes([fields[offset], fields[offset + 1]])
            });

        Self {
            magic: [m0, m1, m2, m3],
            code_sz,
            cdata,
            cdata_sz,
            smc,
            data,
            data_sz,
            mem,
            dbg_sz,
        }
        .validate()
    }

    pub fn bytes(&self) -> [u8; Self::HEADER_SIZE] {
        let mut bytes = [0; Self::HEADER_SIZE];
        bytes[..self.magic.len()].copy_from_slice(&self.magic);

        let fields = [
            self.code_sz,
            self.cdata,
            self.cdata_sz,
            self.smc,
            self.data,
            self.data_sz,
            self.mem,
            self.dbg_sz,
        ];
        for (slot, field) in bytes[self.magic.len()..].chunks_exact_mut(2).zip(fields) {
            slot.copy_from_slice(&field.to_be_bytes());
        }

        bytes
    }

    pub fn validate(self) -> Result<Self, RawBinaryHeaderError> {
        use RawBinaryHeaderError::*;

        if self.magic != Self::VALID_MAGIC {
            return Err(InvalidMagic(self.magic));
        }

        if self.code_sz == 0 || !self.code_sz.is_multiple_of(INSN_SIZE as SizeType) {
            return Err(InvalidCodeSize(self.code_sz));
        }

        if self.cdata == 0 && self.cdata_sz != 0 {
            return Err(EmptyCdataHasNonZeroSize(self.cdata_sz));
        }

        if self.data == 0 && self.data_sz != 0 {
            return Err(EmptyDataHasNonZeroSize(self.data_sz));
        }

        let starts = [Hart::ENTRY_POINT, self.cdata, self.smc, self.data, self.mem];
        let mut previous = Hart::ENTRY_POINT;

        // Filter non-necessary segments and check address ranges
        for address in starts.into_iter().skip(1).filter(|&address| address != 0) {
            if address <= previous || address >= Memory::PERIPHERAL_START {
                return Err(InvalidSegmentStart { address, previous });
            }
            previous = address;
        }

        let [code, cdata, _, data, _] = segment_capacities(starts).map(Option::unwrap_or_default);
        if self.code_sz > code {
            return Err(CodeSizeTooBig(self.code_sz, code));
        }
        if self.cdata_sz > cdata {
            return Err(CdataSizeTooBig(self.cdata_sz, cdata));
        }
        if self.data_sz > data {
            return Err(DataSizeTooBig(self.data_sz, data));
        }

        Ok(self)
    }
}
