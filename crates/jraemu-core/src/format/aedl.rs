//! AEDL resource container recognizer.
//!
//! `AEDL` (`41 45 44 4c`) is the magic of a private bitmap/font resource
//! container used by the apple platform (e.g. `SxImage/tdeng.res`, and some
//! `.dll` modules). The internal layout is still under study; this module
//! reports the header and provides deterministic entity detection without
//! inventing a resource schema.

use crate::error::{JraError, Result};

/// AEDL magic bytes.
pub const AEDL_MAGIC: &[u8; 4] = b"AEDL";

#[derive(Debug, Clone)]
pub struct AedlResource {
    pub length: usize,
    pub header: Vec<u8>,
    pub raw: Vec<u8>,
}

impl AedlResource {
    /// Header size that is retained for inspection (magic + following words).
    const HEADER_LEN: usize = 32;

    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < 4 || &data[..4] != AEDL_MAGIC {
            return Err(JraError::Unsupported("not an AEDL container".into()));
        }
        let header_len = Self::HEADER_LEN.min(data.len());
        Ok(Self {
            length: data.len(),
            header: data[..header_len].to_vec(),
            raw: data.to_vec(),
        })
    }

    pub fn is_aedl(data: &[u8]) -> bool {
        data.len() >= 4 && data[..4] == *AEDL_MAGIC
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_and_parses_header() {
        let data = b"AEDL\xda\xe2\xe8\x02";
        assert!(AedlResource::is_aedl(data));
        let r = AedlResource::parse(data).unwrap();
        assert_eq!(r.length, 8);
        assert_eq!(&r.header[..4], AEDL_MAGIC);
    }

    #[test]
    fn rejects_other_magic() {
        assert!(!AedlResource::is_aedl(b"JTCU"));
        assert!(AedlResource::parse(b"JTCU").is_err());
    }
}
