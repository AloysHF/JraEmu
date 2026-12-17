//! Guest CPU, memory, platform services and frontend-facing devices.

mod cpu;
pub mod display;
mod heap;
pub mod input;
pub mod loader;
mod memory;
pub(crate) mod runtime;
pub mod vfs;

pub use display::{Resolution, Screen, DEFAULT_HEIGHT, DEFAULT_WIDTH};
pub use input::{InputState, JraKey};
pub use vfs::MemoryVfs;
