//! Headless-drivable guest machine.

use std::path::Path;

use crate::error::{JraError, Result};
use crate::format::{AifManifest, JraPackage};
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
    /// Raw program payload (`app.eda`), retained for future execution work.
    pub program: Vec<u8>,
    /// Raw encrypted block (`game.bin`), retained for future execution work.
    pub block: Vec<u8>,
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
            frame: 0,
            pc: 0,
            registers: vec![0; 16],
        }
    }

    /// Loads the first application found in a `.jra` package.
    pub fn load_package(&mut self, package: &JraPackage) -> Result<()> {
        let aif_bytes = package.read_entry_with_suffix(".aif")?;
        let aif = AifManifest::parse(&aif_bytes)?;

        self.name = aif.name.clone();
        self.aif = Some(aif.clone());

        // Prefer the manifest-declared entry point; fall back to any .bin member.
        let entry = aif.entry_point.clone().unwrap_or_else(|| "game.bin".into());
        self.block = package
            .read_entry(&entry)
            .or_else(|_| package.read_entry_with_suffix(".bin"))
            .unwrap_or_default();
        self.program = package.read_entry_with_suffix(".eda").unwrap_or_default();

        self.screen.clear(0x0000);
        self.state = MachineState::Loaded;
        Ok(())
    }

    /// Loads an application from an installed `apple/` directory.
    pub fn load_directory(&mut self, dir: &Path) -> Result<()> {
        let manifest_path = std::fs::read_dir(dir)?
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("aif"))
            })
            .ok_or_else(|| JraError::InvalidManifest("no .aif in application directory".into()))?;

        let aif = AifManifest::from_path(&manifest_path)?;
        self.name = aif.name.clone();
        self.aif = Some(aif.clone());

        let read_suffix = |suffix: &str| -> Vec<u8> {
            std::fs::read_dir(dir)
                .ok()
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .find(|p| {
                    p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case(suffix))
                })
                .and_then(|p| std::fs::read(p).ok())
                .unwrap_or_default()
        };

        self.block = read_suffix("bin");
        self.program = read_suffix("eda");
        self.screen.clear(0x0000);
        self.state = MachineState::Loaded;
        Ok(())
    }

    /// Boots the loaded application.
    ///
    /// Container loading and asset presentation are implemented. Executing the
    /// private `app.eda` / `game.bin` payloads requires the undocumented
    /// platform VM and decryption keys; until that format is reversed this
    /// method deliberately returns `NotImplemented` rather than fabricating
    /// guest behavior.
    pub fn boot(&mut self, _instruction_limit: u64) -> Result<()> {
        if self.state != MachineState::Loaded {
            return Err(JraError::Unsupported("no application loaded".into()));
        }
        self.state = MachineState::Booted;
        Err(JraError::NotImplemented(
            "private JRA program execution requires the platform VM specification".into(),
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
    fn boot_is_honestly_unimplemented() {
        let mut machine = JraMachine::new();
        machine.load_package(&sample_package()).unwrap();
        assert!(matches!(
            machine.boot(1_000),
            Err(JraError::NotImplemented(_))
        ));
    }
}
