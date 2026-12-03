use std::{io::Cursor, path::Path};

use isa_core::SizeType;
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
    #[error("file size ({:#06x}) is less than header size ({:#06x})", .0, RawBinaryHeader::HEADER_SIZE)]
    FileTooSmall(usize),
    #[error("file header is invalid: {0}")]
    InvalidHeader(RawBinaryHeaderError),
    #[error("unexpected bytes after the last declared section")]
    TrailingBytes,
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

        let sections = BinarySections::new(
            CodeSection::from_validated_bytes(
                self.read_section(header.code_sz).await?,
                header.code_sz,
            ),
            DataSection::from_bytes(header.cdata, &self.read_section(header.cdata_sz).await?),
            UninitializedSection::new(header.smc, 0),
            DataSection::from_bytes(header.data, &self.read_section(header.data_sz).await?),
            UninitializedSection::new(header.mem, 0),
            DataSection::from_bytes(0, &self.read_section(header.dbg_sz).await?),
        );

        let mut extra = [0];
        if self.stream.read(&mut extra).await? != 0 {
            return Err(BinaryReaderError::TrailingBytes);
        }

        Ok(LoadedBinary::new(sections))
    }

    async fn read_section(&mut self, size: SizeType) -> std::io::Result<Vec<u8>> {
        let mut bytes = vec![0; usize::from(size)];
        self.stream.read_exact(&mut bytes).await?;
        Ok(bytes)
    }
}
