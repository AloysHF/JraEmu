//! Host keyboard input mapping for the standalone window loop.

use jraemu_core::{InputState, JraKey};
use minifb::Key;

/// Per-key held state indexed by [`JraKey::code`].
pub(crate) type KeyStates = [bool; JraKey::ALL.len()];

/// Default host-key to guest-key mapping for the 19-key phone keypad.
///
/// The layout follows the other desktop feature-phone frontends: arrows move,
/// Enter confirms, Z/X are the soft keys, and the number row drives the
/// keypad. The number pad supplies `*` (numpad `*`) and `#` (numpad `/`)
/// because printable shifted digits are indistinguishable from the digit row.
pub(crate) const KEY_MAP: &[(Key, JraKey)] = &[
    (Key::Up, JraKey::Up),
    (Key::Down, JraKey::Down),
    (Key::Left, JraKey::Left),
    (Key::Right, JraKey::Right),
    (Key::Enter, JraKey::Ok),
    (Key::NumPadEnter, JraKey::Ok),
    (Key::Z, JraKey::LeftSoft),
    (Key::X, JraKey::RightSoft),
    (Key::Key0, JraKey::Digits(0)),
    (Key::Key1, JraKey::Digits(1)),
    (Key::Key2, JraKey::Digits(2)),
    (Key::Key3, JraKey::Digits(3)),
    (Key::Key4, JraKey::Digits(4)),
    (Key::Key5, JraKey::Digits(5)),
    (Key::Key6, JraKey::Digits(6)),
    (Key::Key7, JraKey::Digits(7)),
    (Key::Key8, JraKey::Digits(8)),
    (Key::Key9, JraKey::Digits(9)),
    (Key::NumPadAsterisk, JraKey::Star),
    (Key::NumPadSlash, JraKey::Hash),
];

/// Computes this frame's guest key states from host keyboard state.
pub(crate) fn keyboard_states(is_key_down: impl Fn(Key) -> bool) -> KeyStates {
    let mut states = [false; JraKey::ALL.len()];
    for &(host, guest) in KEY_MAP {
        if is_key_down(host) {
            states[guest.code() as usize] = true;
        }
    }
    states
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

    fn pressed_keys(is_key_down: impl Fn(Key) -> bool) -> Vec<JraKey> {
        let states = keyboard_states(is_key_down);
        JraKey::ALL
            .into_iter()
            .filter(|key| states[key.code() as usize])
            .collect()
    }

    #[test]
    fn maps_default_host_keys() {
        for (host, guest) in [
            (Key::Up, JraKey::Up),
            (Key::Down, JraKey::Down),
            (Key::Left, JraKey::Left),
            (Key::Right, JraKey::Right),
            (Key::Enter, JraKey::Ok),
            (Key::NumPadEnter, JraKey::Ok),
            (Key::Z, JraKey::LeftSoft),
            (Key::X, JraKey::RightSoft),
            (Key::Key0, JraKey::Digits(0)),
            (Key::Key5, JraKey::Digits(5)),
            (Key::Key9, JraKey::Digits(9)),
            (Key::NumPadAsterisk, JraKey::Star),
            (Key::NumPadSlash, JraKey::Hash),
        ] {
            assert_eq!(pressed_keys(|key| key == host), [guest]);
        }
    }

    #[test]
    fn keyboard_covers_every_guest_key() {
        let mut reached = [false; JraKey::ALL.len()];
        for &(host, guest) in KEY_MAP {
            let states = keyboard_states(|key| key == host);
            reached[guest.code() as usize] = true;
            assert!(
                states[guest.code() as usize],
                "{host:?} did not press {guest:?}"
            );
        }
        assert!(reached.into_iter().all(|present| present));
    }

    #[test]
    fn escape_is_reserved_for_window_exit() {
        assert!(pressed_keys(|key| key == Key::Escape).is_empty());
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
