use std::path::{Path, PathBuf};

use isa_core::{Address, RawInstruction, SizeType};
use thiserror::Error;
use tokio::io::AsyncReadExt;

use crate::{
    binary::LoaderError::{FileReadError, FileTooSmall, InvalidHeader}, raw::{RawBinaryHeader, RawBinaryHeaderError},
};

pub trait Section {
    type Data;
    fn size(&self) -> SizeType;
    fn data(&self) -> &[Self::Data];
}

struct CodeSection {
    instrs: Vec<RawInstruction>,
}

impl Section for CodeSection {
    type Data = RawInstruction;

    fn size(&self) -> SizeType {
        SizeType::try_from(self.instrs.len() * size_of::<Self::Data>())
            .expect("code section size exceeds u16 limit")
    }

    fn data(&self) -> &[Self::Data] {
        &self.instrs
    }
}

struct DataSection {
    bytes: Vec<u8>,
}

impl Section for DataSection {
    type Data = u8;

    fn size(&self) -> SizeType {
        SizeType::try_from(self.bytes.len()).expect("data section size exceeds u16 limit")
    }

    fn data(&self) -> &[Self::Data] {
        &self.bytes
    }
}

pub struct LoadedBinary {
    pub code: CodeSection,
    pub cdata: DataSection,
    pub data: DataSection,
    pub dbg: DataSection,

    cdata_addr: Address,
    smc_addr: Address,
    data_addr: Address,
    mem_addr: Address,
}

impl LoadedBinary {
    pub fn cdata_addr(&self) -> Address {
        self.cdata_addr
    }

    pub fn smc_addr(&self) -> Address {
        self.smc_addr
    }

    pub fn data_addr(&self) -> Address {
        self.data_addr
    }

    pub fn mem_addr(&self) -> Address {
        self.mem_addr
    }
}

pub struct BinaryLoader {
    path: PathBuf,
}

#[derive(Error, Debug)]
pub enum LoaderError {
    #[error("file reading failed: {0}")]
    FileReadError(#[from] std::io::Error),
    #[error("file size ({:x}) is less than header size ({:x})", .0, RawBinaryHeader::HEADER_SIZE)]
    FileTooSmall(usize),
    #[error("file header is invalid: {0}")]
    InvalidHeader(RawBinaryHeaderError),
}

impl BinaryLoader {
    pub async fn load(&self) -> Result<LoadedBinary, LoaderError> {
        let path_ref: &Path = self.path.as_ref();
        let file_content = tokio::fs::read(path_ref)
            .await
            .map_err(|e| FileReadError(e))?;

        let header = RawBinaryHeader::from_bytes(
            file_content
                .first_chunk()
                .ok_or(FileTooSmall(file_content.len()))?,
        ).map_err(|e| InvalidHeader(e))?;

        Ok(LoadedBinary {
            code: todo!(),
            cdata: todo!(),
            data: todo!(),
            dbg: todo!(),
            cdata_addr: header.cdata,
            smc_addr: header.smc,
            data_addr: header.data,
            mem_addr: header.mem,
        })
    }
}

