use std::path::Path;

use thiserror::Error;
use tokio::{
    fs::File,
    io::{AsyncWrite, AsyncWriteExt},
};

use crate::{LoadedBinary, RawBinaryHeaderError, Section, raw::RawBinaryHeader};

pub struct BinaryWriter<W> {
    stream: W,
}

#[derive(Error, Debug)]
pub enum BinaryWriterError {
    #[error("binary writing failed: {0}")]
    FileWriteError(#[from] std::io::Error),
    #[error("file header is invalid: {0}")]
    InvalidHeader(#[from] RawBinaryHeaderError),
}

impl BinaryWriter<Vec<u8>> {
    pub fn to_bytes() -> Self {
        Self::new(Vec::new())
    }
}

impl BinaryWriter<File> {
    pub async fn from_path(path: impl AsRef<Path>) -> Result<Self, BinaryWriterError> {
        Ok(Self::new(File::create(path).await?))
    }
}

impl<W: AsyncWrite + Unpin> BinaryWriter<W> {
    pub fn new(stream: W) -> Self {
        Self { stream }
    }

    pub async fn save(mut self, binary: &LoadedBinary) -> Result<W, BinaryWriterError> {
        let header = RawBinaryHeader::from_binary(binary)?;
        let sections = binary.sections();

        self.stream.write_all(&header.bytes()).await?;
        self.stream.write_all(sections.code().data()).await?;
        self.stream.write_all(sections.cdata().data()).await?;
        self.stream.write_all(sections.data().data()).await?;
        self.stream.write_all(sections.dbg().data()).await?;
        self.stream.flush().await?;

        Ok(self.stream)
    }
}
