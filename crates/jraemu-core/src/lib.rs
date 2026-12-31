//! Platform-independent emulator core for the MTK apple/JRA application platform.
//!
//! The core parses distribution packages and manifests, decodes standard
//! assets, and exposes a headlessly drivable machine. It has no dependency on
//! a window system, audio device, or RetroArch.

pub mod emulator;
pub mod error;
pub mod format;
pub mod machine;
pub mod save_state;
pub mod virtual_keypad;

pub use emulator::{JraMachine, MachineState, DEFAULT_INSTRUCTION_LIMIT, FRAME_RATE};
pub use error::{JraError, Result};
pub use format::font::BitmapFontInfo;
pub use format::{AedlResource, AifManifest, AifValue, JraPackage, PackageEntry, SignatureFile};
pub use machine::{InputState, JraKey, MemoryVfs, Resolution, Screen};
pub use save_state::Snapshot;
