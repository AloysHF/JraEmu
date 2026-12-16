//! Monochrome bitmap font recognizer (`ansic.bin` and similar).
//!
//! `ansic.bin` samples have entropy ~3.6, are ~46% `0x00`, and contain
//! repeating `0x10`/`0xf0` byte patterns —— consistent with a packed 1-bpp
//! glyph table. Exact glyph dimensions and codepage mapping remain to be
//! confirmed against rendered reference frames, so this module only reports
//! the statistical signature and preserves the data.

#[derive(Debug, Clone)]
pub struct BitmapFontInfo {
    pub length: usize,
    pub zero_ratio: f32,
    pub entropy: f32,
    /// True when the byte distribution matches the observed font signature.
    pub looks_like_font: bool,
}

impl BitmapFontInfo {
    pub fn analyze(data: &[u8]) -> Self {
        if data.is_empty() {
            return Self {
                length: 0,
                zero_ratio: 0.0,
                entropy: 0.0,
                looks_like_font: false,
            };
        }
        let mut counts = [0u32; 256];
        for b in data {
            counts[*b as usize] += 1;
        }
        let len = data.len() as f32;
        let zero_ratio = counts[0] as f32 / len;
        let mut entropy = 0.0f32;
        for &c in &counts {
            if c > 0 {
                let p = c as f32 / len;
                entropy -= p * p.log2();
            }
        }
        let looks_like_font = zero_ratio > 0.30 && entropy < 5.0;
        Self {
            length: data.len(),
            zero_ratio,
            entropy,
            looks_like_font,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_sparse_font_pattern() {
        let mut data = vec![0u8; 1000];
        for chunk in data.chunks_mut(4) {
            chunk[1] = 0x10;
            chunk[2] = 0xf0;
        }
        let info = BitmapFontInfo::analyze(&data);
        assert!(info.looks_like_font);
        assert!(info.zero_ratio > 0.3);
    }

    #[test]
    fn rejects_high_entropy_data() {
        let data: Vec<u8> = (0..=255).cycle().take(4096).collect();
        assert!(!BitmapFontInfo::analyze(&data).looks_like_font);
    }
}
