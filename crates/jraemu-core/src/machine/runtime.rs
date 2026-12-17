//! Native module calls and platform service gates. Addresses are private to
//! this guest map. Only table offsets and object layouts belong to the ABI.
use super::{cpu::Cpu, heap::Heap, memory::Memory, MemoryVfs, Screen};
use crate::{JraError, JraMachine, Result};
use std::collections::BTreeMap;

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
const GATES: u32 = 0x20000;
const STACK: u32 = 0xff0000;

mod graphics;
mod stdlib;

const ISHELL: u32 = SHELL + 0x100;
const IFILE: u32 = FILE + 0x100;
const IFILEMGR: u32 = IFILE + 0x34;
const IDISPLAY: u32 = DISPLAY + 0x100;
const INETMGR: u32 = NET + 0x100;
const IBITMAP: u32 = BITMAP + 0x100;
const ITAPI: u32 = TAPI + 0x100;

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
    files: BTreeMap<u32, (String, usize)>,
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
            mem.put(obj, obj + 0x100)?
        }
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
            files: BTreeMap::new(),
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
                self.cpu.r[0] = self.service(fs, screen)?;
                self.cpu.bx(self.cpu.r[14]);
            } else {
                self.cpu
                    .step(&mut self.mem)
                    .inspect_err(|_| log::debug!("pc={pc:08x} r={:x?}", self.cpu.r))?;
            }
        }
    }

    pub fn frame(&mut self, fs: &MemoryVfs, screen: &mut Screen, mut budget: u64) -> Result<()> {
        self.ticks += 1;
        let now = self.ticks * 1000 / 30;
        while self.timers.first().is_some_and(|t| t.0 <= now) {
            let (_, callback, arg) = self.timers.remove(0);
            self.call(callback, &[arg], fs, screen, &mut budget)?;
        }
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
            (IDISPLAY | IBITMAP, _) | (ISHELL, 0x4c) => {
                self.graphics(interface, slot, call, fs, screen)
            }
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
                    _ => return Err(unknown()),
                };
                m.put(c, obj)?;
                Ok(0)
            }
            (ISHELL, 0x2c) if c != d => {
                let time = self.ticks * 1000 / 30 + b as u64;
                let i = self.timers.partition_point(|t| t.0 <= time);
                self.timers.insert(i, (time, c, d));
                Ok(0)
            }
            (ISHELL, 0x30) => {
                self.timers.retain(|t| t.1 != b || t.2 != c);
                Ok(0)
            }
            (INETMGR, 0x14) => Ok(0), // OpenSocket unavailable.
            (INETMGR, 0x40) => {
                m.put(NET + 8, b)?;
                Ok(0)
            }
            (INETMGR, 0x30) => Ok(0), // No provisioned network profiles.
            (ISHELL, 0xb0) => {
                log::debug!("device query {b:#x} unavailable");
                Ok(1)
            }
            (IFILEMGR, 0x1c) => Ok(u32::from(!fs.exists(&cstring(m, b)?.to_ascii_lowercase()))),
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
                self.files.insert(handle, (path, 0));
                Ok(handle)
            }
            (IFILE, 0x04) => {
                self.files.remove(&a).ok_or_else(unknown)?;
                Ok(0)
            }
            (IFILE, 0x0c) => {
                let (path, pos) = self.files.get_mut(&a).ok_or_else(unknown)?;
                let bytes = fs.bytes(path)?;
                let n = (c as usize).min(bytes.len() - *pos);
                if n > 0 {
                    m.write(b, n)?.copy_from_slice(&bytes[*pos..*pos + n]);
                    *pos += n
                }
                Ok(n as u32)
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
