//! Overlay stack: host iterates plugins; each plugin paints if the overlay is theirs.
#![cfg(windows)]

use super::*;
use crate::plugin::catalog::catalog;
use crate::plugin::Slot;

pub(crate) fn paint_overlay(ctx: &mut PaintCtx<'_>, css_w: i32, css_h: i32) {
    let geom = SlotGeom {
        slot: Slot::Overlay,
        x: 0.0,
        y: 0.0,
        w: css_w as f32,
        h: css_h as f32,
        left_w: 0,
        css_w,
        css_h,
    };
    for p in catalog() {
        p.paint_tree(ctx, geom);
    }
}
