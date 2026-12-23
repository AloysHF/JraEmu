//! libretro environment command constants used by this core.

pub const RETRO_ENVIRONMENT_SET_ROTATION: u32 = 1;
pub const RETRO_ENVIRONMENT_GET_OVERSCAN: u32 = 2;
pub const RETRO_ENVIRONMENT_GET_CAN_DUPE: u32 = 3;
pub const RETRO_ENVIRONMENT_SET_MESSAGE: u32 = 6;
pub const RETRO_ENVIRONMENT_SHUTDOWN: u32 = 12;
pub const RETRO_ENVIRONMENT_SET_PERFORMANCE_LEVEL: u32 = 13;
pub const RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY: u32 = 9;
pub const RETRO_ENVIRONMENT_SET_PIXEL_FORMAT: u32 = 10;
pub const RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS: u32 = 11;
pub const RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY: u32 = 31;
/// Private extension shared by the in-house cores: the frontend writes a
/// `u32` (0 = portrait, 1 = landscape) describing the host display
/// orientation, so the keypad follows the phone rather than the guest screen.
pub const RETRO_ENVIRONMENT_GET_HOST_ORIENTATION: u32 = 0x2_0000 | 1;
pub const RETRO_ENVIRONMENT_SET_VARIABLES: u32 = 16;
pub const RETRO_ENVIRONMENT_GET_VARIABLE: u32 = 15;
pub const RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE: u32 = 17;
pub const RETRO_ENVIRONMENT_SET_SUPPORT_NO_GAME: u32 = 18;
pub const RETRO_ENVIRONMENT_GET_LIBRETRO_PATH: u32 = 19;
pub const RETRO_ENVIRONMENT_SET_FRAME_TIME_CALLBACK: u32 = 21;
pub const RETRO_ENVIRONMENT_GET_INPUT_BITMASKS: u32 = 28;
pub const RETRO_ENVIRONMENT_GET_CORE_OPTIONS_VERSION: u32 = 52;
pub const RETRO_ENVIRONMENT_SET_CORE_OPTIONS: u32 = 53;
pub const RETRO_ENVIRONMENT_SET_CORE_OPTIONS_INTL: u32 = 54;
pub const RETRO_ENVIRONMENT_SET_CORE_OPTIONS_DISPLAY: u32 = 55;
pub const RETRO_ENVIRONMENT_GET_PREFERRED_HW_RENDER: u32 = 56;
pub const RETRO_ENVIRONMENT_GET_MESSAGE_INTERFACE_VERSION: u32 = 64;
pub const RETRO_ENVIRONMENT_SET_GEOMETRY: u32 = 37;

pub const RETRO_API_VERSION: u32 = 1;
pub const AUDIO_SAMPLE_RATE: f64 = 48_000.0;

// Input device types (libretro.h).
pub const RETRO_DEVICE_NONE: u32 = 0;
pub const RETRO_DEVICE_JOYPAD: u32 = 1;
pub const RETRO_DEVICE_KEYBOARD: u32 = 3;
pub const RETRO_DEVICE_ANALOG: u32 = 5;
pub const RETRO_DEVICE_POINTER: u32 = 6;
pub const RETRO_DEVICE_ID_POINTER_X: u32 = 0;
pub const RETRO_DEVICE_ID_POINTER_Y: u32 = 1;
pub const RETRO_DEVICE_ID_POINTER_PRESSED: u32 = 2;

// RetroPad button IDs, in libretro.h order.
pub const RETRO_DEVICE_ID_JOYPAD_B: u32 = 0;
pub const RETRO_DEVICE_ID_JOYPAD_Y: u32 = 1;
pub const RETRO_DEVICE_ID_JOYPAD_SELECT: u32 = 2;
pub const RETRO_DEVICE_ID_JOYPAD_START: u32 = 3;
pub const RETRO_DEVICE_ID_JOYPAD_UP: u32 = 4;
pub const RETRO_DEVICE_ID_JOYPAD_DOWN: u32 = 5;
pub const RETRO_DEVICE_ID_JOYPAD_LEFT: u32 = 6;
pub const RETRO_DEVICE_ID_JOYPAD_RIGHT: u32 = 7;
pub const RETRO_DEVICE_ID_JOYPAD_A: u32 = 8;
pub const RETRO_DEVICE_ID_JOYPAD_X: u32 = 9;
pub const RETRO_DEVICE_ID_JOYPAD_L: u32 = 10;
pub const RETRO_DEVICE_ID_JOYPAD_R: u32 = 11;
pub const RETRO_DEVICE_ID_JOYPAD_L2: u32 = 12;
pub const RETRO_DEVICE_ID_JOYPAD_R2: u32 = 13;
pub const RETRO_DEVICE_ID_JOYPAD_L3: u32 = 14;
pub const RETRO_DEVICE_ID_JOYPAD_R3: u32 = 15;

// Analog stick indexes and axes.
pub const RETRO_DEVICE_INDEX_ANALOG_LEFT: u32 = 0;
pub const RETRO_DEVICE_INDEX_ANALOG_RIGHT: u32 = 1;
pub const RETRO_DEVICE_ID_ANALOG_X: u32 = 0;
pub const RETRO_DEVICE_ID_ANALOG_Y: u32 = 1;

// Keyboard keysyms used by RETRO_DEVICE_KEYBOARD (SDL 1.2-compatible).
pub const RETROK_RETURN: u32 = 13;
pub const RETROK_HASH: u32 = 35;
pub const RETROK_ASTERISK: u32 = 42;
pub const RETROK_0: u32 = 48;
pub const RETROK_1: u32 = 49;
pub const RETROK_2: u32 = 50;
pub const RETROK_3: u32 = 51;
pub const RETROK_4: u32 = 52;
pub const RETROK_5: u32 = 53;
pub const RETROK_6: u32 = 54;
pub const RETROK_7: u32 = 55;
pub const RETROK_8: u32 = 56;
pub const RETROK_9: u32 = 57;
pub const RETROK_A: u32 = 97;
pub const RETROK_Q: u32 = 113;
pub const RETROK_S: u32 = 115;
pub const RETROK_W: u32 = 119;
pub const RETROK_X: u32 = 120;
pub const RETROK_Z: u32 = 122;
pub const RETROK_KP_ENTER: u32 = 271;
pub const RETROK_UP: u32 = 273;
pub const RETROK_RSHIFT: u32 = 303;
pub const RETROK_DOWN: u32 = 274;
pub const RETROK_RIGHT: u32 = 275;
pub const RETROK_LEFT: u32 = 276;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joypad_and_keyboard_ids_match_libretro() {
        assert_eq!(RETRO_DEVICE_JOYPAD, 1);
        assert_eq!(RETRO_DEVICE_KEYBOARD, 3);
        assert_eq!(RETRO_DEVICE_ANALOG, 5);
        assert_eq!(RETRO_DEVICE_POINTER, 6);
        assert_eq!(RETRO_DEVICE_ID_POINTER_X, 0);
        assert_eq!(RETRO_DEVICE_ID_POINTER_Y, 1);
        assert_eq!(RETRO_DEVICE_ID_POINTER_PRESSED, 2);
        assert_eq!(RETRO_DEVICE_ID_JOYPAD_B, 0);
        assert_eq!(RETRO_DEVICE_ID_JOYPAD_SELECT, 2);
        assert_eq!(RETRO_DEVICE_ID_JOYPAD_START, 3);
        assert_eq!(RETRO_DEVICE_ID_JOYPAD_UP, 4);
        assert_eq!(RETRO_DEVICE_ID_JOYPAD_RIGHT, 7);
        assert_eq!(RETRO_DEVICE_ID_JOYPAD_A, 8);
        assert_eq!(RETRO_DEVICE_ID_JOYPAD_X, 9);
        assert_eq!(RETRO_DEVICE_ID_JOYPAD_L, 10);
        assert_eq!(RETRO_DEVICE_ID_JOYPAD_R, 11);
        assert_eq!(RETRO_DEVICE_ID_JOYPAD_L2, 12);
        assert_eq!(RETRO_DEVICE_ID_JOYPAD_R2, 13);
        assert_eq!(RETRO_DEVICE_ID_JOYPAD_L3, 14);
        assert_eq!(RETRO_DEVICE_ID_JOYPAD_R3, 15);
        assert_eq!(RETROK_RETURN, 13);
        assert_eq!(RETROK_0, 48);
        assert_eq!(RETROK_9, 57);
        assert_eq!(RETROK_A, 97);
        assert_eq!(RETROK_Q, 113);
        assert_eq!(RETROK_S, 115);
        assert_eq!(RETROK_W, 119);
        assert_eq!(RETROK_X, 120);
        assert_eq!(RETROK_Z, 122);
        assert_eq!(RETROK_ASTERISK, 42);
        assert_eq!(RETROK_HASH, 35);
        assert_eq!(RETROK_UP, 273);
        assert_eq!(RETROK_LEFT, 276);
        assert_eq!(RETROK_RSHIFT, 303);
    }
}
