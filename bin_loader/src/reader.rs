use std::{io::Cursor, path::Path};

use isa_core::{Address, Memory, SizeType};
use thiserror::Error;
use tokio::{fs::File, io::AsyncReadExt};

use crate::{
    BinarySections, CodeSection, DataSection, LoadedBinary, RawBinaryHeaderError,
    UninitializedSection, raw::RawBinaryHeader,
};

pub struct BinaryReader<R> {
    stream: R,
}

#[derive(Error, Debug)]
pub enum BinaryReaderError {
    #[error("file reading failed: {0}")]
    FileReadError(#[from] std::io::Error),
    #[error("file size ({:x}) is less than header size ({:x})", .0, RawBinaryHeader::HEADER_SIZE)]
    FileTooSmall(usize),
    #[error("file header is invalid: {0}")]
    InvalidHeader(RawBinaryHeaderError),
}

impl<B: AsRef<[u8]> + Unpin> BinaryReader<Cursor<B>> {
    pub fn from_bytes(bytes: B) -> Self {
        Self {
            stream: Cursor::new(bytes),
        }
    }
}

impl BinaryReader<File> {
    pub async fn from_path(path: impl AsRef<Path>) -> Result<Self, BinaryReaderError> {
        Ok(Self {
            stream: File::open(path).await?,
        })
    }
}

impl<R: tokio::io::AsyncRead + Unpin> BinaryReader<R> {
    pub async fn load(mut self) -> Result<LoadedBinary, BinaryReaderError> {
        let mut header_bytes = [0; RawBinaryHeader::HEADER_SIZE];
        let mut remaining = header_bytes.as_mut_slice();
        while !remaining.is_empty() {
            if self.stream.read_buf(&mut remaining).await? == 0 {
                return Err(BinaryReaderError::FileTooSmall(
                    RawBinaryHeader::HEADER_SIZE - remaining.len(),
                ));
            }
        }
        let header =
            RawBinaryHeader::from_bytes(&header_bytes).map_err(BinaryReaderError::InvalidHeader)?;

        let smc_end = [header.data, header.mem]
            .into_iter()
            .find(|&addr| addr != 0)
            .unwrap_or(Memory::PERIPHERAL_START)
            .min(Memory::PERIPHERAL_START);

        let sections = BinarySections::new(
            CodeSection::from_validated_bytes(self.read_section(header.code_sz).await?),
            DataSection::from_bytes(header.cdata, &self.read_section(header.cdata_sz).await?),
            uninitialized_section(header.smc, smc_end),
            DataSection::from_bytes(header.data, &self.read_section(header.data_sz).await?),
            uninitialized_section(header.mem, Memory::PERIPHERAL_START),
            DataSection::from_bytes(0, &self.read_section(header.dbg_sz).await?),
        );

        Ok(LoadedBinary::new(sections))
    }

    async fn read_section(&mut self, size: SizeType) -> std::io::Result<Vec<u8>> {
        let mut bytes = vec![0; usize::from(size)];
        self.stream.read_exact(&mut bytes).await?;
        Ok(bytes)
    }
}

fn uninitialized_section(start: Address, end: Address) -> UninitializedSection {
    let size = if start == 0 {
        0
    } else {
        end.saturating_sub(start)
    };
    UninitializedSection::new(start, size)
}
