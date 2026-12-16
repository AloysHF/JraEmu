//! Container and asset format parsers for the MTK apple/JRA platform.

pub mod aedl;
pub mod aif;
pub mod font;
pub mod jra;
pub mod sig;

pub use aedl::AedlResource;
pub use aif::{AifManifest, AifValue};
pub use jra::{JraPackage, PackageEntry};
pub use sig::SignatureFile;
