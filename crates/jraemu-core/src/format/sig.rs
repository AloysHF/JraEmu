//! `.sig` signature-file recognizer.
//!
//! Observed layout (e.g. `abook/abook.sig`): a `0x0110` header followed by
//! per-file entries of the form `{ name, 0x0000, 0x0040, 64-byte digest }`.
//! Signature verification is intentionally not performed: the platform key
//! material is not available. This module exposes structure for tools and
//! records what is verified versus assumed.

use crate::error::{JraError, Result};

/// Header word observed at the start of every `.sig` sample.
pub const SIG_HEADER: u16 = 0x0110;
/// Length of the digest stored per file entry.
pub const DIGEST_LEN: usize = 64;

/// One signed-file record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SigEntry {
    /// Name of the protected file.
    pub name: String,
    /// The 64-byte digest.
    pub digest: [u8; DIGEST_LEN],
}

/// Parsed signature manifest.
#[derive(Debug, Clone)]
pub struct SignatureFile {
    pub header: u16,
    pub entries: Vec<SigEntry>,
    pub raw: Vec<u8>,
}

impl SignatureFile {
    /// Parses a `.sig` file. Structural parsing succeeds even if individual
    /// records cannot be identified; in that case `entries` is empty.
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < 2 {
            return Err(JraError::InvalidContainer(
                "signature file too short".into(),
            ));
        }
        let header = u16::from_le_bytes([data[0], data[1]]);
        if header != SIG_HEADER {
            return Err(JraError::InvalidContainer(format!(
                "unexpected signature header {header:#06x}"
            )));
        }

        let entries = scan_entries(data);
        Ok(Self {
            header,
            entries,
            raw: data.to_vec(),
        })
    }

    /// Returns true when the bytes look like a signature file.
    pub fn is_signature(data: &[u8]) -> bool {
        data.len() >= 2 && u16::from_le_bytes([data[0], data[1]]) == SIG_HEADER
    }
}

/// Scans for filename strings followed by a `0x40` length marker and a
/// 64-byte digest. The scan is tolerant of the header's variable-sized fields.
fn scan_entries(data: &[u8]) -> Vec<SigEntry> {
    let mut out = Vec::new();
    let mut pos = 2usize;
    while pos < data.len() {
        let start = pos;
        while pos < data.len() && (data[pos].is_ascii_graphic() || data[pos] == b'.') {
            pos += 1;
        }
        if pos - start < 3 {
            pos = start + 1;
            continue;
        }
        let name = String::from_utf8_lossy(&data[start..pos]).into_owned();
        // Look ahead for the 0x40 marker within a short window.
        let mut marker = pos;
        let limit = (pos + 8).min(data.len());
        while marker < limit && data[marker] != 0x40 {
            marker += 1;
        }
        if marker + 1 + DIGEST_LEN <= data.len() && data[marker] == 0x40 {
            let mut digest = [0u8; DIGEST_LEN];
            digest.copy_from_slice(&data[marker + 1..marker + 1 + DIGEST_LEN]);
            out.push(SigEntry { name, digest });
            pos = marker + 1 + DIGEST_LEN;
        } else {
            pos = start + 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synthetic_signature() {
        let mut data = vec![0x10, 0x01, 0x00, 0x0b, 0x00];
        data.extend_from_slice(b"game.bin");
        data.extend_from_slice(&[0x00, 0x00, 0x40]);
        data.extend(std::iter::repeat_n(0xA5u8, DIGEST_LEN));
        let sig = SignatureFile::parse(&data).unwrap();
        assert_eq!(sig.header, SIG_HEADER);
        assert_eq!(sig.entries.len(), 1);
        assert_eq!(sig.entries[0].name, "game.bin");
        assert_eq!(sig.entries[0].digest[0], 0xA5);
    }

    #[test]
    fn recognizes_header() {
        assert!(SignatureFile::is_signature(&[0x10, 0x01]));
        assert!(!SignatureFile::is_signature(&[0x00, 0x00]));
    }
}
