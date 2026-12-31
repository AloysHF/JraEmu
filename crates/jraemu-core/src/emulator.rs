//! Headless-drivable guest machine.

use std::io::Read;
use std::path::Path;

use crate::error::{JraError, Result};
use crate::format::{apple_data, eda::Module, AifManifest, JraPackage, SignatureFile};
use crate::machine::loader::{self, LoadedModule};
use crate::machine::{runtime::Runtime, InputState, MemoryVfs, Resolution, Screen};
use crate::save_state::{self, Snapshot};

/// Emulator frame rate. The apple platform presents a 30 Hz display.
pub const FRAME_RATE: f64 = 30.0;

/// Default shared instruction budget for boot and for each subsequent frame.
pub const DEFAULT_INSTRUCTION_LIMIT: u64 = 20_000_000;

/// The state of a loaded application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineState {
    Empty,
    Loaded,
    Booted,
}

/// A platform-independent, headlessly drivable apple/JRA machine.
pub struct JraMachine {
    pub screen: Screen,
    pub input: InputState,
    pub state: MachineState,
    pub name: String,
    pub aif: Option<AifManifest>,
    /// Optional second-stage EDA file, still XOR encoded.
    pub program: Vec<u8>,
    /// Encrypted manifest entry, before apple_data_out.
    pub block: Vec<u8>,
    signature: Vec<u8>,
    pub(crate) fs: MemoryVfs,
    applets: std::collections::BTreeMap<u32, JraMachine>,
    runtime: Option<Runtime>,
    frame: u64,
    pc: u32,
    registers: Vec<u32>,
}

impl std::fmt::Debug for JraMachine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JraMachine")
            .field("state", &self.state)
            .field("name", &self.name)
            .field("frame", &self.frame)
            .finish_non_exhaustive()
    }
}

// Bound the expanded application snapshot independently of guest RAM.
fn read_resource(reader: impl Read, remaining: &mut u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(*remaining + 1).read_to_end(&mut bytes)?;
    *remaining = remaining
        .checked_sub(bytes.len() as u64)
        .ok_or_else(|| JraError::Unsupported("application exceeds 128 MiB VFS capacity".into()))?;
    Ok(bytes)
}

impl JraMachine {
    /// Creates an empty machine with a default 240×320 screen.
    pub fn new() -> Self {
        Self::with_resolution(Resolution::DEFAULT)
    }

    pub fn with_resolution(resolution: Resolution) -> Self {
        Self {
            screen: Screen::new(resolution),
            input: InputState::default(),
            state: MachineState::Empty,
            name: String::new(),
            aif: None,
            program: Vec::new(),
            block: Vec::new(),
            signature: Vec::new(),
            fs: MemoryVfs::new(),
            applets: Default::default(),
            runtime: None,
            frame: 0,
            pc: 0,
            registers: vec![0; 16],
        }
    }

    /// Loads the first application found in a `.jra` package.
    pub fn load_package(&mut self, package: &JraPackage) -> Result<()> {
        let entries = package.entries()?;
        let names: Vec<_> = entries
            .iter()
            .filter(|e| !e.is_dir)
            .map(|e| e.name.as_str())
            .collect();
        let mut archive = package.reader()?;
        let mut remaining = 128 << 20;
        self.load_files(&names, |name| {
            read_resource(archive.by_name(name)?, &mut remaining)
        })
    }

    /// Snapshot regular files without following directory links.
    pub fn load_directory(&mut self, dir: &Path) -> Result<()> {
        let mut paths = std::collections::BTreeMap::new();
        let mut todo = vec![dir.to_owned()];
        while let Some(folder) = todo.pop() {
            for item in std::fs::read_dir(folder)? {
                let item = item?;
                let ty = item.file_type()?;
                if ty.is_dir() {
                    todo.push(item.path())
                } else if ty.is_file() {
                    let path = item.path();
                    if let Some(name) = path.strip_prefix(dir).unwrap().to_str() {
                        paths.insert(name.replace('\\', "/"), path);
                    }
                }
            }
        }
        let mut names: Vec<_> = paths.keys().map(String::as_str).collect();
        names.sort_by_key(|n| n.contains('/'));
        if !names
            .iter()
            .any(|n| !n.contains('/') && n.to_ascii_lowercase().ends_with(".aif"))
        {
            return Err(JraError::InvalidManifest("no application manifest".into()));
        }
        let mut remaining = 128 << 20;
        self.load_files(&names, |n| {
            read_resource(std::fs::File::open(&paths[n])?, &mut remaining)
        })
    }

    fn load_files(
        &mut self,
        names: &[&str],
        mut read: impl FnMut(&str) -> Result<Vec<u8>>,
    ) -> Result<()> {
        let manifest = names
            .iter()
            .copied()
            .find(|name| name.to_ascii_lowercase().ends_with(".aif"))
            .ok_or_else(|| JraError::InvalidManifest("no application manifest".into()))?;
        let prefix = &manifest[..manifest.rfind(['/', '\\']).map_or(0, |i| i + 1)];
        let mut fs = MemoryVfs::new();
        for name in names {
            if let Some(rel) = name.strip_prefix(prefix) {
                if !rel.split(['/', '\\']).any(|s| s == ".." || s.contains(':')) {
                    fs.write(&rel.to_ascii_lowercase(), read(name)?)?;
                }
            }
        }
        let manifest_name = manifest[prefix.len()..].to_ascii_lowercase();
        let aif = AifManifest::parse(fs.bytes(&manifest_name)?)?;
        let optional = |name: &str| {
            if name.contains(['/', '\\', ':']) {
                return Vec::new();
            }
            fs.read(&name.to_ascii_lowercase()).unwrap_or_default()
        };
        let leaf = &manifest_name[..manifest_name.len() - 4];
        let signature = optional(&format!("{leaf}.sig"));
        let block = optional(aif.entry_point.as_deref().unwrap_or("game.bin"));
        let program = optional("app.eda");
        self.fs = fs;
        self.applets.clear();
        self.runtime = None;
        self.frame = 0;
        self.input = InputState::default();
        self.name = aif.name.clone();
        self.aif = Some(aif);
        self.signature = signature;
        self.block = block;
        self.program = program;
        self.screen.clear(0);
        self.state = MachineState::Loaded;
        Ok(())
    }

    /// Decrypt and relocate the signed entry for headless inspection. Addresses
    /// belong to the caller's guest map. This does not authenticate or run code.
    pub fn prepare_entry(
        &self,
        body_address: u32,
        shell: u32,
        helper: u32,
        output: u32,
    ) -> Result<LoadedModule> {
        let manifest = self
            .aif
            .as_ref()
            .ok_or_else(|| JraError::Unsupported("no manifest loaded".into()))?;
        let sig = SignatureFile::parse(&self.signature)?;
        if manifest.app_id() != Some(sig.key)
            || !sig
                .entries
                .iter()
                .any(|e| Some(e.name.as_str()) == manifest.entry_point.as_deref())
        {
            return Err(JraError::InvalidManifest(
                "signature metadata does not match entry".into(),
            ));
        }
        let mut data = self.block.clone();
        apple_data::decrypt(sig.key, &mut data);
        loader::load(&Module::parse(&data)?, body_address, shell, helper, output)
    }

    /// Register a loaded application for a one-way StartApplet handoff.
    pub fn register_applet(&mut self, target: JraMachine) -> Result<()> {
        if self.state != MachineState::Loaded
            || target.state != MachineState::Loaded
            || !target.applets.is_empty()
        {
            return Err(JraError::Unsupported(
                "register loaded applets before boot".into(),
            ));
        }
        let id = target
            .aif
            .as_ref()
            .and_then(AifManifest::app_id)
            .filter(|&id| id != 0)
            .ok_or_else(|| JraError::InvalidManifest("missing applet ID".into()))?;
        if self.aif.as_ref().and_then(AifManifest::app_id) == Some(id)
            || self.applets.contains_key(&id)
        {
            return Err(JraError::InvalidManifest(format!(
                "duplicate applet ID {id:#x}"
            )));
        }
        self.applets.insert(id, target);
        Ok(())
    }

    /// Execute module creation and the startup event under one shared budget.
    pub fn boot(&mut self, instruction_limit: u64) -> Result<()> {
        if self.state != MachineState::Loaded {
            return Err(JraError::Unsupported("no application loaded".into()));
        }
        let mut screen = Screen::new(self.screen.resolution);
        screen.take_dirty();
        self.runtime = Some(Runtime::boot(
            self,
            &mut screen,
            instruction_limit,
            None,
            self.applets.keys().copied(),
        )?);
        self.frame = 0;
        self.screen = screen;
        self.state = MachineState::Booted;
        Ok(())
    }

    pub fn run_frame(&mut self, instruction_limit: u64) -> Result<()> {
        let rt = self
            .runtime
            .as_mut()
            .ok_or_else(|| JraError::Unsupported("machine is not booted".into()))?;
        let result = rt.frame(&self.fs, &mut self.screen, &self.input, instruction_limit);
        if let Err(error) = result.and_then(|launch| match launch {
            Some((request, remaining)) => self.start_applet(request, remaining),
            None => Ok(()),
        }) {
            // A partially executed callback cannot be resumed as a fresh frame.
            self.runtime = None;
            self.state = MachineState::Loaded;
            return Err(error);
        }
        self.frame = self.frame.wrapping_add(1);
        self.input.end_frame();
        Ok(())
    }

    fn start_applet(
        &mut self,
        request: crate::machine::runtime::Launch,
        remaining: u64,
    ) -> Result<()> {
        let id = request.id;
        let target = self
            .applets
            .get(&id)
            .ok_or_else(|| JraError::InvalidManifest(format!("unregistered applet {id:#x}")))?;
        // Commit only after a successful boot. Keep the last presented frame
        // until the new applet publishes its own surface.
        let mut screen = self.screen.clone();
        let mut rt = Runtime::boot(
            target,
            &mut screen,
            remaining,
            Some(request),
            self.applets.keys().copied(),
        )?;
        let mut next = self.applets.remove(&id).unwrap();
        next.applets = std::mem::take(&mut self.applets);
        log::info!("started applet {id:#x} ({})", next.name);
        rt.presentations += self.presentations();
        next.runtime = Some(rt);
        next.screen = screen;
        next.frame = self.frame;
        next.input = std::mem::take(&mut self.input);
        next.state = MachineState::Booted;
        *self = next;
        Ok(())
    }

    /// Number of completed guest display updates since boot.
    pub fn presentations(&self) -> u64 {
        self.runtime.as_ref().map_or(0, |rt| rt.presentations)
    }

    pub fn frame(&self) -> u64 {
        self.frame
    }

    pub fn state(&self) -> MachineState {
        self.state
    }

    pub fn frame_pixels(&self) -> Vec<u32> {
        self.screen.as_xrgb8888()
    }

    pub fn save_state(&self) -> std::result::Result<Vec<u8>, String> {
        if self.runtime.is_some() {
            return Err("native runtime snapshots are unsupported".into());
        }
        save_state::save(&self.snapshot())
    }

    pub fn load_state(&mut self, data: &[u8]) -> std::result::Result<(), String> {
        if self.runtime.is_some() {
            return Err("native runtime snapshots are unsupported".into());
        }
        let s = save_state::load(data)?;
        self.frame = s.frame;
        self.pc = s.pc;
        self.registers = s.registers;
        Ok(())
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            frame: self.frame,
            pc: self.pc,
            registers: self.registers.clone(),
            screen_width: self.screen.resolution.width as u32,
            screen_height: self.screen.resolution.height as u32,
        }
    }
}

impl Default for JraMachine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    fn sample_package() -> JraPackage {
        let mut buf = Vec::new();
        {
            let mut w = zip::ZipWriter::new(Cursor::new(&mut buf));
            let opts = zip::write::SimpleFileOptions::default();
            let aif = b"aif\x10\x00\x00\x00\x05\x00\x00\x00abook\x20\x00\x00\x00\x0a\x00\x00\x00\xf0\x58\x72\x82\x45\x00\x66\x4e\x93\x5e\x30\x00\x00\x00\x04\x00\x00\x00\x10\x00\x00\x00\x40\x00\x00\x00\x00\x00\x04\x00\x00\x00\x0b\x00\x00\x03\x50\x00\x00\x00\x08\x00\x00\x00game.bin\x60\x00\x00\x00\x08\x00\x00\x00icon.png\x70\x00\x00\x00\x07\x00\x00\x001.00.00";
            w.start_file("abook/abook.aif", opts).unwrap();
            w.write_all(aif).unwrap();
            w.start_file("abook/font.bin", opts).unwrap();
            w.write_all(b"resource").unwrap();
            w.start_file("abook/game.bin", opts).unwrap();
            w.write_all(b"JTCUtest").unwrap();
            w.finish().unwrap();
        }
        JraPackage::from_slice(buf).unwrap()
    }

    #[test]
    fn loads_package_metadata() {
        let mut machine = JraMachine::new();
        machine.load_package(&sample_package()).unwrap();
        assert_eq!(machine.name, "abook");
        assert_eq!(machine.state(), MachineState::Loaded);
        assert_eq!(machine.block, b"JTCUtest");
        assert_eq!(machine.screen.resolution, Resolution::DEFAULT);
    }

    fn signed_machine(words: &[u32]) -> JraMachine {
        signed_application(42, words)
    }

    fn signed_application(id: u32, words: &[u32]) -> JraMachine {
        let mut aif = b"aif\x10\x00\x00\x00\x04\x00\x00\x00demo".to_vec();
        for word in [0x40u32, 4, id, 0x50, 5] {
            aif.extend(word.to_le_bytes());
        }
        aif.extend(b"x.bin");
        let mut sig = vec![1, 16, 89, 0, 0, 0];
        sig.extend(id.to_le_bytes());
        sig.extend([0, 0, 0, 0, 0, 1, 6]);
        sig.extend(b"x.bin\0");
        sig.extend([64, 0]);
        sig.extend([0; 64]);
        sig.extend([64, 0]);
        sig.extend([0; 64]);
        let mut encrypted: Vec<_> = words.iter().copied().flat_map(u32::to_le_bytes).collect();
        apple_data::encrypt(id, &mut encrypted);
        let mut machine = JraMachine::new();
        machine
            .load_files(&["demo.aif", "demo.sig", "x.bin"], |name| {
                Ok(match name {
                    "demo.aif" => aif.clone(),
                    "demo.sig" => sig.clone(),
                    "x.bin" => encrypted.clone(),
                    _ => unreachable!(),
                })
            })
            .unwrap();
        machine
    }

    #[test]
    fn prepares_only_matching_signed_entries() {
        let mut machine = signed_machine(&[0x10ffffff, 0x94, 4, 1, 0, 1, 0]);
        let encrypted = machine.block.clone();
        let entry = machine.prepare_entry(0x1000, 1, 2, 3).unwrap();
        assert_eq!(entry.bytes[8..], 0x1001u32.to_le_bytes());
        assert_eq!(machine.block, encrypted);
        machine.signature[6] ^= 1;
        assert!(matches!(
            machine.prepare_entry(0x1000, 1, 2, 3),
            Err(JraError::InvalidManifest(_))
        ));
    }

    #[test]
    fn failed_boot_preserves_loaded_state() {
        let mut machine = JraMachine::new();
        machine.load_package(&sample_package()).unwrap();
        assert!(machine.boot(1_000).is_err());
        assert_eq!(machine.state(), MachineState::Loaded);
        assert!(machine.run_frame(1).is_err());
    }

    // Module and applet vtables are relocated by the loader. The event
    // schedules a 40 ms callback which creates a display and fills it red.
    fn timer_app() -> JraMachine {
        let words = [
            0x10ffffff, 0x94, 0xc4, 4, 0, // 00: return module at +0xa0.
            0xe28f1098, 0xe5821000, 0xe3a00000, 0xe12fff1e,
            // 10: return applet at +0xb0 and save the shell.
            0xe28f0098, 0xe5830000, 0xe5801004, 0xe3a00000, 0xe12fff1e,
            // 24: tail-call SetTimer(shell,40,callback,shell).
            0xe5900004, 0xe1a03000, 0xe3a01028, 0xe28f2008, 0xe590c000, 0xe59cc02c, 0xe12fff1c,
            // 40: CreateInstance(shell,display,sp).
            0xe92d401c, 0xe59f1074, 0xe1a0200d, 0xe5903000, 0xe5933008, 0xe12fff33,
            // 58: DrawRect(display,null,0,red,fill).
            0xe59d4000, 0xe1a00004, 0xe3a01000, 0xe3a02000, 0xe3a03cff, 0xe594c000, 0xe59cc014,
            0xe3a01002, 0xe58d1000, 0xe3a01000, 0xe12fff3c,
            // 84: Update(display,1) and return.
            0xe1a00004, 0xe3a01001, 0xe594c000, 0xe59cc01c, 0xe12fff3c, 0xe8bd801c, 0,
            // a0: objects, methods, class ID and relocation offsets.
            0xa4, 0, 0, 0x10, 0xb4, 0, 0, 0x24, 0x01001001, 0xa0, 0xac, 0xb0, 0xbc,
        ];
        signed_machine(&words)
    }

    #[test]
    fn signed_guest_boot_and_timer_present_real_pixels() {
        let mut machine = timer_app();
        assert!(matches!(
            machine.boot(5),
            Err(JraError::Budget { pc: 0x1000b0 })
        ));
        assert_eq!(machine.state(), MachineState::Loaded);
        machine.boot(32).unwrap();
        assert_eq!(machine.state(), MachineState::Booted);
        assert!(!machine.screen.take_dirty());
        machine.run_frame(0).unwrap();
        assert!(!machine.screen.take_dirty());
        machine.run_frame(100).unwrap();
        assert!(machine.screen.take_dirty());
        assert!(machine.screen.pixels.iter().all(|&px| px == 0xf800));
        machine.run_frame(0).unwrap();
        assert!(!machine.screen.take_dirty());
        assert_eq!(machine.frame(), 3);
    }

    #[test]
    fn callback_fault_does_not_advance_or_resume_a_partial_frame() {
        let mut machine = timer_app();
        machine.boot(32).unwrap();
        machine.run_frame(0).unwrap();
        assert!(matches!(
            machine.run_frame(1),
            Err(JraError::Budget { pc: 0x1000e0 })
        ));
        assert_eq!(machine.frame(), 1);
        assert_eq!(machine.state(), MachineState::Loaded);
        assert!(machine.run_frame(100).is_err());
        machine.boot(32).unwrap();
        assert_eq!(machine.frame(), 0);
        assert_eq!(machine.presentations(), 0);
    }

    fn launcher() -> JraMachine {
        signed_application(
            41,
            &[
                0x10ffffff, 0x94, 0x64, 4, 0,
                // Return module at +0x44 and applet at +0x54.
                0xe28f103c, 0xe5821000, 0xe3a00000, 0xe12fff1e, 0xe28f003c, 0xe5830000, 0xe5801004,
                0xe3a00000, 0xe12fff1e,
                // Tail-call StartApplet(shell, 42, 0x20, "abc").
                0xe5900004, 0xe3a0102a, 0xe3a02020, 0xe28f3008, 0xe590c000, 0xe59cc014, 0xe12fff1c,
                0x00636261, 0x48, 0, 0, 0x10, 0x58, 0, 0, 0x24, 0x44, 0x50, 0x54, 0x60,
            ],
        )
    }

    #[test]
    fn registered_applet_runs_its_own_timer_and_presents_on_the_same_timeline() {
        let mut machine = launcher();
        machine.screen = Screen::new(Resolution::new(7, 3));
        machine.register_applet(timer_app()).unwrap();
        assert!(machine.register_applet(timer_app()).is_err());
        assert!(machine.register_applet(launcher()).is_err());
        machine.boot(32).unwrap();
        machine.run_frame(32).unwrap();
        assert_eq!(machine.aif.as_ref().unwrap().app_id(), Some(42));
        machine.run_frame(0).unwrap();
        assert_eq!(machine.presentations(), 0);
        machine.run_frame(100).unwrap();
        assert_eq!(machine.frame(), 3);
        assert_eq!(machine.presentations(), 1);
        assert_eq!(machine.screen.pixels, [0xf800; 21]);
    }

    #[test]
    fn failed_applet_boot_preserves_the_launcher_for_retry() {
        let mut machine = launcher();
        machine.register_applet(timer_app()).unwrap();
        machine.boot(32).unwrap();
        assert!(matches!(machine.run_frame(1), Err(JraError::Budget { .. })));
        assert_eq!(machine.frame(), 0);
        assert_eq!(machine.state(), MachineState::Loaded);
        assert_eq!(machine.aif.as_ref().unwrap().app_id(), Some(41));
        machine.boot(32).unwrap();
        machine.run_frame(32).unwrap();
        assert_eq!(machine.aif.as_ref().unwrap().app_id(), Some(42));
    }
}
