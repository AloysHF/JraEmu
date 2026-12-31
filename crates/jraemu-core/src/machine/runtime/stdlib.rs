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
            (HELPER, 0x9c) => {
                log::debug!("guest debug format at {a:#x}");
                Ok(0)
            }
            (HELPER, 0x20 | 0x13c) | (OS, 0x3c) => {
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
                    let zero = spec == b'0';
                    let mut width = 0;
                    while spec.is_ascii_digit() {
                        width = width * 10 + (spec - b'0') as usize;
                        if width > 256 {
                            return Err(unknown());
                        }
                        spec = it.next().ok_or_else(unknown)?;
                    }
                    let v = match (slot, index) {
                        (0x13c, _) => m.word(c.wrapping_add(4 * index))?,
                        (_, 0) => c,
                        (_, 1) => d,
                        _ => m.word(call.sp.wrapping_add(4 * (index - 2)))?,
                    };
                    index += 1;
                    if width != 0 && matches!(spec, b's' | b'c') {
                        return Err(unknown());
                    }
                    let start = out.len();
                    let pad = if zero { width } else { 0 };
                    match spec {
                        b's' => out.extend(m.read(v, strlen(m, v, 1)? as usize)?),
                        b'd' | b'i' => out.extend(format!("{:0pad$}", v as i32).bytes()),
                        b'u' => out.extend(format!("{v:0pad$}").bytes()),
                        b'x' => out.extend(format!("{v:0pad$x}").bytes()),
                        b'X' => out.extend(format!("{v:0pad$X}").bytes()),
                        b'p' => out.extend(format!("{v:08x}").bytes()),
                        b'c' => out.push(v as u8),
                        _ => return Err(unknown()),
                    }
                    if out.len() - start < width {
                        let spaces = start + width - out.len();
                        out.splice(start..start, std::iter::repeat_n(b' ', spaces));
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
            (EXT, 0x00) => Ok(self.heap.available()),
            (EXT, 0x24) => Ok(0x200000), // OEM_ScreenMem_GetLeftSize.
            (EXT, 0x34) => Ok(u32::MAX), // Video decoder unavailable.
            (EXT, 0x88) => {
                let handle = self.heap.alloc(m, 0x68, true)?;
                if handle != 0 {
                    self.digests.insert(handle, md5::Context::new());
                }
                Ok(handle)
            }
            (EXT, 0x8c) => {
                if a != 0 && b != 0 {
                    self.digests
                        .get_mut(&a)
                        .ok_or_else(unknown)?
                        .consume(m.read(b, c as usize)?);
                }
                Ok(0)
            }
            (EXT, 0x94) if b != 0 => {
                let ctx = self.digests.remove(&b).ok_or_else(unknown)?;
                if a != 0 {
                    m.write(a, 16)?.copy_from_slice(&ctx.finalize().0);
                }
                self.heap.release(m, b, true)
            }
            (EXT, 0xe4) | (OS, 0x584) => {
                log::warn!("legacy 3DES service unavailable");
                Ok(u32::MAX)
            }
            (EXT, 0x10c) | (OS, 0x498) => Ok(86), // APPLE_OS_GetLang: China.
            (EXT, 0x12c) => Ok(a),                // No idle backlight on the virtual display.
            (OS, 0x5a0) => Ok(b'C' as u32),       // apple_get_root_driver.
            (EXT, 0x154) => Ok(0),                // Coherent instruction and data memory.
            (HELPER, 0xac) | (HELPER, 0xb0) => Ok((self.ticks * 1000 / 30) as u32),
            (HELPER, 0xb4) => Ok((self.ticks / 30) as u32),
            (HELPER, 0xb8) => {
                if b != 0 {
                    let fields: [u16; 7] = [2026, 12, 17, 12, 0, 0, 4];
                    for (i, value) in fields.into_iter().enumerate() {
                        m.write(b + 2 * i as u32, 2)?
                            .copy_from_slice(&value.to_le_bytes());
                    }
                }
                Ok(0)
            }
            (HELPER, 0x18) | (OS, 0x1c) => strchr(m, a, b as u8, false),
            (HELPER, 0x1c) => strchr(m, a, b as u8, true),
            (HELPER, 0x2c) => wstrcmp(m, a, b),
            (HELPER, 0x34) => wstrchr(m, a, b as u16, false),
            (HELPER, 0x38) => wstrchr(m, a, b as u16, true),
            (HELPER, 0x40) => ansi_to_unicode(m, b, a),
            (HELPER, 0x44) => unicode_to_ansi(m, b, a),
            (HELPER, 0x50) | (OS, 0xc4) => utf8_to_wstr(m, a, b, c, d),
            (HELPER, 0x54) | (OS, 0x490) => wstr_to_utf8(m, a, b, c, d),
            (HELPER, 0x58) => {
                wstr_case(m, a, true)?;
                Ok(a)
            }
            (HELPER, 0x5c) => {
                wstr_case(m, a, false)?;
                Ok(a)
            }
            (HELPER, 0x70) => {
                let len = strlen(m, a, 2)? + 1;
                let ptr = self.heap.alloc(m, 2 * len, true)?;
                if ptr != 0 {
                    m.move_bytes(ptr, a, 2 * len as usize)?;
                }
                Ok(ptr)
            }
            (OS, 0xb0) => ansi_to_unicode(m, a, b),
            (OS, 0xb8) => unicode_to_ansi(m, a, b),
            (HELPER, 0x90) | (OS, 0x40) => Ok(strtol(m, a, 10, false)),
            (HELPER, 0xc4) => Ok(strtol(m, a, c.max(10), false)),
            (HELPER, 0xcc) => strncmp(m, a, b, c),
            (HELPER, 0xd0) => stricmp(m, a, b, u32::MAX),
            (HELPER, 0xd4) => stricmp(m, a, b, c),
            (HELPER, 0xe0) => memchr(m, a, b as u8, c),
            (HELPER, 0xe8) => stristr(m, a, b),
            (HELPER, 0xf4) => {
                let s = m.read(a, strlen(m, a, 1)? as usize)?.to_vec();
                let ptr = self.heap.alloc(m, (s.len() + 1) as u32, true)?;
                if ptr != 0 {
                    m.write(ptr, s.len() + 1)?.fill(0);
                    m.write(ptr, s.len())?.copy_from_slice(&s);
                }
                Ok(ptr)
            }
            (HELPER, 0x114) => {
                strcase(m, a, true)?;
                Ok(a)
            }
            (HELPER, 0x118) => {
                strcase(m, a, false)?;
                Ok(a)
            }
            (HELPER, 0x11c) => wstricmp(m, a, b, u32::MAX),
            (HELPER, 0x120) => wstricmp(m, a, b, c),
            (HELPER, 0x124) => inet_aton(m, a, b),
            (HELPER, 0x128) => inet_ntoa(m, a, b),
            (HELPER, 0x12c) => Ok(a.swap_bytes()),
            (HELPER, 0x130) => Ok((a >> 8) | ((a & 0xff) << 8)),
            (HELPER, 0xa8) => {
                let len = b as usize;
                let mut out = Vec::with_capacity(len);
                let mut state = self.rand_state;
                while out.len() < len {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    let take = (len - out.len()).min(4);
                    out.extend_from_slice(&state.to_le_bytes()[..take]);
                }
                self.rand_state = state;
                if len != 0 {
                    m.write(a, len)?.copy_from_slice(&out);
                }
                Ok(a)
            }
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

fn strchr(m: &Memory, p: u32, ch: u8, last: bool) -> Result<u32> {
    let mut found = 0;
    let mut q = p;
    for _ in 0..65536 {
        let b = m.byte(q)?;
        if b == ch {
            found = q;
            if !last {
                return Ok(q);
            }
        }
        if b == 0 {
            return Ok(found);
        }
        q = q.wrapping_add(1);
    }
    Err(JraError::Decode("unterminated guest string".into()))
}

fn wstrcmp(m: &Memory, a: u32, b: u32) -> Result<u32> {
    for i in 0..65536 {
        let x = m.half(a.wrapping_add(2 * i))?;
        let y = m.half(b.wrapping_add(2 * i))?;
        if x != y || x == 0 {
            return Ok((x as i32 - y as i32) as u32);
        }
    }
    Err(JraError::Decode("unterminated guest string".into()))
}

fn wstrchr(m: &Memory, p: u32, ch: u16, last: bool) -> Result<u32> {
    let mut found = 0;
    let mut q = p;
    for _ in 0..65536 {
        let c = m.half(q)?;
        if c == ch {
            found = q;
            if !last {
                return Ok(q);
            }
        }
        if c == 0 {
            return Ok(found);
        }
        q = q.wrapping_add(2);
    }
    Err(JraError::Decode("unterminated guest string".into()))
}

/// SXMOBI_AnsiiToUnicodeString: ANSI/OEM bytes to UCS-2.
fn ansi_to_unicode(m: &mut Memory, dst: u32, src: u32) -> Result<u32> {
    let bytes = m.read(src, strlen(m, src, 1)? as usize)?;
    if dst == 0 {
        return Ok(0);
    }
    let mut out = Vec::with_capacity((bytes.len() + 1) * 2);
    for &b in bytes.iter() {
        out.extend_from_slice(&(b as u16).to_le_bytes());
    }
    out.extend_from_slice(&[0, 0]);
    m.write(dst, out.len())?.copy_from_slice(&out);
    Ok(out.len() as u32 / 2)
}

/// SXMOBI_UnicodeToAnsii: UCS-2 to ANSI/OEM bytes.
fn unicode_to_ansi(m: &mut Memory, dst: u32, src: u32) -> Result<u32> {
    let len = strlen(m, src, 2)? as usize;
    if dst == 0 {
        return Ok(0);
    }
    let mut out = Vec::with_capacity(len + 1);
    for i in 0..len {
        let c = m.half(src.wrapping_add(2 * i as u32))?;
        out.push(if c < 0x100 { c as u8 } else { b'?' });
    }
    out.push(0);
    m.write(dst, out.len())?.copy_from_slice(&out);
    Ok(out.len() as u32 - 1)
}

/// apple_UTF8ToWStr(src, nLen, dst, nSizeInBytes).
fn utf8_to_wstr(m: &mut Memory, src: u32, nlen: u32, dst: u32, size: u32) -> Result<u32> {
    if src == 0 || dst == 0 || size == 0 {
        return Ok(0);
    }
    let total = strlen(m, src, 1)?;
    let mut len = nlen.min(total) as usize;
    let mut s = src;
    if len > 3 && m.read(s, 3)? == [0xef, 0xbb, 0xbf] {
        len -= 3;
        s += 3;
    }
    let mut capacity = size as i32 - 1;
    let mut d = dst;
    let mut pos = 0usize;
    let one = |m: &Memory, p: u32| -> Result<u8> { m.byte(p) };
    while pos < len {
        let b0 = one(m, s + pos as u32)?;
        let (ch, used) = if b0 < 0x80 {
            (b0 as u32, 1)
        } else if b0 & 0xe0 == 0xc0 && pos + 1 < len {
            let b1 = one(m, s + pos as u32 + 1)?;
            if b1 & 0xc0 != 0x80 {
                (u32::MAX, 0)
            } else {
                (((b0 as u32 & 0x1f) << 6) | (b1 as u32 & 0x3f), 2)
            }
        } else if b0 & 0xf0 == 0xe0 && pos + 2 < len {
            let b1 = one(m, s + pos as u32 + 1)?;
            let b2 = one(m, s + pos as u32 + 2)?;
            if b1 & 0xc0 != 0x80 || b2 & 0xc0 != 0x80 {
                (u32::MAX, 0)
            } else {
                (
                    ((b0 as u32 & 0x0f) << 12) | ((b1 as u32 & 0x3f) << 6) | (b2 as u32 & 0x3f),
                    3,
                )
            }
        } else {
            (u32::MAX, 0)
        };
        if ch == u32::MAX || capacity < 2 {
            m.put(d, 0)?;
            return Ok(0);
        }
        m.write(d, 2)?.copy_from_slice(&(ch as u16).to_le_bytes());
        d += 2;
        capacity -= 2;
        pos += used;
    }
    m.put(d, 0)?;
    Ok(1)
}

/// apple_WStrToUTF8(src, nLen, dst, nSizeInBytes).
fn wstr_to_utf8(m: &mut Memory, src: u32, nlen: u32, dst: u32, size: u32) -> Result<u32> {
    if src == 0 || dst == 0 || size == 0 {
        return Ok(0);
    }
    let total = strlen(m, src, 2)?;
    let count = nlen.min(total) as usize;
    let max = size - 1;
    let mut d = dst;
    let mut written = 0;
    for i in 0..count {
        let c = m.half(src.wrapping_add(2 * i as u32))?;
        let need = if c < 0x80 {
            1
        } else if c < 0x800 {
            2
        } else {
            3
        };
        if written + need > max {
            break;
        }
        if need == 1 {
            m.write(d, 1)?[0] = c as u8;
        } else if need == 2 {
            m.write(d, 2)?
                .copy_from_slice(&[0xc0 | ((c >> 6) as u8 & 0x1f), 0x80 | (c as u8 & 0x3f)]);
        } else {
            m.write(d, 3)?.copy_from_slice(&[
                0xe0 | ((c >> 12) as u8 & 0x0f),
                0x80 | ((c >> 6) as u8 & 0x3f),
                0x80 | (c as u8 & 0x3f),
            ]);
        }
        d += need;
        written += need;
    }
    m.write(d, 1)?[0] = 0;
    Ok(1)
}

/// OEM_WStrLower / OEM_WStrUpper.
fn wstr_case(m: &mut Memory, p: u32, lower: bool) -> Result<()> {
    if p == 0 {
        return Ok(());
    }
    for i in 0..65536 {
        let q = p.wrapping_add(2 * i);
        let c = m.half(q)?;
        if c == 0 {
            break;
        }
        let out = if lower {
            if (0x41..=0x5a).contains(&c) || (0xc0..=0xdd).contains(&c) {
                c + 0x20
            } else {
                c
            }
        } else if (0x61..=0x7a).contains(&c) || (0xe0..=0xfd).contains(&c) {
            c - 0x20
        } else {
            c
        };
        if out != c {
            m.write(q, 2)?.copy_from_slice(&out.to_le_bytes());
        }
    }
    Ok(())
}

fn strtol(m: &Memory, p: u32, base: u32, signed: bool) -> u32 {
    let mut q = p;
    while matches!(m.byte(q), Ok(b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)) {
        q = q.wrapping_add(1);
    }
    let mut neg = false;
    match m.byte(q) {
        Ok(b'-') => {
            neg = true;
            q = q.wrapping_add(1);
        }
        Ok(b'+') => q = q.wrapping_add(1),
        _ => {}
    }
    let mut radix = base;
    if radix == 0 {
        if matches!(m.byte(q), Ok(b'0')) {
            if matches!(m.byte(q.wrapping_add(1)), Ok(b'x' | b'X')) {
                radix = 16;
                q = q.wrapping_add(2);
            } else {
                radix = 8;
            }
        } else {
            radix = 10;
        }
    } else if radix == 16
        && matches!(m.byte(q), Ok(b'0'))
        && matches!(m.byte(q.wrapping_add(1)), Ok(b'x' | b'X'))
    {
        q = q.wrapping_add(2);
    }
    let mut acc: u64 = 0;
    let mut any = false;
    for _ in 0..65536 {
        let Ok(ch) = m.byte(q) else { break };
        let digit = match ch {
            b'0'..=b'9' => (ch - b'0') as u32,
            b'a'..=b'z' => (ch - b'a') as u32 + 10,
            b'A'..=b'Z' => (ch - b'A') as u32 + 10,
            _ => 99,
        };
        if digit >= radix {
            break;
        }
        acc = acc.wrapping_mul(radix as u64).wrapping_add(digit as u64);
        any = true;
        q = q.wrapping_add(1);
    }
    if !any {
        return 0;
    }
    let v = acc as u32;
    if neg {
        v.wrapping_neg()
    } else if signed {
        v as i32 as u32
    } else {
        v
    }
}

fn strncmp(m: &Memory, a: u32, b: u32, n: u32) -> Result<u32> {
    for i in 0..n {
        let x = m.byte(a.wrapping_add(i))?;
        let y = m.byte(b.wrapping_add(i))?;
        if x != y {
            return Ok((x as i32 - y as i32) as u32);
        }
        if x == 0 {
            return Ok(0);
        }
    }
    Ok(0)
}

fn stricmp(m: &Memory, a: u32, b: u32, limit: u32) -> Result<u32> {
    let mut i = 0u32;
    while i < limit {
        let x = m.byte(a.wrapping_add(i))?;
        let y = m.byte(b.wrapping_add(i))?;
        let lx = x.to_ascii_lowercase();
        let ly = y.to_ascii_lowercase();
        if lx != ly {
            return Ok((lx as i32 - ly as i32) as u32);
        }
        if x == 0 {
            return Ok(0);
        }
        i += 1;
    }
    Ok(0)
}

fn memchr(m: &Memory, p: u32, ch: u8, n: u32) -> Result<u32> {
    for i in 0..n {
        let q = p.wrapping_add(i);
        if m.byte(q)? == ch {
            return Ok(q);
        }
    }
    Ok(0)
}

fn stristr(m: &Memory, hay: u32, needle: u32) -> Result<u32> {
    let n = m.read(needle, strlen(m, needle, 1)? as usize)?;
    if n.is_empty() {
        return Ok(0);
    }
    let len = strlen(m, hay, 1)? as usize;
    let h = m.read(hay, len)?;
    for i in 0..=len.saturating_sub(n.len()) {
        if h[i..i + n.len()]
            .iter()
            .zip(n.iter())
            .all(|(x, y)| x.eq_ignore_ascii_case(y))
        {
            return Ok(hay.wrapping_add(i as u32));
        }
    }
    Ok(0)
}

fn strcase(m: &mut Memory, p: u32, lower: bool) -> Result<()> {
    if p == 0 {
        return Ok(());
    }
    for i in 0..65536 {
        let q = p.wrapping_add(i);
        let b = m.byte(q)?;
        if b == 0 {
            break;
        }
        let out = if lower {
            b.to_ascii_lowercase()
        } else {
            b.to_ascii_uppercase()
        };
        if out != b {
            m.write(q, 1)?[0] = out;
        }
    }
    Ok(())
}

fn wstricmp(m: &Memory, a: u32, b: u32, limit: u32) -> Result<u32> {
    let mut i = 0u32;
    while i < limit {
        let x = m.half(a.wrapping_add(2 * i))?;
        let y = m.half(b.wrapping_add(2 * i))?;
        let lx = if (0x41..=0x5a).contains(&x) {
            x + 0x20
        } else {
            x
        };
        let ly = if (0x41..=0x5a).contains(&y) {
            y + 0x20
        } else {
            y
        };
        if lx != ly {
            return Ok((lx as i32 - ly as i32) as u32);
        }
        if x == 0 {
            return Ok(0);
        }
        i += 1;
    }
    Ok(0)
}

fn inet_aton(m: &mut Memory, s: u32, out: u32) -> Result<u32> {
    if s == 0 || out == 0 {
        return Ok(0);
    }
    let text = cstring(m, s)?;
    let value = parse_ipv4(text.as_bytes());
    m.put(out, value)?;
    Ok(1)
}

fn parse_ipv4(s: &[u8]) -> u32 {
    let mut parts = [0u8; 4];
    let mut pos = 0usize;
    for (i, part) in parts.iter_mut().enumerate() {
        let start = pos;
        let mut value: u32 = 0;
        while pos < s.len() && s[pos].is_ascii_digit() {
            value = value.wrapping_mul(10).wrapping_add((s[pos] - b'0') as u32);
            pos += 1;
        }
        if pos == start {
            return u32::MAX;
        }
        *part = value as u8;
        if i < 3 {
            if pos >= s.len() || s[pos] != b'.' {
                return u32::MAX;
            }
            pos += 1;
        }
    }
    if pos < s.len() && s[pos].is_ascii_alphanumeric() {
        return u32::MAX;
    }
    u32::from_le_bytes(parts)
}

fn inet_ntoa(m: &mut Memory, addr: u32, dst: u32) -> Result<u32> {
    if dst == 0 {
        return Ok(0);
    }
    let text = format!(
        "{}.{}.{}.{}",
        addr & 0xff,
        (addr >> 8) & 0xff,
        (addr >> 16) & 0xff,
        (addr >> 24) & 0xff
    );
    m.write(dst, text.len() + 1)?
        .copy_from_slice(&[text.as_bytes(), &[0]].concat());
    Ok(text.len() as u32)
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
