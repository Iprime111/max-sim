use isa_core::{Address, Hart, RawInstruction, SizeType};

use thiserror::Error;

use crate::{LoadedBinary, Section};
use crate::raw::RawBinaryHeaderError::{CdataSizeTooBig, CodeSizeTooBig, DataSizeTooBig, EmptyCdataHasNonZeroSize, EmptyDataHasNonZeroSize, InvalidCodeSize, InvalidMagic};

pub type Magic = [u8; 4];

#[derive(Debug, Clone)]
#[repr(C)]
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
        "code_sz ({0:#06x}) is greater than cdata - {entry_point:#06x} ({1:#06x})",
        entry_point = Hart::ENTRY_POINT
    )]
    CodeSizeTooBig(SizeType, SizeType),
    #[error("cdata_sz ({0:#06x}) is greater than smc - cdata ({1:#06x})")]
    CdataSizeTooBig(SizeType, SizeType),
    #[error("data_sz ({0:#06x}) is greater than mem - data ({1:#06x})")]
    DataSizeTooBig(SizeType, SizeType),
}

impl RawBinaryHeader {
    const CODE_ALIGNMENT: SizeType = size_of::<RawInstruction>() as SizeType;

    pub const HEADER_SIZE: usize = size_of::<Self>();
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
        let mut res: Self = Self {
            magic: Self::VALID_MAGIC,
            code_sz: 0,
            cdata: 0,
            cdata_sz: 0,
            smc: 0,
            data: 0,
            data_sz: 0,
            mem: 0,
            dbg_sz: 0,
        };

        unsafe {
            let dst_ptr = (&mut res as *mut Self).cast::<u8>();
            let src_ptr = bytes.as_ptr();
            std::ptr::copy_nonoverlapping(src_ptr, dst_ptr, Self::HEADER_SIZE);
        }
        
        res.validate()       
    }

    pub fn bytes(&self) -> [u8; Self::HEADER_SIZE] {
        let mut res: [u8; Self::HEADER_SIZE] = [0; Self::HEADER_SIZE];

        unsafe {
            let dst_ptr = &mut res as *mut u8;
            let src_ptr = (self as *const Self).cast::<u8>();
            std::ptr::copy_nonoverlapping(src_ptr, dst_ptr, Self::HEADER_SIZE);
        }
        
        res
    }
    
    pub fn validate(self) -> Result<Self, RawBinaryHeaderError> {
        if self.magic != Self::VALID_MAGIC {
            return Err(InvalidMagic(self.magic));
        }

        if self.code_sz == 0 || self.code_sz % Self::CODE_ALIGNMENT != 0 {
            return Err(InvalidCodeSize(self.code_sz));
        }

        if self.cdata == 0 && self.cdata_sz != 0 {
            return Err(EmptyCdataHasNonZeroSize(self.cdata_sz));
        }
        
        if self.data == 0 && self.data_sz != 0 {
            return Err(EmptyDataHasNonZeroSize(self.data_sz));
        }

        if self.cdata != 0 {
            let code_capacity = self.cdata.saturating_sub(Hart::ENTRY_POINT);
            if self.code_sz > code_capacity {
                return Err(CodeSizeTooBig(self.code_sz, code_capacity));
            }

            let cdata_capacity = self.smc.saturating_sub(self.cdata);
            if self.cdata_sz > cdata_capacity {
                return Err(CdataSizeTooBig(self.cdata_sz, cdata_capacity));
            }
        }

        if self.data != 0 {
            let data_capacity = self.mem.saturating_sub(self.data);
            if self.data_sz > data_capacity {
                return Err(DataSizeTooBig(self.data_sz, data_capacity));
            }
        }

        Ok(self)
    }
}
