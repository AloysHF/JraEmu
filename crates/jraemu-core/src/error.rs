use thiserror::Error;

/// Errors produced by the JRA emulator core.
#[derive(Debug, Error)]
pub enum JraError {
    #[error("guest {access} fault at {address:#010x} ({size} bytes)")]
    Memory {
        access: &'static str,
        address: u32,
        size: usize,
    },
    #[error("unsupported instruction at {pc:#010x}: {opcode:#010x} (thumb={thumb})")]
    Instruction { pc: u32, opcode: u32, thumb: bool },
    #[error("software interrupt at {pc:#010x}: {opcode:#010x}")]
    Swi { pc: u32, opcode: u32 },
    #[error("instruction limit reached at {pc:#010x}")]
    Budget { pc: u32 },
    #[error("unsupported service at {pc:#010x} (lr={lr:#010x}, r0-r3={args:x?})")]
    Service { pc: u32, lr: u32, args: [u32; 4] },
    #[error("guest {stage} failed with {code:#x}")]
    Guest { stage: &'static str, code: u32 },
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("invalid JRA container: {0}")]
    InvalidContainer(String),

    #[error("invalid aif manifest: {0}")]
    InvalidManifest(String),

    #[error("unsupported format: {0}")]
    Unsupported(String),

    #[error("feature not implemented: {0}")]
    NotImplemented(String),

    #[error("decode error: {0}")]
    Decode(String),

    #[error("save-state error: {0}")]
    SaveState(String),

    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
}

pub type Result<T> = std::result::Result<T, JraError>;
