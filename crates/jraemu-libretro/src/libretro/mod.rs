//! libretro integration for the JRA emulator.
//!
//! The ABI declares a broad type and constant surface that the C frontend
//! relies on structurally, even when a given core does not actively use every
//! symbol. Keep the full surface available without dead-code noise.
#![allow(dead_code)]

pub mod api;
pub mod constants;
pub mod logger;
pub mod types;
