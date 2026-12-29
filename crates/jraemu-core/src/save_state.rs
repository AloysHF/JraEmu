//! Versioned, checksummed save-state codec.
//!
//! Envelope: magic `JRASTAT` (8 bytes) + u32 version + u32 compressed length
//! + u32 CRC32 + LZ4 payload of a bincode-serialized snapshot.

use crc32fast::Hasher;
use serde::{Deserialize, Serialize};

/// Envelope magic.
pub const SAVE_MAGIC: &[u8; 8] = b"JRASTAT\0";
/// Current save-state version.
pub const SAVE_VERSION: u32 = 1;

/// Serializable machine snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub frame: u64,
    pub pc: u32,
    pub registers: Vec<u32>,
    pub screen_width: u32,
    pub screen_height: u32,
}

/// Serializes a snapshot to a checksummed byte envelope.
pub fn save(snapshot: &Snapshot) -> Result<Vec<u8>, String> {
    let plain = bincode::serialize(snapshot).map_err(|e| e.to_string())?;
    let compressed = lz4_flex::block::compress_prepend_size(&plain);
    let mut hasher = Hasher::new();
    hasher.update(&compressed);
    let crc = hasher.finalize();

    let mut out = Vec::with_capacity(8 + 4 + 4 + 4 + compressed.len());
    out.extend_from_slice(SAVE_MAGIC);
    out.extend_from_slice(&SAVE_VERSION.to_le_bytes());
    out.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&compressed);
    Ok(out)
}

/// Loads and validates a snapshot envelope.
pub fn load(data: &[u8]) -> Result<Snapshot, String> {
    const HEADER: usize = 8 + 4 + 4 + 4;
    if data.len() < HEADER {
        return Err("save state too short".into());
    }
    if &data[..8] != SAVE_MAGIC {
        return Err("bad save-state magic".into());
    }
    let version = u32::from_le_bytes(data[8..12].try_into().unwrap());
    if version != SAVE_VERSION {
        return Err(format!("unsupported save-state version {version}"));
    }
    let len = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
    let crc = u32::from_le_bytes(data[16..20].try_into().unwrap());
    if data.len() < HEADER + len {
        return Err("truncated save state".into());
    }
    let compressed = &data[HEADER..HEADER + len];
    let mut hasher = Hasher::new();
    hasher.update(compressed);
    if hasher.finalize() != crc {
        return Err("save-state checksum mismatch".into());
    }
    let plain = lz4_flex::block::decompress_size_prepended(compressed)
        .map_err(|e| format!("decompression failed: {e}"))?;
    bincode::deserialize(&plain).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_snapshot() {
        let snapshot = Snapshot {
            frame: 42,
            pc: 0x1000,
            registers: vec![1, 2, 3, 4],
            screen_width: 240,
            screen_height: 320,
        };
        let bytes = save(&snapshot).unwrap();
        assert_eq!(&bytes[..8], SAVE_MAGIC);
        assert_eq!(load(&bytes).unwrap(), snapshot);
    }

    #[test]
    fn detects_corruption() {
        let snapshot = Snapshot {
            frame: 1,
            pc: 0,
            registers: vec![],
            screen_width: 240,
            screen_height: 320,
        };
        let mut bytes = save(&snapshot).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xff;
        assert!(load(&bytes).is_err());
    }
}
