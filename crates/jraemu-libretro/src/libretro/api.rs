//! Exported libretro C API.

use std::ffi::{c_char, c_void, CStr};
use std::os::raw::{c_int, c_uint};
use std::sync::Mutex;

use jraemu_core::virtual_keypad::{self, KeypadHold, Layout};
use jraemu_core::{InputState, JraKey, JraMachine, JraPackage};

use super::constants::*;
use super::logger;
use super::types::*;

/// Per-guest-key held state indexed by [`JraKey::code`].
type KeyStates = [bool; JraKey::ALL.len()];

const ANALOG_DEADZONE: i16 = 0x4000;
const OPTION_VIRTUAL_KEYPAD: &CStr = c"jraemu_virtual_keypad";

struct Core {
    machine: JraMachine,
    video_refresh: Option<retro_video_refresh_t>,
    audio_sample: Option<retro_audio_sample_t>,
    audio_batch: Option<retro_audio_sample_batch_t>,
    input_poll: Option<retro_input_poll_t>,
    input_state: Option<retro_input_state_t>,
    environ: Option<retro_environment_t>,
    frame: Vec<u32>,
    virtual_keypad: bool,
    keypad: KeypadHold,
    presented_size: (u32, u32),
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
            virtual_keypad: false,
            keypad: KeypadHold::new(),
            presented_size: (0, 0),
        }
    }
}

/// Height of the presented canvas: the guest screen plus the keypad dock when
/// enabled.
fn presented_height(virtual_keypad: bool, width: u32, height: u32) -> u32 {
    if virtual_keypad {
        Layout::canvas_height(width, height)
    } else {
        height
    }
}

fn game_geometry(virtual_keypad: bool, width: u32, height: u32) -> retro_game_geometry {
    let presented = presented_height(virtual_keypad, width, height);
    retro_game_geometry {
        base_width: width,
        base_height: presented,
        max_width: width.max(480),
        max_height: presented_height(true, width, height).max(height.max(800)),
        aspect_ratio: width as f32 / presented as f32,
    }
}

fn pointer_axis(value: i16, extent: u32) -> u32 {
    let scaled = (i32::from(value) + 32767).max(0) as u32;
    (scaled * extent / 65534).min(extent.saturating_sub(1))
}

fn set_core_options(environ: retro_environment_t) {
    let mut variables = [
        retro_variable {
            key: OPTION_VIRTUAL_KEYPAD.as_ptr(),
            value: c"Virtual Keypad; disabled|enabled".as_ptr(),
        },
        retro_variable {
            key: std::ptr::null(),
            value: std::ptr::null(),
        },
    ];
    // Safety: `environ` is the frontend callback; `variables` is null-terminated.
    unsafe {
        environ(
            RETRO_ENVIRONMENT_SET_VARIABLES,
            variables.as_mut_ptr() as *mut c_void,
        );
    }
}

fn get_core_option(environ: retro_environment_t, key: &CStr) -> Option<String> {
    let mut variable = retro_variable {
        key: key.as_ptr(),
        value: std::ptr::null(),
    };
    // Safety: `environ` is the frontend callback; `variable.key` is a valid
    // NUL-terminated string and `value` is an out pointer.
    let ok = unsafe {
        environ(
            RETRO_ENVIRONMENT_GET_VARIABLE,
            &mut variable as *mut _ as *mut c_void,
        )
    };
    if !ok || variable.value.is_null() {
        return None;
    }
    // Safety: the frontend owns the returned C string.
    unsafe { CStr::from_ptr(variable.value) }
        .to_str()
        .ok()
        .map(str::to_owned)
}

fn parse_virtual_keypad(value: Option<&str>) -> bool {
    value == Some("enabled")
}

fn read_virtual_keypad(environ: Option<retro_environment_t>) -> bool {
    let value = environ.and_then(|environ| get_core_option(environ, OPTION_VIRTUAL_KEYPAD));
    parse_virtual_keypad(value.as_deref())
}

fn core_options_changed(environ: Option<retro_environment_t>) -> bool {
    let Some(environ) = environ else {
        return false;
    };
    let mut updated = false;
    // Safety: `environ` is the frontend callback; `updated` is an out pointer.
    unsafe {
        environ(
            RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE,
            &mut updated as *mut bool as *mut c_void,
        );
    }
    updated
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

/// Writes all 19 guest key states into the machine each frame so held keys
/// stay down and releases propagate as edges.
fn apply_key_states(input: &mut InputState, states: &KeyStates) {
    for key in JraKey::ALL {
        input.set(key, states[key.code() as usize]);
    }
}

/// Maps RetroPad buttons and analog sticks onto guest key states.
///
/// The layout mirrors the standalone gamepad mapper one-to-one: D-pad and
/// sticks move, A/B/Start confirm, X plus L is the left soft key, Y plus R is
/// the right soft key, L2 fires `*`, R2 fires `#`, and holding Select turns
/// the pad into a numeric keypad.
fn pad_key_states(is_pressed: impl Fn(u32) -> bool, analog: impl Fn(u32, u32) -> i16) -> KeyStates {
    let mut states = [false; JraKey::ALL.len()];
    let mut press = |key: JraKey| {
        states[key.code() as usize] = true;
    };

    // libretro analog axes report +Y downwards; the guest D-pad does not.
    let stick_up = analog(RETRO_DEVICE_INDEX_ANALOG_LEFT, RETRO_DEVICE_ID_ANALOG_Y)
        < -ANALOG_DEADZONE
        || analog(RETRO_DEVICE_INDEX_ANALOG_RIGHT, RETRO_DEVICE_ID_ANALOG_Y) < -ANALOG_DEADZONE;
    let stick_down = analog(RETRO_DEVICE_INDEX_ANALOG_LEFT, RETRO_DEVICE_ID_ANALOG_Y)
        > ANALOG_DEADZONE
        || analog(RETRO_DEVICE_INDEX_ANALOG_RIGHT, RETRO_DEVICE_ID_ANALOG_Y) > ANALOG_DEADZONE;
    let stick_left = analog(RETRO_DEVICE_INDEX_ANALOG_LEFT, RETRO_DEVICE_ID_ANALOG_X)
        < -ANALOG_DEADZONE
        || analog(RETRO_DEVICE_INDEX_ANALOG_RIGHT, RETRO_DEVICE_ID_ANALOG_X) < -ANALOG_DEADZONE;
    let stick_right = analog(RETRO_DEVICE_INDEX_ANALOG_LEFT, RETRO_DEVICE_ID_ANALOG_X)
        > ANALOG_DEADZONE
        || analog(RETRO_DEVICE_INDEX_ANALOG_RIGHT, RETRO_DEVICE_ID_ANALOG_X) > ANALOG_DEADZONE;

    let up = is_pressed(RETRO_DEVICE_ID_JOYPAD_UP) || stick_up;
    let down = is_pressed(RETRO_DEVICE_ID_JOYPAD_DOWN) || stick_down;
    let left = is_pressed(RETRO_DEVICE_ID_JOYPAD_LEFT) || stick_left;
    let right = is_pressed(RETRO_DEVICE_ID_JOYPAD_RIGHT) || stick_right;

    // Number layer: directions are 1-4 (up, down, left, right), face buttons
    // are 5-8 (A, B, X, Y), Start is 9, and either shoulder is 0. Select
    // suppresses the normal pad keys while held and sends nothing alone.
    if is_pressed(RETRO_DEVICE_ID_JOYPAD_SELECT) {
        if up {
            press(JraKey::Digits(1));
        }
        if down {
            press(JraKey::Digits(2));
        }
        if left {
            press(JraKey::Digits(3));
        }
        if right {
            press(JraKey::Digits(4));
        }
        if is_pressed(RETRO_DEVICE_ID_JOYPAD_A) {
            press(JraKey::Digits(5));
        }
        if is_pressed(RETRO_DEVICE_ID_JOYPAD_B) {
            press(JraKey::Digits(6));
        }
        if is_pressed(RETRO_DEVICE_ID_JOYPAD_X) {
            press(JraKey::Digits(7));
        }
        if is_pressed(RETRO_DEVICE_ID_JOYPAD_Y) {
            press(JraKey::Digits(8));
        }
        if is_pressed(RETRO_DEVICE_ID_JOYPAD_START) {
            press(JraKey::Digits(9));
        }
        if is_pressed(RETRO_DEVICE_ID_JOYPAD_L) || is_pressed(RETRO_DEVICE_ID_JOYPAD_R) {
            press(JraKey::Digits(0));
        }
        return states;
    }

    if up {
        press(JraKey::Up);
    }
    if down {
        press(JraKey::Down);
    }
    if left {
        press(JraKey::Left);
    }
    if right {
        press(JraKey::Right);
    }
    // A/B/Start all confirm.
    if is_pressed(RETRO_DEVICE_ID_JOYPAD_A)
        || is_pressed(RETRO_DEVICE_ID_JOYPAD_B)
        || is_pressed(RETRO_DEVICE_ID_JOYPAD_START)
    {
        press(JraKey::Ok);
    }
    // X plus the left shoulder duplicate the left soft key.
    if is_pressed(RETRO_DEVICE_ID_JOYPAD_X) || is_pressed(RETRO_DEVICE_ID_JOYPAD_L) {
        press(JraKey::LeftSoft);
    }
    // Y plus the right shoulder duplicate the right soft key.
    if is_pressed(RETRO_DEVICE_ID_JOYPAD_Y) || is_pressed(RETRO_DEVICE_ID_JOYPAD_R) {
        press(JraKey::RightSoft);
    }
    if is_pressed(RETRO_DEVICE_ID_JOYPAD_L2) {
        press(JraKey::Star);
    }
    if is_pressed(RETRO_DEVICE_ID_JOYPAD_R2) {
        press(JraKey::Hash);
    }
    states
}

/// Maps a polled keyboard onto guest key states.
fn keyboard_key_states(is_pressed: impl Fn(u32) -> bool) -> KeyStates {
    let mut states = [false; JraKey::ALL.len()];
    let mut press = |key: JraKey| {
        states[key.code() as usize] = true;
    };

    if is_pressed(RETROK_UP) {
        press(JraKey::Up);
    }
    if is_pressed(RETROK_DOWN) {
        press(JraKey::Down);
    }
    if is_pressed(RETROK_LEFT) {
        press(JraKey::Left);
    }
    if is_pressed(RETROK_RIGHT) {
        press(JraKey::Right);
    }
    if is_pressed(RETROK_RETURN) || is_pressed(RETROK_KP_ENTER) {
        press(JraKey::Ok);
    }
    if is_pressed(RETROK_Z) {
        press(JraKey::LeftSoft);
    }
    if is_pressed(RETROK_X) {
        press(JraKey::RightSoft);
    }
    for digit in 0..=9u32 {
        if is_pressed(RETROK_0 + digit) {
            press(JraKey::Digits(digit as u8));
        }
    }
    if is_pressed(RETROK_ASTERISK) {
        press(JraKey::Star);
    }
    if is_pressed(RETROK_HASH) {
        press(JraKey::Hash);
    }
    states
}

/// Combines pad and keyboard sources as a logical OR per guest key.
fn combined_key_states(
    pad: impl Fn(u32) -> bool,
    analog: impl Fn(u32, u32) -> i16,
    keyboard: impl Fn(u32) -> bool,
) -> KeyStates {
    let mut states = pad_key_states(pad, analog);
    let keys = keyboard_key_states(keyboard);
    for (state, key) in states.iter_mut().zip(keys) {
        *state |= key;
    }
    states
}

/// Polls the frontend and writes the current guest key states into the machine.
fn update_input(core: &mut Core) {
    if let Some(poll) = core.input_poll {
        // Safety: `poll` is the frontend callback installed through
        // `retro_set_input_poll`.
        unsafe { poll() };
    }
    let mut states = match core.input_state {
        Some(read) => {
            let pad = |id| {
                // Safety: `read` is the frontend callback installed through
                // `retro_set_input_state`.
                unsafe { read(0, RETRO_DEVICE_JOYPAD, 0, id) != 0 }
            };
            let analog = |index, id| {
                // Safety: same callback, queried with the analog device.
                unsafe { read(0, RETRO_DEVICE_ANALOG, index, id) }
            };
            let keyboard = |key| {
                // Safety: same callback, queried with the keyboard device.
                unsafe { read(0, RETRO_DEVICE_KEYBOARD, 0, key) != 0 }
            };
            combined_key_states(pad, analog, keyboard)
        }
        None => [false; JraKey::ALL.len()],
    };
    if core.virtual_keypad {
        let keypad_key = core.input_state.and_then(|read| {
            // Safety: `read` is the frontend callback installed through
            // `retro_set_input_state`.
            let pressed =
                unsafe { read(0, RETRO_DEVICE_POINTER, 0, RETRO_DEVICE_ID_POINTER_PRESSED) != 0 };
            if !pressed {
                return None;
            }
            let width = core.machine.screen.resolution.width as u32;
            let height = core.machine.screen.resolution.height as u32;
            let presented = presented_height(true, width, height);
            // Safety: same pointer callback; coordinates are signed 16-bit axes.
            let x = pointer_axis(
                unsafe { read(0, RETRO_DEVICE_POINTER, 0, RETRO_DEVICE_ID_POINTER_X) },
                width,
            );
            // Safety: same pointer callback.
            let y = pointer_axis(
                unsafe { read(0, RETRO_DEVICE_POINTER, 0, RETRO_DEVICE_ID_POINTER_Y) },
                presented,
            );
            if y >= height {
                Layout::new(width, height)
                    .button_at(x as i32, y as i32)
                    .map(|button| button.key)
            } else {
                None
            }
        });
        core.keypad.set(keypad_key);
    } else {
        core.keypad.clear();
    }
    if let Some(key) = core.keypad.held() {
        states[key.code() as usize] = true;
    }
    apply_key_states(&mut core.machine.input, &states);
}

fn input_descriptors() -> [retro_input_descriptor; 16] {
    let pad = |id: u32, description: &'static CStr| retro_input_descriptor {
        port: 0,
        device: RETRO_DEVICE_JOYPAD,
        index: 0,
        id,
        description: description.as_ptr(),
    };
    [
        pad(RETRO_DEVICE_ID_JOYPAD_UP, c"D-Pad Up"),
        pad(RETRO_DEVICE_ID_JOYPAD_DOWN, c"D-Pad Down"),
        pad(RETRO_DEVICE_ID_JOYPAD_LEFT, c"D-Pad Left"),
        pad(RETRO_DEVICE_ID_JOYPAD_RIGHT, c"D-Pad Right"),
        pad(RETRO_DEVICE_ID_JOYPAD_A, c"OK / Confirm"),
        pad(RETRO_DEVICE_ID_JOYPAD_B, c"OK / Confirm"),
        pad(RETRO_DEVICE_ID_JOYPAD_X, c"Left soft key"),
        pad(RETRO_DEVICE_ID_JOYPAD_Y, c"Right soft key"),
        pad(RETRO_DEVICE_ID_JOYPAD_START, c"OK / Confirm"),
        pad(RETRO_DEVICE_ID_JOYPAD_SELECT, c"Number layer (hold)"),
        pad(
            RETRO_DEVICE_ID_JOYPAD_L,
            c"Left soft key / digit 0 (with Select)",
        ),
        pad(
            RETRO_DEVICE_ID_JOYPAD_R,
            c"Right soft key / digit 0 (with Select)",
        ),
        pad(RETRO_DEVICE_ID_JOYPAD_L2, c"Star (*) key"),
        pad(RETRO_DEVICE_ID_JOYPAD_R2, c"Hash (#) key"),
        retro_input_descriptor {
            port: 0,
            device: RETRO_DEVICE_POINTER,
            index: 0,
            id: 0,
            description: c"Virtual keypad pointer".as_ptr(),
        },
        retro_input_descriptor {
            port: 0,
            device: RETRO_DEVICE_NONE,
            index: 0,
            id: 0,
            description: std::ptr::null(),
        },
    ]
}

fn register_input_descriptors(environ: retro_environment_t) {
    let descriptors: &'static mut [retro_input_descriptor] =
        Box::leak(Box::new(input_descriptors()));
    // Safety: `environ` is the frontend environment callback; the table is
    // null-terminated and kept alive for the process lifetime.
    unsafe {
        environ(
            RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS,
            descriptors.as_mut_ptr() as *mut c_void,
        );
    }
}

#[no_mangle]
pub unsafe extern "C" fn retro_set_environment(cb: retro_environment_t) {
    with_core(|c| c.environ = Some(cb));
    set_core_options(cb);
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
        info.geometry = game_geometry(c.virtual_keypad, res.width as u32, res.height as u32);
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
            if let Err(e) = c.machine.boot(5_000_000) {
                log::error!("failed to boot application: {e}");
                return false;
            }
            log::info!("loaded: {}", c.machine.name);
            c.virtual_keypad = read_virtual_keypad(c.environ);
            c.keypad.clear();
            c.presented_size = (0, 0);

            // Request XRGB8888 pixel format from the frontend.
            if let Some(environ) = c.environ {
                let mut format = retro_pixel_format::RETRO_PIXEL_FORMAT_XRGB8888 as i32;
                environ(
                    RETRO_ENVIRONMENT_SET_PIXEL_FORMAT,
                    &mut format as *mut _ as *mut c_void,
                );
                register_input_descriptors(environ);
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
pub extern "C" fn retro_unload_game() {
    with_core(|c| {
        c.keypad.clear();
        c.presented_size = (0, 0);
    });
}

#[no_mangle]
pub extern "C" fn retro_get_region() -> c_uint {
    retro_region::RETRO_REGION_NTSC as c_uint
}

#[no_mangle]
pub extern "C" fn retro_reset() {
    with_core(|c| {
        c.machine = JraMachine::with_resolution(c.machine.screen.resolution);
        c.keypad.clear();
        c.presented_size = (0, 0);
    });
}

#[no_mangle]
pub unsafe extern "C" fn retro_run() {
    guard((), || {
        with_core(|c| {
            if core_options_changed(c.environ) {
                let virtual_keypad = read_virtual_keypad(c.environ);
                if virtual_keypad != c.virtual_keypad {
                    c.virtual_keypad = virtual_keypad;
                    c.keypad.clear();
                }
            }
            update_input(c);
            if let Err(error) = c.machine.run_frame(5_000_000) {
                log::error!("frame failed: {error}");
            }
            let res = c.machine.screen.resolution;
            let (w, h) = (res.width, res.height);
            let presented = presented_height(c.virtual_keypad, w as u32, h as u32);
            if c.environ.is_some() && c.presented_size != (w as u32, presented) {
                let geometry = game_geometry(c.virtual_keypad, w as u32, h as u32);
                if let Some(environ) = c.environ {
                    // Safety: `environ` is the frontend callback and `geometry`
                    // is a valid out-structure for SET_GEOMETRY.
                    unsafe {
                        environ(
                            RETRO_ENVIRONMENT_SET_GEOMETRY,
                            &geometry as *const _ as *mut c_void,
                        );
                    }
                }
                c.presented_size = (w as u32, presented);
            }
            let screen = c.machine.frame_pixels();
            c.frame.clear();
            c.frame.extend_from_slice(&screen);
            if c.virtual_keypad {
                c.frame.resize(w * presented as usize, 0);
                virtual_keypad::draw(&mut c.frame, w as u32, presented, h as u32, c.keypad.held());
            }

            if let Some(refresh) = c.video_refresh {
                refresh(
                    c.frame.as_ptr() as *const c_void,
                    w as u32,
                    presented,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn pressed(states: &KeyStates) -> Vec<JraKey> {
        JraKey::ALL
            .into_iter()
            .filter(|key| states[key.code() as usize])
            .collect()
    }

    fn no_pad(_id: u32) -> bool {
        false
    }

    fn zero_analog(_index: u32, _id: u32) -> i16 {
        0
    }

    fn no_key(_key: u32) -> bool {
        false
    }

    fn pad_only(is_pressed: impl Fn(u32) -> bool) -> KeyStates {
        pad_key_states(is_pressed, zero_analog)
    }

    fn keyboard_only(is_pressed: impl Fn(u32) -> bool) -> KeyStates {
        keyboard_key_states(is_pressed)
    }

    #[test]
    fn keyboard_maps_default_keys() {
        for (keysym, guest) in [
            (RETROK_UP, JraKey::Up),
            (RETROK_DOWN, JraKey::Down),
            (RETROK_LEFT, JraKey::Left),
            (RETROK_RIGHT, JraKey::Right),
            (RETROK_RETURN, JraKey::Ok),
            (RETROK_KP_ENTER, JraKey::Ok),
            (RETROK_Z, JraKey::LeftSoft),
            (RETROK_X, JraKey::RightSoft),
            (RETROK_ASTERISK, JraKey::Star),
            (RETROK_HASH, JraKey::Hash),
        ] {
            assert_eq!(
                pressed(&keyboard_only(|key| key == keysym)),
                [guest],
                "keysym {keysym} should map to {guest:?}"
            );
        }
        for digit in 0..=9u32 {
            assert_eq!(
                pressed(&keyboard_only(|key| key == RETROK_0 + digit)),
                [JraKey::Digits(digit as u8)]
            );
        }
    }

    #[test]
    fn keyboard_covers_every_guest_key() {
        let keysyms = [
            RETROK_UP,
            RETROK_DOWN,
            RETROK_LEFT,
            RETROK_RIGHT,
            RETROK_RETURN,
            RETROK_KP_ENTER,
            RETROK_Z,
            RETROK_X,
            RETROK_ASTERISK,
            RETROK_HASH,
        ]
        .into_iter()
        .chain((0..=9u32).map(|digit| RETROK_0 + digit));
        let mut reached = [false; JraKey::ALL.len()];
        for keysym in keysyms {
            let states = keyboard_only(|key| key == keysym);
            for (reached, pressed) in reached.iter_mut().zip(states) {
                *reached |= pressed;
            }
        }
        assert!(reached.into_iter().all(|present| present));
    }

    #[test]
    fn pad_maps_directions_face_buttons_and_triggers() {
        for (id, guest) in [
            (RETRO_DEVICE_ID_JOYPAD_UP, JraKey::Up),
            (RETRO_DEVICE_ID_JOYPAD_DOWN, JraKey::Down),
            (RETRO_DEVICE_ID_JOYPAD_LEFT, JraKey::Left),
            (RETRO_DEVICE_ID_JOYPAD_RIGHT, JraKey::Right),
            (RETRO_DEVICE_ID_JOYPAD_A, JraKey::Ok),
            (RETRO_DEVICE_ID_JOYPAD_B, JraKey::Ok),
            (RETRO_DEVICE_ID_JOYPAD_START, JraKey::Ok),
            (RETRO_DEVICE_ID_JOYPAD_X, JraKey::LeftSoft),
            (RETRO_DEVICE_ID_JOYPAD_L, JraKey::LeftSoft),
            (RETRO_DEVICE_ID_JOYPAD_Y, JraKey::RightSoft),
            (RETRO_DEVICE_ID_JOYPAD_R, JraKey::RightSoft),
            (RETRO_DEVICE_ID_JOYPAD_L2, JraKey::Star),
            (RETRO_DEVICE_ID_JOYPAD_R2, JraKey::Hash),
        ] {
            assert_eq!(
                pressed(&pad_only(|pressed_id| pressed_id == id)),
                [guest],
                "pad button {id} should map to {guest:?}"
            );
        }
    }

    #[test]
    fn pad_analog_sticks_use_libretro_y_axis() {
        let states = pad_key_states(no_pad, |index, id| {
            if index == RETRO_DEVICE_INDEX_ANALOG_LEFT && id == RETRO_DEVICE_ID_ANALOG_Y {
                -0x5000
            } else if index == RETRO_DEVICE_INDEX_ANALOG_RIGHT && id == RETRO_DEVICE_ID_ANALOG_X {
                0x5000
            } else {
                0
            }
        });
        assert_eq!(pressed(&states), [JraKey::Up, JraKey::Right]);
    }

    #[test]
    fn pad_number_layer_maps_digits_and_hides_normal_keys() {
        let layer = |id: u32| id == RETRO_DEVICE_ID_JOYPAD_SELECT;
        for (id, digit) in [
            (RETRO_DEVICE_ID_JOYPAD_UP, 1),
            (RETRO_DEVICE_ID_JOYPAD_DOWN, 2),
            (RETRO_DEVICE_ID_JOYPAD_LEFT, 3),
            (RETRO_DEVICE_ID_JOYPAD_RIGHT, 4),
            (RETRO_DEVICE_ID_JOYPAD_A, 5),
            (RETRO_DEVICE_ID_JOYPAD_B, 6),
            (RETRO_DEVICE_ID_JOYPAD_X, 7),
            (RETRO_DEVICE_ID_JOYPAD_Y, 8),
            (RETRO_DEVICE_ID_JOYPAD_START, 9),
            (RETRO_DEVICE_ID_JOYPAD_L, 0),
            (RETRO_DEVICE_ID_JOYPAD_R, 0),
        ] {
            assert_eq!(
                pressed(&pad_only(|pressed_id| layer(pressed_id) || pressed_id == id)),
                [JraKey::Digits(digit)],
                "Select + pad button {id} should map to digit {digit}"
            );
        }
        // Select alone sends nothing, and normal keys are suppressed while held.
        assert!(pressed(&pad_only(layer)).is_empty());
        assert_eq!(
            pressed(&pad_only(|id| layer(id) || id == RETRO_DEVICE_ID_JOYPAD_X)),
            [JraKey::Digits(7)]
        );
    }

    #[test]
    fn pad_covers_every_guest_key() {
        let buttons = [
            RETRO_DEVICE_ID_JOYPAD_UP,
            RETRO_DEVICE_ID_JOYPAD_DOWN,
            RETRO_DEVICE_ID_JOYPAD_LEFT,
            RETRO_DEVICE_ID_JOYPAD_RIGHT,
            RETRO_DEVICE_ID_JOYPAD_A,
            RETRO_DEVICE_ID_JOYPAD_B,
            RETRO_DEVICE_ID_JOYPAD_X,
            RETRO_DEVICE_ID_JOYPAD_Y,
            RETRO_DEVICE_ID_JOYPAD_START,
            RETRO_DEVICE_ID_JOYPAD_SELECT,
            RETRO_DEVICE_ID_JOYPAD_L,
            RETRO_DEVICE_ID_JOYPAD_R,
            RETRO_DEVICE_ID_JOYPAD_L2,
            RETRO_DEVICE_ID_JOYPAD_R2,
        ];
        let mut reached = [false; JraKey::ALL.len()];
        for button in buttons {
            for states in [
                pad_only(|id| id == button),
                pad_only(|id| id == RETRO_DEVICE_ID_JOYPAD_SELECT || id == button),
            ] {
                for (reached, pressed) in reached.iter_mut().zip(states) {
                    *reached |= pressed;
                }
            }
        }
        assert!(reached.into_iter().all(|present| present));
    }

    #[test]
    fn combined_merges_pad_and_keyboard_per_key() {
        let states = combined_key_states(
            |id| id == RETRO_DEVICE_ID_JOYPAD_A,
            zero_analog,
            |key| key == RETROK_Z || key == RETROK_3,
        );
        assert_eq!(
            pressed(&states),
            [JraKey::Ok, JraKey::LeftSoft, JraKey::Digits(3)]
        );
        assert!(pressed(&combined_key_states(no_pad, zero_analog, no_key)).is_empty());
    }

    #[test]
    fn input_descriptors_are_null_terminated() {
        let descriptors = input_descriptors();
        assert_eq!(descriptors.len(), 16);
        let terminator = descriptors.last().unwrap();
        assert_eq!(terminator.device, RETRO_DEVICE_NONE);
        assert!(terminator.description.is_null());
        assert_eq!(descriptors[0].id, RETRO_DEVICE_ID_JOYPAD_UP);
        assert_eq!(descriptors[0].device, RETRO_DEVICE_JOYPAD);
        assert!(descriptors
            .iter()
            .any(|descriptor| descriptor.device == RETRO_DEVICE_POINTER));
    }

    #[test]
    fn virtual_keypad_option_parses_and_resizes_geometry() {
        assert!(parse_virtual_keypad(Some("enabled")));
        assert!(!parse_virtual_keypad(Some("disabled")));
        assert!(!parse_virtual_keypad(None));

        let (width, height) = (240, 320);
        let presented = presented_height(true, width, height);
        assert_eq!(presented, Layout::canvas_height(width, height));
        assert_eq!(presented_height(false, width, height), height);
        let geometry = game_geometry(true, width, height);
        assert_eq!(geometry.base_height, presented);
        assert!(geometry.max_height >= presented);
    }

    #[test]
    fn keypad_dock_hit_testing_matches_pointer_axis() {
        let (width, height) = (240, 320);
        let presented = presented_height(true, width, height);
        let layout = Layout::new(width, height);
        let ok = layout.button_rect(1, 1).unwrap();
        let cx = ok.x + ok.width / 2;
        let cy = ok.y + ok.height / 2;
        let x = pointer_axis((cx * 65534 / width as i32 - 32767) as i16, width);
        let y = pointer_axis((cy * 65534 / presented as i32 - 32767) as i16, presented);
        assert!(y >= height);
        assert_eq!(
            layout
                .button_at(x as i32, y as i32)
                .map(|button| button.key),
            Some(JraKey::Ok)
        );
    }

    #[test]
    fn applying_states_tracks_holds_and_releases() {
        let mut input = InputState::default();
        let mut states = [false; JraKey::ALL.len()];
        states[JraKey::Ok.code() as usize] = true;
        apply_key_states(&mut input, &states);
        assert!(input.is_down(JraKey::Ok));
        assert!(input.was_pressed(JraKey::Ok));
        input.end_frame();
        apply_key_states(&mut input, &states);
        assert!(input.is_down(JraKey::Ok));
        assert!(!input.was_pressed(JraKey::Ok));
        states[JraKey::Ok.code() as usize] = false;
        apply_key_states(&mut input, &states);
        assert!(!input.is_down(JraKey::Ok));
    }
}
