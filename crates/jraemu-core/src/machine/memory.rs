//! Checked little-endian bus. Data accesses are byte-addressed, including
//! unaligned words. Instruction fetches require natural alignment.
use crate::{JraError, Result};

struct Region {
    base: u32,
    bytes: Vec<u8>,
    writable: bool,
    executable: bool,
}

#[derive(Default)]
pub(super) struct Memory(Vec<Region>);

impl Memory {
    pub fn map(&mut self, base: u32, size: usize, writable: bool, executable: bool) -> Result<()> {
        let end = u64::from(base).saturating_add(size as u64);
        if size == 0
            || end > 1 << 32
            || self.0.iter().any(|r| {
                u64::from(r.base) < end
                    && u64::from(base) < u64::from(r.base) + r.bytes.len() as u64
            })
        {
            return Err(JraError::Memory {
                access: "map",
                address: base,
                size,
            });
        }
        self.0.push(Region {
            base,
            bytes: vec![0; size],
            writable,
            executable,
        });
        Ok(())
    }

    fn locate(&self, address: u32, size: usize, access: &'static str) -> Result<(usize, usize)> {
        for (i, r) in self.0.iter().enumerate() {
            let off = address.wrapping_sub(r.base) as usize;
            if off < r.bytes.len()
                && size <= r.bytes.len() - off
                && (access != "write" || r.writable)
                && (access != "fetch" || (r.executable && (address as usize).is_multiple_of(size)))
            {
                return Ok((i, off));
            }
        }
        Err(JraError::Memory {
            access,
            address,
            size,
        })
    }
    pub fn read(&self, a: u32, n: usize) -> Result<&[u8]> {
        let (i, o) = self.locate(a, n, "read")?;
        Ok(&self.0[i].bytes[o..o + n])
    }
    pub fn write(&mut self, a: u32, n: usize) -> Result<&mut [u8]> {
        let (i, o) = self.locate(a, n, "write")?;
        Ok(&mut self.0[i].bytes[o..o + n])
    }
    pub fn fetch(&self, pc: u32, thumb: bool) -> Result<u32> {
        let n = if thumb { 2 } else { 4 };
        let (i, o) = self.locate(pc, n, "fetch")?;
        let mut bytes = [0; 4];
        bytes[..n].copy_from_slice(&self.0[i].bytes[o..o + n]);
        Ok(u32::from_le_bytes(bytes))
    }
    pub fn byte(&self, a: u32) -> Result<u8> {
        Ok(self.read(a, 1)?[0])
    }
    pub fn half(&self, a: u32) -> Result<u16> {
        Ok(u16::from_le_bytes(self.read(a, 2)?.try_into().unwrap()))
    }
    pub fn word(&self, a: u32) -> Result<u32> {
        Ok(u32::from_le_bytes(self.read(a, 4)?.try_into().unwrap()))
    }
    pub fn put(&mut self, a: u32, v: u32) -> Result<()> {
        self.write(a, 4)?.copy_from_slice(&v.to_le_bytes());
        Ok(())
    }
    pub fn move_bytes(&mut self, dst: u32, src: u32, n: usize) -> Result<()> {
        if n == 0 {
            return Ok(());
        }
        let (i, s) = self.locate(src, n, "read")?;
        let (j, d) = self.locate(dst, n, "write")?;
        if i == j {
            self.0[i].bytes.copy_within(s..s + n, d)
        } else {
            let bytes = self.read(src, n)?.to_vec();
            self.write(dst, n)?.copy_from_slice(&bytes)
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checked_regions_and_unaligned_data() {
        let mut m = Memory::default();
        m.map(0x100, 10, true, false).unwrap();
        m.map(0x200, 8, false, true).unwrap();
        assert!(m.map(0x109, 2, true, true).is_err());
        assert!(m.map(u32::MAX, 2, true, true).is_err());
        m.put(0x101, 0x12345678).unwrap();
        m.move_bytes(0x102, 0x101, 4).unwrap();
        assert_eq!(m.half(0x103).unwrap(), 0x3456);
        assert!(m.fetch(0x100, false).is_err());
        assert!(m.fetch(0x202, false).is_err());
        assert!(m.fetch(0x202, true).is_ok());
        assert!(m.put(0x200, 1).is_err());
        assert!(m.word(0x107).is_err());
        assert!(m.byte(0).is_err());
    }
}
