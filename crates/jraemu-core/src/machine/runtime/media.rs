//! Software state for the platform's IMedia interface. No audio hardware is
//! modelled; playback requests are accepted and state transitions follow the
//! observed platform state machine.
use super::*;

/// OEMMedia_MapFormat: maps an IMedia class ID to its audio format code.
pub(super) fn format(id: u32) -> Option<u32> {
    match id.wrapping_sub(0x0100_5500) {
        0 => Some(0),
        1 => Some(0x11),
        2 => Some(5),
        3 => Some(3),
        4 => Some(0xd),
        8 => Some(6),
        9 => Some(7),
        _ => None,
    }
}

impl Runtime {
    pub(super) fn media(&mut self, slot: u32, call: Call) -> Result<u32> {
        let [a, b, c, d] = call.args;
        let unknown = || call.unknown();
        let m = &mut self.mem;
        match slot {
            0x00 => {
                let n = m.word(a + 4)?.wrapping_add(1);
                m.put(a + 4, n)?;
                Ok(n)
            }
            0x04 => {
                let n = m.word(a + 4)?.wrapping_sub(1);
                m.put(a + 4, n)?;
                if n == 0 {
                    self.media_state = 1;
                    let shell = m.word(a + 0x48)?;
                    if shell != 0 {
                        let count = m.word(shell + 4)?.saturating_sub(1);
                        m.put(shell + 4, count)?;
                    }
                    self.heap.release(m, a, false)?;
                }
                Ok(0)
            }
            0x08 => Ok(1), // QueryInterface.
            0x0c => {
                m.put(a + 0x2c, b)?;
                m.put(a + 0x30, c)?;
                Ok(0)
            }
            0x10 => self.media_set_parm(call, a, b, c, d),
            0x14 => {
                if b == 4 {
                    if c != 0 {
                        let v = m.word(a + 0x174)?;
                        m.put(c, v)?;
                    }
                    Ok(0)
                } else {
                    Ok(0x14)
                }
            }
            0x18 => {
                log::debug!("media play {a:x} class={:x}", m.word(a + 0x44)?);
                self.media_state = 3;
                Ok(0)
            }
            0x1c => Ok(0), // Record.
            0x20 => {
                log::debug!("media stop {a:x}");
                if self.media_state == 1 {
                    return Ok(0);
                }
                self.media_state = 1;
                Ok(0)
            }
            0x24 => Ok(1), // Seek.
            0x28 => {
                if self.media_state == 3 {
                    self.media_state = 5;
                    Ok(0)
                } else {
                    Ok(1)
                }
            }
            0x2c => {
                if self.media_state == 5 {
                    self.media_state = 3;
                    Ok(0)
                } else {
                    Ok(1)
                }
            }
            0x30 => Ok(0), // GetTotalTime.
            0x34 => Ok(self.media_state),
            _ => Err(unknown()),
        }
    }

    fn media_set_parm(
        &mut self,
        call: Call,
        this: u32,
        parm: u32,
        value: u32,
        extra: u32,
    ) -> Result<u32> {
        log::debug!("media parm {parm:#x} value={value:x} extra={extra:x}");
        let m = &mut self.mem;
        match parm {
            1 => {
                if value == 0 {
                    return Ok(1);
                }
                let kind = m.word(value)?;
                m.put(this + 0x68, kind)?;
                m.put(this + 0x1a0, 0)?;
                match kind {
                    0 => {
                        let p = m.word(value + 4)?;
                        if p == 0 {
                            return Ok(1);
                        }
                        let s = cstring(m, p)?;
                        let bytes = s.as_bytes();
                        if bytes.len() > 0xfc {
                            return Ok(1);
                        }
                        m.write(this + 0x6c, bytes.len() + 1)?.fill(0);
                        m.write(this + 0x6c, bytes.len())?.copy_from_slice(bytes);
                        Ok(0)
                    }
                    1 | 2 => {
                        let p = m.word(value + 4)?;
                        let len = m.word(value + 8)?;
                        if p == 0 || len == 0 {
                            return Ok(1);
                        }
                        m.put(this + 8, p)?;
                        m.put(this + 0xc, len)?;
                        Ok(0)
                    }
                    _ => Ok(1),
                }
            }
            4 => {
                m.put(this + 0x174, value)?;
                Ok(0)
            }
            5 => Ok(0), // Mute.
            0xb => {
                if value == 0 {
                    m.put(this + 0x40, 1)?;
                } else {
                    m.put(this + 0x38, value)?;
                }
                Ok(0)
            }
            0x66 => {
                if value != 0 && extra > 0 {
                    m.put(this + 0x19c, value)?;
                    m.put(this + 0x198, extra)?;
                }
                Ok(0)
            }
            0x67 => {
                if value != 0 {
                    let x = m.word(value)?;
                    let y = m.word(value + 4)?;
                    let z = m.word(value + 8)?;
                    m.put(this + 0x1a4, x)?;
                    m.put(this + 0x1a8, y)?;
                    m.put(this + 0x1ac, z)?;
                }
                Ok(0)
            }
            _ => Err(call.unknown()),
        }
    }
}
