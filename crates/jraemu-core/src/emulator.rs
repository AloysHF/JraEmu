//! Headless-drivable guest machine.

use std::path::Path;

use crate::error::{JraError, Result};
use crate::format::{apple_data, eda::Module, AifManifest, JraPackage, SignatureFile};
use crate::machine::loader::{self, LoadedModule};
use crate::machine::{InputState, Resolution, Screen};
use crate::save_state::{self, Snapshot};

/// Emulator frame rate. The apple platform presents a 30 Hz display.
pub const FRAME_RATE: f64 = 30.0;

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
        self.load_files(&names, |name| package.read_entry(name))
    }

    /// Load immediate children only. Never resolve a guest filename on the host.
    pub fn load_directory(&mut self, dir: &Path) -> Result<()> {
        let mut files = Vec::new();
        for item in std::fs::read_dir(dir)? {
            let item = item?;
            if item.file_type()?.is_file() {
                if let Ok(name) = item.file_name().into_string() {
                    files.push(name);
                }
            }
        }
        let names: Vec<_> = files.iter().map(String::as_str).collect();
        self.load_files(&names, |name| Ok(std::fs::read(dir.join(name))?))
    }

    fn load_files(&mut self, names: &[&str], read: impl Fn(&str) -> Result<Vec<u8>>) -> Result<()> {
        let manifest = names
            .iter()
            .copied()
            .find(|name| name.to_ascii_lowercase().ends_with(".aif"))
            .ok_or_else(|| JraError::InvalidManifest("no application manifest".into()))?;
        let aif = AifManifest::parse(&read(manifest)?)?;
        let prefix = &manifest[..manifest.rfind(['/', '\\']).map_or(0, |i| i + 1)];
        let siblings = names.iter().copied().filter_map(|name| {
            let leaf = name.strip_prefix(prefix)?;
            (!leaf.contains(['/', '\\'])).then_some((leaf, name))
        });
        let optional = |leaf: &str| -> Result<Vec<u8>> {
            match siblings.clone().find(|(n, _)| n.eq_ignore_ascii_case(leaf)) {
                Some((_, name)) => read(name),
                None => Ok(Vec::new()),
            }
        };
        let leaf = &manifest[prefix.len()..manifest.len() - 4];
        let signature = optional(&format!("{leaf}.sig"))?;
        let block = optional(aif.entry_point.as_deref().unwrap_or("game.bin"))?;
        let program = optional("app.eda")?;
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

    /// Native instruction execution and service dispatch are still pending.
    pub fn boot(&mut self, _instruction_limit: u64) -> Result<()> {
        if self.state != MachineState::Loaded {
            return Err(JraError::Unsupported("no application loaded".into()));
        }
        Err(JraError::NotImplemented(
            "ARM execution and platform service dispatch".into(),
        ))
    }

    /// Renders a deterministic boot frame from verified manifest metadata.
    /// This is honest presentation of loaded state, not application execution.
    pub fn render_boot_frame(&mut self) {
        let bg = 0x0010u16;
        self.screen.clear(bg);
        self.screen.dirty = true;
    }

    /// Advances one frame. Guest program execution is not implemented; the
    /// frame counter and input edge state still advance deterministically.
    pub fn run_frame(&mut self, _instruction_limit: u64) -> Result<()> {
        if self.state != MachineState::Booted {
            return Err(JraError::Unsupported("machine is not booted".into()));
        }
        self.frame += 1;
        self.pc = self.pc.wrapping_add(1);
        self.input.end_frame();
        Ok(())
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
        save_state::save(&self.snapshot())
    }

    pub fn load_state(&mut self, data: &[u8]) -> std::result::Result<(), String> {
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

    #[test]
    fn prepares_only_matching_signed_entries() {
        let mut aif = b"aif\x10\x00\x00\x00\x04\x00\x00\x00demo".to_vec();
        for word in [0x40u32, 4, 42, 0x50, 5] {
            aif.extend(word.to_le_bytes());
        }
        aif.extend(b"x.bin");
        let mut sig = vec![1, 16, 89, 0, 0, 0, 42, 0, 0, 0, 0, 0, 0, 0, 0, 1, 6];
        sig.extend(b"x.bin\0");
        sig.extend([64, 0]);
        sig.extend([0; 64]);
        sig.extend([64, 0]);
        sig.extend([0; 64]);
        let mut encrypted: Vec<_> = [0x10ffffffu32, 0x94, 4, 1, 0, 1, 0]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        apple_data::encrypt(42, &mut encrypted);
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
    fn boot_is_honestly_unimplemented() {
        let mut machine = JraMachine::new();
        machine.load_package(&sample_package()).unwrap();
        assert!(matches!(
            machine.boot(1_000),
            Err(JraError::NotImplemented(_))
        ));
        assert_eq!(machine.state(), MachineState::Loaded);
        assert!(machine.run_frame(1).is_err());
    }
}
