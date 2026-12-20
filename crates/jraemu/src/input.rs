//! Host keyboard input mapping for the standalone window loop.
//!
//! The default layout is identical to the libretro keyboard table: arrows
//! move, Enter confirms, X/Z are the left/right soft keys, S/A are `*`/`#`,
//! and the number row drives 0-9. Every guest key has exactly one physical
//! key; Q, W and Right Shift are unused. `--remap GUEST_KEY:KEY` rebinds a
//! guest key to any host key.

use std::str::FromStr;

use jraemu_core::{InputState, JraKey};
use minifb::Key;

/// Per-key held state indexed by [`JraKey::code`].
pub(crate) type KeyStates = [bool; JraKey::ALL.len()];

const DEFAULT_KEY_MAP: &[(JraKey, &[Key])] = &[
    (JraKey::Digits(0), &[Key::Key0]),
    (JraKey::Digits(1), &[Key::Key1]),
    (JraKey::Digits(2), &[Key::Key2]),
    (JraKey::Digits(3), &[Key::Key3]),
    (JraKey::Digits(4), &[Key::Key4]),
    (JraKey::Digits(5), &[Key::Key5]),
    (JraKey::Digits(6), &[Key::Key6]),
    (JraKey::Digits(7), &[Key::Key7]),
    (JraKey::Digits(8), &[Key::Key8]),
    (JraKey::Digits(9), &[Key::Key9]),
    (JraKey::LeftSoft, &[Key::X]),
    (JraKey::RightSoft, &[Key::Z]),
    (JraKey::Ok, &[Key::Enter]),
    (JraKey::Left, &[Key::Left]),
    (JraKey::Right, &[Key::Right]),
    (JraKey::Up, &[Key::Up]),
    (JraKey::Down, &[Key::Down]),
    (JraKey::Star, &[Key::S]),
    (JraKey::Hash, &[Key::A]),
];

/// One `--remap GUEST_KEY:KEY` entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RemapSpec {
    guest_key: JraKey,
    key: Key,
}

impl std::fmt::Display for RemapSpec {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{}:{}",
            guest_key_name(self.guest_key),
            key_name(self.key)
        )
    }
}

impl FromStr for RemapSpec {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (guest_key, key) = value
            .split_once(':')
            .ok_or_else(|| "expected GUEST_KEY:KEY, for example enter:space".to_string())?;
        let guest_key = parse_guest_key(guest_key.trim())?;
        let key = parse_key(key.trim())?;
        Ok(Self { guest_key, key })
    }
}

/// Maps host keyboard state onto guest keys using the default table plus
/// any user-supplied remappings.
pub(crate) struct KeyboardMapper {
    mappings: Vec<(JraKey, Vec<Key>)>,
}

impl KeyboardMapper {
    pub(crate) fn new(remappings: &[RemapSpec]) -> Self {
        let mut mappings: Vec<(JraKey, Vec<Key>)> = DEFAULT_KEY_MAP
            .iter()
            .map(|&(guest_key, keys)| (guest_key, keys.to_vec()))
            .collect();
        for remapping in remappings {
            if let Some((_, keys)) = mappings
                .iter_mut()
                .find(|(guest_key, _)| *guest_key == remapping.guest_key)
            {
                keys.clear();
                keys.push(remapping.key);
            }
        }
        Self { mappings }
    }

    /// Computes this frame's guest key states from host keyboard state.
    pub(crate) fn states(&self, is_key_down: impl Fn(Key) -> bool) -> KeyStates {
        let mut states = [false; JraKey::ALL.len()];
        for &(guest_key, ref host_keys) in &self.mappings {
            if host_keys.iter().any(|&key| is_key_down(key)) {
                states[guest_key.code() as usize] = true;
            }
        }
        states
    }
}

fn parse_guest_key(name: &str) -> Result<JraKey, String> {
    match name.to_ascii_lowercase().as_str() {
        "0" => Ok(JraKey::Digits(0)),
        "1" => Ok(JraKey::Digits(1)),
        "2" => Ok(JraKey::Digits(2)),
        "3" => Ok(JraKey::Digits(3)),
        "4" => Ok(JraKey::Digits(4)),
        "5" => Ok(JraKey::Digits(5)),
        "6" => Ok(JraKey::Digits(6)),
        "7" => Ok(JraKey::Digits(7)),
        "8" => Ok(JraKey::Digits(8)),
        "9" => Ok(JraKey::Digits(9)),
        "q" => Ok(JraKey::LeftSoft),
        "e" => Ok(JraKey::RightSoft),
        "enter" => Ok(JraKey::Ok),
        "left" => Ok(JraKey::Left),
        "right" => Ok(JraKey::Right),
        "up" => Ok(JraKey::Up),
        "down" => Ok(JraKey::Down),
        "n" => Ok(JraKey::Star),
        "m" => Ok(JraKey::Hash),
        _ => Err(format!(
            "unknown guest key '{name}'; expected 0-9, q, e, enter, left, right, up, down, n, or m"
        )),
    }
}

fn guest_key_name(guest_key: JraKey) -> &'static str {
    match guest_key {
        JraKey::Digits(0) => "0",
        JraKey::Digits(1) => "1",
        JraKey::Digits(2) => "2",
        JraKey::Digits(3) => "3",
        JraKey::Digits(4) => "4",
        JraKey::Digits(5) => "5",
        JraKey::Digits(6) => "6",
        JraKey::Digits(7) => "7",
        JraKey::Digits(8) => "8",
        JraKey::Digits(9) => "9",
        JraKey::LeftSoft => "q",
        JraKey::RightSoft => "e",
        JraKey::Ok => "enter",
        JraKey::Left => "left",
        JraKey::Right => "right",
        JraKey::Up => "up",
        JraKey::Down => "down",
        JraKey::Star => "n",
        JraKey::Hash => "m",
        JraKey::Digits(_) => "?",
    }
}

fn key_name(key: Key) -> &'static str {
    match key {
        Key::Key0 => "0",
        Key::Key1 => "1",
        Key::Key2 => "2",
        Key::Key3 => "3",
        Key::Key4 => "4",
        Key::Key5 => "5",
        Key::Key6 => "6",
        Key::Key7 => "7",
        Key::Key8 => "8",
        Key::Key9 => "9",
        Key::A => "a",
        Key::B => "b",
        Key::C => "c",
        Key::D => "d",
        Key::E => "e",
        Key::F => "f",
        Key::G => "g",
        Key::H => "h",
        Key::I => "i",
        Key::J => "j",
        Key::K => "k",
        Key::L => "l",
        Key::M => "m",
        Key::N => "n",
        Key::O => "o",
        Key::P => "p",
        Key::Q => "q",
        Key::R => "r",
        Key::S => "s",
        Key::T => "t",
        Key::U => "u",
        Key::V => "v",
        Key::W => "w",
        Key::X => "x",
        Key::Y => "y",
        Key::Z => "z",
        Key::F1 => "f1",
        Key::F2 => "f2",
        Key::F3 => "f3",
        Key::F4 => "f4",
        Key::F5 => "f5",
        Key::F6 => "f6",
        Key::F7 => "f7",
        Key::F8 => "f8",
        Key::F9 => "f9",
        Key::F10 => "f10",
        Key::F11 => "f11",
        Key::F12 => "f12",
        Key::Up => "up",
        Key::Down => "down",
        Key::Left => "left",
        Key::Right => "right",
        Key::Space => "space",
        Key::Enter => "enter",
        Key::Backspace => "backspace",
        Key::Tab => "tab",
        Key::Delete => "delete",
        Key::Home => "home",
        Key::End => "end",
        Key::PageUp => "pageup",
        Key::PageDown => "pagedown",
        Key::LeftShift => "leftshift",
        Key::RightShift => "rightshift",
        Key::LeftCtrl => "leftctrl",
        Key::RightCtrl => "rightctrl",
        Key::LeftAlt => "leftalt",
        Key::RightAlt => "rightalt",
        _ => "?",
    }
}

fn parse_key(name: &str) -> Result<Key, String> {
    let normalized = name.to_ascii_lowercase();
    let key = match normalized.as_str() {
        "a" => Key::A,
        "b" => Key::B,
        "c" => Key::C,
        "d" => Key::D,
        "e" => Key::E,
        "f" => Key::F,
        "g" => Key::G,
        "h" => Key::H,
        "i" => Key::I,
        "j" => Key::J,
        "k" => Key::K,
        "l" => Key::L,
        "m" => Key::M,
        "n" => Key::N,
        "o" => Key::O,
        "p" => Key::P,
        "q" => Key::Q,
        "r" => Key::R,
        "s" => Key::S,
        "t" => Key::T,
        "u" => Key::U,
        "v" => Key::V,
        "w" => Key::W,
        "x" => Key::X,
        "y" => Key::Y,
        "z" => Key::Z,
        "0" => Key::Key0,
        "1" => Key::Key1,
        "2" => Key::Key2,
        "3" => Key::Key3,
        "4" => Key::Key4,
        "5" => Key::Key5,
        "6" => Key::Key6,
        "7" => Key::Key7,
        "8" => Key::Key8,
        "9" => Key::Key9,
        "f1" => Key::F1,
        "f2" => Key::F2,
        "f3" => Key::F3,
        "f4" => Key::F4,
        "f5" => Key::F5,
        "f6" => Key::F6,
        "f7" => Key::F7,
        "f8" => Key::F8,
        "f9" => Key::F9,
        "f10" => Key::F10,
        "f11" => Key::F11,
        "f12" => Key::F12,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "space" => Key::Space,
        "enter" | "return" => Key::Enter,
        "backspace" => Key::Backspace,
        "tab" => Key::Tab,
        "delete" => Key::Delete,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "leftshift" => Key::LeftShift,
        "rightshift" => Key::RightShift,
        "leftctrl" => Key::LeftCtrl,
        "rightctrl" => Key::RightCtrl,
        "leftalt" => Key::LeftAlt,
        "rightalt" => Key::RightAlt,
        "escape" | "esc" => {
            return Err("escape is reserved for exiting the standalone emulator".to_string());
        }
        _ => return Err(format!("unknown key '{name}'")),
    };
    Ok(key)
}

/// Writes all 19 guest key states into the machine input each frame.
///
/// Writing every key keeps held keys down and propagates releases as edges.
pub(crate) fn apply_states(input: &mut InputState, states: &KeyStates) {
    for key in JraKey::ALL {
        input.set(key, states[key.code() as usize]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remap(value: &str) -> RemapSpec {
        value.parse().unwrap()
    }

    fn pressed_keys(states: &KeyStates) -> Vec<JraKey> {
        JraKey::ALL
            .into_iter()
            .filter(|key| states[key.code() as usize])
            .collect()
    }

    #[test]
    fn maps_default_host_keys() {
        let mapper = KeyboardMapper::new(&[]);
        for (host, guest) in [
            (Key::Up, JraKey::Up),
            (Key::Down, JraKey::Down),
            (Key::Left, JraKey::Left),
            (Key::Right, JraKey::Right),
            (Key::Enter, JraKey::Ok),
            (Key::X, JraKey::LeftSoft),
            (Key::Z, JraKey::RightSoft),
            (Key::S, JraKey::Star),
            (Key::A, JraKey::Hash),
            (Key::Key0, JraKey::Digits(0)),
            (Key::Key5, JraKey::Digits(5)),
            (Key::Key9, JraKey::Digits(9)),
        ] {
            assert_eq!(pressed_keys(&mapper.states(|key| key == host)), [guest]);
        }
    }

    #[test]
    fn default_map_is_a_bijection_between_guest_keys_and_host_keys() {
        assert_eq!(DEFAULT_KEY_MAP.len(), JraKey::ALL.len());
        let mut guests = Vec::new();
        let mut hosts = Vec::new();
        for &(guest, host_keys) in DEFAULT_KEY_MAP {
            assert_eq!(host_keys.len(), 1, "{guest:?} must have one host key");
            guests.push(guest);
            hosts.push(host_keys[0]);
        }
        for key in JraKey::ALL {
            assert_eq!(
                guests.iter().filter(|&&guest| guest == key).count(),
                1,
                "{key:?} must have exactly one host key"
            );
        }
        for (index, host) in hosts.iter().enumerate() {
            assert!(
                !hosts[..index].contains(host),
                "{host:?} is bound to more than one guest key"
            );
        }
    }

    #[test]
    fn keyboard_covers_every_guest_key_exactly_once() {
        let mapper = KeyboardMapper::new(&[]);
        let mut reached = [0usize; JraKey::ALL.len()];
        for &(guest, host_keys) in DEFAULT_KEY_MAP {
            for &host in host_keys {
                let states = mapper.states(|key| key == host);
                assert_eq!(pressed_keys(&states), [guest]);
                reached[guest.code() as usize] += 1;
            }
        }
        for key in JraKey::ALL {
            assert_eq!(
                reached[key.code() as usize],
                1,
                "{key:?} must be reachable from exactly one host key"
            );
        }
    }

    #[test]
    fn unused_host_keys_map_to_nothing() {
        let mapper = KeyboardMapper::new(&[]);
        for host in [
            Key::Q,
            Key::W,
            Key::RightShift,
            Key::NumPadEnter,
            Key::NumPadAsterisk,
            Key::NumPadSlash,
            Key::Slash,
            Key::Escape,
        ] {
            assert!(
                pressed_keys(&mapper.states(|key| key == host)).is_empty(),
                "{host:?} must not produce a guest key"
            );
        }
    }

    #[test]
    fn remapping_replaces_the_default_keys() {
        let mapper = KeyboardMapper::new(&[remap("enter:space")]);
        assert_eq!(
            pressed_keys(&mapper.states(|key| key == Key::Space)),
            [JraKey::Ok]
        );
        assert!(pressed_keys(&mapper.states(|key| key == Key::Enter)).is_empty());
        assert!(pressed_keys(&mapper.states(|key| key == Key::NumPadEnter)).is_empty());
    }

    #[test]
    fn last_duplicate_remapping_wins() {
        let mapper = KeyboardMapper::new(&[remap("enter:space"), remap("enter:backspace")]);
        assert!(pressed_keys(&mapper.states(|key| key == Key::Space)).is_empty());
        assert_eq!(
            pressed_keys(&mapper.states(|key| key == Key::Backspace)),
            [JraKey::Ok]
        );
    }

    #[test]
    fn parser_accepts_all_guest_key_names() {
        for name in [
            "0", "1", "9", "q", "e", "enter", "left", "right", "up", "down", "n", "m",
        ] {
            assert!(format!("{name}:space").parse::<RemapSpec>().is_ok());
        }
    }

    #[test]
    fn parser_rejects_invalid_specs_and_reserved_escape() {
        assert!("enter".parse::<RemapSpec>().is_err());
        assert!("a:space".parse::<RemapSpec>().is_err());
        assert!("enter:not-a-key".parse::<RemapSpec>().is_err());
        assert!("enter:escape".parse::<RemapSpec>().is_err());
        assert!("enter:esc".parse::<RemapSpec>().is_err());
    }

    #[test]
    fn escape_is_reserved_for_window_exit() {
        let mapper = KeyboardMapper::new(&[]);
        assert!(pressed_keys(&mapper.states(|key| key == Key::Escape)).is_empty());
    }

    #[test]
    fn apply_states_tracks_holds_and_releases() {
        let mut input = InputState::default();
        let mut states = [false; JraKey::ALL.len()];
        states[JraKey::Ok.code() as usize] = true;
        apply_states(&mut input, &states);
        assert!(input.is_down(JraKey::Ok));
        assert!(input.was_pressed(JraKey::Ok));
        input.end_frame();
        apply_states(&mut input, &states);
        assert!(input.is_down(JraKey::Ok));
        assert!(!input.was_pressed(JraKey::Ok));
        states[JraKey::Ok.code() as usize] = false;
        apply_states(&mut input, &states);
        assert!(!input.is_down(JraKey::Ok));
    }
}
