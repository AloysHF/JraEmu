//! RGB565 framebuffer and XRGB8888 presentation.
//!
//! The apple platform uses 240×320 RGB565 as its primary display, with
//! 240×400 and 176×220 variants. The core owns a platform-independent
//! framebuffer; frontends present it in their native pixel format.

/// Default native LCD width.
pub const DEFAULT_WIDTH: usize = 240;
/// Default native LCD height.
pub const DEFAULT_HEIGHT: usize = 320;

/// A screen resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolution {
    pub width: usize,
    pub height: usize,
}

impl Resolution {
    pub const fn new(width: usize, height: usize) -> Self {
        Self { width, height }
    }

    pub const DEFAULT: Self = Self::new(DEFAULT_WIDTH, DEFAULT_HEIGHT);
    pub const WQVGA: Self = Self::new(240, 400);
    pub const QVGA_LOW: Self = Self::new(176, 220);

    pub fn pixel_count(self) -> usize {
        self.width.saturating_mul(self.height)
    }
}

impl Default for Resolution {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Convert an RGB565 sample to an XRGB8888 word (alpha = 255).
pub const fn rgb565_to_xrgb8888(c: u16) -> u32 {
    let r5 = ((c >> 11) & 0x1f) as u32;
    let g6 = ((c >> 5) & 0x3f) as u32;
    let b5 = (c & 0x1f) as u32;
    let r = (r5 * 255 + 15) / 31;
    let g = (g6 * 255 + 31) / 63;
    let b = (b5 * 255 + 15) / 31;
    0xff00_0000 | (r << 16) | (g << 8) | b
}

/// An RGB565 framebuffer with a dirty flag.
#[derive(Clone)]
pub struct Screen {
    pub resolution: Resolution,
    pub pixels: Vec<u16>,
    pub dirty: bool,
}

impl std::fmt::Debug for Screen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Screen")
            .field("resolution", &self.resolution)
            .field("pixels", &self.pixels.len())
            .field("dirty", &self.dirty)
            .finish()
    }
}

impl Screen {
    pub fn new(resolution: Resolution) -> Self {
        Self {
            resolution,
            pixels: vec![0; resolution.pixel_count()],
            dirty: true,
        }
    }

    pub fn clear(&mut self, color: u16) {
        self.pixels.fill(color);
        self.dirty = true;
    }

    pub fn set_pixel(&mut self, x: usize, y: usize, color: u16) {
        if x < self.resolution.width && y < self.resolution.height {
            self.pixels[y * self.resolution.width + x] = color;
            self.dirty = true;
        }
    }

    pub fn pixel(&self, x: usize, y: usize) -> Option<u16> {
        if x < self.resolution.width && y < self.resolution.height {
            self.pixels.get(y * self.resolution.width + x).copied()
        } else {
            None
        }
    }

    /// Returns the framebuffer converted to XRGB8888, as expected by
    /// libretro's `RETRO_PIXEL_FORMAT_XRGB8888`.
    pub fn as_xrgb8888(&self) -> Vec<u32> {
        self.pixels.iter().map(|c| rgb565_to_xrgb8888(*c)).collect()
    }

    /// Consumes and clears the dirty flag.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb565_conversion_endpoints() {
        assert_eq!(rgb565_to_xrgb8888(0x0000), 0xff00_0000);
        assert_eq!(rgb565_to_xrgb8888(0xffff), 0xffff_ffff);
        assert_eq!(rgb565_to_xrgb8888(0xf800), 0xffff_0000);
        assert_eq!(rgb565_to_xrgb8888(0x001f), 0xff00_00ff);
    }

    #[test]
    fn framebuffer_tracks_dirty_state() {
        let mut screen = Screen::new(Resolution::DEFAULT);
        assert_eq!(screen.pixels.len(), 240 * 320);
        assert!(screen.take_dirty());
        screen.set_pixel(10, 20, 0xf800);
        assert!(screen.dirty);
        assert_eq!(screen.pixel(10, 20), Some(0xf800));
        assert_eq!(screen.as_xrgb8888()[20 * 240 + 10], 0xffff_0000);
        assert!(screen.take_dirty());
        assert!(!screen.take_dirty());
    }
}
