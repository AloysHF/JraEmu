//! Native module calls and platform service gates. Addresses are private to
//! this guest map. Only table offsets and object layouts belong to the ABI.
use super::{cpu::Cpu, heap::Heap, memory::Memory, InputState, JraKey, MemoryVfs, Screen};
use crate::{JraError, JraMachine, Result};
use std::collections::{BTreeMap, VecDeque};

const HELPER: u32 = 0x10000;
const SHELL: u32 = 0x11000;
const FILE: u32 = 0x12000;
const MANAGER: u32 = 0x13000;
const EXT: u32 = 0x14000;
const OS: u32 = 0x15000;
const MODULE: u32 = 0x16000;
const APPLET: u32 = 0x17000;
const RETURN: u32 = 0x18000;
const DISPLAY: u32 = 0x19000;
const EVENT: u32 = 0x1a000;
const LCD: u32 = 0x1000000;
const BITMAP: u32 = 0x1d000;
const CLIP: u32 = BITMAP + 0x4c;
const TAPI: u32 = 0x1c000;
const NET: u32 = 0x1b000;
const IGRAPHICS: u32 = 0x1e000;
const IMEDIA: u32 = 0x1f000;
const ITHREAD: u32 = 0x1f200;
const GATES: u32 = 0x20000;
const STACK: u32 = 0xff0000;
const THREAD_STACK: u32 = 0xfe0000;
const RESUME_SENTINEL: u32 = 0x00f2_f2f2;

mod graphics;
mod media;
mod stdlib;
mod thread;

const ISHELL: u32 = SHELL + 0x100;
const IFILE: u32 = FILE + 0x100;
const IFILEMGR: u32 = IFILE + 0x34;
const IDISPLAY: u32 = DISPLAY + 0x100;
const INETMGR: u32 = NET + 0x100;
const IBITMAP: u32 = BITMAP + 0x100;
const ITAPI: u32 = TAPI + 0x100;
const IGRAPHICS_VT: u32 = IGRAPHICS + 0x100;
const IMEDIA_VT: u32 = IMEDIA + 0x100;
const ITHREAD_VT: u32 = ITHREAD + 0x100;

const TABLES: &[(u32, u32)] = &[
    (HELPER, 0x1a0),
    (EXT, 0x1a4),
    (OS, 0x6f0),
    (ISHELL, 0xe8),
    (IFILE, 0x34),
    (IFILEMGR, 0x50),
    (IDISPLAY, 0x8c),
    (INETMGR, 0x44),
    (IBITMAP, 0x50),
    (ITAPI, 0x2c),
    (IGRAPHICS_VT, 0xb0),
    (IMEDIA_VT, 0x38),
    (ITHREAD_VT, 0x30),
];

#[derive(Clone, Copy)]
struct Call {
    pc: u32,
    lr: u32,
    args: [u32; 4],
    sp: u32,
}
impl Call {
    fn unknown(self) -> JraError {
        JraError::Service {
            pc: self.pc,
            lr: self.lr,
            args: self.args,
        }
    }
}

pub(crate) struct Runtime {
    cpu: Cpu,
    mem: Memory,
    heap: Heap,
    alpha: BTreeMap<u32, Vec<u8>>,
    pub(crate) presentations: u64,
    ticks: u64,
    timers: Vec<(u64, u32, u32)>,
    messages: VecDeque<(u32, u32, u32)>,
    threads: Vec<u32>,
    thread_cpus: BTreeMap<u32, Cpu>,
    thread_yield: Option<u32>,
    thread_exit: Option<(u32, u32)>,
    files: BTreeMap<u32, (String, usize)>,
    media_state: u32,
    rand_state: u32,
    app: u32,
    handler: u32,
    keys_down: u32,
    touch_down: Option<(u16, u16)>,
}

impl Runtime {
    fn new() -> Result<Self> {
        let mut mem = Memory::default();
        mem.map(0x10000, 0x20000, true, false)?;
        mem.map(0xf00000, 0x100000, true, false)?;
        let heap = Heap::new(&mut mem)?;
        // Unsupported slots trap at their own address, including holes.
        for &(table, len) in TABLES {
            for slot in (table..table + len).step_by(4) {
                mem.put(slot, slot + GATES)?;
            }
        }
        for obj in [SHELL, FILE, DISPLAY, NET, TAPI, BITMAP] {
            mem.put(obj, obj + 0x100)?;
        }
        mem.put(DISPLAY + 4, 1)?;
        mem.put(MANAGER, IFILEMGR)?;
        mem.put(HELPER + 0x190, EXT)?;
        mem.put(HELPER + 0x19c, OS)?;
        mem.put(SHELL + 4, 1)?;
        Ok(Self {
            cpu: Cpu::default(),
            mem,
            heap,
            alpha: BTreeMap::new(),
            presentations: 0,
            ticks: 0,
            timers: vec![],
            messages: VecDeque::new(),
            threads: vec![],
            thread_cpus: BTreeMap::new(),
            thread_yield: None,
            thread_exit: None,
            files: BTreeMap::new(),
            media_state: 1,
            rand_state: 0x1234_5678,
            app: 0,
            handler: 0,
            keys_down: 0,
            touch_down: None,
        })
    }

    pub fn boot(machine: &JraMachine, screen: &mut Screen, mut budget: u64) -> Result<Self> {
        let image = machine.prepare_entry(0x10009c, SHELL, HELPER, MODULE)?;
        let id = machine
            .aif
            .as_ref()
            .and_then(|a| a.app_id())
            .ok_or_else(|| JraError::InvalidManifest("missing application ID".into()))?;
        let mut rt = Self::new()?;
        rt.mem.map(image.base, image.bytes.len(), true, true)?;
        rt.mem
            .write(image.base, image.bytes.len())?
            .copy_from_slice(&image.bytes);
        rt.mem.put(DISPLAY + 8, BITMAP)?;
        rt.mem.put(SHELL + 8, id)?;
        rt.mem.put(EVENT + 4, id)?;
        rt.mem.put(
            EVENT + 16,
            screen.resolution.width as u32 | ((screen.resolution.height as u32) << 16),
        )?;
        rt.mem.put(CLIP + 4, rt.mem.word(EVENT + 16)?)?;
        let res = screen.resolution;
        rt.mem.map(LCD, res.pixel_count() * 2, true, false)?;
        graphics::bitmap(
            &mut rt.mem,
            BITMAP,
            LCD,
            res.width as u32,
            res.height as u32,
        )?;
        let fs = &machine.fs;
        let code = rt.call(image.pc, &image.arguments, fs, screen, &mut budget)?;
        let module = rt.mem.word(MODULE)?;
        if code != 0 || module == 0 {
            return Err(JraError::Guest {
                stage: "module entry",
                code,
            });
        }
        let create = rt.mem.word(rt.mem.word(module)?.wrapping_add(8))?;
        let code = rt.call(
            create,
            &[module, SHELL, id, APPLET],
            fs,
            screen,
            &mut budget,
        )?;
        let app = rt.mem.word(APPLET)?;
        if code != 0 || app == 0 {
            return Err(JraError::Guest {
                stage: "applet creation",
                code,
            });
        }
        let handle = rt.mem.word(rt.mem.word(app)?.wrapping_add(8))?;
        rt.call(handle, &[app, 0, 0, EVENT], fs, screen, &mut budget)?;
        rt.app = app;
        rt.handler = handle;
        Ok(rt)
    }

    fn call(
        &mut self,
        entry: u32,
        args: &[u32],
        fs: &MemoryVfs,
        screen: &mut Screen,
        budget: &mut u64,
    ) -> Result<u32> {
        log::debug!("call {entry:08x} {args:x?}");
        self.cpu.r[..args.len()].copy_from_slice(args);
        self.cpu.r[13] = STACK;
        self.cpu.r[14] = RETURN;
        self.cpu.bx(entry);
        loop {
            let pc = self.cpu.r[15];
            if pc == RETURN {
                log::debug!("return {:x} remaining {budget}", self.cpu.r[0]);
                return Ok(self.cpu.r[0]);
            }
            *budget = budget.checked_sub(1).ok_or(JraError::Budget { pc })?;
            if (0x30000..0x40000).contains(&pc) {
                let value = self.service(fs, screen)?;
                self.cpu.r[0] = value;
                self.cpu.bx(self.cpu.r[14]);
            } else {
                self.cpu.step(&mut self.mem)?;
            }
        }
    }

    pub fn frame(
        &mut self,
        fs: &MemoryVfs,
        screen: &mut Screen,
        input: &InputState,
        mut budget: u64,
    ) -> Result<()> {
        self.ticks += 1;
        self.deliver_keys(input, fs, screen, &mut budget)?;
        self.deliver_pointer(input, fs, screen, &mut budget)?;
        self.dispatch_messages(fs, screen, &mut budget)?;
        self.run_threads(fs, screen, &mut budget)?;
        let now = self.ticks * 1000 / 30;
        while self.timers.first().is_some_and(|t| t.0 <= now) {
            let (_, callback, arg) = self.timers.remove(0);
            if callback == RESUME_SENTINEL {
                self.resume_thread(arg, fs, screen, &mut budget)?;
            } else {
                self.call(callback, &[arg], fs, screen, &mut budget)?;
            }
            self.dispatch_messages(fs, screen, &mut budget)?;
            self.run_threads(fs, screen, &mut budget)?;
        }
        Ok(())
    }

    fn dispatch_messages(
        &mut self,
        fs: &MemoryVfs,
        screen: &mut Screen,
        budget: &mut u64,
    ) -> Result<()> {
        // Events queued by a handler are delivered before the next input or timer.
        let mut budget_events = 256;
        while let Some((event, wparam, dwparam)) = self.messages.pop_front() {
            budget_events -= 1;
            if budget_events == 0 {
                return Err(JraError::Budget { pc: self.cpu.r[15] });
            }
            self.call(
                self.handler,
                &[self.app, event, wparam, dwparam],
                fs,
                screen,
                budget,
            )?;
        }
        Ok(())
    }

    fn deliver_keys(
        &mut self,
        input: &InputState,
        fs: &MemoryVfs,
        screen: &mut Screen,
        budget: &mut u64,
    ) -> Result<()> {
        const KEYS: [JraKey; 19] = [
            JraKey::Up,
            JraKey::Down,
            JraKey::Left,
            JraKey::Right,
            JraKey::Ok,
            JraKey::LeftSoft,
            JraKey::RightSoft,
            JraKey::Star,
            JraKey::Hash,
            JraKey::Digits(0),
            JraKey::Digits(1),
            JraKey::Digits(2),
            JraKey::Digits(3),
            JraKey::Digits(4),
            JraKey::Digits(5),
            JraKey::Digits(6),
            JraKey::Digits(7),
            JraKey::Digits(8),
            JraKey::Digits(9),
        ];
        let mut mask = 0u32;
        for (i, &key) in KEYS.iter().enumerate() {
            let bit = 1u32 << i;
            let now = input.is_down(key);
            let was = self.keys_down & bit != 0;
            if now {
                mask |= bit;
            }
            if now == was {
                continue;
            }
            let avk = match key {
                JraKey::Up => 0xe031,
                JraKey::Down => 0xe032,
                JraKey::Left => 0xe033,
                JraKey::Right => 0xe034,
                JraKey::Ok => 0xe035,
                JraKey::LeftSoft => 0xe036,
                JraKey::RightSoft => 0xe037,
                JraKey::Star => 0xe02b,
                JraKey::Hash => 0xe02c,
                JraKey::Digits(d) => 0xe021 + u32::from(d.min(9)),
            };
            let event = if now { 0x101 } else { 0x102 };
            self.call(self.handler, &[self.app, event, avk, 0], fs, screen, budget)?;
            if now {
                self.call(self.handler, &[self.app, 0x100, avk, 0], fs, screen, budget)?;
            }
        }
        self.keys_down = mask;
        Ok(())
    }

    /// Delivers guest pen events using the firmware's event codes.
    ///
    /// A press starts with pen-down (0x723) followed by a move (0x724), a
    /// drag reports moves (0x724), and releasing reports pen-up (0x726) at
    /// the last held coordinates. The coordinates travel as wparam/dwparam.
    fn deliver_pointer(
        &mut self,
        input: &InputState,
        fs: &MemoryVfs,
        screen: &mut Screen,
        budget: &mut u64,
    ) -> Result<()> {
        let current = input.touch();
        let previous = self.touch_down;
        if current == previous {
            return Ok(());
        }
        match (previous, current) {
            (None, Some((x, y))) => {
                let coordinates = [u32::from(x), u32::from(y)];
                self.call(
                    self.handler,
                    &[self.app, 0x723, coordinates[0], coordinates[1]],
                    fs,
                    screen,
                    budget,
                )?;
                self.call(
                    self.handler,
                    &[self.app, 0x724, coordinates[0], coordinates[1]],
                    fs,
                    screen,
                    budget,
                )?;
            }
            (Some(_), Some((x, y))) => {
                self.call(
                    self.handler,
                    &[self.app, 0x724, u32::from(x), u32::from(y)],
                    fs,
                    screen,
                    budget,
                )?;
            }
            (Some((x, y)), None) => {
                self.call(
                    self.handler,
                    &[self.app, 0x726, u32::from(x), u32::from(y)],
                    fs,
                    screen,
                    budget,
                )?;
            }
            (None, None) => {}
        }
        self.touch_down = current;
        Ok(())
    }

    fn service(&mut self, fs: &MemoryVfs, screen: &mut Screen) -> Result<u32> {
        let [a, b, c, d, ..] = self.cpu.r;
        let pc = self.cpu.r[15];
        let lr = self.cpu.r[14];
        log::debug!("{lr:08x} -> {pc:08x} {a:x} {b:x} {c:x} {d:x}");
        let call = Call {
            pc,
            lr,
            args: [a, b, c, d],
            sp: self.cpu.r[13],
        };
        let unknown = || call.unknown();
        let address = pc - GATES;
        let &(interface, _) = TABLES
            .iter()
            .find(|&&(start, len)| (start..start + len).contains(&address))
            .ok_or_else(unknown)?;
        let slot = address - interface;
        let m = &mut self.mem;
        match (interface, slot) {
            (HELPER | OS | EXT, _) => self.stdlib(interface, slot, call),
            (IDISPLAY | IBITMAP | IGRAPHICS_VT, _) | (ISHELL, 0x4c) => {
                self.graphics(interface, slot, call, fs, screen)
            }
            (IMEDIA_VT, _) => self.media(slot, call),
            (ITHREAD_VT, _) => self.thread(slot, call),
            (ISHELL, 0x00) | (ISHELL, 0x04) => {
                let n = m
                    .word(SHELL + 4)?
                    .wrapping_add(if slot == 0 { 1 } else { u32::MAX });
                m.put(SHELL + 4, n)?;
                Ok(n)
            }
            (ISHELL, 0x08) => {
                let obj = match b {
                    0x01001001 => DISPLAY,
                    0x01001003 => MANAGER,
                    0x0100102e => NET,
                    0x01001007 => TAPI,
                    0x01005501 | 0x01005502 | 0x01005503 | 0x01005504 | 0x0100550a | 0x0100550b => {
                        let Some(fmt) = media::format(b) else {
                            return Ok(0xe);
                        };
                        let obj = self.heap.alloc(m, 0x1b0, false)?;
                        if obj == 0 {
                            return Ok(2);
                        }
                        m.put(obj, IMEDIA_VT)?;
                        m.put(obj + 4, 1)?;
                        m.put(obj + 0x38, 1)?;
                        m.put(obj + 0x3c, fmt)?;
                        m.put(obj + 0x40, 1)?;
                        m.put(obj + 0x44, b)?;
                        m.put(obj + 0x48, SHELL)?;
                        m.put(obj + 0x174, u32::MAX)?;
                        let n = m.word(SHELL + 4)?.wrapping_add(1);
                        m.put(SHELL + 4, n)?;
                        m.put(c, obj)?;
                        return Ok(0);
                    }
                    0x01001021 => {
                        let obj = self.heap.alloc(m, 0x100, true)?;
                        if obj == 0 {
                            return Ok(2);
                        }
                        graphics::bitmap(m, obj, obj + 0x100, 0, 0)?;
                        m.put(c, obj)?;
                        return Ok(0);
                    }
                    0x01001017 => {
                        let obj = self.heap.alloc(m, 0x60, false)?;
                        if obj == 0 {
                            return Ok(2);
                        }
                        m.put(obj, ITHREAD_VT)?;
                        m.put(obj + 4, 1)?;
                        m.put(obj + 8, SHELL)?;
                        m.put(c, obj)?;
                        return Ok(0);
                    }
                    0x01002001 => {
                        let obj = self.heap.alloc(m, 0x11c, false)?;
                        if obj == 0 {
                            return Ok(2);
                        }
                        m.put(obj, IGRAPHICS_VT)?;
                        m.put(obj + 4, 1)?;
                        m.put(obj + 0xc, SHELL)?;
                        m.put(obj + 0x10, DISPLAY)?;
                        m.put(obj + 0x24, 0xffff_fffe)?;
                        m.put(obj + 0x30, 2 | (1 << 8))?;
                        m.write(obj + 0x67, 2)?.copy_from_slice(&[0, 1]);
                        let n = m.word(SHELL + 4)?.wrapping_add(1);
                        m.put(SHELL + 4, n)?;
                        m.put(c, obj)?;
                        return Ok(0);
                    }
                    _ => return Err(unknown()),
                };
                m.put(c, obj)?;
                Ok(0)
            }
            (ISHELL, 0x2c) => {
                let (callback, arg) = if c == d && c != 0 {
                    (m.word(c + 0x10)?, m.word(c + 0x14)?)
                } else {
                    (c, d)
                };
                let time = self.ticks * 1000 / 30 + b as u64;
                let i = self.timers.partition_point(|t| t.0 <= time);
                self.timers.insert(i, (time, callback, arg));
                Ok(0)
            }
            (ISHELL, 0x30) => {
                let (callback, arg) = if b == c && b != 0 {
                    (m.word(b + 0x10)?, m.word(b + 0x14)?)
                } else {
                    (b, c)
                };
                self.timers.retain(|t| t.1 != callback || t.2 != arg);
                Ok(0)
            }
            (INETMGR, 0x00) | (INETMGR, 0x04) | (IFILEMGR, 0x00) => {
                let n = m
                    .word(NET + 4)?
                    .wrapping_add(if slot == 0 { 1 } else { u32::MAX });
                m.put(NET + 4, n)?;
                Ok(n)
            }
            (INETMGR, 0x14) => Ok(0), // OpenSocket unavailable.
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
            (ISHELL, 0x88) => {
                log::debug!("register notify cls={c:#x} mask={d:#x} pfn={b:#x}");
                Ok(0)
            }
            (ISHELL, 0x54) => {
                let s0 = m.word(call.sp)?;
                let s1 = m.word(call.sp.wrapping_add(4))?;
                log::debug!("send event {b:#x} {c:#x} {d:#x} {s0:#x} {s1:#x}");
                let id = m.word(SHELL + 8)?;
                if c == id {
                    self.messages.push_back((d, s0 & 0xffff, s1));
                }
                Ok(1)
            }
            (ISHELL, 0x14) => {
                log::debug!("start applet {b:#x} {c:#x} {d:#x} unavailable");
                Ok(1)
            }
            (ISHELL, 0x18) => Ok(0),
            (ISHELL, 0x1c) => Ok(0),
            (ISHELL, 0x20) => Ok(self.app),
            (ISHELL, 0x10) => {
                if a != 0 && b != 0 {
                    m.write(b, 0x40)?.fill(0);
                    let values = [
                        (0u32, screen.resolution.width),
                        (2, screen.resolution.height),
                        (8, 4),
                        (0xa, 0xff),
                        (0xc, 0x1f4),
                        (0xe, 0x10),
                    ];
                    for (off, value) in values {
                        m.write(b + off, 2)?
                            .copy_from_slice(&(value as u16).to_le_bytes());
                    }
                }
                Ok(0)
            }
            (ISHELL, 0xb0) => {
                log::debug!("device query {b:#x} unavailable");
                Ok(1)
            }
            (IFILEMGR, 0x1c) => Ok(u32::from(!fs.exists(&cstring(m, b)?.to_ascii_lowercase()))),
            (IFILEMGR, 0x4c) => Ok(b'C' as u32), // Root removable drive letter.
            (IFILEMGR, 0x10) | (IFILEMGR, 0x14) | (IFILEMGR, 0x18) => Ok(1), // Read-only volume.
            (IFILEMGR, 0x04) => Ok(0),
            (IFILEMGR, 0x08) | (IFILEMGR, 0x0c) => {
                let path = cstring(m, b)?.to_ascii_lowercase();
                log::debug!("file {path:?} mode/out={c:x}");
                if !fs.exists(&path) {
                    return Ok(if slot == 0x0c { 1 } else { 0 });
                }
                if slot == 0x0c {
                    m.put(c.wrapping_add(8), fs.bytes(&path)?.len() as u32)?;
                    return Ok(0);
                }
                if c != 1 {
                    return Ok(0); // Open for writing is unavailable.
                }
                let Some(handle) = (0x20000..0x30000)
                    .step_by(8)
                    .find(|p| !self.files.contains_key(p))
                else {
                    return Ok(0);
                };
                m.put(handle, IFILE)?;
                m.put(handle + 4, 1)?;
                self.files.insert(handle, (path, 0));
                Ok(handle)
            }
            (IFILE, 0x00) => {
                let n = m.word(a + 4)?.wrapping_add(1);
                m.put(a + 4, n)?;
                Ok(n)
            }
            (IFILE, 0x04) => {
                self.files.remove(&a).ok_or_else(unknown)?;
                Ok(0)
            }
            (IFILE, 0x08) => {
                self.files.get(&a).ok_or_else(unknown)?;
                Ok(1)
            }
            (IFILE, 0x0c) => {
                let (path, pos) = self.files.get_mut(&a).ok_or_else(unknown)?;
                let bytes = fs.bytes(path)?;
                let n = (c as usize).min(bytes.len().saturating_sub(*pos));
                if n > 0 {
                    m.write(b, n)?.copy_from_slice(&bytes[*pos..*pos + n]);
                    *pos += n
                }
                Ok(n as u32)
            }
            (IFILE, 0x14) => Ok(0),
            (IFILE, 0x18) => {
                if a == 0 || b == 0 {
                    return Ok(1);
                }
                let (path, _) = self.files.get(&a).ok_or_else(unknown)?;
                let size = fs.bytes(path)?.len() as u32;
                m.write(b, 0x4c)?.fill(0);
                m.put(b.wrapping_add(8), size)?;
                Ok(0)
            }
            (IFILE, 0x1c) => {
                let (path, pos) = self.files.get_mut(&a).ok_or_else(unknown)?;
                let len = fs.bytes(path)?.len() as i64;
                let offset = c as i32 as i64;
                let target = match b {
                    0 => offset,
                    1 => len + offset,
                    2 => *pos as i64 + offset,
                    _ => return Ok(1),
                };
                if !(0..=len).contains(&target) {
                    return Ok(1);
                }
                *pos = target as usize;
                Ok(0)
            }
            (IFILE, 0x20) => Ok(1),
            (IFILE, 0x30) => {
                let (path, _) = self.files.get(&a).ok_or_else(unknown)?;
                Ok(fs.bytes(path)?.len() as u32)
            }
            _ => Err(unknown()),
        }
    }
}

fn cstring(m: &Memory, p: u32) -> Result<String> {
    let mut bytes = Vec::new();
    for i in 0..4096 {
        let x = m.byte(p.wrapping_add(i))?;
        if x == 0 {
            return String::from_utf8(bytes)
                .map_err(|_| JraError::Decode("guest string encoding".into()));
        }
        bytes.push(x);
    }
    Err(JraError::Decode("unterminated guest string".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Resolution;

    fn invoke(
        rt: &mut Runtime,
        fs: &MemoryVfs,
        table: u32,
        offset: u32,
        args: [u32; 4],
    ) -> Result<u32> {
        let entry = rt.mem.word(table + offset)?;
        rt.call(
            entry,
            &args,
            fs,
            &mut Screen::new(Resolution::new(1, 1)),
            &mut 1,
        )
    }

    #[test]
    fn helper_and_os_use_distinct_heap_layouts_and_trap_unknown_slots() {
        let mut rt = Runtime::new().unwrap();
        let fs = MemoryVfs::new();
        let m = &rt.mem;
        assert_eq!(m.word(HELPER + 0x19c).unwrap(), OS);
        let ptr = invoke(&mut rt, &fs, HELPER, 0x68, [0x24, 0, 0, 0]).unwrap();
        assert_eq!(ptr, 0x400010);
        assert_eq!(rt.mem.word(ptr - 12).unwrap(), 0x40000034);
        let raw = invoke(&mut rt, &fs, OS, 0x1e0, [32, 0, 0, 0]).unwrap();
        assert_eq!(raw, 0x400040);
        invoke(&mut rt, &fs, OS, 0x14, [ptr, 0xff, 8, 0]).unwrap();
        invoke(&mut rt, &fs, HELPER, 0, [raw, ptr, 8, 0]).unwrap();
        assert_eq!(rt.mem.word(raw).unwrap(), !0);
        invoke(&mut rt, &fs, HELPER, 0x6c, [ptr, 0, 0, 0]).unwrap();
        invoke(&mut rt, &fs, OS, 0x1e4, [raw, 0, 0, 0]).unwrap();
        assert_eq!(
            invoke(&mut rt, &fs, HELPER, 0x68, [64, 0, 0, 0]).unwrap(),
            ptr
        );
        assert_eq!(rt.mem.word(ptr).unwrap(), 0);
        assert_eq!(
            invoke(&mut rt, &fs, HELPER, 0x68, [!0, 0, 0, 0]).unwrap(),
            0
        );
        assert!(matches!(
            invoke(&mut rt, &fs, OS, 0x6e0, [1, 2, 3, 4]),
            Err(JraError::Service {
                pc: 0x356e0,
                lr: RETURN,
                args: [1, 2, 3, 4]
            })
        ));
    }

    #[test]
    fn guest_files_are_read_only_with_independent_positions() {
        let mut rt = Runtime::new().unwrap();
        let mut fs = MemoryVfs::new();
        fs.write("res/sub/data", vec![1, 2, 3]).unwrap();
        let name = b"res\\sub\\data\0";
        rt.mem
            .write(EVENT, name.len())
            .unwrap()
            .copy_from_slice(name);
        let args = [MANAGER, EVENT, 1, 0];
        let a = invoke(&mut rt, &fs, IFILEMGR, 8, args).unwrap();
        let b = invoke(&mut rt, &fs, IFILEMGR, 8, args).unwrap();
        assert_ne!(a, b);
        assert_eq!(
            invoke(&mut rt, &fs, IFILEMGR, 12, [MANAGER, EVENT, MODULE, 0]).unwrap(),
            0
        );
        assert_eq!(rt.mem.word(MODULE + 8).unwrap(), 3);
        for (handle, n) in [(a, 2), (a, 1), (a, 0), (b, 2)] {
            assert_eq!(
                invoke(&mut rt, &fs, IFILE, 12, [handle, MODULE, 2, 0]).unwrap(),
                n
            );
        }
        assert_eq!(rt.mem.half(MODULE).unwrap(), 0x201);
        invoke(&mut rt, &fs, IFILE, 4, [a, 0, 0, 0]).unwrap();
        assert!(invoke(&mut rt, &fs, IFILE, 12, [a, MODULE, 1, 0]).is_err());
        rt.mem.write(EVENT, 5).unwrap().copy_from_slice(b"../x\0");
        assert_eq!(invoke(&mut rt, &fs, IFILEMGR, 8, args).unwrap(), 0);
    }

    #[test]
    fn blit_honors_source_alpha_and_clip_before_present() {
        let mut rt = Runtime::new().unwrap();
        let mut screen = Screen::new(Resolution::new(4, 1));
        let fs = MemoryVfs::new();
        rt.mem.map(LCD, 8, true, false).unwrap();
        rt.mem.put(CLIP, 1).unwrap();
        rt.mem.put(CLIP + 4, 0x10003).unwrap();
        let data = 0x21000;
        graphics::bitmap(&mut rt.mem, MODULE, data, 4, 1).unwrap();
        rt.alpha.insert(MODULE, vec![255, 255, 0, 255]);
        rt.mem.put(data, 0x07e0f800).unwrap();
        rt.mem.put(data + 4, 0xffff001f).unwrap();
        for (i, word) in [1, MODULE, 0, 0, 2].into_iter().enumerate() {
            rt.mem.put(STACK + 4 * i as u32, word).unwrap();
        }
        rt.call(
            IDISPLAY + 0x18 + GATES,
            &[DISPLAY, 0, 0, 4],
            &fs,
            &mut screen,
            &mut 1,
        )
        .unwrap();
        assert_eq!(screen.pixels, [0; 4]);
        rt.call(
            IDISPLAY + 0x1c + GATES,
            &[DISPLAY, 1],
            &fs,
            &mut screen,
            &mut 1,
        )
        .unwrap();
        assert_eq!(screen.pixels, [0, 0x7e0, 0, 0xffff]);
        assert_eq!(rt.presentations, 1);
    }

    #[test]
    fn pen_events_use_firmware_codes_and_last_coordinates() {
        let mut rt = Runtime::new().unwrap();
        let fs = MemoryVfs::new();
        let mut screen = Screen::new(Resolution::new(240, 320));
        let mut budget = 100_000;
        rt.mem.map(0x280000, 0x1000, true, true).unwrap();
        for (i, word) in [
            0xE484_1004u32, // str r1, [r4], #4
            0xE484_2004,    // str r2, [r4], #4
            0xE484_3004,    // str r3, [r4], #4
            0xE12F_FF1E,    // bx lr
        ]
        .into_iter()
        .enumerate()
        {
            rt.mem.put(0x280000 + i as u32 * 4, word).unwrap();
        }
        rt.app = 0x1234;
        rt.handler = 0x280000;
        rt.cpu.r[4] = 0x26000;
        let mut input = InputState::default();

        rt.deliver_pointer(&input, &fs, &mut screen, &mut budget)
            .unwrap();
        input.set_touch(Some((10, 20)));
        rt.deliver_pointer(&input, &fs, &mut screen, &mut budget)
            .unwrap();
        input.set_touch(Some((30, 40)));
        rt.deliver_pointer(&input, &fs, &mut screen, &mut budget)
            .unwrap();
        input.set_touch(None);
        rt.deliver_pointer(&input, &fs, &mut screen, &mut budget)
            .unwrap();
        rt.deliver_pointer(&input, &fs, &mut screen, &mut budget)
            .unwrap();

        let log: Vec<u32> = (0..12)
            .map(|i| rt.mem.word(0x26000 + i * 4).unwrap())
            .collect();
        assert_eq!(
            log,
            [
                0x723, 10, 20, // pen down
                0x724, 10, 20, // initial move
                0x724, 30, 40, // drag move
                0x726, 30, 40, // pen up at the last point
            ]
        );
    }

    #[test]
    fn display_destination_and_device_bitmap_have_different_return_conventions() {
        let mut rt = Runtime::new().unwrap();
        let fs = MemoryVfs::new();
        assert_eq!(
            invoke(&mut rt, &fs, IDISPLAY, 0x3c, [DISPLAY, 0, 0, 0]).unwrap(),
            BITMAP
        );
        assert_eq!(
            invoke(&mut rt, &fs, IDISPLAY, 0x40, [DISPLAY, MODULE, 0, 0]).unwrap(),
            0
        );
        assert_eq!(rt.mem.word(MODULE).unwrap(), BITMAP);
        assert_eq!(rt.mem.word(BITMAP + 4).unwrap(), 2);
    }
}
