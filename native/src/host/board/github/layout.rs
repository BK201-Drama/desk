//! GitHub card section rects. No drawing.
#![cfg(windows)]

use super::super::{section_visible, CssRect};

pub(crate) const PROFILE_H: f32 = 32.99;
pub(crate) const CLOCK_W: f32 = 72.0;
pub(crate) const CLOCK_WALL_GAP: f32 = 10.0;

pub(crate) fn clock_row_top(card_y: f32) -> f32 {
    card_y + PROFILE_H + 8.0
}

pub(crate) fn clock_rect(card_x: f32, card_y: f32, row_h: f32) -> CssRect {
    let top = clock_row_top(card_y);
    (
        card_x.floor() as i32,
        top.floor() as i32,
        CLOCK_W.ceil() as i32,
        row_h.ceil() as i32,
    )
}

pub(crate) fn wall_rect(card_x: f32, card_y: f32, card_w: f32, row_h: f32) -> CssRect {
    let top = clock_row_top(card_y);
    let wall_x = card_x + CLOCK_W + CLOCK_WALL_GAP;
    let wall_w = card_w - CLOCK_W - CLOCK_WALL_GAP;
    (
        wall_x.floor() as i32,
        top.floor() as i32,
        wall_w.ceil() as i32,
        row_h.ceil() as i32,
    )
}

pub(crate) fn profile_rect(card_x: f32, card_y: f32, card_w: f32) -> CssRect {
    (
        card_x.floor() as i32,
        card_y.floor() as i32,
        card_w.ceil() as i32,
        PROFILE_H.ceil() as i32,
    )
}

pub(crate) fn rest_rect(card_x: f32, card_y: f32, card_w: f32, row_h: f32) -> CssRect {
    let top = clock_row_top(card_y) + row_h + 8.0;
    (
        card_x.floor() as i32,
        top.floor() as i32,
        card_w.ceil() as i32,
        900,
    )
}

/// [profile, clock, contrib/wall, pins+langs]
#[cfg(test)]
pub(crate) fn sections_visible(
    clip: Option<CssRect>,
    x: f32,
    y: f32,
    w: f32,
    row_h: f32,
) -> [bool; 4] {
    [
        section_visible(clip, profile_rect(x, y, w)),
        section_visible(clip, clock_rect(x, y, row_h)),
        section_visible(clip, wall_rect(x, y, w, row_h)),
        section_visible(clip, rest_rect(x, y, w, row_h)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_clip_skips_contrib_pins_langs() {
        let x = 11.0;
        let y = 10.0;
        let w = 360.0;
        let row_h = 64.0;
        let clock = clock_rect(x, y, row_h);
        let vis = sections_visible(Some(clock), x, y, w, row_h);
        assert_eq!(vis, [false, true, false, false]);
        assert_eq!(vis[2], false, "contrib draw-call count must be 0");
        assert_eq!(vis[3], false, "pins/langs draw-call count must be 0");
    }

    #[test]
    fn full_paint_keeps_all_sections() {
        let vis = sections_visible(None, 11.0, 10.0, 360.0, 64.0);
        assert_eq!(vis, [true, true, true, true]);
    }
}
