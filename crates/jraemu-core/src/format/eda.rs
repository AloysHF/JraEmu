//! XOR decoding and native ARM module layouts shared by EDA, BIN and DLL files.

use crate::error::{JraError, Result};

pub const MAGIC: [u8; 4] = [0xff, 0xff, 0xff, 0x10];

pub(super) fn byte_sum(n: u32) -> u8 {
    n.to_le_bytes().into_iter().fold(0, u8::wrapping_add)
}

/// The secondary loader sums the bytes of the application ID and the file size.
pub fn xor_key(app_id: u32, size: u32) -> u8 {
    match byte_sum(app_id).wrapping_add(byte_sum(size)) {
        0 => 0xa9,
        k => k,
    }
}

/// Decode with the verified key derivation and reject unrecognized output.
pub fn decode(app_id: u32, data: &[u8]) -> Result<Vec<u8>> {
    let size = u32::try_from(data.len())
        .map_err(|_| JraError::Decode("EDA exceeds guest address space".into()))?;
    decode_with_key(data, xor_key(app_id, size))
}

/// Heuristic for standalone inspection when the application ID is unavailable.
/// Tied frequencies are ambiguous. A recognized prefix alone cannot prove correctness.
pub fn decode_by_frequency(data: &[u8]) -> Result<Vec<u8>> {
    let mut counts = [0usize; 256];
    for &b in data {
        counts[b as usize] += 1;
    }
    let max = counts.iter().max().unwrap();
    let mut keys = counts.iter().enumerate().filter(|(_, n)| *n == max);
    let key = keys.next().unwrap().0;
    if keys.next().is_some() {
        return Err(JraError::Decode("ambiguous EDA XOR key".into()));
    }
    decode_with_key(data, key as u8)
}

fn decode_with_key(data: &[u8], key: u8) -> Result<Vec<u8>> {
    let bytes: Vec<_> = data.iter().map(|b| b ^ key).collect();
    Module::parse(&bytes)?;
    Ok(bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// The host supplies the 0x94-byte initializer for FF FF FF 10.
    Packed,
    /// A compiled 0x98-byte ARM initializer precedes the body.
    Embedded,
    /// Entry at byte zero, without an identified relocation table.
    Bare,
}

/// Checked view of a decrypted module. All offsets are relative to the body.
#[derive(Debug)]
pub struct Module<'a> {
    layout: Layout,
    body: &'a [u8],
    offsets: &'a [u8],
    callback: u32,
}

fn word(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}

impl<'a> Module<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        let invalid = || JraError::InvalidContainer("invalid ARM module bounds".into());
        if data.len() < 4 || !data.len().is_multiple_of(4) {
            return Err(invalid());
        }
        let (layout, fields, start, span) = match word(data) {
            v if v == u32::from_le_bytes(MAGIC) => (Layout::Packed, 4, 20, 0x94),
            0xe92d41f0
                if data.get(4..12) == Some(&[0, 0x50, 0xa0, 0xe1, 0x70, 0, 0x9f, 0xe5])
                    && data.get(0x7c..0x80) == Some(&0xe12fff1cu32.to_le_bytes()) =>
            {
                (Layout::Embedded, 0x80, 0x98, 0x98)
            }
            0xe92d400e | 0xe92d401c | 0xe92d4038 | 0xe92d4070 | 0xe1a00001 => {
                return Ok(Self {
                    layout: Layout::Bare,
                    body: data,
                    offsets: &[],
                    callback: 0,
                })
            }
            v => {
                return Err(JraError::Unsupported(format!(
                    "unknown ARM module prefix {v:#010x}"
                )))
            }
        };
        let header = data.get(fields..fields + 16).ok_or_else(invalid)?;
        if word(header) != span {
            return Err(JraError::Unsupported(format!(
                "unexpected initializer size {:#x}",
                word(header)
            )));
        }
        let size = word(&header[4..]) as usize;
        let count = word(&header[8..]) as usize;
        let callback = word(&header[12..]);
        let (body, offsets) = data
            .get(start..)
            .and_then(|d| d.split_at_checked(size))
            .ok_or_else(invalid)?;
        if size < 4 || !size.is_multiple_of(4) || count.checked_mul(4) != Some(offsets.len()) {
            return Err(invalid());
        }
        let module = Self {
            layout,
            body,
            offsets,
            callback,
        };
        for off in module.relocations() {
            if !off.is_multiple_of(4) || off as usize > size - 4 {
                return Err(JraError::InvalidContainer(format!(
                    "bad relocation {off:#x}"
                )));
            }
        }
        Ok(module)
    }

    pub fn layout(&self) -> Layout {
        self.layout
    }

    pub fn body(&self) -> &'a [u8] {
        self.body
    }

    /// A nonzero offset is called with BX before transferring to the body.
    pub fn callback(&self) -> u32 {
        self.callback
    }

    pub fn relocations(&self) -> impl ExactSizeIterator<Item = u32> + '_ {
        self.offsets
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_and_recovers_xor() {
        let mut plain = vec![0; 32];
        plain[..4].copy_from_slice(&0xe92d400eu32.to_le_bytes());
        let encoded: Vec<_> = plain.iter().map(|b| b ^ 0x2a).collect();
        assert_eq!(decode(0x01020304, &encoded).unwrap(), plain);
        assert_eq!(decode_by_frequency(&encoded).unwrap(), plain);
        assert_eq!(xor_key(0xff, 1), 0xa9);
        assert!(decode_by_frequency(&[1, 2]).is_err());
        assert!(decode(0, &encoded).is_err());
    }

    #[test]
    fn rejects_truncated_and_misaligned_tables() {
        let mut data: Vec<_> = [u32::from_le_bytes(MAGIC), 0x94, 4, 1, 0, 0, 0]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        for n in 0..data.len() {
            assert!(Module::parse(&data[..n]).is_err());
        }
        assert!(Module::parse(&data).is_ok());
        for (at, val) in [(4, 0), (8, u32::MAX), (12, u32::MAX), (24, 1), (24, 4)] {
            let mut bad = data.clone();
            bad[at..at + 4].copy_from_slice(&val.to_le_bytes());
            assert!(Module::parse(&bad).is_err());
        }
        data.extend([0; 4]);
        assert!(Module::parse(&data).is_err());
    }
}
