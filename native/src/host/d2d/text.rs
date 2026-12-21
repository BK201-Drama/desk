#![cfg(windows)]

use super::*;
use super::{CASCADIA_ASC, CASCADIA_DESC, SEGOE_ASC, SEGOE_DESC};

impl Frame {
    fn weight_key(w: i32) -> i32 {
        if w >= 700 {
            700
        } else if w >= 600 {
            600
        } else if w >= 500 {
            500
        } else {
            400
        }
    }

    fn dwrite_weight(w: i32) -> DWRITE_FONT_WEIGHT {
        match Self::weight_key(w) {
            700 => DWRITE_FONT_WEIGHT_BOLD,
            600 => DWRITE_FONT_WEIGHT_SEMI_BOLD,
            500 => DWRITE_FONT_WEIGHT_MEDIUM,
            _ => DWRITE_FONT_WEIGHT_REGULAR,
        }
    }

    fn text_format(
        &mut self,
        px: f32,
        weight: i32,
        face: u8,
        align: u8,
    ) -> Option<IDWriteTextFormat> {
        let px = px.max(1.0);
        let key = (px.to_bits(), Self::weight_key(weight), face, align);
        if let Some(f) = self.formats.get(&key) {
            return Some(f.clone());
        }
        let family = match face {
            1 => w!("Cascadia Mono"),
            2 => w!("Cascadia Code"),
            3 => w!("Segoe UI Symbol"),
            _ => w!("Segoe UI"),
        };
        unsafe {
            // Segoe UI has no Medium (500); CSS 500 resolves to Regular,
            // while DirectWrite's default matching lands on semibold.
            let dw_weight = if (face == 0 || face == 3) && Self::weight_key(weight) == 500 {
                DWRITE_FONT_WEIGHT_REGULAR
            } else {
                Self::dwrite_weight(weight)
            };
            let fmt: IDWriteTextFormat = self
                .dw
                .CreateTextFormat(
                    family,
                    None,
                    dw_weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    px,
                    w!("zh-cn"),
                )
                .ok()?;
            let text_align = match align {
                1 => DWRITE_TEXT_ALIGNMENT_CENTER,
                2 => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_LEADING,
            };
            let _ = fmt.SetTextAlignment(text_align);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if face == 0 || face == 3 {
                let trimming = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let sign = self.dw.CreateEllipsisTrimmingSign(&fmt).ok();
                let _ = fmt.SetTrimming(&trimming, sign.as_ref());
            }
            self.formats.insert(key, fmt.clone());
            Some(fmt)
        }
    }

    /// CSS ascent/descent in device pixels. Chromium rounds each to an integer
    /// device pixel after `zoom`; DWrite reports fractional DIPs. Using the
    /// rounded values makes our baselines land where master CSS puts them.
    fn metrics_dev(&self, px: f32, face: u8) -> (f32, f32) {
        let (a, d) = if face == 0 || face == 3 {
            (SEGOE_ASC, SEGOE_DESC)
        } else {
            (CASCADIA_ASC, CASCADIA_DESC)
        };
        let fs_dev = px.max(0.0) * self.zoom;
        ((fs_dev * a).round(), (fs_dev * d).round())
    }

    /// CSS normal line-height in CSS px (content box height).
    pub fn line_height_normal(&self, px: f32, face: u8) -> f32 {
        let (a, d) = self.metrics_dev(px, face);
        (a + d) / self.zoom
    }

    /// Baseline offset from the line-box top, matching Chromium's half-leading.
    /// `line_height`: explicit CSS line-height in px; None = normal.
    pub fn baseline_offset(&self, px: f32, face: u8, line_height: Option<f32>) -> f32 {
        let (a, d) = self.metrics_dev(px, face);
        let content = (a + d) / self.zoom;
        let line = line_height.unwrap_or(content);
        (a + (line - content) * self.zoom * 0.5) / self.zoom
    }

    pub fn asc_css(&self, px: f32, face: u8) -> f32 {
        self.metrics_dev(px, face).0 / self.zoom
    }

    pub fn x_height_css(&self, px: f32, face: u8) -> f32 {
        let ratio = if face == 0 {
            1024.0 / 2048.0
        } else {
            1060.0 / 2048.0
        };
        px * ratio
    }
}

mod layout;
