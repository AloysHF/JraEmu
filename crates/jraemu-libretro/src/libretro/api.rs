//! Exported libretro C API.

use std::ffi::{c_char, c_void, CStr};
use std::os::raw::{c_int, c_uint};
use std::sync::Mutex;

use jraemu_core::virtual_keypad::{self, KeypadHold, KeypadOrientation, Layout};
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

/// Ask the frontend which way its display is oriented.
///
/// Frontends without this private extension return false, leaving the keypad
/// layout on the guest screen aspect ratio.
fn host_keypad_orientation(environ: Option<retro_environment_t>) -> KeypadOrientation {
    let Some(environ) = environ else {
        return KeypadOrientation::Auto;
    };
    let mut landscape: u32 = 0;
    // Safety: `environ` is the frontend callback and `landscape` is a valid
    // out-pointer for the private host-orientation query.
    let ok = unsafe {
        environ(
            RETRO_ENVIRONMENT_GET_HOST_ORIENTATION,
            &mut landscape as *mut u32 as *mut c_void,
        )
    };
    if !ok {
        return KeypadOrientation::Auto;
    }
    if landscape != 0 {
        KeypadOrientation::Landscape
    } else {
        KeypadOrientation::Portrait
    }
}

/// Presented canvas size: the guest screen, or the guest plus the keypad dock
/// (portrait) / side rails (landscape) when the keypad is enabled.
fn presented_size(
    virtual_keypad: bool,
    width: u32,
    height: u32,
    orientation: KeypadOrientation,
) -> (u32, u32) {
    if virtual_keypad {
        Layout::with_orientation(width, height, orientation).canvas_size()
    } else {
        (width, height)
    }
}

fn game_geometry(
    virtual_keypad: bool,
    width: u32,
    height: u32,
    orientation: KeypadOrientation,
) -> retro_game_geometry {
    let (presented_width, presented_height) =
        presented_size(virtual_keypad, width, height, orientation);
    let (max_width, max_height) = presented_size(true, width, height, orientation);
    retro_game_geometry {
        base_width: presented_width,
        base_height: presented_height,
        max_width: max_width.max(presented_width),
        max_height: max_height.max(presented_height),
        aspect_ratio: presented_width as f32 / presented_height as f32,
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
/// sticks move, Start confirms, A is the left soft key, B is the right soft
/// key, X is `*`, and Y is `#`. Holding L3 (L3+button combos) engages the
/// number layer: directions are 1-4, A/B/X/Y are 5-8, Start is 9 and L is 0.
/// L3 alone sends nothing; L, R, Select, L2, R2 and R3 are otherwise unused.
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
    // are 5-8 (A, B, X, Y), Start is 9 and L is 0. L3 suppresses the normal
    // pad keys while held and sends nothing alone.
    if is_pressed(RETRO_DEVICE_ID_JOYPAD_L3) {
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
        if is_pressed(RETRO_DEVICE_ID_JOYPAD_L) {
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
    if is_pressed(RETRO_DEVICE_ID_JOYPAD_START) {
        press(JraKey::Ok);
    }
    if is_pressed(RETRO_DEVICE_ID_JOYPAD_A) {
        press(JraKey::LeftSoft);
    }
    if is_pressed(RETRO_DEVICE_ID_JOYPAD_B) {
        press(JraKey::RightSoft);
    }
    if is_pressed(RETRO_DEVICE_ID_JOYPAD_X) {
        press(JraKey::Star);
    }
    if is_pressed(RETRO_DEVICE_ID_JOYPAD_Y) {
        press(JraKey::Hash);
    }
    states
}

/// Maps a polled keyboard onto guest key states.
///
/// The layout matches the standalone window's default table and RetroArch's
/// default keyboard-to-RetroPad bindings: one physical key per guest key.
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
    if is_pressed(RETROK_RETURN) {
        press(JraKey::Ok);
    }
    if is_pressed(RETROK_X) {
        press(JraKey::LeftSoft);
    }
    if is_pressed(RETROK_Z) {
        press(JraKey::RightSoft);
    }
    if is_pressed(RETROK_S) {
        press(JraKey::Star);
    }
    if is_pressed(RETROK_A) {
        press(JraKey::Hash);
    }
    for digit in 0..=9u32 {
        if is_pressed(RETROK_0 + digit) {
            press(JraKey::Digits(digit as u8));
        }
    }
    states
}

/// Combines pad and keyboard sources as a logical union per guest key.
fn combined_key_states(
    pad: impl Fn(u32) -> bool,
    analog: impl Fn(u32, u32) -> i16,
    keyboard: impl Fn(u32) -> bool,
) -> KeyStates {
    let mut states = pad_key_states(&pad, analog);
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
    let (keypad_key, touch) = core
        .input_state
        .map(|read| {
            let width = core.machine.screen.resolution.width as u32;
            let height = core.machine.screen.resolution.height as u32;
            let orientation = host_keypad_orientation(core.environ);
            let (canvas_width, canvas_height) =
                presented_size(core.virtual_keypad, width, height, orientation);
            let layout = Layout::with_orientation(width, height, orientation);
            // Safety: `read` is the frontend callback installed through
            // `retro_set_input_state`.
            let pressed =
                unsafe { read(0, RETRO_DEVICE_POINTER, 0, RETRO_DEVICE_ID_POINTER_PRESSED) != 0 };
            // Safety: same pointer callback; coordinates are signed 16-bit axes.
            let x = pointer_axis(
                unsafe { read(0, RETRO_DEVICE_POINTER, 0, RETRO_DEVICE_ID_POINTER_X) },
                canvas_width,
            );
            // Safety: same pointer callback.
            let y = pointer_axis(
                unsafe { read(0, RETRO_DEVICE_POINTER, 0, RETRO_DEVICE_ID_POINTER_Y) },
                canvas_height,
            );
            if !pressed {
                return (None, None);
            }
            if core.virtual_keypad && layout.in_keypad_area(x as i32, y as i32) {
                (
                    layout
                        .button_at(x as i32, y as i32)
                        .map(|button| button.key),
                    None,
                )
            } else {
                let (guest_x, guest_y) = if core.virtual_keypad {
                    (layout.guest_x() as u32, layout.guest_y() as u32)
                } else {
                    (0, 0)
                };
                (
                    None,
                    Some((
                        x.saturating_sub(guest_x).min(width - 1) as u16,
                        y.saturating_sub(guest_y).min(height - 1) as u16,
                    )),
                )
            }
        })
        .unwrap_or((None, None));
    core.keypad.set(keypad_key);
    core.machine.input.set_touch(touch);
    if let Some(key) = core.keypad.held() {
        states[key.code() as usize] = true;
    }
    apply_key_states(&mut core.machine.input, &states);
}

fn input_descriptors() -> [retro_input_descriptor; 12] {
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
        pad(RETRO_DEVICE_ID_JOYPAD_A, c"Left soft key"),
        pad(RETRO_DEVICE_ID_JOYPAD_B, c"Right soft key"),
        pad(RETRO_DEVICE_ID_JOYPAD_X, c"Star (*) key"),
        pad(RETRO_DEVICE_ID_JOYPAD_Y, c"Hash (#) key"),
        pad(RETRO_DEVICE_ID_JOYPAD_START, c"OK / Confirm"),
        pad(
            RETRO_DEVICE_ID_JOYPAD_L3,
            c"Number layer (hold): + L = digit 0",
        ),
        retro_input_descriptor {
            port: 0,
            device: RETRO_DEVICE_POINTER,
            index: 0,
            id: RETRO_DEVICE_ID_POINTER_PRESSED,
            description: c"Touch / Virtual Keypad".as_ptr(),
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
        let orientation = host_keypad_orientation(c.environ);
        let info = &mut *info;
        info.geometry = game_geometry(
            c.virtual_keypad,
            res.width as u32,
            res.height as u32,
            orientation,
        );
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
            if let Err(e) = c.machine.boot(jraemu_core::DEFAULT_INSTRUCTION_LIMIT) {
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
            if let Err(error) = c.machine.run_frame(jraemu_core::DEFAULT_INSTRUCTION_LIMIT) {
                log::error!("frame failed: {error}");
            }
            let res = c.machine.screen.resolution;
            let (w, h) = (res.width, res.height);
            let orientation = host_keypad_orientation(c.environ);
            let (canvas_width, canvas_height) =
                presented_size(c.virtual_keypad, w as u32, h as u32, orientation);
            if c.environ.is_some() && c.presented_size != (canvas_width, canvas_height) {
                let geometry = game_geometry(c.virtual_keypad, w as u32, h as u32, orientation);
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
                c.presented_size = (canvas_width, canvas_height);
            }
            let screen = c.machine.frame_pixels();
            c.frame.clear();
            if c.virtual_keypad {
                let layout = Layout::with_orientation(w as u32, h as u32, orientation);
                let guest_x = layout.guest_x() as usize;
                let guest_y = layout.guest_y() as usize;
                let stride = canvas_width as usize;
                c.frame.resize(stride * canvas_height as usize, 0);
                for row in 0..h {
                    let src = row * w;
                    let dst = (row + guest_y) * stride + guest_x;
                    c.frame[dst..dst + w].copy_from_slice(&screen[src..src + w]);
                }
                virtual_keypad::draw_with_orientation(
                    &mut c.frame,
                    canvas_width,
                    canvas_height,
                    w as u32,
                    h as u32,
                    orientation,
                    c.keypad.held(),
                );
            } else {
                c.frame.extend_from_slice(&screen);
            }

            if let Some(refresh) = c.video_refresh {
                refresh(
                    c.frame.as_ptr() as *const c_void,
                    canvas_width,
                    canvas_height,
                    (canvas_width as usize * std::mem::size_of::<u32>()) as usize,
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

    const KEYBOARD_MAP: [(u32, JraKey); 19] = [
        (RETROK_UP, JraKey::Up),
        (RETROK_DOWN, JraKey::Down),
        (RETROK_LEFT, JraKey::Left),
        (RETROK_RIGHT, JraKey::Right),
        (RETROK_RETURN, JraKey::Ok),
        (RETROK_X, JraKey::LeftSoft),
        (RETROK_Z, JraKey::RightSoft),
        (RETROK_S, JraKey::Star),
        (RETROK_A, JraKey::Hash),
        (RETROK_0, JraKey::Digits(0)),
        (RETROK_1, JraKey::Digits(1)),
        (RETROK_2, JraKey::Digits(2)),
        (RETROK_3, JraKey::Digits(3)),
        (RETROK_4, JraKey::Digits(4)),
        (RETROK_5, JraKey::Digits(5)),
        (RETROK_6, JraKey::Digits(6)),
        (RETROK_7, JraKey::Digits(7)),
        (RETROK_8, JraKey::Digits(8)),
        (RETROK_9, JraKey::Digits(9)),
    ];

    const PAD_BASE_MAP: [(u32, JraKey); 9] = [
        (RETRO_DEVICE_ID_JOYPAD_UP, JraKey::Up),
        (RETRO_DEVICE_ID_JOYPAD_DOWN, JraKey::Down),
        (RETRO_DEVICE_ID_JOYPAD_LEFT, JraKey::Left),
        (RETRO_DEVICE_ID_JOYPAD_RIGHT, JraKey::Right),
        (RETRO_DEVICE_ID_JOYPAD_START, JraKey::Ok),
        (RETRO_DEVICE_ID_JOYPAD_A, JraKey::LeftSoft),
        (RETRO_DEVICE_ID_JOYPAD_B, JraKey::RightSoft),
        (RETRO_DEVICE_ID_JOYPAD_X, JraKey::Star),
        (RETRO_DEVICE_ID_JOYPAD_Y, JraKey::Hash),
    ];

    const PAD_LAYER_MAP: [(u32, JraKey); 10] = [
        (RETRO_DEVICE_ID_JOYPAD_UP, JraKey::Digits(1)),
        (RETRO_DEVICE_ID_JOYPAD_DOWN, JraKey::Digits(2)),
        (RETRO_DEVICE_ID_JOYPAD_LEFT, JraKey::Digits(3)),
        (RETRO_DEVICE_ID_JOYPAD_RIGHT, JraKey::Digits(4)),
        (RETRO_DEVICE_ID_JOYPAD_A, JraKey::Digits(5)),
        (RETRO_DEVICE_ID_JOYPAD_B, JraKey::Digits(6)),
        (RETRO_DEVICE_ID_JOYPAD_X, JraKey::Digits(7)),
        (RETRO_DEVICE_ID_JOYPAD_Y, JraKey::Digits(8)),
        (RETRO_DEVICE_ID_JOYPAD_START, JraKey::Digits(9)),
        (RETRO_DEVICE_ID_JOYPAD_L, JraKey::Digits(0)),
    ];

    const PAD_UNUSED: [u32; 6] = [
        RETRO_DEVICE_ID_JOYPAD_L,
        RETRO_DEVICE_ID_JOYPAD_R,
        RETRO_DEVICE_ID_JOYPAD_SELECT,
        RETRO_DEVICE_ID_JOYPAD_L2,
        RETRO_DEVICE_ID_JOYPAD_R2,
        RETRO_DEVICE_ID_JOYPAD_R3,
    ];

    #[test]
    fn keyboard_maps_default_keys() {
        for (keysym, guest) in KEYBOARD_MAP {
            assert_eq!(
                pressed(&keyboard_only(|key| key == keysym)),
                [guest],
                "keysym {keysym} should map to {guest:?}"
            );
        }
    }

    #[test]
    fn keyboard_map_is_a_bijection_between_guest_keys_and_keysyms() {
        assert_eq!(KEYBOARD_MAP.len(), JraKey::ALL.len());
        let mut counts = [0usize; JraKey::ALL.len()];
        for (index, &(keysym, guest)) in KEYBOARD_MAP.iter().enumerate() {
            assert!(
                !KEYBOARD_MAP[..index]
                    .iter()
                    .any(|&(other, _)| other == keysym),
                "keysym {keysym} is bound more than once"
            );
            let states = keyboard_only(|key| key == keysym);
            assert_eq!(pressed(&states), [guest]);
            counts[guest.code() as usize] += 1;
        }
        for guest in JraKey::ALL {
            assert_eq!(
                counts[guest.code() as usize],
                1,
                "{guest:?} must be reachable from exactly one keysym"
            );
        }
    }

    #[test]
    fn unused_keyboard_keys_map_to_nothing() {
        for keysym in [
            RETROK_Q,
            RETROK_W,
            RETROK_RSHIFT,
            RETROK_KP_ENTER,
            RETROK_ASTERISK,
            RETROK_HASH,
        ] {
            assert!(
                pressed(&keyboard_only(|key| key == keysym)).is_empty(),
                "keysym {keysym} must not produce a guest key"
            );
        }
    }

    #[test]
    fn pad_maps_directions_face_buttons_and_start() {
        for (id, guest) in PAD_BASE_MAP {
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
        let layer = |id: u32| id == RETRO_DEVICE_ID_JOYPAD_L3;
        for (id, guest) in PAD_LAYER_MAP {
            assert_eq!(
                pressed(&pad_only(|pressed_id| layer(pressed_id) || pressed_id == id)),
                [guest],
                "L3 + pad button {id} should map to {guest:?}"
            );
        }
        // L3 alone sends nothing, and normal keys are suppressed while held.
        assert!(pressed(&pad_only(layer)).is_empty());
        assert_eq!(
            pressed(&pad_only(|id| layer(id) || id == RETRO_DEVICE_ID_JOYPAD_A)),
            [JraKey::Digits(5)]
        );
    }

    #[test]
    fn pad_number_layer_directions_accept_the_sticks() {
        for (index, id, value, digit) in [
            (
                RETRO_DEVICE_INDEX_ANALOG_LEFT,
                RETRO_DEVICE_ID_ANALOG_Y,
                -0x5000,
                1,
            ),
            (
                RETRO_DEVICE_INDEX_ANALOG_LEFT,
                RETRO_DEVICE_ID_ANALOG_Y,
                0x5000,
                2,
            ),
            (
                RETRO_DEVICE_INDEX_ANALOG_LEFT,
                RETRO_DEVICE_ID_ANALOG_X,
                -0x5000,
                3,
            ),
            (
                RETRO_DEVICE_INDEX_ANALOG_RIGHT,
                RETRO_DEVICE_ID_ANALOG_X,
                0x5000,
                4,
            ),
        ] {
            let states = pad_key_states(
                |pressed_id| pressed_id == RETRO_DEVICE_ID_JOYPAD_L3,
                |axis_index, axis_id| {
                    if axis_index == index && axis_id == id {
                        value
                    } else {
                        0
                    }
                },
            );
            assert_eq!(
                pressed(&states),
                [JraKey::Digits(digit)],
                "L3 + analog ({index}, {id}) = {value} should map to digit {digit}"
            );
        }
    }

    #[test]
    fn unused_pad_buttons_map_to_nothing() {
        let layer = |id: u32| id == RETRO_DEVICE_ID_JOYPAD_L3;
        for id in PAD_UNUSED {
            assert!(
                pressed(&pad_only(|pressed_id| pressed_id == id)).is_empty(),
                "pad button {id} must not produce a guest key"
            );
            if id != RETRO_DEVICE_ID_JOYPAD_L {
                assert!(
                    pressed(&pad_only(|pressed_id| layer(pressed_id) || pressed_id == id))
                        .is_empty(),
                    "L3 + pad button {id} must not produce a guest key"
                );
            }
        }
        assert!(pressed(&pad_only(layer)).is_empty());
    }

    #[test]
    fn pad_covers_every_guest_key_exactly_once() {
        let mut counts = [0usize; JraKey::ALL.len()];
        let layer = |id: u32| id == RETRO_DEVICE_ID_JOYPAD_L3;
        for (id, guest) in PAD_BASE_MAP {
            let states = pad_only(|pressed_id| pressed_id == id);
            assert_eq!(pressed(&states), [guest]);
            counts[guest.code() as usize] += 1;
        }
        for (id, guest) in PAD_LAYER_MAP {
            let states = pad_only(|pressed_id| layer(pressed_id) || pressed_id == id);
            assert_eq!(pressed(&states), [guest]);
            counts[guest.code() as usize] += 1;
        }
        for guest in JraKey::ALL {
            assert_eq!(
                counts[guest.code() as usize],
                1,
                "{guest:?} must be reachable from exactly one pad entry"
            );
        }
    }

    #[test]
    fn combined_key_states_is_a_union_of_pad_and_keyboard() {
        let states = combined_key_states(
            |id| id == RETRO_DEVICE_ID_JOYPAD_A,
            zero_analog,
            |key| key == RETROK_Z || key == RETROK_3,
        );
        assert_eq!(
            pressed(&states),
            [JraKey::LeftSoft, JraKey::RightSoft, JraKey::Digits(3)]
        );

        // The same guest key from both sources still yields one state.
        let states = combined_key_states(
            |id| id == RETRO_DEVICE_ID_JOYPAD_B,
            zero_analog,
            |key| key == RETROK_Z,
        );
        assert_eq!(pressed(&states), [JraKey::RightSoft]);

        // Pad buttons never mask unrelated keyboard keys.
        let states = combined_key_states(
            |id| id == RETRO_DEVICE_ID_JOYPAD_A,
            zero_analog,
            |key| key == RETROK_Z,
        );
        assert_eq!(pressed(&states), [JraKey::LeftSoft, JraKey::RightSoft]);

        assert!(pressed(&combined_key_states(no_pad, zero_analog, no_key)).is_empty());
    }

    #[test]
    fn retroarch_default_bindings_match_keyboard_results() {
        let retroarch_default: [(u32, u32, Option<JraKey>); 7] = [
            (RETROK_X, RETRO_DEVICE_ID_JOYPAD_A, Some(JraKey::LeftSoft)),
            (RETROK_Z, RETRO_DEVICE_ID_JOYPAD_B, Some(JraKey::RightSoft)),
            (RETROK_S, RETRO_DEVICE_ID_JOYPAD_X, Some(JraKey::Star)),
            (RETROK_A, RETRO_DEVICE_ID_JOYPAD_Y, Some(JraKey::Hash)),
            (RETROK_Q, RETRO_DEVICE_ID_JOYPAD_L, None),
            (
                RETROK_RETURN,
                RETRO_DEVICE_ID_JOYPAD_START,
                Some(JraKey::Ok),
            ),
            (RETROK_UP, RETRO_DEVICE_ID_JOYPAD_UP, Some(JraKey::Up)),
        ];
        for (keysym, pad_id, guest) in retroarch_default {
            let expected: Vec<JraKey> = guest.into_iter().collect();
            assert_eq!(
                pressed(&keyboard_only(|key| key == keysym)),
                expected,
                "keyboard key {keysym} should match RetroPad button {pad_id}"
            );
            assert_eq!(
                pressed(&pad_only(|id| id == pad_id)),
                expected,
                "RetroPad button {pad_id} should match keyboard key {keysym}"
            );
        }
        for (keysym, pad_id, guest) in [
            (RETROK_DOWN, RETRO_DEVICE_ID_JOYPAD_DOWN, JraKey::Down),
            (RETROK_LEFT, RETRO_DEVICE_ID_JOYPAD_LEFT, JraKey::Left),
            (RETROK_RIGHT, RETRO_DEVICE_ID_JOYPAD_RIGHT, JraKey::Right),
        ] {
            assert_eq!(pressed(&keyboard_only(|key| key == keysym)), [guest]);
            assert_eq!(pressed(&pad_only(|id| id == pad_id)), [guest]);
        }
    }

    #[test]
    fn input_descriptors_cover_used_pad_buttons_once() {
        let descriptors = input_descriptors();
        assert_eq!(descriptors.len(), 12);
        let terminator = descriptors.last().unwrap();
        assert_eq!(terminator.device, RETRO_DEVICE_NONE);
        assert!(terminator.description.is_null());
        assert_eq!(descriptors[0].id, RETRO_DEVICE_ID_JOYPAD_UP);
        assert_eq!(descriptors[0].device, RETRO_DEVICE_JOYPAD);
        let pointer = descriptors
            .iter()
            .find(|descriptor| descriptor.device == RETRO_DEVICE_POINTER)
            .expect("pointer descriptor");
        assert_eq!(pointer.id, RETRO_DEVICE_ID_POINTER_PRESSED);
        assert_eq!(
            // SAFETY: the pointer descriptor points at a literal.
            unsafe { CStr::from_ptr(pointer.description) }
                .to_str()
                .unwrap(),
            "Touch / Virtual Keypad"
        );

        let pad_ids: Vec<u32> = descriptors
            .iter()
            .filter(|descriptor| descriptor.device == RETRO_DEVICE_JOYPAD)
            .map(|descriptor| descriptor.id)
            .collect();
        assert_eq!(
            pad_ids,
            [
                RETRO_DEVICE_ID_JOYPAD_UP,
                RETRO_DEVICE_ID_JOYPAD_DOWN,
                RETRO_DEVICE_ID_JOYPAD_LEFT,
                RETRO_DEVICE_ID_JOYPAD_RIGHT,
                RETRO_DEVICE_ID_JOYPAD_A,
                RETRO_DEVICE_ID_JOYPAD_B,
                RETRO_DEVICE_ID_JOYPAD_X,
                RETRO_DEVICE_ID_JOYPAD_Y,
                RETRO_DEVICE_ID_JOYPAD_START,
                RETRO_DEVICE_ID_JOYPAD_L3,
            ]
        );
        for unused in PAD_UNUSED {
            assert!(!pad_ids.contains(&unused));
        }
        for descriptor in descriptors
            .iter()
            .filter(|descriptor| descriptor.device != RETRO_DEVICE_NONE)
        {
            assert!(!descriptor.description.is_null());
        }
    }

    #[test]
    fn virtual_keypad_option_parses_and_resizes_geometry() {
        assert!(parse_virtual_keypad(Some("enabled")));
        assert!(!parse_virtual_keypad(Some("disabled")));
        assert!(!parse_virtual_keypad(None));

        let (width, height) = (240, 320);
        let (canvas_width, canvas_height) =
            presented_size(true, width, height, KeypadOrientation::Auto);
        assert_eq!(canvas_height, Layout::canvas_height(width, height));
        assert_eq!(canvas_width, width);
        assert_eq!(
            presented_size(false, width, height, KeypadOrientation::Auto),
            (width, height)
        );
        let geometry = game_geometry(true, width, height, KeypadOrientation::Auto);
        assert_eq!(geometry.base_height, canvas_height);
        assert!(geometry.max_height >= canvas_height);
    }

    #[test]
    fn keypad_dock_hit_testing_matches_pointer_axis() {
        let (width, height) = (240, 320);
        let (_, canvas_height) = presented_size(true, width, height, KeypadOrientation::Auto);
        let layout = Layout::new(width, height);
        let ok = layout.button_rect(1, 1).unwrap();
        let cx = ok.x + ok.width / 2;
        let cy = ok.y + ok.height / 2;
        let x = pointer_axis((cx * 65534 / width as i32 - 32767) as i16, width);
        let y = pointer_axis(
            (cy * 65534 / canvas_height as i32 - 32767) as i16,
            canvas_height,
        );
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
