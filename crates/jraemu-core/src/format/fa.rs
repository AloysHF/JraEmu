//! Big-endian FA1CE101 module bundles. Checksums cover encoded bytes.
//! These checks detect corruption, not authenticity.

use super::eda::byte_sum;
use crate::error::{JraError, Result};

pub const MAGIC: [u8; 4] = [0xfa, 0x1c, 0xe1, 1];

#[derive(Debug)]
pub struct Bundle<'a> {
    pub name: &'a [u8],
    /// Three big-endian words between the name and the member count.
    pub unknown: [u32; 3],
    /// Verified and XOR-decoded members in directory order.
    pub members: Vec<Vec<u8>>,
}

fn invalid() -> JraError {
    JraError::InvalidContainer("invalid FA1CE101 length or count".into())
}

fn take<'a>(data: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    let (head, tail) = data.split_at_checked(n).ok_or_else(invalid)?;
    *data = tail;
    Ok(head)
}

fn word(data: &mut &[u8]) -> Result<u32> {
    Ok(u32::from_be_bytes(take(data, 4)?.try_into().unwrap()))
}

// The two passes deliberately skip the last complete window and ignore
// bytes beyond the last aligned word.
fn checksum(data: &[u8]) -> [u8; 8] {
    let n = data.len() & !3;
    let permute = |b: &[u8]| u32::from_be_bytes([b[2], b[0], b[1], b[3]]);
    let mut xor = 0;
    for i in (0..n.saturating_sub(4)).step_by(5) {
        xor ^= permute(&data[i..]);
    }
    let mut sum = 0u32;
    for b in data[..n].windows(9) {
        let other = u32::from_be_bytes([b[5], b[7], b[4], b[6]]);
        sum = sum.wrapping_add(permute(b) ^ other);
    }
    ((u64::from(xor) << 32) | u64::from(sum)).to_be_bytes()
}

fn checked_record<'a>(data: &mut &'a [u8], size: usize) -> Result<&'a [u8]> {
    let mut record = take(data, size)?;
    let expected = take(&mut record, 8)?;
    if checksum(record) != expected {
        return Err(JraError::InvalidContainer(
            "FA1CE101 checksum mismatch".into(),
        ));
    }
    Ok(record)
}

pub(super) fn decode_payload(data: &[u8]) -> Result<Vec<u8>> {
    let size = u32::try_from(data.len()).map_err(|_| invalid())?;
    let &[a, b, c, d, ..] = data else {
        return Err(invalid());
    };
    let first = byte_sum(size);
    let second = first
        .wrapping_add(a)
        .wrapping_add(b.wrapping_mul(c))
        .wrapping_add(d);
    let second = if second == 0 { 0x9a } else { second };
    let mut result = data.to_vec();
    let (head, tail) = result.split_at_mut(data.len().min(1024));
    for b in head {
        *b ^= first;
    }
    for b in tail {
        *b ^= second;
    }
    Ok(result)
}

impl<'a> Bundle<'a> {
    pub fn parse(mut data: &'a [u8]) -> Result<Self> {
        if take(&mut data, 4)? != MAGIC {
            return Err(JraError::InvalidContainer("bad FA1CE101 magic".into()));
        }
        let len = word(&mut data)? as usize;
        let mut header = checked_record(&mut data, len)?;
        let name_len = word(&mut header)? as usize;
        let name = take(&mut header, name_len)?;
        let unknown = [word(&mut header)?, word(&mut header)?, word(&mut header)?];
        let count = word(&mut header)? as usize;
        if count.checked_mul(4) != Some(header.len()) {
            return Err(invalid());
        }
        let mut members = Vec::new();
        for _ in 0..count {
            let size = word(&mut header)? as usize;
            let mut entry = checked_record(&mut data, size)?;
            let payload = word(&mut entry)? as usize;
            if payload != entry.len() {
                return Err(invalid());
            }
            members.push(decode_payload(entry)?);
        }
        if !data.is_empty() {
            return Err(invalid());
        }
        Ok(Self {
            name,
            unknown,
            members,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_permutations_and_bounds() {
        let data: Vec<_> = (0..24).collect();
        assert_eq!(checksum(&data), 0x18001c14b110b0b0u64.to_be_bytes());
    }

    #[test]
    fn parses_and_checks_both_records() {
        let mut header = vec![0, 0, 0, 1, b'x'];
        for v in [1u32, 2, 3, 1, 20] {
            header.extend(v.to_be_bytes());
        }
        let mut data = MAGIC.to_vec();
        data.extend(((header.len() + 8) as u32).to_be_bytes());
        let member = [0, 0, 0, 8, 9, 8, 8, 8, 8, 8, 8, 8];
        data.extend(checksum(&header));
        data.extend(header);
        data.extend(checksum(&member));
        data.extend(member);
        let parsed = Bundle::parse(&data).unwrap();
        assert_eq!(parsed.name, b"x");
        assert_eq!(parsed.unknown, [1, 2, 3]);
        assert_eq!(parsed.members[0], [1, 0, 0, 0, 0, 0, 0, 0]);
        for n in 0..data.len() {
            assert!(Bundle::parse(&data[..n]).is_err());
        }
        for pos in [4, 8, 41, 49] {
            data[pos] ^= 1;
            assert!(Bundle::parse(&data).is_err());
            data[pos] ^= 1;
        }
    }

    #[test]
    fn changes_mask_after_first_kibibyte() {
        let mut data = vec![0; 1025];
        data[..4].copy_from_slice(&[1, 2, 3, 4]);
        assert_eq!(&decode_payload(&data).unwrap()[1023..], &[5, 16]);
        data[0] = 241;
        assert_eq!(decode_payload(&data).unwrap()[1024], 0x9a);
    }
}
