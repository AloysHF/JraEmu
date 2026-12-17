//! Version 0x1001 signature metadata. Parsing does not authenticate a module.

use crate::error::{JraError, Result};

pub const SIG_HEADER: u16 = 0x1001;
pub const DIGEST_LEN: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SigEntry {
    pub name: String,
    pub digest: [u8; DIGEST_LEN],
}

#[derive(Debug, Clone)]
pub struct SignatureFile {
    pub header: u16,
    /// Application ID used by the loader as the apple_data key.
    pub key: u32,
    pub entries: Vec<SigEntry>,
    pub raw: Vec<u8>,
}

fn invalid() -> JraError {
    JraError::InvalidContainer("malformed signature record".into())
}

fn take<'a>(data: &mut &'a [u8], len: usize) -> Result<&'a [u8]> {
    let (value, tail) = data.split_at_checked(len).ok_or_else(invalid)?;
    *data = tail;
    Ok(value)
}

fn short_field<'a>(data: &mut &'a [u8]) -> Result<&'a [u8]> {
    let len = take(data, 1)?[0];
    take(data, len.into())
}

fn signature<'a>(data: &mut &'a [u8]) -> Result<&'a [u8]> {
    let size = u16::from_le_bytes(take(data, 2)?.try_into().unwrap());
    take(data, size.into())
}

impl SignatureFile {
    pub fn is_signature(data: &[u8]) -> bool {
        data.starts_with(&SIG_HEADER.to_le_bytes())
    }

    /// Read just the fixed ten-byte prefix, without requiring the variable records.
    pub fn header_key(data: &[u8]) -> Result<u32> {
        if !Self::is_signature(data) {
            return Err(JraError::InvalidContainer(
                "unexpected signature version".into(),
            ));
        }
        Ok(u32::from_le_bytes(
            data.get(6..10).ok_or_else(invalid)?.try_into().unwrap(),
        ))
    }

    pub fn parse(data: &[u8]) -> Result<Self> {
        let key = Self::header_key(data)?;
        let end = u32::from_le_bytes(data[2..6].try_into().unwrap()) as usize;
        // The word at +2 points to the final length-prefixed signature.
        let mut records = data.get(14..end).ok_or_else(invalid)?;
        short_field(&mut records)?; // Optional device identifier.
        let count = take(&mut records, 1)?[0];
        let mut entries = Vec::new();
        for _ in 0..count {
            let name = short_field(&mut records)?;
            let name = std::str::from_utf8(name)
                .map_err(|_| invalid())?
                .trim_end_matches('\0')
                .to_owned();
            let digest = signature(&mut records)?.try_into().map_err(|_| invalid())?;
            entries.push(SigEntry { name, digest });
        }
        let mut tail = &data[end..];
        if !records.is_empty() || signature(&mut tail)?.is_empty() || !tail.is_empty() {
            return Err(invalid());
        }
        Ok(Self {
            header: SIG_HEADER,
            key,
            entries,
            raw: data.to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_little_endian_header() {
        let data = [1, 16, 0, 0, 0, 0, 0x78, 0x56, 0x34, 0x12];
        assert_eq!(SignatureFile::header_key(&data).unwrap(), 0x12345678);
        assert!(!SignatureFile::is_signature(&[16, 1]));
        assert!(SignatureFile::header_key(&data[..9]).is_err());
        assert!(SignatureFile::parse(&data).is_err());
    }

    #[test]
    fn bounded_records() {
        let mut data = vec![1, 16, 0, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0, 2, 65, 0, 1, 7];
        data.extend_from_slice(b"x.bin\0\0");
        data.extend([64, 0]);
        data.extend([0xa5; 64]);
        let end = data.len() as u32;
        data[2..6].copy_from_slice(&end.to_le_bytes());
        data.extend([64, 0]);
        data.extend([0x33; 64]);
        let sig = SignatureFile::parse(&data).unwrap();
        assert_eq!(sig.key, 7);
        assert_eq!(sig.entries[0].name, "x.bin");
        assert_eq!(sig.entries[0].digest, [0xa5; 64]);
        for n in 0..data.len() {
            assert!(SignatureFile::parse(&data[..n]).is_err());
        }
        data[2] += 1;
        assert!(SignatureFile::parse(&data).is_err());
    }
}
