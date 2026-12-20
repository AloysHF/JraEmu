//! Physical gamepad-to-guest-key mapping via gilrs.
//!
//! The layout mirrors the libretro core's RetroPad mapping one-to-one: D-pad
//! and sticks move, Start confirms, A (South) is the left soft key, B (East)
//! is the right soft key, X (North) is `*`, and Y (West) is `#`. Holding L3
//! (LeftThumb) engages the number layer: directions are 1-4, face buttons are
//! 5-8, Start is 9 and L (LeftTrigger) is 0. L3 alone sends nothing.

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
    // are 5-8 (South, East, North, West), Start is 9 and LeftTrigger (L) is 0.
    // L3 suppresses the normal pad keys while held and sends nothing alone.
    if is_pressed(Button::LeftThumb) {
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
        if is_pressed(Button::South) {
            press(JraKey::Digits(5));
        }
        if is_pressed(Button::East) {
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
        if is_pressed(Button::LeftTrigger) {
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
    if is_pressed(Button::Start) {
        press(JraKey::Ok);
    }
    if is_pressed(Button::South) {
        press(JraKey::LeftSoft);
    }
    if is_pressed(Button::East) {
        press(JraKey::RightSoft);
    }
    if is_pressed(Button::North) {
        press(JraKey::Star);
    }
    if is_pressed(Button::West) {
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

    const BASE_MAP: [(Button, JraKey); 9] = [
        (Button::DPadUp, JraKey::Up),
        (Button::DPadDown, JraKey::Down),
        (Button::DPadLeft, JraKey::Left),
        (Button::DPadRight, JraKey::Right),
        (Button::Start, JraKey::Ok),
        (Button::South, JraKey::LeftSoft),
        (Button::East, JraKey::RightSoft),
        (Button::North, JraKey::Star),
        (Button::West, JraKey::Hash),
    ];

    const LAYER_MAP: [(Button, JraKey); 10] = [
        (Button::DPadUp, JraKey::Digits(1)),
        (Button::DPadDown, JraKey::Digits(2)),
        (Button::DPadLeft, JraKey::Digits(3)),
        (Button::DPadRight, JraKey::Digits(4)),
        (Button::South, JraKey::Digits(5)),
        (Button::East, JraKey::Digits(6)),
        (Button::North, JraKey::Digits(7)),
        (Button::West, JraKey::Digits(8)),
        (Button::Start, JraKey::Digits(9)),
        (Button::LeftTrigger, JraKey::Digits(0)),
    ];

    const ALL_BUTTONS: [Button; 19] = [
        Button::DPadUp,
        Button::DPadDown,
        Button::DPadLeft,
        Button::DPadRight,
        Button::South,
        Button::East,
        Button::North,
        Button::West,
        Button::C,
        Button::Z,
        Button::LeftTrigger,
        Button::LeftTrigger2,
        Button::RightTrigger,
        Button::RightTrigger2,
        Button::Select,
        Button::Start,
        Button::Mode,
        Button::LeftThumb,
        Button::RightThumb,
    ];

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
    fn buttons_follow_retropad_layout() {
        for (button, guest) in BASE_MAP {
            assert_eq!(
                pressed_keys(|b| b == button, zero_axis),
                [guest],
                "{button:?} should map to {guest:?}"
            );
        }
    }

    #[test]
    fn unused_buttons_and_l3_alone_report_no_keys() {
        let mapped = [
            Button::DPadUp,
            Button::DPadDown,
            Button::DPadLeft,
            Button::DPadRight,
            Button::Start,
            Button::South,
            Button::East,
            Button::North,
            Button::West,
            Button::LeftThumb,
        ];
        for button in ALL_BUTTONS {
            if mapped.contains(&button) {
                continue;
            }
            assert!(
                pressed_keys(|b| b == button, zero_axis).is_empty(),
                "{button:?} must not produce a guest key"
            );
            if button != Button::LeftTrigger {
                assert!(
                    pressed_keys(|b| b == Button::LeftThumb || b == button, zero_axis).is_empty(),
                    "L3 + {button:?} must not produce a guest key"
                );
            }
        }
        assert!(pressed_keys(|b| b == Button::LeftThumb, zero_axis).is_empty());
    }

    #[test]
    fn l3_number_layer_maps_digits_and_hides_normal_keys() {
        let layer = |b: Button| b == Button::LeftThumb;
        for (button, guest) in LAYER_MAP {
            assert_eq!(
                pressed_keys(|b| layer(b) || b == button, zero_axis),
                [guest],
                "L3 + {button:?} should map to {guest:?}"
            );
        }
        assert!(pressed_keys(layer, zero_axis).is_empty());
    }

    #[test]
    fn l3_number_layer_directions_accept_the_sticks() {
        let layer = |b: Button| b == Button::LeftThumb;
        for (axis, value, digit) in [
            (Axis::LeftStickY, 0.8, 1),
            (Axis::LeftStickY, -0.8, 2),
            (Axis::LeftStickX, -0.8, 3),
            (Axis::LeftStickX, 0.8, 4),
            (Axis::RightStickY, 0.8, 1),
            (Axis::RightStickY, -0.8, 2),
            (Axis::RightStickX, -0.8, 3),
            (Axis::RightStickX, 0.8, 4),
        ] {
            assert_eq!(
                pressed_keys(layer, |candidate| {
                    if candidate == axis {
                        value
                    } else {
                        0.0
                    }
                }),
                [JraKey::Digits(digit)],
                "{axis:?} = {value} with L3 should map to digit {digit}"
            );
        }
    }

    #[test]
    fn every_guest_key_is_reachable_exactly_once_from_the_pad() {
        let mut counts = [0usize; JraKey::ALL.len()];
        for (button, guest) in BASE_MAP {
            let keys = pressed_keys(|b| b == button, zero_axis);
            assert_eq!(keys, [guest]);
            counts[guest.code() as usize] += 1;
        }
        for (button, guest) in LAYER_MAP {
            let keys = pressed_keys(|b| b == Button::LeftThumb || b == button, zero_axis);
            assert_eq!(keys, [guest]);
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
    fn pad_buttons_never_trigger_more_than_one_guest_key() {
        for button in ALL_BUTTONS {
            assert!(pressed_keys(|b| b == button, zero_axis).len() <= 1);
            assert!(pressed_keys(|b| b == Button::LeftThumb || b == button, zero_axis).len() <= 1);
        }
    }
}
