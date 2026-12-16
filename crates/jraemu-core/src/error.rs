use thiserror::Error;

/// Errors produced by the JRA emulator core.
#[derive(Debug, Error)]
pub enum JraError {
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
