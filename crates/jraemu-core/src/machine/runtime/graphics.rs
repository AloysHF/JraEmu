//! RGB565 memory bitmaps and LCD presentation.
use super::*;

impl Runtime {
    pub(super) fn graphics(
        &mut self,
        interface: u32,
        slot: u32,
        call: Call,
        fs: &MemoryVfs,
        screen: &mut Screen,
    ) -> Result<u32> {
        let [a, b, c, d] = call.args;
        let unknown = || call.unknown();
        let m = &mut self.mem;
        match (interface, slot) {
            (IDISPLAY, 0x00) => {
                let n = m.word(DISPLAY + 4)?.wrapping_add(1);
                m.put(DISPLAY + 4, n)?;
                Ok(n)
            }
            (IDISPLAY, 0x04) => {
                let n = m.word(DISPLAY + 4)?.saturating_sub(1);
                m.put(DISPLAY + 4, n)?;
                Ok(0)
            }
            (IGRAPHICS_VT, 0x00) => {
                let n = m.word(a + 4)?.wrapping_add(1);
                m.put(a + 4, n)?;
                Ok(n)
            }
            (IGRAPHICS_VT, 0x04) => {
                let n = m.word(a + 4)?.wrapping_sub(1);
                m.put(a + 4, n)?;
                if n == 0 {
                    let deps = [m.word(a + 0x14)?, m.word(a + 0x10)?, m.word(a + 0xc)?];
                    for p in deps {
                        if p == 0 {
                            continue;
                        }
                        let count = m.word(p + 4)?.wrapping_sub(1);
                        m.put(p + 4, count)?;
                        if count == 0 && p != DISPLAY && p != SHELL {
                            self.alpha.remove(&p);
                            self.heap.release(m, p, true)?;
                        }
                    }
                    let extra = m.word(a + 0x60)?;
                    if extra != 0 {
                        self.heap.release(m, extra, false)?;
                    }
                    self.heap.release(m, a, false)?;
                }
                Ok(0)
            }
            (IGRAPHICS_VT, 0x0c | 0x14 | 0x24 | 0x40 | 0x80..=0x8c | 0x90) => Ok(a),
            (IGRAPHICS_VT, 0x18 | 0x1c | 0x30 | 0x34 | 0x38 | 0x3c) => Ok(1),
            (
                IGRAPHICS_VT,
                0x08
                | 0x10
                | 0x20
                | 0x28
                | 0x2c
                | 0x44
                | 0x48
                | 0x4c
                | 0x50..=0x78
                | 0x7c
                | 0x94..=0xac,
            ) => Ok(0),
            (ISHELL, 0x4c) if c == 0 && d == 0x1001021 => {
                let name = cstring(m, b)?.to_ascii_lowercase();
                log::debug!("bitmap {name:?}");
                if !fs.exists(&name) {
                    return Ok(0);
                }
                let data = fs.bytes(&name)?;
                let mut reader = image::ImageReader::with_format(
                    std::io::Cursor::new(data),
                    image::ImageFormat::Png,
                );
                let mut limits = image::Limits::default();
                limits.max_image_width = Some(2048);
                limits.max_image_height = Some(2048);
                reader.limits(limits);
                let image = reader
                    .decode()
                    .map_err(|err| JraError::Decode(err.to_string()))?
                    .into_rgba8();
                let (w, h) = image.dimensions();
                let ptr = self.heap.alloc(m, 0x100 + 2 * w * h, true)?;
                if ptr == 0 {
                    return Ok(0);
                }
                bitmap(m, ptr, ptr + 0x100, w, h)?;
                self.alpha
                    .insert(ptr, image.pixels().map(|p| p[3]).collect());
                for (pixel, rgb) in image.pixels().zip(
                    m.write(ptr + 0x100, (2 * w * h) as usize)?
                        .as_chunks_mut::<2>()
                        .0,
                ) {
                    let color = rgb565(u32::from_le_bytes(pixel.0));
                    rgb.copy_from_slice(&color.to_le_bytes());
                }
                Ok(ptr)
            }
            (IDISPLAY, 0x74) => {
                let sp = call.sp;
                let (mut x, mut y) = (b as i32 as i64, c as i32 as i64);
                let (ex, ey) = (d as i32 as i64, m.word(sp)? as i32 as i64);
                let color = rgb565(m.word(sp.wrapping_add(4))? >> 8);
                let [x0, y0, x1, y1] = clip(m, screen)?;
                let (dx, dy) = ((ex - x).abs(), -(ey - y).abs());
                if dx > 65535 || dy < -65535 {
                    return Err(unknown());
                }
                let mut err = dx + dy;
                loop {
                    if (x0..x1).contains(&x) && (y0..y1).contains(&y) {
                        let out = LCD + 2 * (y as u32 * screen.resolution.width as u32 + x as u32);
                        m.write(out, 2)?.copy_from_slice(&color.to_le_bytes());
                    }
                    if x == ex && y == ey {
                        break;
                    }
                    let e = 2 * err;
                    if e >= dy {
                        err += dy;
                        x += (ex - x).signum()
                    }
                    if e <= dx {
                        err += dx;
                        y += (ey - y).signum()
                    }
                }
                Ok(0)
            }
            (IDISPLAY, 0x14) => {
                let flags = m.word(call.sp)?;
                let [x, y, right, bottom] = rect(m, b, screen)?;
                let outline = rgb565(if c == u32::MAX {
                    m.word(BITMAP + 0x61)?
                } else {
                    c >> 8
                });
                log::debug!("draw rect {x} {y} {right} {bottom} flags={flags}");
                let [x0, y0, x1, y1] = clip(m, screen)?;
                for row in y0.max(y)..y1.min(bottom) {
                    for col in x0.max(x)..x1.min(right) {
                        let out =
                            LCD + 2 * (row as u32 * screen.resolution.width as u32 + col as u32);
                        let edge = row == y || row == bottom - 1 || col == x || col == right - 1;
                        let color = if right - x == 1 || bottom - y == 1 {
                            rgb565(d >> 8)
                        } else if flags & 4 != 0 {
                            !m.half(out)?
                        } else if edge && flags & 1 != 0 {
                            outline
                        } else if flags & 2 != 0 {
                            rgb565(d >> 8)
                        } else {
                            continue;
                        };
                        m.write(out, 2)?.copy_from_slice(&color.to_le_bytes());
                    }
                }
                Ok(0)
            }
            (IDISPLAY, 0x18) => {
                let sp = call.sp;
                let h = m.word(sp)?;
                let src = m.word(sp.wrapping_add(4))?;
                let sx = m.word(sp.wrapping_add(8))?;
                let sy = m.word(sp.wrapping_add(12))?;
                let rop = m.word(sp.wrapping_add(16))?;
                log::debug!("blit {src:x} ({sx},{sy}) {d}x{h} -> {b},{c} rop={rop}");
                if rop != 2 {
                    return Err(unknown());
                }
                let wsrc = m.half(src.wrapping_add(0x14))? as i64;
                let hsrc = m.half(src.wrapping_add(0x16))? as i64;
                let pixels = m.word(src.wrapping_add(8))?;
                let alpha = self.alpha.get(&src);
                let [x0, y0, x1, y1] = clip(m, screen)?;
                let x = b as i32 as i64;
                let y = c as i32 as i64;
                let dx = sx as i32 as i64 - x;
                let dy = sy as i32 as i64 - y;
                for row in y.max(y0).max(-dy)..y1.min(y + h as i32 as i64).min(hsrc - dy) {
                    for col in x.max(x0).max(-dx)..x1.min(x + d as i32 as i64).min(wsrc - dx) {
                        let offset = ((row + dy) * wsrc + col + dx) as usize;
                        if alpha.and_then(|a| a.get(offset)) == Some(&0) {
                            continue;
                        }
                        let color = m.half(pixels.wrapping_add((offset as u32).wrapping_mul(2)))?;
                        let out =
                            LCD + 2 * (row as u32 * screen.resolution.width as u32 + col as u32);
                        m.write(out, 2)?.copy_from_slice(&color.to_le_bytes());
                    }
                }
                Ok(0)
            }
            (IDISPLAY, 0x1c) | (IDISPLAY, 0x84) => {
                let ret = if slot == 0x84 { 1 } else { 0 };
                for (pixel, bytes) in screen.pixels.iter_mut().zip(
                    m.read(LCD, screen.resolution.pixel_count() * 2)?
                        .as_chunks::<2>()
                        .0,
                ) {
                    *pixel = u16::from_le_bytes(*bytes);
                }
                screen.dirty = true;
                self.presentations += 1;
                Ok(ret)
            }
            (IDISPLAY, 0x3c) | (IDISPLAY, 0x40) | (IBITMAP, 0x00) | (IBITMAP, 0x04) => {
                let obj = if interface == IDISPLAY { BITMAP } else { a };
                let refs = obj.wrapping_add(4);
                let n = m
                    .word(refs)?
                    .wrapping_add(if slot == 4 { u32::MAX } else { 1 });
                m.put(refs, n)?;
                if n == 0 && obj != BITMAP {
                    let pixels = m.word(obj.wrapping_add(0x20))?;
                    if pixels != 0 {
                        self.heap.release(m, pixels, true)?;
                    }
                    self.alpha.remove(&obj);
                    self.heap.release(m, obj, true)?;
                }
                match (interface, slot) {
                    (IDISPLAY, 0x40) => {
                        m.put(b, BITMAP)?;
                        Ok(0)
                    }
                    (IDISPLAY, 0x3c) => Ok(BITMAP),
                    _ => Ok(n),
                }
            }
            (IBITMAP, 0x30) => {
                m.put(b, m.half(a.wrapping_add(0x14))? as u32)?;
                m.put(b.wrapping_add(4), m.half(a.wrapping_add(0x16))? as u32)?;
                m.put(b.wrapping_add(8), 16)?;
                Ok(0)
            }
            (IBITMAP, 0x38) => {
                if a == 0 {
                    return Ok(1);
                }
                m.put(a.wrapping_add(0x10), b)?;
                m.write(a.wrapping_add(0x21), 1)?[0] = 1;
                Ok(0)
            }
            (IBITMAP, 0x3c) => {
                if a == 0 || b == 0 {
                    return Ok(1);
                }
                m.put(b, m.word(a.wrapping_add(0x10))?)?;
                Ok(0)
            }
            (IBITMAP, 0x44) => {
                let data = m.read(b, c as usize)?.to_vec();
                let image = image::load_from_memory(&data)
                    .map_err(|err| JraError::Decode(err.to_string()))?
                    .into_rgba8();
                let (w, h) = image.dimensions();
                if w == 0 || h == 0 || w > 2048 || h > 2048 {
                    return Ok(0x14);
                }
                let old = m.word(a.wrapping_add(0x20))?;
                if old != 0 {
                    self.heap.release(m, old, true)?;
                }
                let pixels = self.heap.alloc(m, 2 * w * h, true)?;
                if pixels == 0 {
                    return Ok(0x14);
                }
                for (pixel, rgb) in image.pixels().zip(
                    m.write(pixels, (2 * w * h) as usize)?
                        .as_chunks_mut::<2>()
                        .0,
                ) {
                    let color = rgb565(u32::from_le_bytes(pixel.0));
                    rgb.copy_from_slice(&color.to_le_bytes());
                }
                m.put(a.wrapping_add(8), pixels)?;
                m.put(a.wrapping_add(0x20), pixels)?;
                m.write(a.wrapping_add(0x14), 2)?
                    .copy_from_slice(&(w as u16).to_le_bytes());
                m.write(a.wrapping_add(0x16), 2)?
                    .copy_from_slice(&(h as u16).to_le_bytes());
                m.put(a.wrapping_add(0x18), w)?;
                m.put(a.wrapping_add(0x1c), 16)?;
                self.alpha.insert(a, image.pixels().map(|p| p[3]).collect());
                Ok(0)
            }
            (IDISPLAY, 0x48) => {
                if b == 0 {
                    m.put(CLIP, 0)?;
                    m.put(CLIP + 4, m.word(EVENT + 16)?)?
                } else {
                    m.move_bytes(CLIP, b, 8)?
                }
                Ok(0)
            }
            (IDISPLAY, 0x4c) => {
                m.move_bytes(b, CLIP, 8)?;
                Ok(0)
            }
            (IDISPLAY, 0x28) => {
                if b > 16 {
                    return Ok(0);
                }
                let p = BITMAP + 0x55 + 4 * b;
                let old = m.word(p)?;
                m.put(p, (c >> 8) | 0xff000000)?;
                Ok(old << 8)
            }
            (IDISPLAY, 0x10) => {
                let sp = call.sp;
                let mut x = m.word(sp)? as i32 as i64;
                let y = m.word(sp.wrapping_add(4))? as i32 as i64;
                let rect = m.word(sp.wrapping_add(8))?;
                let flags = m.word(sp.wrapping_add(12))?;
                log::debug!("text {x},{y} rect={rect:x} flags={flags:x}");
                if !matches!(rect, 0 | u32::MAX) || flags & !0x8000 != 0 {
                    return Err(unknown());
                }
                let [x0, y0, x1, y1] = clip(m, screen)?;
                let color = rgb565(m.word(BITMAP + 0x59)?);
                for i in 0..d.min(50) {
                    let ch = m.half(c.wrapping_add(i * 2))?;
                    if ch == 0 {
                        break;
                    }
                    let glyph = glyph(ch);
                    for row in 0..16 {
                        for col in 0..glyph.get_width() {
                            let px = x + col as i64;
                            let py = y + row as i64;
                            if (x0..x1).contains(&px)
                                && (y0..y1).contains(&py)
                                && glyph.get_pixel(col, row)
                            {
                                let out = LCD
                                    + 2 * (py as u32 * screen.resolution.width as u32 + px as u32);
                                m.write(out, 2)?.copy_from_slice(&color.to_le_bytes());
                            }
                        }
                    }
                    x += glyph.get_width() as i64;
                }
                Ok(0)
            }
            (IDISPLAY, 0x0c) => {
                let mut width = 0;
                let mut count = 0;
                let max = m.word(call.sp)?;
                let output = m.word(call.sp.wrapping_add(4))?;
                while count < d {
                    let ch = m.half(c.wrapping_add(2 * count))?;
                    if ch == 0 {
                        break;
                    }
                    let advance = glyph(ch).get_width() as u32;
                    if width + advance > max {
                        break;
                    }
                    width += advance;
                    count += 1;
                }
                if output != 0 {
                    m.put(output, count)?
                }
                Ok(width)
            }
            (IDISPLAY, 0x08) => {
                if c != 0 {
                    m.put(c, 20)?
                }
                if d != 0 {
                    m.put(d, 0)?
                }
                Ok(16)
            }
            (IDISPLAY, 0x24) => Ok(0), // Backlight has no host side effects.
            _ => Err(unknown()),
        }
    }
}

fn glyph(ch: u16) -> &'static unifont::Glyph {
    char::from_u32(ch as u32)
        .and_then(unifont::get_glyph)
        .unwrap_or_else(|| unifont::get_glyph('?').unwrap())
}
// The native byte order after removing the low padding byte is R, G, B.
fn rgb565(color: u32) -> u16 {
    (((color & 0xf8) << 8) | ((color & 0xfc00) >> 5) | ((color >> 19) & 31)) as u16
}
fn rect(m: &Memory, p: u32, screen: &Screen) -> Result<[i64; 4]> {
    if p == 0 {
        return Ok([
            0,
            0,
            screen.resolution.width as i64,
            screen.resolution.height as i64,
        ]);
    }
    let x = m.half(p)? as i16 as i64;
    let y = m.half(p.wrapping_add(2))? as i16 as i64;
    let w = m.half(p.wrapping_add(4))? as i16 as i64;
    let h = m.half(p.wrapping_add(6))? as i16 as i64;
    Ok([x, y, x + w, y + h])
}
fn clip(m: &Memory, screen: &Screen) -> Result<[i64; 4]> {
    let [x, y, right, bottom] = rect(m, CLIP, screen)?;
    Ok([
        x.max(0),
        y.max(0),
        right.min(screen.resolution.width as i64),
        bottom.min(screen.resolution.height as i64),
    ])
}

pub(super) fn bitmap(m: &mut Memory, ptr: u32, data: u32, w: u32, h: u32) -> Result<()> {
    m.put(ptr, IBITMAP)?;
    m.put(ptr + 4, 1)?;
    m.put(ptr + 8, data)?;
    m.put(ptr + 0x14, w | (h << 16))?;
    m.put(ptr + 0x18, w)?;
    m.put(ptr + 0x1c, 16)?;
    m.put(ptr + 0x20, 0)?;
    Ok(())
}
