use std::{io::Cursor, path::Path};

use isa_core::{Address, RawInstruction, SizeType};
use thiserror::Error;
use tokio::{
    fs::File,
    io::{AsyncRead, AsyncReadExt},
};

use crate::raw::{RawBinaryHeader, RawBinaryHeaderError};

pub trait Section {
    type Data;
    fn size(&self) -> SizeType;
    fn data(&self) -> &[Self::Data];
}

pub struct CodeSection {
    instrs: Vec<RawInstruction>,
}

impl CodeSection {
    fn from_bytes(bytes: &[u8]) -> Self {
        // The header validates the size and alignment before the section is read.
        SizeType::try_from(bytes.len()).expect("code section is too big");

        let (instructions, remainder) = bytes.as_chunks::<{ size_of::<RawInstruction>() }>();
        assert!(remainder.is_empty(), "wrong alignment");

        Self {
            instrs: instructions
                .iter()
                .copied()
                .map(RawInstruction::from_be_bytes)
                .collect(),
        }
    }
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

pub struct DataSection {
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

pub struct BinaryLoader<R> {
    stream: R,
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

impl<B: AsRef<[u8]> + Unpin> BinaryLoader<Cursor<B>> {
    pub fn from_bytes(bytes: B) -> Self {
        Self {
            stream: Cursor::new(bytes),
        }
    }
}

impl BinaryLoader<File> {
    pub async fn from_path(path: impl AsRef<Path>) -> Result<Self, LoaderError> {
        Ok(Self {
            stream: File::open(path).await?,
        })
    }
}

impl<R: AsyncRead + Unpin> BinaryLoader<R> {
    pub async fn load(mut self) -> Result<LoadedBinary, LoaderError> {
        let mut header_bytes = [0; RawBinaryHeader::HEADER_SIZE];
        let mut remaining = header_bytes.as_mut_slice();
        while !remaining.is_empty() {
            if self.stream.read_buf(&mut remaining).await? == 0 {
                return Err(LoaderError::FileTooSmall(
                    RawBinaryHeader::HEADER_SIZE - remaining.len(),
                ));
            }
        }
        let header =
            RawBinaryHeader::from_bytes(&header_bytes).map_err(LoaderError::InvalidHeader)?;

        let code = CodeSection::from_bytes(&self.read_section(header.code_sz).await?);
        let cdata = self.read_section(header.cdata_sz).await?;
        let data = self.read_section(header.data_sz).await?;
        let dbg = self.read_section(header.dbg_sz).await?;

        Ok(LoadedBinary {
            code,
            cdata: DataSection { bytes: cdata },
            data: DataSection { bytes: data },
            dbg: DataSection { bytes: dbg },
            cdata_addr: header.cdata,
            smc_addr: header.smc,
            data_addr: header.data,
            mem_addr: header.mem,
        })
    }

    async fn read_section(&mut self, size: SizeType) -> std::io::Result<Vec<u8>> {
        let mut bytes = vec![0; usize::from(size)];
        self.stream.read_exact(&mut bytes).await?;
        Ok(bytes)
    }
}
