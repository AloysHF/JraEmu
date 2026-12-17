//! Guest machine components: display, input, and sandboxed filesystem.

pub mod display;
pub mod input;
pub mod loader;
pub mod vfs;

pub use display::{Resolution, Screen, DEFAULT_HEIGHT, DEFAULT_WIDTH};
pub use input::{InputState, JraKey};
pub use vfs::MemoryVfs;
