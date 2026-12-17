//! Helper and OS routines shared by the native loaders and applets.
use super::*;

impl Runtime {
    pub(super) fn stdlib(&mut self, interface: u32, slot: u32, call: Call) -> Result<u32> {
        let [a, b, c, d] = call.args;
        let unknown = || call.unknown();
        let m = &mut self.mem;
        match (interface, slot) {
            (HELPER, 0xd8) | (OS, 0x34) => {
                let x = m.read(a, strlen(m, a, 1)? as usize)?;
                let y = m.read(b, strlen(m, b, 1)? as usize)?;
                if y.is_empty() {
                    return Ok(a);
                }
                Ok(x.windows(y.len())
                    .position(|s| s == y)
                    .map_or(0, |i| a + i as u32))
            }
            (HELPER, 0xc8) | (OS, 0x30) => {
                if c == 0 {
                    return Ok(a);
                }
                let mut len = 0;
                while len < c && m.byte(b.wrapping_add(len))? != 0 {
                    len += 1
                }
                m.move_bytes(a, b, len as usize)?;
                m.write(a, c as usize)?[len as usize..].fill(0);
                Ok(a)
            }
            (HELPER, 0xdc) | (OS, 0x04) => {
                if c == 0 {
                    return Ok(0);
                }
                Ok(m.read(a, c as usize)?.cmp(m.read(b, c as usize)?) as i32 as u32)
            }
            (HELPER, 0x14) | (OS, 0x28) => strlen(m, a, 1),
            (HELPER, 0x30) | (OS, 0x44) => strlen(m, a, 2),
            (HELPER, 0x08) | (OS, 0x24) => copy_string(m, a, b, 1, false),
            (HELPER, 0x0c) | (OS, 0x18) => copy_string(m, a, b, 1, true),
            (HELPER, 0x24) | (OS, 0x48) => copy_string(m, a, b, 2, false),
            (HELPER, 0x28) | (OS, 0x50) => copy_string(m, a, b, 2, true),
            (HELPER, 0x10) | (OS, 0x20) => {
                let x = m.read(a, strlen(m, a, 1)? as usize)?;
                let y = m.read(b, strlen(m, b, 1)? as usize)?;
                Ok(x.cmp(y) as i32 as u32)
            }
            (HELPER, 0x20) | (OS, 0x3c) => {
                let fmt = cstring(m, b)?;
                log::debug!("sprintf {fmt:?}");
                let mut out = Vec::new();
                let mut it = fmt.bytes();
                let mut index = 0;
                while let Some(ch) = it.next() {
                    if ch != b'%' {
                        out.push(ch);
                        continue;
                    }
                    let mut spec = it.next().ok_or_else(unknown)?;
                    if spec == b'%' {
                        out.push(spec);
                        continue;
                    }
                    if spec.is_ascii_digit() && spec != b'0' {
                        return Err(unknown());
                    }
                    let mut width = 0;
                    while spec.is_ascii_digit() {
                        width = width * 10 + (spec - b'0') as usize;
                        if width > 256 {
                            return Err(unknown());
                        }
                        spec = it.next().ok_or_else(unknown)?;
                    }
                    let v = match index {
                        0 => c,
                        1 => d,
                        _ => m.word(call.sp.wrapping_add(4 * (index - 2)))?,
                    };
                    index += 1;
                    if width != 0 && matches!(spec, b's' | b'c') {
                        return Err(unknown());
                    }
                    match spec {
                        b's' => out.extend(m.read(v, strlen(m, v, 1)? as usize)?),
                        b'd' | b'i' => out.extend(format!("{:0width$}", v as i32).bytes()),
                        b'u' => out.extend(format!("{v:0width$}").bytes()),
                        b'x' => out.extend(format!("{v:0width$x}").bytes()),
                        b'X' => out.extend(format!("{v:0width$X}").bytes()),
                        b'c' => out.push(v as u8),
                        _ => return Err(unknown()),
                    }
                    if out.len() > 65536 {
                        return Err(unknown());
                    }
                }
                out.push(0);
                m.write(a, out.len())?.copy_from_slice(&out);
                Ok(out.len() as u32 - 1)
            }
            (HELPER, 0x00) | (OS, 0x0c) | (OS, 0x10) => {
                m.move_bytes(a, b, c as usize)?;
                Ok(a)
            }
            (HELPER, 0x04) | (OS, 0x14) => {
                if c != 0 {
                    m.write(a, c as usize)?.fill(b as u8)
                }
                Ok(a)
            }
            (HELPER, 0x68) | (OS, 0x1e0) => self.heap.alloc(m, a, interface == HELPER),
            (HELPER, 0x6c) | (OS, 0x1e4) => self.heap.release(m, a, interface == HELPER),
            (HELPER, 0x8c) => Ok(0x20000000 + 1107),
            (HELPER, 0xc0) => m.word(APPLET),
            (EXT, 0x154) => Ok(0), // Coherent instruction and data memory.
            (HELPER, 0xac) | (HELPER, 0xb0) => Ok((self.ticks * 1000 / 30) as u32),
            (HELPER, 0xb4) => Ok((self.ticks / 30) as u32),
            _ => Err(unknown()),
        }
    }
}

fn copy_string(m: &mut Memory, dst: u32, src: u32, unit: u32, append: bool) -> Result<u32> {
    let start = if append {
        strlen(m, dst, unit)? * unit
    } else {
        0
    };
    let bytes = (strlen(m, src, unit)? + 1) * unit;
    m.move_bytes(dst.wrapping_add(start), src, bytes as usize)?;
    Ok(dst)
}

fn strlen(m: &Memory, p: u32, unit: u32) -> Result<u32> {
    for i in 0..65536 {
        if m.read(p.wrapping_add(i * unit), unit as usize)?
            .iter()
            .all(|&b| b == 0)
        {
            return Ok(i);
        }
    }
    Err(JraError::Decode("unterminated guest string".into()))
}
