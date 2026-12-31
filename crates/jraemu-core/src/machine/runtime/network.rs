//! Offline network services. Deliver failures on the next frame without host I/O.
use super::*;

pub(super) struct Pending {
    pub(super) due: u64,
    owner: u32,
    pub(super) callback: u32,
    pub(super) arg: u32,
}

impl Runtime {
    pub(super) fn network(&mut self, interface: u32, slot: u32, call: Call) -> Result<u32> {
        let [a, b, c, d] = call.args;
        let m = &mut self.mem;
        match (interface, slot) {
            (INETMGR, 0x00) | (INETMGR, 0x04) => {
                let n = m
                    .word(NET + 4)?
                    .wrapping_add(if slot == 0 { 1 } else { u32::MAX });
                m.put(NET + 4, n)?;
                Ok(n)
            }
            (INETMGR, 0x0c) if b != 0 && c != 0 && d != 0 => {
                // No host DNS. Resume the caller with an empty address list.
                m.write(b, 20)?.fill(0);
                m.put(NET + 0x18, u32::MAX)?;
                let callback = m.word(d.wrapping_add(0x10))?;
                if callback != 0 {
                    self.network_callbacks.push_back(Pending {
                        due: self.ticks + 1,
                        owner: NET,
                        callback,
                        arg: m.word(d.wrapping_add(0x14))?,
                    });
                }
                Ok(0)
            }
            (INETMGR, 0x10) => m.word(NET + 0x18),
            (INETMGR, 0x14) => {
                if b > 1 {
                    return Ok(0);
                }
                let obj = self.heap.alloc(m, 0xac, true)?;
                if obj != 0 {
                    m.put(obj, ISOCKET)?;
                    m.put(obj + 4, 1)?;
                    m.put(obj + 8, u32::MAX)?;
                    m.write(obj + 0xa8, 1)?[0] = b as u8;
                }
                Ok(obj)
            }
            (ISOCKET, 0 | 4) => {
                let refs = a.wrapping_add(4);
                let count = m
                    .word(refs)?
                    .wrapping_add(if slot == 0 { 1 } else { u32::MAX });
                m.put(refs, count)?;
                if count == 0 {
                    self.network_callbacks.retain(|cb| cb.owner != a);
                    self.heap.release(m, a, true)?;
                }
                Ok(count)
            }
            (ISOCKET, 0x10 | 0x3c) if slot == 0x10 || b == 0x100f => {
                self.network_callbacks.retain(|cb| cb.owner != a);
                if slot == 0x3c {
                    m.put(a.wrapping_add(0x80), 0)?;
                }
                Ok(0)
            }
            (ISOCKET, 0x18) => m.word(a.wrapping_add(0x80)),
            (ISOCKET, 0x1c) if d != 0 => {
                m.put(a.wrapping_add(0x80), u32::MAX)?;
                self.network_callbacks.push_back(Pending {
                    due: self.ticks + 1,
                    owner: a,
                    callback: d,
                    arg: m.word(call.sp)?,
                });
                Ok(0)
            }
            (INETMGR, 0x40) => {
                m.put(NET + 8, b)?;
                Ok(0)
            }
            (INETMGR, 0x30) => Ok(10), // APPLE_GetDataCountSize.
            (INETMGR, 0x38) => {
                if b >= 10 || c == 0 {
                    return Ok(1);
                }
                m.write(c, 0x84)?.fill(0);
                m.write(c + 0x82, 1)?[0] = b as u8;
                Ok(0)
            }
            _ => Err(call.unknown()),
        }
    }
}
