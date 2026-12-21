#![cfg(windows)]

use super::super::*;
use super::super::{CachedText, MeasureKey, TextKey};

impl Frame {
    fn make_layout(
        &self,
        s: &str,
        fmt: &IDWriteTextFormat,
        px: f32,
        tracking_em: f32,
        w: f32,
        h: f32,
    ) -> Option<IDWriteTextLayout> {
        // Single-line API: HTML/CSS collapses CR/LF/TAB to spaces (normal/nowrap).
        // DWrite treats CR/LF as a hard line break, which also makes
        // GetLineMetrics fail when we only ask for one line.
        let clean: String = s
            .chars()
            .map(|c| {
                if matches!(c, '\r' | '\n' | '\t') {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        let wide: Vec<u16> = clean.encode_utf16().collect();
        if wide.is_empty() {
            return None;
        }
        let layout_w = if w > 0.0 { w } else { 4096.0 };
        let layout_h = if h > 0.0 { h } else { px * 3.0 };
        unsafe {
            let layout: IDWriteTextLayout = self
                .dw
                .CreateTextLayout(&wide, fmt, layout_w, layout_h)
                .ok()?;
            if tracking_em.abs() > 0.00001 {
                if let Ok(l1) = layout.cast::<IDWriteTextLayout1>() {
                    let spacing = tracking_em * px;
                    let _ = l1.SetCharacterSpacing(
                        0.0,
                        spacing,
                        0.0,
                        DWRITE_TEXT_RANGE {
                            startPosition: 0,
                            length: wide.len() as u32,
                        },
                    );
                }
            }
            Some(layout)
        }
    }

    fn measure_f(&mut self, s: &str, px: f32, weight: i32, face: u8, tracking_em: f32) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        let key = MeasureKey {
            s: s.to_string(),
            px: px.to_bits(),
            weight,
            face,
            tracking: tracking_em.to_bits(),
        };
        if let Some(w) = self.measures.borrow().get(&key) {
            return *w;
        }
        let rough = (s.chars().count() as f32) * px * 0.5;
        let Some(fmt) = self.text_format(px, weight, face, 0) else {
            return rough;
        };
        let Some(layout) = self.make_layout(s, &fmt, px, tracking_em, 4096.0, px * 3.0) else {
            return rough;
        };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        let w = unsafe {
            if layout.GetMetrics(&mut metrics).is_err() {
                rough
            } else {
                metrics.widthIncludingTrailingWhitespace
            }
        };
        let mut m = self.measures.borrow_mut();
        if m.len() > 8192 {
            m.clear();
        }
        m.insert(key, w);
        w
    }

    fn baseline_f(&mut self, s: &str, px: f32, weight: i32, face: u8) -> f32 {
        let probe = if s.is_empty() { "A" } else { s };
        let key = MeasureKey {
            s: probe.to_string(),
            px: px.to_bits(),
            weight,
            face,
            tracking: 0,
        };
        if let Some(b) = self.baselines.borrow().get(&key) {
            return *b;
        }
        let rough = px * 0.8;
        let Some(fmt) = self.text_format(px, weight, face, 0) else {
            return rough;
        };
        let Some(layout) = self.make_layout(probe, &fmt, px, 0.0, 4096.0, px * 3.0) else {
            return rough;
        };
        let mut lines = [DWRITE_LINE_METRICS::default()];
        let mut count = 0u32;
        let b = unsafe {
            if layout.GetLineMetrics(Some(&mut lines), &mut count).is_err() || count == 0 {
                rough
            } else {
                lines[0].baseline
            }
        };
        let mut m = self.baselines.borrow_mut();
        if m.len() > 8192 {
            m.clear();
        }
        m.insert(key, b);
        b
    }

    pub fn measure(&mut self, s: &str, px: i32, weight: i32, mono: bool) -> f32 {
        self.measure_f(s, px as f32, weight, if mono { 1 } else { 0 }, 0.0)
    }

    pub fn measure_f_face(
        &mut self,
        s: &str,
        px: f32,
        weight: i32,
        face: u8,
        tracking_em: f32,
    ) -> f32 {
        self.measure_f(s, px, weight, face, tracking_em)
    }

    pub fn measure_tracked(
        &mut self,
        s: &str,
        px: f32,
        weight: i32,
        mono: bool,
        tracking_em: f32,
    ) -> f32 {
        self.measure_f(s, px, weight, if mono { 1 } else { 0 }, tracking_em)
    }

    pub fn baseline(&mut self, s: &str, px: i32, weight: i32, mono: bool) -> f32 {
        self.baseline_f(s, px as f32, weight, if mono { 1 } else { 0 })
    }

    pub fn baseline_px(&mut self, s: &str, px: f32, weight: i32, mono: bool) -> f32 {
        self.baseline_f(s, px, weight, if mono { 1 } else { 0 })
    }

    pub fn text(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        color: [u8; 4],
        px: i32,
        semibold: bool,
    ) {
        let weight = if semibold { 600 } else { 400 };
        self.draw_text(
            x as f32, y as f32, w as f32, h as f32, s, color, px as f32, weight, 0, 0, 0.0, None,
            None,
        );
    }

    pub fn text_w(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        color: [u8; 4],
        px: i32,
        weight: i32,
    ) {
        self.draw_text(
            x as f32, y as f32, w as f32, h as f32, s, color, px as f32, weight, 0, 0, 0.0, None,
            None,
        );
    }

    pub fn text_center(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        color: [u8; 4],
        px: i32,
        semibold: bool,
    ) {
        let weight = if semibold { 600 } else { 400 };
        self.draw_text(
            x as f32, y as f32, w as f32, h as f32, s, color, px as f32, weight, 0, 1, 0.0, None,
            None,
        );
    }

    pub fn text_mono(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        color: [u8; 4],
        px: i32,
        semibold: bool,
    ) {
        let weight = if semibold { 600 } else { 400 };
        self.draw_text(
            x as f32, y as f32, w as f32, h as f32, s, color, px as f32, weight, 1, 0, 0.0, None,
            None,
        );
    }

    pub fn text_mono_w(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        color: [u8; 4],
        px: i32,
        weight: i32,
    ) {
        self.draw_text(
            x as f32, y as f32, w as f32, h as f32, s, color, px as f32, weight, 1, 0, 0.0, None,
            None,
        );
    }

    pub fn text_tracked(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        color: [u8; 4],
        px: i32,
        weight: i32,
        mono: bool,
        tracking_em: f32,
    ) {
        self.draw_text(
            x as f32,
            y as f32,
            w as f32,
            h as f32,
            s,
            color,
            px as f32,
            weight,
            if mono { 1 } else { 0 },
            0,
            tracking_em,
            None,
            None,
        );
    }

    /// CSS-px float variant. `face`: 0 Segoe UI, 1 Cascadia Mono, 2 Cascadia Code.
    pub fn text_f(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        s: &str,
        color: [u8; 4],
        px: f32,
        weight: i32,
        face: u8,
        center: bool,
        tracking_em: f32,
    ) {
        self.draw_text(
            x,
            y,
            w,
            h,
            s,
            color,
            px,
            weight,
            face,
            if center { 1 } else { 0 },
            tracking_em,
            None,
            None,
        );
    }

    /// Full CSS-text control: float px, align 0/1/2, optional line-height
    /// (CSS px, None = normal) and optional explicit baseline y (CSS px).
    #[allow(clippy::too_many_arguments)]
    pub fn text_ex(
        &mut self,
        x: f32,
        line_top: f32,
        w: f32,
        s: &str,
        color: [u8; 4],
        px: f32,
        weight: i32,
        face: u8,
        align: u8,
        tracking_em: f32,
        line_height: Option<f32>,
        baseline_y: Option<f32>,
    ) {
        self.draw_text(
            x,
            line_top,
            w,
            (px * 4.0 + 32.0).max(48.0),
            s,
            color,
            px,
            weight,
            face,
            align,
            tracking_em,
            line_height,
            baseline_y,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        _h: f32,
        s: &str,
        color: [u8; 4],
        px: f32,
        weight: i32,
        face: u8,
        align: u8,
        tracking_em: f32,
        line_height: Option<f32>,
        baseline_y: Option<f32>,
    ) {
        if w <= 0.0 || s.is_empty() {
            return;
        }
        let key = TextKey {
            s: s.to_string(),
            px: px.max(1.0).to_bits(),
            weight: Self::weight_key(weight),
            face,
            align,
            tracking: tracking_em.to_bits(),
            w: w.to_bits(),
        };
        let (layout, dw_baseline) = {
            let cached = self
                .layouts
                .borrow()
                .get(&key)
                .map(|c| (c.layout.clone(), c.baseline));
            if let Some(v) = cached {
                v
            } else {
                let Some(fmt) = self.text_format(px, weight, face, align) else {
                    return;
                };
                let Some(layout) = self.make_layout(s, &fmt, px, tracking_em, w, 0.0) else {
                    return;
                };
                let mut lines = [DWRITE_LINE_METRICS::default()];
                let mut count = 0u32;
                let dw_baseline = unsafe {
                    if layout.GetLineMetrics(Some(&mut lines), &mut count).is_ok() && count > 0 {
                        lines[0].baseline
                    } else {
                        px * 0.8
                    }
                };
                let mut map = self.layouts.borrow_mut();
                if map.len() > 8192 {
                    map.clear();
                }
                map.insert(
                    key,
                    CachedText {
                        layout: layout.clone(),
                        baseline: dw_baseline,
                    },
                );
                (layout, dw_baseline)
            }
        };
        let Ok(brush) = self.brush(color) else { return };
        let target_baseline =
            baseline_y.unwrap_or_else(|| y + self.baseline_offset(px, face, line_height));
        let origin = D2D_POINT_2F {
            x,
            y: target_baseline - dw_baseline,
        };
        unsafe {
            self.rt
                .DrawTextLayout(origin, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
    }
}
