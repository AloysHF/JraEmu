//! Feature-phone keypad input model.

/// A guest key, named after the physical feature-phone keypad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JraKey {
    Up,
    Down,
    Left,
    Right,
    Ok,
    LeftSoft,
    RightSoft,
    Digits(u8),
    Star,
    Hash,
}

impl JraKey {
    /// All 19 guest keys in [`JraKey::code`] order.
    ///
    /// Frontends write every entry each frame so held keys stay down and
    /// released keys propagate as edges.
    pub const ALL: [Self; 19] = [
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::Ok,
        Self::LeftSoft,
        Self::RightSoft,
        Self::Star,
        Self::Hash,
        Self::Digits(0),
        Self::Digits(1),
        Self::Digits(2),
        Self::Digits(3),
        Self::Digits(4),
        Self::Digits(5),
        Self::Digits(6),
        Self::Digits(7),
        Self::Digits(8),
        Self::Digits(9),
    ];

    /// Parses a key name used by CLI `--press` and libretro mappings.
    pub fn from_name(name: &str) -> Option<Self> {
        let key = match name.to_ascii_lowercase().as_str() {
            "up" => Self::Up,
            "down" => Self::Down,
            "left" => Self::Left,
            "right" => Self::Right,
            "ok" | "enter" => Self::Ok,
            "lsk" | "softleft" | "leftsoft" => Self::LeftSoft,
            "rsk" | "softright" | "rightsoft" => Self::RightSoft,
            "*" | "star" => Self::Star,
            "#" | "hash" => Self::Hash,
            d if d.len() == 1 && d.as_bytes()[0].is_ascii_digit() => {
                Self::Digits(d.as_bytes()[0] - b'0')
            }
            _ => return None,
        };
        Some(key)
    }

    /// Stable numeric identifier for save-state serialization.
    pub fn code(self) -> u8 {
        match self {
            Self::Up => 0,
            Self::Down => 1,
            Self::Left => 2,
            Self::Right => 3,
            Self::Ok => 4,
            Self::LeftSoft => 5,
            Self::RightSoft => 6,
            Self::Star => 7,
            Self::Hash => 8,
            Self::Digits(d) => 9 + d.min(9),
        }
    }
}

/// Per-frame key and touch state.
#[derive(Debug, Default, Clone)]
pub struct InputState {
    down: [bool; 19],
    pressed_this_frame: [bool; 19],
    touch: Option<(u16, u16)>,
}

impl InputState {
    fn index(key: JraKey) -> usize {
        key.code() as usize
    }

    pub fn set(&mut self, key: JraKey, pressed: bool) {
        let i = Self::index(key);
        if pressed && !self.down[i] {
            self.pressed_this_frame[i] = true;
        }
        self.down[i] = pressed;
    }

    pub fn is_down(&self, key: JraKey) -> bool {
        self.down[Self::index(key)]
    }

    pub fn was_pressed(&self, key: JraKey) -> bool {
        self.pressed_this_frame[Self::index(key)]
    }

    /// Sets the current guest touch point, or `None` when released.
    pub fn set_touch(&mut self, point: Option<(u16, u16)>) {
        self.touch = point;
    }

    /// Returns the current guest touch point, if the pointer is held.
    pub fn touch(&self) -> Option<(u16, u16)> {
        self.touch
    }

    /// Clears edge-triggered state at the end of a frame.
    pub fn end_frame(&mut self) {
        self.pressed_this_frame.fill(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_key_names() {
        assert_eq!(JraKey::from_name("UP"), Some(JraKey::Up));
        assert_eq!(JraKey::from_name("lsk"), Some(JraKey::LeftSoft));
        assert_eq!(JraKey::from_name("7"), Some(JraKey::Digits(7)));
        assert_eq!(JraKey::from_name("#"), Some(JraKey::Hash));
        assert_eq!(JraKey::from_name("nope"), None);
    }

    #[test]
    fn all_keys_cover_every_code_once() {
        let mut seen = [false; JraKey::ALL.len()];
        for key in JraKey::ALL {
            let code = key.code() as usize;
            assert!(code < seen.len());
            assert!(!seen[code], "duplicate code {code} for {key:?}");
            seen[code] = true;
        }
        assert!(seen.into_iter().all(|present| present));
    }

    #[test]
    fn tracks_press_edges() {
        let mut input = InputState::default();
        input.set(JraKey::Ok, true);
        assert!(input.is_down(JraKey::Ok));
        assert!(input.was_pressed(JraKey::Ok));
        input.end_frame();
        assert!(input.is_down(JraKey::Ok));
        assert!(!input.was_pressed(JraKey::Ok));
        input.set(JraKey::Ok, false);
        assert!(!input.is_down(JraKey::Ok));
    }

    #[test]
    fn tracks_touch_point() {
        let mut input = InputState::default();
        assert_eq!(input.touch(), None);
        input.set_touch(Some((120, 160)));
        assert_eq!(input.touch(), Some((120, 160)));
        input.set_touch(None);
        assert_eq!(input.touch(), None);
    }
}
