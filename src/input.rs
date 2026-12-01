use crate::{Error, Result};
use std::io::{Cursor, Read, Seek, SeekFrom};

pub(crate) enum Input {
    Bytes(Cursor<Vec<u8>>),
    Spool(tempfile::NamedTempFile),
}

impl Input {
    pub fn spool(reader: impl Read, maximum: u64) -> Result<Self> {
        Ok(Self::Spool(spool(reader, maximum)?))
    }
    pub fn len(&self) -> Result<u64> {
        Ok(match self {
            Self::Bytes(bytes) => bytes.get_ref().len() as u64,
            Self::Spool(file) => file.as_file().metadata()?.len(),
        })
    }
    pub fn mime(&mut self) -> Result<String> {
        self.rewind()?;
        let mut signature = Vec::new();
        self.take(64 * 1024).read_to_end(&mut signature)?;
        self.rewind()?;
        Ok(file_format::FileFormat::from_bytes(&signature)
            .media_type()
            .into())
    }
}
impl Read for Input {
    fn read(&mut self, output: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Bytes(bytes) => bytes.read(output),
            Self::Spool(file) => file.read(output),
        }
    }
}
impl Seek for Input {
    fn seek(&mut self, position: SeekFrom) -> std::io::Result<u64> {
        match self {
            Self::Bytes(bytes) => bytes.seek(position),
            Self::Spool(file) => file.seek(position),
        }
    }
}

pub(crate) fn spool(reader: impl Read, maximum: u64) -> Result<tempfile::NamedTempFile> {
    let mut temporary = tempfile::NamedTempFile::new()?;
    let size = std::io::copy(&mut reader.take(maximum.saturating_add(1)), &mut temporary)?;
    if size > maximum {
        return Err(Error::TooBig {
            actual: size,
            maximum,
        });
    }
    temporary.rewind()?;
    Ok(temporary)
}
