//! ARMv5 user-mode interpreter. r15 stores the next fetch address between steps.
use super::memory::Memory;
use crate::{JraError, Result};

const PC: usize = 15;
const LR: usize = 14;
const SP: usize = 13;

#[derive(Default)]
pub(super) struct Cpu {
    pub r: [u32; 16],
    thumb: bool,
    n: bool,
    z: bool,
    c: bool,
    v: bool,
    q: bool,
}

fn sign(value: u32, bits: u32) -> u32 {
    (((value << (32 - bits)) as i32) >> (32 - bits)) as u32
}

impl Cpu {
    pub fn bx(&mut self, target: u32) {
        self.thumb = target & 1 != 0;
        self.jump(target);
    }
    fn jump(&mut self, target: u32) {
        self.r[PC] = target & if self.thumb { !1 } else { !3 };
    }
    fn reg(&self, i: usize) -> u32 {
        if i == PC {
            self.r[PC].wrapping_add(if self.thumb { 2 } else { 4 })
        } else {
            self.r[i]
        }
    }
    fn condition(&self, cc: u32) -> bool {
        let yes = match cc >> 1 {
            0 => self.z,
            1 => self.c,
            2 => self.n,
            3 => self.v,
            4 => self.c && !self.z,
            5 => self.n == self.v,
            6 => !self.z && self.n == self.v,
            _ => true,
        };
        yes ^ (cc & 1 != 0)
    }
    fn nz(&mut self, value: u32) {
        self.n = value >> 31 != 0;
        self.z = value == 0;
    }
    // SUB and SBC use the complement of the subtrahend and carry = !borrow.
    fn add(&mut self, a: u32, b: u32, carry: bool, flags: bool) -> u32 {
        let sum = a as u64 + b as u64 + carry as u64;
        let result = sum as u32;
        if flags {
            self.nz(result);
            self.c = sum >> 32 != 0;
            self.v = ((a ^ result) & (b ^ result)) >> 31 != 0;
        }
        result
    }
    fn shift(&self, x: u32, kind: u32, mut amount: u32, immediate: bool) -> (u32, bool) {
        if amount == 0 {
            if !immediate || kind == 0 {
                return (x, self.c);
            }
            if kind == 3 {
                return ((x >> 1) | ((self.c as u32) << 31), x & 1 != 0);
            }
            amount = 32;
        }
        match kind {
            0 => (
                x.checked_shl(amount).unwrap_or(0),
                amount <= 32 && (x >> (32 - amount)) & 1 != 0,
            ),
            1 => (
                x.checked_shr(amount).unwrap_or(0),
                amount <= 32 && (x >> (amount - 1)) & 1 != 0,
            ),
            2 => (
                ((x as i32) >> amount.min(31)) as u32,
                (x >> (amount - 1).min(31)) & 1 != 0,
            ),
            _ => {
                let v = x.rotate_right(amount);
                (v, v >> 31 != 0)
            }
        }
    }
    fn alu(&mut self, op: u32, a: u32, b: u32, carry: bool, flags: bool) -> u32 {
        let value = match op {
            0 | 8 => a & b,
            1 | 9 => a ^ b,
            2 | 10 => return self.add(a, !b, true, flags),
            3 => return self.add(b, !a, true, flags),
            4 | 11 => return self.add(a, b, false, flags),
            5 => return self.add(a, b, self.c, flags),
            6 => return self.add(a, !b, self.c, flags),
            7 => return self.add(b, !a, self.c, flags),
            12 => a | b,
            13 => b,
            14 => a & !b,
            _ => !b,
        };
        if flags {
            self.nz(value);
            self.c = carry;
        }
        value
    }
    // Transfer kind uses the Thumb register-offset encoding.
    fn transfer(&mut self, m: &mut Memory, kind: u32, rd: usize, a: u32) -> Result<()> {
        let x = self.reg(rd);
        let v = match kind {
            0 => return m.put(a, x),
            1 => {
                m.write(a, 2)?.copy_from_slice(&(x as u16).to_le_bytes());
                return Ok(());
            }
            2 => {
                m.write(a, 1)?[0] = x as u8;
                return Ok(());
            }
            3 => sign(m.byte(a)? as u32, 8),
            4 => m.word(a)?,
            5 => m.half(a)? as u32,
            6 => m.byte(a)? as u32,
            _ => sign(m.half(a)? as u32, 16),
        };
        if rd == PC {
            self.bx(v)
        } else {
            self.r[rd] = v
        }
        Ok(())
    }
    fn block(&mut self, m: &mut Memory, list: u32, mut a: u32, load: bool) -> Result<()> {
        for i in 0..16 {
            if list & (1 << i) != 0 {
                self.transfer(m, if load { 4 } else { 0 }, i, a)?;
                a = a.wrapping_add(4);
            }
        }
        Ok(())
    }

    pub fn step(&mut self, m: &mut Memory) -> Result<()> {
        let pc = self.r[PC];
        let op = m.fetch(pc, self.thumb)?;
        self.r[PC] = pc.wrapping_add(if self.thumb { 2 } else { 4 });
        log::trace!(target: "jraemu_core::cpu", "{pc:08x} {op:08x} {:x?}", self.r);
        if self.thumb {
            self.thumb_step(m, pc, op)
        } else {
            self.arm(m, pc, op)
        }
    }

    fn arm(&mut self, m: &mut Memory, pc: u32, op: u32) -> Result<()> {
        let bad = || JraError::Instruction {
            pc,
            opcode: op,
            thumb: false,
        };
        let cc = op >> 28;
        let bit = |n: u32| op & (1 << n) != 0;
        let idx = |n: u32| ((op >> n) & 15) as usize;
        let (rn, rd, rs, rm) = (idx(16), idx(12), idx(8), idx(0));
        let base = self.reg(rn);
        let next = self.reg(PC);
        let s = bit(20);
        if cc == 15 {
            if op & 0xfe00_0000 != 0xfa00_0000 {
                return Err(bad());
            }
            self.r[LR] = self.r[PC];
            self.bx(next.wrapping_add(sign(op << 2, 26)) | 1 | ((op >> 23) & 2));
            return Ok(());
        }
        if !self.condition(cc) {
            return Ok(());
        }
        let code = op & 0x0fff_ffff;
        let operand = || {
            if bit(25) {
                let rotate = (rs * 2) as u32;
                let v = (op & 255).rotate_right(rotate);
                (v, if rotate == 0 { self.c } else { v >> 31 != 0 })
            } else {
                let amount = if bit(4) {
                    self.r[rs] & 255
                } else {
                    (op >> 7) & 31
                };
                let x = if bit(4) && rm == PC {
                    next.wrapping_add(4)
                } else {
                    self.reg(rm)
                };
                self.shift(x, (op >> 5) & 3, amount, !bit(4))
            }
        };
        if matches!(code & 0x0fff_fff0, 0x012fff10 | 0x012fff30) {
            let target = self.reg(rm);
            if bit(5) {
                self.r[LR] = self.r[PC]
            }
            self.bx(target);
        } else if code & 0x0fff_0ff0 == 0x016f_0f10 && rd != PC && rm != PC {
            self.r[rd] = self.r[rm].leading_zeros();
        } else if code & 0x0fff_0fff == 0x010f_0000 && rd != PC {
            self.r[rd] = (self.n as u32) << 31
                | (self.z as u32) << 30
                | (self.c as u32) << 29
                | (self.v as u32) << 28
                | (self.q as u32) << 27
                | 0x10;
        } else if code & 0x0fff_fff0 == 0x0128_f000 || code & 0x0fff_f000 == 0x0328_f000 {
            let x = operand().0;
            self.n = x >> 31 != 0;
            self.z = x & (1 << 30) != 0;
            self.c = x & (1 << 29) != 0;
            self.v = x & (1 << 28) != 0;
            self.q = x & (1 << 27) != 0;
        } else if code & 0x0ff0_f090 == 0x0160_0080 || code & 0x0ff0_0090 == 0x0100_0080 {
            // SMULxy and SMLAxy select a signed halfword from each operand.
            if [rn, rs, rm, rd].contains(&PC) {
                return Err(bad());
            }
            let half = |x: u32, top| (if top { x >> 16 } else { x }) as i16 as i32;
            let product = half(self.r[rm], bit(5)) * half(self.r[rs], bit(6));
            self.r[rn] = if bit(22) {
                product as u32
            } else {
                let (sum, overflow) = product.overflowing_add(self.r[rd] as i32);
                self.q |= overflow;
                sum as u32
            };
        } else if code & 0x0fc0_00f0 == 0x90 || code & 0x0f80_00f0 == 0x0080_0090 {
            if [rn, rd, rs, rm].contains(&PC) {
                return Err(bad());
            }
            let (x, y) = (self.r[rm], self.r[rs]);
            if bit(23) {
                if rd == rn {
                    return Err(bad());
                }
                let mut p = if bit(22) {
                    (x as i32 as i64 * y as i32 as i64) as u64
                } else {
                    x as u64 * y as u64
                };
                if bit(21) {
                    p = p.wrapping_add((base as u64) << 32 | self.r[rd] as u64)
                }
                self.r[rd] = p as u32;
                self.r[rn] = (p >> 32) as u32;
                if s {
                    self.z = p == 0;
                    self.n = p >> 63 != 0
                }
            } else {
                if !bit(21) && rd != 0 {
                    return Err(bad());
                }
                let p = x
                    .wrapping_mul(y)
                    .wrapping_add(if bit(21) { self.r[rd] } else { 0 });
                self.r[rn] = p;
                if s {
                    self.nz(p)
                }
            }
        } else if code >> 26 == 1 || code & 0x0e00_0090 == 0x90 {
            let extra = code >> 26 == 0;
            let (offset, kind) = if extra {
                let k = match ((op >> 5) & 3, s) {
                    (1, false) => 1,
                    (1, true) => 5,
                    (2 | 3, false) if rd.is_multiple_of(2) && rd < LR => {
                        if (!bit(24) && bit(21)) || (!bit(22) && rm == PC) {
                            return Err(bad());
                        }
                        if bit(5) {
                            8
                        } else {
                            9
                        }
                    }
                    (2, true) => 3,
                    (3, true) => 7,
                    _ => return Err(bad()),
                };
                let off = if bit(22) {
                    (op >> 4) & 0xf0 | op & 15
                } else if rs == 0 {
                    self.reg(rm)
                } else {
                    return Err(bad());
                };
                (off, k)
            } else {
                if bit(25) && bit(4) {
                    return Err(bad());
                }
                let off = if bit(25) {
                    self.shift(self.reg(rm), (op >> 5) & 3, (op >> 7) & 31, true)
                        .0
                } else {
                    op & 4095
                };
                (off, 4 * s as u32 + 2 * bit(22) as u32)
            };
            let writeback = !bit(24) || bit(21);
            if (writeback && (rn == PC || rn == rd)) || (rd == PC && kind & 3 != 0) {
                return Err(bad());
            }
            let end = if bit(23) {
                base.wrapping_add(offset)
            } else {
                base.wrapping_sub(offset)
            };
            let addr = if bit(24) { end } else { base };
            if kind >= 8 {
                // STRD / LDRD transfer a consecutive pair, low register first.
                if writeback && rn == rd + 1 {
                    return Err(bad());
                }
                self.block(m, 3 << rd, addr, kind == 9)?;
            } else {
                self.transfer(m, kind, rd, addr)?;
            }
            if writeback {
                self.r[rn] = end
            }
        } else if code >> 26 == 0 {
            let alu = (op >> 21) & 15;
            let test = (8..=11).contains(&alu);
            if (test && (!s || rd != 0))
                || (!test && s && rd == PC)
                || (!bit(25) && bit(4) && (rs == PC || bit(7)))
            {
                return Err(bad());
            }
            let (b, carry) = operand();
            let a = if rn == PC && !bit(25) && bit(4) {
                next.wrapping_add(4)
            } else {
                base
            };
            let result = self.alu(alu, a, b, carry, s);
            if !test {
                if rd == PC {
                    self.jump(result)
                } else {
                    self.r[rd] = result
                }
            }
        } else if code >> 25 == 4 {
            let list = op & 0xffff;
            if list == 0 || rn == PC || bit(22) || (s && bit(21) && list & (1 << rn) != 0) {
                return Err(bad());
            }
            let n = list.count_ones() * 4;
            let end = if bit(23) {
                base.wrapping_add(n)
            } else {
                base.wrapping_sub(n)
            };
            let start = if bit(23) { base } else { end };
            self.block(
                m,
                list,
                start.wrapping_add(if bit(23) == bit(24) { 4 } else { 0 }),
                s,
            )?;
            if bit(21) {
                self.r[rn] = end
            }
        } else if code >> 25 == 5 {
            if bit(24) {
                self.r[LR] = self.r[PC]
            }
            self.jump(next.wrapping_add(sign(op << 2, 26)));
        } else if code >> 24 == 15 {
            return Err(JraError::Swi { pc, opcode: op });
        } else {
            return Err(bad());
        }
        Ok(())
    }

    fn thumb_step(&mut self, m: &mut Memory, pc: u32, op: u32) -> Result<()> {
        let bad = || JraError::Instruction {
            pc,
            opcode: op,
            thumb: true,
        };
        let (d, b, t) = (
            (op & 7) as usize,
            ((op >> 3) & 7) as usize,
            ((op >> 8) & 7) as usize,
        );
        let (x, y) = (self.r[d], self.r[b]);
        let next = self.reg(PC);
        let byte = op & 255;
        let imm = (op >> 6) & 31;
        let load = op & 0x800 != 0;
        match op >> 11 {
            0..=2 => {
                let (v, c) = self.shift(y, op >> 11, imm, true);
                self.nz(v);
                self.c = c;
                self.r[d] = v;
            }
            3 => {
                let z = if op & 1024 != 0 {
                    imm & 7
                } else {
                    self.r[(imm & 7) as usize]
                };
                self.r[d] = self.alu(if op & 512 != 0 { 2 } else { 4 }, y, z, self.c, true);
            }
            4..=7 => {
                let k = [13, 10, 4, 2][((op >> 11) & 3) as usize];
                let v = self.alu(k, self.r[t], byte, self.c, true);
                if k != 10 {
                    self.r[t] = v
                }
            }
            8 if op & 1024 == 0 => {
                let k = (op >> 6) & 15;
                let v = match k {
                    2..=4 | 7 => {
                        let (v, c) = self.shift(x, if k == 7 { 3 } else { k - 2 }, y & 255, false);
                        self.nz(v);
                        self.c = c;
                        v
                    }
                    9 => self.add(0, !y, true, true),
                    13 => {
                        let v = x.wrapping_mul(y);
                        self.nz(v);
                        v
                    }
                    _ => self.alu(k, x, y, self.c, true),
                };
                if !matches!(k, 8 | 10 | 11) {
                    self.r[d] = v
                }
            }
            8 => {
                let dst = d + ((op >> 4) & 8) as usize;
                let src = self.reg(((op >> 3) & 15) as usize);
                let v = match (op >> 8) & 3 {
                    0 => self.reg(dst).wrapping_add(src),
                    1 => {
                        self.add(self.reg(dst), !src, true, true);
                        return Ok(());
                    }
                    2 => src,
                    _ => {
                        if d != 0 {
                            return Err(bad());
                        }
                        if op & 128 != 0 {
                            self.r[LR] = self.r[PC] | 1
                        }
                        self.bx(src);
                        return Ok(());
                    }
                };
                if dst == PC {
                    self.jump(v)
                } else {
                    self.r[dst] = v
                }
            }
            9 => self.r[t] = m.word((next & !3).wrapping_add(byte * 4))?,
            10 | 11 => self.transfer(
                m,
                (op >> 9) & 7,
                d,
                y.wrapping_add(self.r[(imm & 7) as usize]),
            )?,
            12..=17 => {
                let (scale, k) = match op >> 12 {
                    6 => (4, 0),
                    7 => (1, 2),
                    _ => (2, 1),
                };
                self.transfer(m, k + 4 * load as u32, d, y.wrapping_add(imm * scale))?
            }
            18 | 19 => self.transfer(m, 4 * load as u32, t, self.r[SP].wrapping_add(byte * 4))?,
            20 | 21 => {
                self.r[t] = (if load { self.r[SP] } else { next & !3 }).wrapping_add(byte * 4)
            }
            22 if op >> 8 == 0xb0 => {
                let n = (byte & 127) * 4;
                self.r[SP] = if byte & 128 == 0 {
                    self.r[SP].wrapping_add(n)
                } else {
                    self.r[SP].wrapping_sub(n)
                }
            }
            22 | 23 if op & 0x600 == 0x400 => {
                let mut list = byte;
                if op & 256 != 0 {
                    list |= 1 << if load { PC } else { LR }
                }
                if list == 0 {
                    return Err(bad());
                }
                let n = list.count_ones() * 4;
                let sp = self.r[SP];
                if load {
                    self.block(m, list, sp, true)?;
                    self.r[SP] = sp.wrapping_add(n)
                } else {
                    let a = sp.wrapping_sub(n);
                    self.block(m, list, a, false)?;
                    self.r[SP] = a
                }
            }
            24 | 25 => {
                if byte == 0 {
                    return Err(bad());
                }
                let a = self.r[t];
                self.block(m, byte, a, load)?;
                if !load || byte & (1 << t) == 0 {
                    self.r[t] = a.wrapping_add(byte.count_ones() * 4)
                }
            }
            26 | 27 => match (op >> 8) & 15 {
                15 => return Err(JraError::Swi { pc, opcode: op }),
                14 => return Err(bad()),
                cc => {
                    if self.condition(cc) {
                        self.jump(next.wrapping_add(sign(byte * 2, 9)))
                    }
                }
            },
            28 => self.jump(next.wrapping_add(sign(op << 1, 12))),
            30 => self.r[LR] = next.wrapping_add(sign(op << 12, 23)),
            29 | 31 => {
                let stay_thumb = op & 0x1000 != 0;
                if !stay_thumb && op & 1 != 0 {
                    return Err(bad());
                }
                let addr = self.r[LR].wrapping_add((op & 2047) * 2);
                self.r[LR] = self.r[PC] | 1;
                self.thumb = stay_thumb;
                self.jump(addr);
            }
            _ => return Err(bad()),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(thumb: bool) -> (Cpu, Memory) {
        let mut mem = Memory::default();
        mem.map(0x100, 0x400, true, true).unwrap();
        let mut cpu = Cpu::default();
        cpu.bx(0x100 | thumb as u32);
        cpu.r[SP] = 0x480;
        (cpu, mem)
    }

    fn execute(cpu: &mut Cpu, m: &mut Memory, op: u32) {
        m.put(cpu.r[PC], op).unwrap();
        cpu.step(m).unwrap();
    }

    #[test]
    fn thumb_blx_pair_enters_arm_then_returns_to_thumb() {
        let (mut cpu, mut m) = setup(true);
        execute(&mut cpu, &mut m, 0xf000);
        execute(&mut cpu, &mut m, 0xe802);
        assert_eq!(cpu.r[PC], 0x108);
        assert_eq!(cpu.r[LR], 0x105);
        assert!(!cpu.thumb);
        execute(&mut cpu, &mut m, 0xe12fff1e);
        assert!(cpu.thumb);
        assert_eq!(cpu.r[PC], 0x104);
    }

    #[test]
    fn all_arm_data_operations_and_condition_codes() {
        for (op, expected) in [
            2,
            5,
            3,
            0xffff_fffd,
            9,
            10,
            3,
            0xffff_fffd,
            2,
            5,
            3,
            9,
            7,
            3,
            4,
            !3u32,
        ]
        .into_iter()
        .enumerate()
        {
            let (mut cpu, mut m) = setup(false);
            cpu.r[1] = 6;
            cpu.c = true;
            execute(&mut cpu, &mut m, 0xe2110003 | ((op as u32) << 21));
            if (8..=11).contains(&op) {
                assert_eq!(cpu.r[0], 0)
            } else {
                assert_eq!(cpu.r[0], expected)
            }
            assert_eq!(cpu.n, expected >> 31 != 0);
            assert_eq!(cpu.z, expected == 0);
        }
        let (mut cpu, mut m) = setup(false);
        cpu.r[0] = i32::MAX as u32;
        execute(&mut cpu, &mut m, 0xe2900001); // ADDS
        assert!(cpu.n && cpu.v && !cpu.c && !cpu.z);
        for (cc, expected) in [
            false, true, false, true, true, false, true, false, false, true, true, false, true,
            false, true,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(cpu.condition(cc as u32), expected);
        }
        execute(&mut cpu, &mut m, 0x03a00001); // MOVEQ
        assert_eq!(cpu.r[0], 0x80000000);
        execute(&mut cpu, &mut m, 0xe0900000);
        assert!(!cpu.n && cpu.v && cpu.c && cpu.z);
        execute(&mut cpu, &mut m, 0xe2500001); // SUBS
        assert!(cpu.n && !cpu.v && !cpu.c && !cpu.z);
        execute(&mut cpu, &mut m, 0xe2d00000); // SBCS with borrow
        assert_eq!(cpu.r[0], u32::MAX - 1);
        assert!(cpu.c);
    }

    #[test]
    fn shifter_boundaries_rrx_register_and_status() {
        let (mut cpu, mut m) = setup(false);
        let x = 0x80000001;
        cpu.c = true;
        for (kind, amount, imm, expected) in [
            (0, 0, true, (x, true)),
            (0, 32, false, (0, true)),
            (0, 33, false, (0, false)),
            (1, 0, true, (0, true)),
            (1, 0, false, (x, true)),
            (1, 255, false, (0, false)),
            (2, 32, false, (!0, true)),
            (2, 1, true, (0xc0000000, true)),
            (3, 0, true, (0xc0000000, true)),
            (3, 32, false, (x, true)),
            (3, 4, true, (0x18000000, false)),
        ] {
            assert_eq!(cpu.shift(x, kind, amount, imm), expected)
        }
        cpu.r[1] = x;
        cpu.r[2] = 0x101;
        execute(&mut cpu, &mut m, 0xe1b00211); // MOVS r0,r1,LSL r2
        assert_eq!(cpu.r[0], 2);
        assert!(cpu.c);
        execute(&mut cpu, &mut m, 0xe3b00102); // rotated immediate
        assert_eq!(cpu.r[0], 0x80000000);
        assert!(cpu.c);
        execute(&mut cpu, &mut m, 0xe128f001);
        execute(&mut cpu, &mut m, 0xe10f0000);
        assert_eq!(cpu.r[0], 0x80000010);
        execute(&mut cpu, &mut m, 0xe16f3f12);
        assert_eq!(cpu.r[3], 23);
    }

    #[test]
    fn short_long_signed_unsigned_multiply_accumulate() {
        let (mut cpu, mut m) = setup(false);
        cpu.r[1] = !1;
        cpu.r[2] = 3;
        execute(&mut cpu, &mut m, 0xe0100291);
        assert_eq!(cpu.r[0], !5);
        assert!(cpu.n);
        cpu.r[3] = 10;
        execute(&mut cpu, &mut m, 0xe0203291);
        assert_eq!(cpu.r[0], 4);
        execute(&mut cpu, &mut m, 0xe0830291);
        assert_eq!((cpu.r[3], cpu.r[0]), (2, !5));
        execute(&mut cpu, &mut m, 0xe0d30291);
        assert_eq!((cpu.r[3], cpu.r[0]), (!0, !5));
        assert!(cpu.n);
        execute(&mut cpu, &mut m, 0xe0f30291);
        assert_eq!((cpu.r[3], cpu.r[0]), (!0, !11));
        execute(&mut cpu, &mut m, 0xe0a30291);
        assert_eq!((cpu.r[3], cpu.r[0]), (2, !17));
    }

    #[test]
    fn arm_transfers_writeback_signed_extensions_and_shifted_index() {
        let (mut cpu, mut m) = setup(false);
        cpu.r[1] = 0x300;
        cpu.r[2] = 0x112280ff;
        cpu.r[3] = 2;
        execute(&mut cpu, &mut m, 0xe5a12004); // STR pre-index
        execute(&mut cpu, &mut m, 0xe4110004); // LDR post-index
        assert_eq!((cpu.r[0], cpu.r[1]), (0x112280ff, 0x300));
        execute(&mut cpu, &mut m, 0xe7910083);
        assert_eq!(cpu.r[0], 0x112280ff);
        execute(&mut cpu, &mut m, 0xe1c120b2);
        execute(&mut cpu, &mut m, 0xe19100b3);
        assert_eq!(cpu.r[0], 0x80ff);
        execute(&mut cpu, &mut m, 0xe1d100f2);
        assert_eq!(cpu.r[0], 0xffff80ff);
        execute(&mut cpu, &mut m, 0xe5c12000);
        execute(&mut cpu, &mut m, 0xe5d10000);
        assert_eq!(cpu.r[0], 255);
        execute(&mut cpu, &mut m, 0xe1d100d0);
        assert_eq!(cpu.r[0], !0);
    }

    #[test]
    fn block_transfers_all_address_orders() {
        for (mode, start, end) in [
            (0, 0x2fc, 0x2f8),
            (1, 0x300, 0x308),
            (2, 0x2f8, 0x2f8),
            (3, 0x304, 0x308),
        ] {
            let (mut cpu, mut m) = setup(false);
            cpu.r[..3].copy_from_slice(&[11, 22, 0x300]);
            execute(&mut cpu, &mut m, 0xe8220003 | (mode << 23));
            assert_eq!(cpu.r[2], end);
            assert_eq!(m.word(start).unwrap(), 11);
            assert_eq!(m.word(start + 4).unwrap(), 22);
            execute(&mut cpu, &mut m, 0xe8320018 | ((mode ^ 3) << 23));
            assert_eq!(&cpu.r[2..5], &[0x300, 11, 22]);
        }
    }

    #[test]
    fn pipeline_branches_bl_bx_blx_interwork() {
        let (mut cpu, mut m) = setup(false);
        execute(&mut cpu, &mut m, 0xe1a0000f);
        assert_eq!(cpu.r[0], 0x108);
        execute(&mut cpu, &mut m, 0xeb000001);
        assert_eq!((cpu.r[PC], cpu.r[LR]), (0x110, 0x108));
        execute(&mut cpu, &mut m, 0xe12fff1e);
        execute(&mut cpu, &mut m, 0xfb000000);
        assert_eq!(cpu.r[PC], 0x112);
        assert!(cpu.thumb);
        execute(&mut cpu, &mut m, 0x4679); // MOV r1,pc
        assert_eq!(cpu.r[1], 0x116);
        execute(&mut cpu, &mut m, 0x4780); // BLX r0
        assert_eq!((cpu.r[PC], cpu.r[LR]), (0x108, 0x117));
        assert!(!cpu.thumb);
        execute(&mut cpu, &mut m, 0xe12fff3e);
        assert!(cpu.thumb);
        assert_eq!(cpu.r[PC], 0x116);
        m.put(0x120, 0xdeadbeef).unwrap();
        execute(&mut cpu, &mut m, 0x4a02);
        assert_eq!(cpu.r[2], 0xdeadbeef);
        execute(&mut cpu, &mut m, 0x4770);
        assert!(!cpu.thumb);
        assert_eq!(cpu.r[PC], 0x10c);
        execute(&mut cpu, &mut m, 0xeafffffe);
        assert_eq!(cpu.r[PC], 0x10c);
    }

    #[test]
    fn thumb_alu_high_registers_and_branches() {
        let (mut cpu, mut m) = setup(true);
        for op in [
            0x2003, 0x2102, 0x0040, 0x1840, 0x1e40, 0x3001, 0x3802, 0x4348, 0x4680, 0x4440, 0x2818,
        ] {
            execute(&mut cpu, &mut m, op);
        }
        assert_eq!((cpu.r[0], cpu.r[8]), (24, 12));
        assert!(cpu.z && cpu.c);
        execute(&mut cpu, &mut m, 0xd101);
        assert_eq!(cpu.r[PC], 0x118);
        execute(&mut cpu, &mut m, 0xd001);
        assert_eq!(cpu.r[PC], 0x11e);
        execute(&mut cpu, &mut m, 0xe001);
        assert_eq!(cpu.r[PC], 0x124);
        execute(&mut cpu, &mut m, 0xf000);
        execute(&mut cpu, &mut m, 0xf802);
        assert_eq!((cpu.r[PC], cpu.r[LR]), (0x12c, 0x129));
        assert!(cpu.thumb);
    }

    #[test]
    fn thumb_memory_stack_and_multiple() {
        let (mut cpu, mut m) = setup(true);
        cpu.r[..3].copy_from_slice(&[0x80ff, 0x300, 2]);
        for op in [
            0x5288, 0x568b, 0x5e8c, 0x6048, 0x684d, 0x7048, 0x784e, 0x8088, 0x888f,
        ] {
            execute(&mut cpu, &mut m, op)
        }
        assert_eq!(&cpu.r[3..8], &[!0, 0xffff80ff, 0x80ff, 255, 0x80ff]);
        for op in [
            0xb084, 0x9002, 0x9b02, 0xac01, 0xb004, 0xc105, 0x3908, 0xc960,
        ] {
            execute(&mut cpu, &mut m, op)
        }
        assert_eq!(&cpu.r[3..7], &[0x80ff, 0x474, 0x80ff, 2]);
        cpu.r[LR] = 0x200;
        execute(&mut cpu, &mut m, 0xb505);
        execute(&mut cpu, &mut m, 0xbd18);
        assert_eq!(&cpu.r[3..5], &[0x80ff, 2]);
        assert!(!cpu.thumb);
        assert_eq!((cpu.r[SP], cpu.r[PC]), (0x480, 0x200));
    }

    #[test]
    fn undefined_swi_and_bus_faults_are_distinct() {
        for (thumb, op) in [
            (true, 0xde00),
            (true, 0xbe00),
            (false, 0xe7f000f0),
            (false, 0xee000010),
            (false, 0xffffffff),
        ] {
            let (mut cpu, mut m) = setup(thumb);
            m.put(0x100, op).unwrap();
            assert!(
                matches!(cpu.step(&mut m),Err(JraError::Instruction{pc:0x100,opcode,thumb:t}) if opcode==op&&t==thumb)
            );
        }
        for (thumb, op) in [(true, 0xdf12), (false, 0xef123456)] {
            let (mut cpu, mut m) = setup(thumb);
            m.put(0x100, op).unwrap();
            assert!(matches!(cpu.step(&mut m),Err(JraError::Swi{pc:0x100,opcode}) if opcode==op));
        }
        let (mut cpu, mut m) = setup(false);
        m.put(0x100, 0xe5901000).unwrap();
        assert!(matches!(
            cpu.step(&mut m),
            Err(JraError::Memory {
                address: 0,
                access: "read",
                ..
            })
        ));
    }

    #[test]
    fn signed_halfword_multiply_and_sticky_saturation_flag() {
        let (mut cpu, mut m) = setup(false);
        cpu.r[0] = 0xfffe_0003;
        cpu.r[1] = 0x0004_fffb;
        execute(&mut cpu, &mut m, 0xe162_01e0); // SMULTT r2, r0, r1
        assert_eq!(cpu.r[2] as i32, -8);
        cpu.r[3] = i32::MIN as u32;
        execute(&mut cpu, &mut m, 0xe104_3180); // SMLABB r4, r0, r1, r3
        assert_eq!(cpu.r[4], 0x7fff_fff1);
        execute(&mut cpu, &mut m, 0xe105_2180);
        execute(&mut cpu, &mut m, 0xe10f_6000); // MRS r6, CPSR
        assert_ne!(cpu.r[6] & (1 << 27), 0);
        execute(&mut cpu, &mut m, 0xe328_f000);
        execute(&mut cpu, &mut m, 0xe10f_6000);
        assert_eq!(cpu.r[6] & (1 << 27), 0);
    }

    #[test]
    fn doubleword_transfer_preserves_register_order_and_writeback() {
        let (mut cpu, mut m) = setup(false);
        cpu.r[..3].copy_from_slice(&[0x1234, 0x5678, 0x300]);
        execute(&mut cpu, &mut m, 0xe1e2_00f8); // STRD r0, r1, [r2, #8]!
        assert_eq!(cpu.r[2], 0x308);
        assert_eq!(m.word(0x308).unwrap(), 0x1234);
        assert_eq!(m.word(0x30c).unwrap(), 0x5678);
        execute(&mut cpu, &mut m, 0xe042_40d8); // LDRD r4, r5, [r2], #-8
        assert_eq!(&cpu.r[4..6], &[0x1234, 0x5678]);
        assert_eq!(cpu.r[2], 0x300);
    }
}
