//! AEDL resource container recognizer.
//!
//! A module variant wraps obfuscated native code. Other resource layouts
//! remain unclassified.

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

    /// Decode only the variant whose payload validates as a packed module.
    pub fn decode_module(&self) -> Result<Vec<u8>> {
        let data = self
            .raw
            .strip_prefix(AEDL_MAGIC)
            .ok_or_else(|| JraError::Decode("missing AEDL prefix".into()))?;
        let decoded = super::fa::decode_payload(data)?;
        if super::eda::Module::parse(&decoded)?.layout() != super::eda::Layout::Packed {
            return Err(JraError::Unsupported("unrecognized AEDL payload".into()));
        }
        Ok(decoded)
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
    fn decodes_wrapped_module_only() {
        let mut bytes = AEDL_MAGIC.to_vec();
        let words = [
            u32::from_le_bytes(super::super::eda::MAGIC),
            0x94,
            4,
            0,
            0,
            0,
        ];
        let payload: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
        bytes.extend(payload.iter().map(|b| b ^ 24));
        assert_eq!(
            AedlResource::parse(&bytes)
                .unwrap()
                .decode_module()
                .unwrap(),
            payload
        );
        bytes[4] ^= 1;
        assert!(AedlResource::parse(&bytes)
            .unwrap()
            .decode_module()
            .is_err());
    }

    #[test]
    fn rejects_other_magic() {
        assert!(!AedlResource::is_aedl(b"JTCU"));
        assert!(AedlResource::parse(b"JTCU").is_err());
    }
}
