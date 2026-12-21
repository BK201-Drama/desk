//! Visual tokens. Numbers come from master CSS (`ux_css`) or named constants.
#![cfg(windows)]

use super::*;

pub(super) const RADIUS: i32 = 14;
pub(super) const HOVER_PAD: i32 = 12;
pub(super) const FENCE_HOVER_BG_A: u8 = 128;
pub(super) const A_LEFT: u8 = 0;
pub(super) const A_CENTER: u8 = 1;
pub(super) const A_RIGHT: u8 = 2;

pub(super) fn tok(id: &str, fallback: i32) -> i32 {
    crate::ux_css::token_i(id, fallback)
}

pub(super) fn css_dim(window: i32) -> i32 {
    crate::ux_css::css_px(window)
}

pub(super) fn fence_hover_bg_alpha(is_current: bool) -> u8 {
    if is_current {
        FENCE_HOVER_BG_A
    } else {
        0
    }
}

pub(super) fn ease_out(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    p * p * (3.0 - 2.0 * p)
}

pub(super) const DAYS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
pub(super) const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

pub(super) const CONTRIB: [[u8; 4]; 5] = [
    // CSS --contrib-0: rgba(26, 35, 50, 0.08) → 20/255.
    [26, 35, 50, 20],
    [149, 213, 178, 255],
    [82, 183, 136, 255],
    [45, 106, 79, 255],
    [27, 67, 50, 255],
];

pub(super) fn fence_rows(name: &str, custom: u32) -> u32 {
    if custom > 0 {
        return custom.min(5);
    }
    match name {
        "游戏" | "工具" => 3,
        "工作" | "系统" => 1,
        _ => 2,
    }
}

pub(super) fn parse_hex(s: &str) -> [u8; 4] {
    let t = s.trim();
    let t = match t {
        "var(--lang-ts)" => "#3178c6",
        "var(--lang-js)" => "#f1e05a",
        "var(--lang-py)" => "#3572a5",
        "var(--lang-rs)" => "#dea584",
        other => other.trim_start_matches('#'),
    };
    let t = t.trim_start_matches('#');
    if t.len() >= 6 {
        let r = u8::from_str_radix(&t[0..2], 16).unwrap_or(128);
        let g = u8::from_str_radix(&t[2..4], 16).unwrap_or(128);
        let b = u8::from_str_radix(&t[4..6], 16).unwrap_or(128);
        [r, g, b, 255]
    } else {
        INK_SOFT
    }
}
