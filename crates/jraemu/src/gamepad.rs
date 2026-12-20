//! Physical gamepad-to-guest-key mapping via gilrs.
//!
//! The layout mirrors the libretro core's RetroPad mapping one-to-one: D-pad
//! and sticks move, South/East/Start confirm, North plus the left shoulder is
//! the left soft key, West plus the right shoulder is the right soft key, L2
//! fires `*`, and R2 fires `#`. Holding Select engages the number layer, which
//! turns the pad into a numeric keypad.

use gilrs::{Axis, Button, EventType, Gilrs};
use jraemu_core::JraKey;

use crate::input::KeyStates;

const STICK_DEADZONE: f32 = 0.5;

/// Polls the first connected physical gamepad and maps it onto phone keys.
pub(crate) struct GamepadMapper {
    gilrs: Option<Gilrs>,
}

impl GamepadMapper {
    pub(crate) fn new() -> Self {
        let gilrs = match Gilrs::new() {
            Ok(gilrs) => {
                log::info!("Gamepad support enabled");
                Some(gilrs)
            }
            Err(error) => {
                log::warn!("Gamepad support unavailable: {error}");
                None
            }
        };
        Self { gilrs }
    }

    /// ORs the pad's held keys into `states`.
    pub(crate) fn or_into(&mut self, states: &mut KeyStates) {
        let Some(gilrs) = self.gilrs.as_mut() else {
            return;
        };

        while let Some(event) = gilrs.next_event() {
            match event.event {
                EventType::Connected => {
                    log::info!("Gamepad connected: {}", gilrs.gamepad(event.id).name());
                }
                EventType::Disconnected => {
                    log::info!("Gamepad disconnected: {}", event.id);
                }
                _ => {}
            }
        }

        for (_id, gamepad) in gilrs.gamepads() {
            if !gamepad.is_connected() {
                continue;
            }
            let pad = map_pad_keys(
                |button| gamepad.is_pressed(button),
                |axis| gamepad.value(axis),
            );
            for key in JraKey::ALL {
                if pad[key.code() as usize] {
                    states[key.code() as usize] = true;
                }
            }
            return;
        }
    }
}

/// Maps pad buttons and stick axes onto guest keys.
///
/// Accepts closures so the layout can be unit-tested without a physical pad.
fn map_pad_keys(is_pressed: impl Fn(Button) -> bool, axis: impl Fn(Axis) -> f32) -> KeyStates {
    let mut states = [false; JraKey::ALL.len()];
    let mut press = |key: JraKey| {
        states[key.code() as usize] = true;
    };

    let stick_up =
        axis(Axis::LeftStickY) > STICK_DEADZONE || axis(Axis::RightStickY) > STICK_DEADZONE;
    let stick_down =
        axis(Axis::LeftStickY) < -STICK_DEADZONE || axis(Axis::RightStickY) < -STICK_DEADZONE;
    let stick_left =
        axis(Axis::LeftStickX) < -STICK_DEADZONE || axis(Axis::RightStickX) < -STICK_DEADZONE;
    let stick_right =
        axis(Axis::LeftStickX) > STICK_DEADZONE || axis(Axis::RightStickX) > STICK_DEADZONE;

    let up = is_pressed(Button::DPadUp) || stick_up;
    let down = is_pressed(Button::DPadDown) || stick_down;
    let left = is_pressed(Button::DPadLeft) || stick_left;
    let right = is_pressed(Button::DPadRight) || stick_right;

    // Number layer: directions are 1-4 (up, down, left, right), face buttons
    // are 5-8 (East, South, North, West), Start is 9, and either shoulder is 0.
    // Select suppresses the normal pad keys while held and sends nothing alone.
    if is_pressed(Button::Select) {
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
        if is_pressed(Button::East) {
            press(JraKey::Digits(5));
        }
        if is_pressed(Button::South) {
            press(JraKey::Digits(6));
        }
        if is_pressed(Button::North) {
            press(JraKey::Digits(7));
        }
        if is_pressed(Button::West) {
            press(JraKey::Digits(8));
        }
        if is_pressed(Button::Start) {
            press(JraKey::Digits(9));
        }
        if is_pressed(Button::LeftTrigger) || is_pressed(Button::RightTrigger) {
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
    // South/East/Start all confirm, matching the libretro RetroPad layout.
    if is_pressed(Button::South) || is_pressed(Button::East) || is_pressed(Button::Start) {
        press(JraKey::Ok);
    }
    // North plus the left shoulder duplicate the left soft key.
    if is_pressed(Button::North) || is_pressed(Button::LeftTrigger) {
        press(JraKey::LeftSoft);
    }
    // West plus the right shoulder duplicate the right soft key.
    if is_pressed(Button::West) || is_pressed(Button::RightTrigger) {
        press(JraKey::RightSoft);
    }
    if is_pressed(Button::LeftTrigger2) {
        press(JraKey::Star);
    }
    if is_pressed(Button::RightTrigger2) {
        press(JraKey::Hash);
    }
    states
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none_pressed(_button: Button) -> bool {
        false
    }

    fn zero_axis(_axis: Axis) -> f32 {
        0.0
    }

    fn pressed_keys(
        is_pressed: impl Fn(Button) -> bool,
        axis: impl Fn(Axis) -> f32,
    ) -> Vec<JraKey> {
        let states = map_pad_keys(is_pressed, axis);
        JraKey::ALL
            .into_iter()
            .filter(|key| states[key.code() as usize])
            .collect()
    }

    #[test]
    fn idle_pad_reports_no_keys() {
        assert!(pressed_keys(none_pressed, zero_axis).is_empty());
    }

    #[test]
    fn sticks_past_deadzone_map_to_directions() {
        let keys = pressed_keys(none_pressed, |axis| match axis {
            Axis::LeftStickY => 0.8,
            Axis::LeftStickX => -0.9,
            _ => 0.0,
        });
        assert_eq!(keys, [JraKey::Up, JraKey::Left]);
    }

    #[test]
    fn sticks_inside_deadzone_are_ignored() {
        let keys = pressed_keys(none_pressed, |axis| match axis {
            Axis::LeftStickY => 0.4,
            Axis::RightStickX => -0.49,
            _ => 0.0,
        });
        assert!(keys.is_empty());
    }

    #[test]
    fn face_buttons_follow_retropad_layout() {
        assert_eq!(
            pressed_keys(|b| b == Button::South, zero_axis),
            [JraKey::Ok]
        );
        assert_eq!(pressed_keys(|b| b == Button::East, zero_axis), [JraKey::Ok]);
        assert_eq!(
            pressed_keys(|b| b == Button::Start, zero_axis),
            [JraKey::Ok]
        );
        assert_eq!(
            pressed_keys(|b| b == Button::North, zero_axis),
            [JraKey::LeftSoft]
        );
        assert_eq!(
            pressed_keys(|b| b == Button::West, zero_axis),
            [JraKey::RightSoft]
        );
    }

    #[test]
    fn shoulders_duplicate_soft_keys() {
        assert_eq!(
            pressed_keys(|b| b == Button::LeftTrigger, zero_axis),
            [JraKey::LeftSoft]
        );
        assert_eq!(
            pressed_keys(|b| b == Button::RightTrigger, zero_axis),
            [JraKey::RightSoft]
        );
    }

    #[test]
    fn triggers_map_to_star_and_hash() {
        assert_eq!(
            pressed_keys(|b| b == Button::LeftTrigger2, zero_axis),
            [JraKey::Star]
        );
        assert_eq!(
            pressed_keys(|b| b == Button::RightTrigger2, zero_axis),
            [JraKey::Hash]
        );
    }

    #[test]
    fn number_layer_maps_digits() {
        let layer = |b: Button| b == Button::Select;
        for (button, digit) in [
            (Button::DPadUp, 1),
            (Button::DPadDown, 2),
            (Button::DPadLeft, 3),
            (Button::DPadRight, 4),
            (Button::East, 5),
            (Button::South, 6),
            (Button::North, 7),
            (Button::West, 8),
            (Button::Start, 9),
            (Button::LeftTrigger, 0),
            (Button::RightTrigger, 0),
        ] {
            assert_eq!(
                pressed_keys(|b| layer(b) || b == button, zero_axis),
                [JraKey::Digits(digit)],
                "{button:?} should map to digit {digit}"
            );
        }
    }

    #[test]
    fn number_layer_suppresses_normal_keys_and_select_is_pure_modifier() {
        assert_eq!(
            pressed_keys(|b| b == Button::Select || b == Button::North, zero_axis),
            [JraKey::Digits(7)]
        );
        assert!(pressed_keys(|b| b == Button::Select, zero_axis).is_empty());
    }

    #[test]
    fn number_layer_directions_accept_the_sticks() {
        assert_eq!(
            pressed_keys(
                |b| b == Button::Select,
                |axis| if axis == Axis::LeftStickY { 0.8 } else { 0.0 },
            ),
            [JraKey::Digits(1)]
        );
    }

    #[test]
    fn every_guest_key_is_reachable_from_the_pad() {
        let buttons = [
            Button::DPadUp,
            Button::DPadDown,
            Button::DPadLeft,
            Button::DPadRight,
            Button::South,
            Button::East,
            Button::North,
            Button::West,
            Button::Start,
            Button::Select,
            Button::LeftTrigger,
            Button::RightTrigger,
            Button::LeftTrigger2,
            Button::RightTrigger2,
        ];
        let mut reached = [false; JraKey::ALL.len()];
        for button in buttons {
            for states in [
                map_pad_keys(|b| b == button, zero_axis),
                map_pad_keys(|b| b == Button::Select || b == button, zero_axis),
            ] {
                for key in JraKey::ALL {
                    reached[key.code() as usize] |= states[key.code() as usize];
                }
            }
        }
        assert!(reached.into_iter().all(|present| present));
    }
}
