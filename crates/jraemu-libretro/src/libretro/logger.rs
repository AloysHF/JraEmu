//! Bridges the `log` facade to the frontend's log callback.

use std::os::raw::{c_char, c_int};

/// Log levels from the libretro API.
pub const RETRO_LOG_DEBUG: c_int = 0;
pub const RETRO_LOG_INFO: c_int = 1;
pub const RETRO_LOG_WARN: c_int = 2;
pub const RETRO_LOG_ERROR: c_int = 3;

pub type RetroLogCallback = unsafe extern "C" fn(level: c_int, fmt: *const c_char, ...);

static mut LOG_CB: Option<RetroLogCallback> = None;

/// # Safety
/// Called with a valid callback pointer from the frontend.
pub unsafe fn set_callback(cb: Option<RetroLogCallback>) {
    LOG_CB = cb;
}

pub struct LibretroLogger;

impl log::Log for LibretroLogger {
    fn enabled(&self, _meta: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        // # Safety: LOG_CB is only written during retro_set_environment, before
        // the core does any work, and the frontend keeps it valid for the core's lifetime.
        unsafe {
            if let Some(cb) = LOG_CB {
                let level = match record.level() {
                    log::Level::Error => RETRO_LOG_ERROR,
                    log::Level::Warn => RETRO_LOG_WARN,
                    log::Level::Info => RETRO_LOG_INFO,
                    log::Level::Debug | log::Level::Trace => RETRO_LOG_DEBUG,
                };
                let msg = std::ffi::CString::new(record.args().to_string())
                    .unwrap_or_else(|_| std::ffi::CString::new("(invalid log message)").unwrap());
                cb(level, c"%s".as_ptr(), msg.as_ptr());
            }
        }
    }

    fn flush(&self) {}
}

pub static LOGGER: LibretroLogger = LibretroLogger;
