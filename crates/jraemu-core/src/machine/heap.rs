//! Zeroed helper allocations with the OEM queue header and 16-byte alignment.
use super::memory::Memory;
use crate::{JraError, Result};
use std::collections::BTreeMap;

pub const START: u32 = 0x400000;
pub const END: u32 = 0xf00000;
const HEAD: u32 = 0x1f000;

pub(super) struct Heap {
    free: BTreeMap<u32, u32>,
    live: BTreeMap<u32, (u32, bool)>,
    serial: u32,
}

impl Heap {
    pub fn new(m: &mut Memory) -> Result<Self> {
        m.map(START, (END - START) as usize, true, true)?;
        m.put(HEAD + 8, HEAD)?;
        m.put(HEAD + 12, HEAD)?;
        Ok(Self {
            free: BTreeMap::from([(START, END - START)]),
            live: BTreeMap::new(),
            serial: 16,
        })
    }
    pub fn available(&self) -> u32 {
        self.free.values().copied().sum()
    }
    pub fn alloc(&mut self, m: &mut Memory, n: u32, helper: bool) -> Result<u32> {
        let header = if helper { 16 } else { 0 };
        if n > END - START {
            return Ok(0);
        }
        let size = (n + header).max(1).next_multiple_of(16);
        let Some((&p, &len)) = self.free.iter().find(|(_, len)| **len >= size) else {
            return Ok(0);
        };
        self.free.remove(&p);
        if len > size {
            self.free.insert(p + size, len - size);
        }
        m.write(p, size as usize)?.fill(0);
        if helper {
            self.serial = self.serial.wrapping_add(1);
            let prev = m.word(HEAD + 12)?;
            m.put(p, self.serial)?;
            m.put(p + 4, 0x40000000 | (n + 16))?;
            m.put(p + 8, HEAD)?;
            m.put(p + 12, prev)?;
            m.put(prev.wrapping_add(8), p)?;
            m.put(HEAD + 12, p)?;
        }
        self.live.insert(p + header, (size, helper));
        Ok(p + header)
    }
    pub fn release(&mut self, m: &mut Memory, ptr: u32, helper: bool) -> Result<u32> {
        if ptr == 0 {
            return Ok(0);
        }
        let Some((mut size, _)) = self.live.remove(&ptr).filter(|(_, h)| *h == helper) else {
            return Err(JraError::Memory {
                access: "free",
                address: ptr,
                size: 0,
            });
        };
        let mut p = ptr;
        if helper {
            p -= 16;
            let next = m.word(p + 8)?;
            let prev = m.word(p + 12)?;
            m.put(next.wrapping_add(12), prev)?;
            m.put(prev.wrapping_add(8), next)?;
        }
        if let Some(n) = self.free.remove(&(p + size)) {
            size += n
        }
        if let Some((&prev, &n)) = self.free.range(..p).next_back() {
            if prev + n == p {
                self.free.remove(&prev);
                p = prev;
                size += n;
            }
        }
        self.free.insert(p, size);
        Ok(0)
    }
}
