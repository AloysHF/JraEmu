//! Exported libretro C API.

use std::ffi::{c_char, c_void, CStr};
use std::os::raw::{c_int, c_uint};
use std::sync::Mutex;

use jraemu_core::{JraMachine, JraPackage};

use super::constants::*;
use super::logger;
use super::types::*;

struct Core {
    machine: JraMachine,
    video_refresh: Option<retro_video_refresh_t>,
    audio_sample: Option<retro_audio_sample_t>,
    audio_batch: Option<retro_audio_sample_batch_t>,
    input_poll: Option<retro_input_poll_t>,
    input_state: Option<retro_input_state_t>,
    environ: Option<retro_environment_t>,
    frame: Vec<u32>,
}

impl Core {
    fn new() -> Self {
        Self {
            machine: JraMachine::new(),
            video_refresh: None,
            audio_sample: None,
            audio_batch: None,
            input_poll: None,
            input_state: None,
            environ: None,
            frame: Vec::new(),
        }
    }
}

// SAFETY: all access to CORE is serialized through the Mutex and the libretro
// API is single-threaded by contract.
unsafe impl Send for Core {}

static CORE: std::sync::LazyLock<Mutex<Core>> =
    std::sync::LazyLock::new(|| Mutex::new(Core::new()));

fn with_core<T>(body: impl FnOnce(&mut Core) -> T) -> T {
    let mut guard = match CORE.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    };
    body(&mut guard)
}

fn guard<T>(fallback: T, body: impl FnOnce() -> T) -> T
where
    T: std::panic::UnwindSafe,
{
    let body = std::panic::AssertUnwindSafe(body);
    std::panic::catch_unwind(body).unwrap_or(fallback)
}

/// Copies a C string pointer into an owned String, safely returning "" for null.
unsafe fn cstr(ptr: *const c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        CStr::from_ptr(ptr).to_string_lossy().into_owned()
    }
}

#[no_mangle]
pub unsafe extern "C" fn retro_set_environment(cb: retro_environment_t) {
    with_core(|c| c.environ = Some(cb));
    // Ask for the log callback through the GET_LOG_INTERFACE command (32).
    let get_log_interface: retro_environment_t = cb;
    let mut iface: LogInterface = LogInterface {
        callback: None,
        log_level: std::ptr::null(),
    };
    if get_log_interface(32, &mut iface as *mut _ as *mut c_void) && iface.callback.is_some() {
        let cb_opt = iface.callback;
        logger::set_callback(cb_opt);
        let _ = log::set_logger(&logger::LOGGER);
        log::set_max_level(log::LevelFilter::Info);
    }
}

#[repr(C)]
struct LogInterface {
    callback: Option<logger::RetroLogCallback>,
    log_level: *const c_int,
}

#[no_mangle]
pub unsafe extern "C" fn retro_set_video_refresh(cb: retro_video_refresh_t) {
    with_core(|c| c.video_refresh = Some(cb));
}

#[no_mangle]
pub unsafe extern "C" fn retro_set_audio_sample(cb: retro_audio_sample_t) {
    with_core(|c| c.audio_sample = Some(cb));
}

#[no_mangle]
pub unsafe extern "C" fn retro_set_audio_sample_batch(cb: retro_audio_sample_batch_t) {
    with_core(|c| c.audio_batch = Some(cb));
}

#[no_mangle]
pub unsafe extern "C" fn retro_set_input_poll(cb: retro_input_poll_t) {
    with_core(|c| c.input_poll = Some(cb));
}

#[no_mangle]
pub unsafe extern "C" fn retro_set_input_state(cb: retro_input_state_t) {
    with_core(|c| c.input_state = Some(cb));
}

#[no_mangle]
pub extern "C" fn retro_set_controller_port_device(_port: c_uint, _device: c_uint) {}

#[no_mangle]
pub extern "C" fn retro_init() {
    log::info!("JraEmu core init");
}

#[no_mangle]
pub extern "C" fn retro_deinit() {
    log::info!("JraEmu core deinit");
}

#[no_mangle]
pub extern "C" fn retro_api_version() -> c_uint {
    RETRO_API_VERSION
}

#[no_mangle]
pub unsafe extern "C" fn retro_get_system_info(info: *mut retro_system_info) {
    if info.is_null() {
        return;
    }
    let info = &mut *info;
    info.library_name = c"JraEmu".as_ptr();
    info.library_version = c"0.1.0".as_ptr();
    info.valid_extensions = c"jra|zip".as_ptr();
    info.need_fullpath = true;
    info.block_extract = true;
}

#[no_mangle]
pub unsafe extern "C" fn retro_get_system_av_info(info: *mut retro_system_av_info) {
    if info.is_null() {
        return;
    }
    with_core(|c| {
        let res = c.machine.screen.resolution;
        let info = &mut *info;
        info.geometry.base_width = res.width as u32;
        info.geometry.base_height = res.height as u32;
        info.geometry.max_width = res.width as u32;
        info.geometry.max_height = res.height as u32;
        info.geometry.aspect_ratio = res.width as f32 / res.height as f32;
        info.timing.fps = jraemu_core::FRAME_RATE;
        info.timing.sample_rate = AUDIO_SAMPLE_RATE;
    });
}

#[no_mangle]
pub unsafe extern "C" fn retro_load_game(game: *const retro_game_info) -> bool {
    guard(false, || {
        if game.is_null() {
            return false;
        }
        let game = &*game;
        if game.path.is_null() {
            log::error!("JraEmu requires a full path to a .jra package");
            return false;
        }
        let path = std::path::PathBuf::from(cstr(game.path));
        let result = with_core(|c| {
            let pkg = match JraPackage::from_path(&path) {
                Ok(p) => p,
                Err(e) => {
                    log::error!("failed to open package: {e}");
                    return false;
                }
            };
            if let Err(e) = c.machine.load_package(&pkg) {
                log::error!("failed to load application: {e}");
                return false;
            }
            log::info!("loaded: {}", c.machine.name);

            // Request XRGB8888 pixel format from the frontend.
            if let Some(environ) = c.environ {
                let mut format = retro_pixel_format::RETRO_PIXEL_FORMAT_XRGB8888 as i32;
                environ(
                    RETRO_ENVIRONMENT_SET_PIXEL_FORMAT,
                    &mut format as *mut _ as *mut c_void,
                );
            }

            c.frame = c.machine.frame_pixels();
            true
        });
        result
    })
}

#[no_mangle]
pub unsafe extern "C" fn retro_load_game_special(
    _game_type: c_uint,
    _info: *const retro_game_info,
    _num_info: usize,
) -> bool {
    false
}

#[no_mangle]
pub extern "C" fn retro_unload_game() {}

#[no_mangle]
pub extern "C" fn retro_get_region() -> c_uint {
    retro_region::RETRO_REGION_NTSC as c_uint
}

#[no_mangle]
pub extern "C" fn retro_reset() {
    with_core(|c| {
        c.machine = JraMachine::with_resolution(c.machine.screen.resolution);
    });
}

#[no_mangle]
pub unsafe extern "C" fn retro_run() {
    guard((), || {
        with_core(|c| {
            if let Some(poll) = c.input_poll {
                poll();
            }
            // Guest execution is not implemented; still advance deterministic state.
            let _ = c.machine.run_frame(5_000_000);
            c.frame = c.machine.frame_pixels();

            if let Some(refresh) = c.video_refresh {
                let (w, h) = (
                    c.machine.screen.resolution.width,
                    c.machine.screen.resolution.height,
                );
                refresh(
                    c.frame.as_ptr() as *const c_void,
                    w as u32,
                    h as u32,
                    (w * std::mem::size_of::<u32>()) as usize,
                );
            }
        });
    });
}

#[no_mangle]
pub extern "C" fn retro_serialize_size() -> usize {
    with_core(|c| c.machine.save_state().map(|s| s.len()).unwrap_or(0))
}

#[no_mangle]
pub unsafe extern "C" fn retro_serialize(data: *mut c_void, size: usize) -> bool {
    guard(false, || {
        if data.is_null() {
            return false;
        }
        with_core(|c| match c.machine.save_state() {
            Ok(bytes) if bytes.len() <= size => {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), data as *mut u8, bytes.len());
                true
            }
            _ => false,
        })
    })
}

#[no_mangle]
pub unsafe extern "C" fn retro_unserialize(data: *const c_void, size: usize) -> bool {
    guard(false, || {
        if data.is_null() || size == 0 {
            return false;
        }
        let bytes = std::slice::from_raw_parts(data as *const u8, size);
        with_core(|c| c.machine.load_state(bytes).is_ok())
    })
}

#[no_mangle]
pub extern "C" fn retro_cheat_reset() {}

#[no_mangle]
pub extern "C" fn retro_cheat_set(_index: c_uint, _enabled: bool, _code: *const c_char) {}

#[no_mangle]
pub extern "C" fn retro_get_memory_data(_id: c_uint) -> *mut c_void {
    std::ptr::null_mut()
}

#[no_mangle]
pub extern "C" fn retro_get_memory_size(_id: c_uint) -> usize {
    0
}
