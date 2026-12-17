//! `.aif` application manifest parser.
//!
//! The manifest is a small TLV-like structure. The four-byte magic is
//! `aif\x10`. Numeric fields (screen flags, version tags) and a set of
//! length-prefixed strings (application name, entry point, icon, version)
//! have been observed directly in corpus samples.
//!
//! The exact semantics of every numeric field are still under study. This
//! parser therefore performs a tolerant scan: it extracts what is verifiable
//! (magic, version byte, printable strings, and the observed TLV records)
//! and preserves unknown bytes instead of guessing their meaning.

use crate::error::{JraError, Result};

/// Magic prefix of every `.aif` manifest.
pub const AIF_MAGIC: &[u8; 3] = b"aif";
/// Minimum plausible manifest size (magic + version + one record).
const MIN_MANIFEST_LEN: usize = 8;
/// Maximum accepted TLV payload length; real values are file names and versions.
const MAX_TLV_LEN: usize = 256;

/// A single observed TLV record from the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AifValue {
    /// Raw tag word read little-endian.
    pub tag: u32,
    /// Decoded printable payload, when the bytes are printable ASCII.
    pub text: Option<String>,
    /// Raw payload bytes.
    pub bytes: Vec<u8>,
}

impl AifValue {
    /// Returns the decoded text when the payload was printable.
    pub fn as_str(&self) -> Option<&str> {
        self.text.as_deref()
    }
}

/// Parsed `.aif` application manifest.
#[derive(Debug, Clone)]
pub struct AifManifest {
    /// Version byte following the magic (`0x10` in all observed samples).
    pub version: u8,
    /// Application name (first printable run after the header).
    pub name: String,
    /// Entry point file name, e.g. `game.bin`.
    pub entry_point: Option<String>,
    /// Icon file name, e.g. `icon.png`.
    pub icon: Option<String>,
    /// Human-readable version string, e.g. `1.00.00`.
    pub version_string: Option<String>,
    /// Ten-byte application identifier observed after the name field.
    pub id_hash: Option<[u8; 10]>,
    /// All TLV records found by the tolerant scan.
    pub values: Vec<AifValue>,
    /// Original bytes, retained for tools and future format work.
    pub raw: Vec<u8>,
}

impl AifManifest {
    /// Parses a manifest from raw bytes.
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < MIN_MANIFEST_LEN {
            return Err(JraError::InvalidManifest(format!(
                "manifest too short: {} bytes",
                data.len()
            )));
        }
        if &data[0..3] != AIF_MAGIC {
            return Err(JraError::InvalidManifest(format!(
                "bad magic: {:02x?}",
                &data[0..4]
            )));
        }

        let version = data[3];
        let values = scan_tlv_records(data);
        let name = find_name(data).unwrap_or_default();

        let strings: Vec<&str> = values.iter().filter_map(|v| v.as_str()).collect();
        let entry_point = strings
            .iter()
            .copied()
            .find(|s| is_entry_point(s))
            .map(str::to_owned);
        let icon = strings
            .iter()
            .copied()
            .find(|s| s.to_ascii_lowercase().ends_with(".png"))
            .map(str::to_owned);
        let version_string = strings
            .iter()
            .copied()
            .find(|s| is_version_string(s))
            .map(str::to_owned);

        let id_hash = find_id_hash(data, &name);

        Ok(Self {
            version,
            name,
            entry_point,
            icon,
            version_string,
            id_hash,
            values,
            raw: data.to_vec(),
        })
    }

    /// Application ID in the observed 0x40 record immediately before tag 0x50.
    pub fn app_id(&self) -> Option<u32> {
        let record = self.raw.windows(16).find(|w| {
            w[..8] == [0x40, 0, 0, 0, 4, 0, 0, 0] && w[12..16] == 0x50u32.to_le_bytes()
        })?;
        Some(u32::from_le_bytes(record[8..12].try_into().unwrap()))
    }

    /// Parses a manifest from a file path.
    pub fn from_path(path: &std::path::Path) -> Result<Self> {
        Self::parse(&std::fs::read(path)?)
    }

    /// Returns a short human-readable summary.
    pub fn summary(&self) -> String {
        format!(
            "aif v{:#04x} name={:?} entry={:?} icon={:?} version={:?}",
            self.version, self.name, self.entry_point, self.icon, self.version_string
        )
    }
}

/// Scans for `[u32 LE tag][u32 LE len][payload]` records whose payload is
/// printable ASCII. Unknown regions are skipped one byte at a time so that
/// partially documented manifest variants still yield useful fields.
fn scan_tlv_records(data: &[u8]) -> Vec<AifValue> {
    let mut out = Vec::new();
    let mut pos = MIN_MANIFEST_LEN.saturating_sub(4);
    while pos + 8 <= data.len() {
        let tag = u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
        let len = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
            as usize;
        if (1..=MAX_TLV_LEN).contains(&len) && pos + 8 + len <= data.len() {
            let payload = &data[pos + 8..pos + 8 + len];
            if let Some(text) = printable_ascii(payload) {
                out.push(AifValue {
                    tag,
                    text: Some(text),
                    bytes: payload.to_vec(),
                });
                pos += 8 + len;
                continue;
            }
        }
        pos += 1;
    }
    out
}

/// Finds the application name as the first printable ASCII run of at least
/// three characters after the header region.
fn find_name(data: &[u8]) -> Option<String> {
    let start = MIN_MANIFEST_LEN;
    let mut pos = start;
    while pos < data.len() {
        if data[pos].is_ascii_alphanumeric() || data[pos] == b'_' {
            let begin = pos;
            while pos < data.len()
                && (data[pos].is_ascii_alphanumeric()
                    || data[pos] == b'_'
                    || data[pos] == b'.'
                    || data[pos] == b'-')
            {
                pos += 1;
            }
            if pos - begin >= 3 {
                return Some(String::from_utf8_lossy(&data[begin..pos]).into_owned());
            }
        } else {
            pos += 1;
        }
    }
    None
}

/// Locates the ten-byte identifier that follows the name field in observed
/// manifests by looking for a `u32 == 10` length marker and validating that
/// the following bytes are non-printable (a hash rather than text).
fn find_id_hash(data: &[u8], name: &str) -> Option<[u8; 10]> {
    let name_end = data
        .windows(name.len())
        .position(|w| w == name.as_bytes())
        .map(|p| p + name.len())?;
    let mut pos = name_end;
    while pos + 14 <= data.len() {
        let len = u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
        if len == 10 {
            let mut hash = [0u8; 10];
            hash.copy_from_slice(&data[pos + 4..pos + 14]);
            if hash.iter().any(|b| *b >= 0x80) {
                return Some(hash);
            }
        }
        pos += 1;
    }
    None
}

fn printable_ascii(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || bytes.iter().any(|b| !b.is_ascii_graphic() && *b != b' ') {
        return None;
    }
    Some(String::from_utf8_lossy(bytes).into_owned())
}

fn is_entry_point(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    [".bin", ".eda", ".dll", ".jar"]
        .iter()
        .any(|e| lower.ends_with(e))
}

fn is_version_string(s: &str) -> bool {
    let mut parts = s.split('.');
    parts
        .next()
        .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        && parts
            .next()
            .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        && parts
            .next()
            .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        && parts.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bytes of `abook/abook.aif` from the compatibility corpus.
    const ABOOK_AIF: &[u8] = &[
        0x61, 0x69, 0x66, 0x10, 0x00, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, b'a', b'b', b'o', b'o',
        b'k', 0x20, 0x00, 0x00, 0x00, 0x0a, 0x00, 0x00, 0x00, 0xf0, 0x58, 0x72, 0x82, 0x45, 0x00,
        0x66, 0x4e, 0x93, 0x5e, 0x30, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00,
        0x00, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x0b, 0x00, 0x00, 0x03,
        0x50, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, b'g', b'a', b'm', b'e', b'.', b'b', b'i',
        b'n', 0x60, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, b'i', b'c', b'o', b'n', b'.', b'p',
        b'n', b'g', 0x70, 0x00, 0x00, 0x00, 0x07, 0x00, 0x00, 0x00, b'1', b'.', b'0', b'0', b'.',
        b'0', b'0', 0x80, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00,
    ];

    #[test]
    fn parses_abook_manifest() {
        let m = AifManifest::parse(ABOOK_AIF).expect("manifest must parse");
        assert_eq!(m.version, 0x10);
        assert_eq!(m.name, "abook");
        assert_eq!(m.entry_point.as_deref(), Some("game.bin"));
        assert_eq!(m.icon.as_deref(), Some("icon.png"));
        assert_eq!(m.version_string.as_deref(), Some("1.00.00"));
        assert_eq!(
            m.id_hash,
            Some([0xf0, 0x58, 0x72, 0x82, 0x45, 0x00, 0x66, 0x4e, 0x93, 0x5e])
        );
    }

    #[test]
    fn rejects_bad_magic() {
        let err = AifManifest::parse(b"nope\x10\x00\x00\x00").unwrap_err();
        assert!(matches!(err, JraError::InvalidManifest(_)));
    }

    #[test]
    fn records_entry_icon_and_version() {
        let m = AifManifest::parse(ABOOK_AIF).unwrap();
        let texts: Vec<&str> = m.values.iter().filter_map(|v| v.as_str()).collect();
        assert!(texts.contains(&"game.bin"));
        assert!(texts.contains(&"icon.png"));
        assert!(texts.contains(&"1.00.00"));
    }
}
