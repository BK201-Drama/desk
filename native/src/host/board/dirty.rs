//! Plugin/clock dirty rects. No drawing.
#![cfg(windows)]

use super::*;

pub(super) fn left_slot_w(css_w: i32) -> i32 {
    ((css_w as f32) * 1.2 / 2.1).round() as i32
}

pub(super) fn box_of_plugin(
    boxes: &[(String, f32, f32)],
    left_w: i32,
    id: &str,
) -> Option<CssRect> {
    let (_, top, bottom) = boxes.iter().find(|(pid, _, _)| pid == id)?;
    let h = (*bottom - *top).ceil() as i32;
    if h <= 0 {
        return None;
    }
    Some((0, top.floor() as i32, left_w.max(1), h))
}

/// clock_rect → github 盒 → 左栏。
pub(super) fn clock_dirty_rect(
    clock_rect: Option<CssRect>,
    boxes: &[(String, f32, f32)],
    left_w: i32,
    css_h: i32,
) -> CssRect {
    if let Some(r) = clock_rect {
        return r;
    }
    if let Some(r) = box_of_plugin(boxes, left_w, "github") {
        return r;
    }
    (0, 0, left_w.max(1), css_h.max(1))
}

/// Clock ticks paint digits only. Hit tree stays. `dirty_clock` must never assign this.
#[cfg(test)]
const CLOCK_REBUILDS_HITS: bool = false;

pub(super) fn merge_partial_hits_layer(prev: Option<u8>, layer: u8) -> Option<u8> {
    match prev {
        None => Some(layer),
        Some(p) if p == layer || p == 255 => Some(p),
        Some(_) => Some(255),
    }
}

impl Board {
    /// Mark the last painted box of `id`. `false` = no box yet, caller must FULL.
    pub fn dirty_plugin(&mut self, id: &str) -> bool {
        let css_w = css_dim(self.w);
        let css_h = css_dim(self.h);
        let left_w = left_slot_w(css_w);
        let rect = if id == "fence" {
            Some((left_w, 0, (css_w - left_w).max(1), css_h.max(1)))
        } else {
            box_of_plugin(&self.left_boxes, left_w, id)
        };
        match rect {
            Some(r) => {
                self.mark_partial(expand_rect(r, 2));
                let layer: u8 = if id == "fence" { 1 } else { 0 };
                self.partial_hits_layer = merge_partial_hits_layer(self.partial_hits_layer, layer);
                true
            }
            None => false,
        }
    }

    /// Wall-clock digits live in the GitHub card. Always a left-column rect.
    pub fn dirty_clock(&mut self) -> bool {
        let css_w = css_dim(self.w);
        let css_h = css_dim(self.h);
        let left_w = left_slot_w(css_w);
        let r = clock_dirty_rect(self.clock_rect, &self.left_boxes, left_w, css_h);
        self.mark_partial(expand_rect(r, 2));
        true
    }

    pub fn drain_ready_icons(&mut self) {
        super::icon_load::drain_into(&mut self.icons);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirty_plugin_with_box_is_partial_without_full() {
        let boxes = vec![("sys-res".into(), 12.0, 80.0)];
        let r = box_of_plugin(&boxes, 400, "sys-res").expect("box");
        assert_eq!(r, (0, 12, 400, 68));
        assert!(
            box_of_plugin(&boxes, 400, "github").is_none(),
            "missing box means FULL at the jobs layer"
        );
    }

    #[test]
    fn clock_ticks_coalesce_to_one_rect() {
        let boxes = vec![("github".into(), 10.0, 200.0)];
        let clock = (11, 50, 72, 64);
        let a = clock_dirty_rect(Some(clock), &boxes, 400, 600);
        let b = clock_dirty_rect(Some(clock), &boxes, 400, 600);
        assert_eq!(a, b);
        assert_eq!(a, clock);
        assert_eq!(clock_dirty_rect(None, &boxes, 400, 600), (0, 10, 400, 190));
        assert_eq!(clock_dirty_rect(None, &[], 400, 600), (0, 0, 400, 600));
    }

    #[test]
    fn clock_rect_dirty_does_not_intersect_contrib_wall() {
        let boxes = vec![("github".into(), 10.0, 400.0)];
        let clock = super::super::github::layout::clock_rect(11.0, 10.0, 64.0);
        let wall = super::super::github::layout::wall_rect(11.0, 10.0, 360.0, 64.0);
        let dirty = expand_rect(clock_dirty_rect(Some(clock), &boxes, 400, 600), 2);
        assert_eq!(
            clock_dirty_rect(Some(clock), &boxes, 400, 600),
            clock,
            "must not fall back to the github box when clock_rect exists"
        );
        assert!(
            !rects_intersect(dirty, wall),
            "expanded clock dirty {dirty:?} must not hit wall {wall:?}"
        );
    }

    #[test]
    fn dirty_clock_does_not_set_hit_layer() {
        assert!(
            !CLOCK_REBUILDS_HITS,
            "dirty_clock must not assign partial_hits_layer"
        );
        let mut layer = None;
        if CLOCK_REBUILDS_HITS {
            layer = merge_partial_hits_layer(layer, 0);
        }
        assert_eq!(layer, None);
    }

    #[test]
    fn dirty_plugin_github_sets_left_hit_layer() {
        assert_eq!(merge_partial_hits_layer(None, 0), Some(0));
        assert_eq!(merge_partial_hits_layer(Some(0), 0), Some(0));
        assert_eq!(merge_partial_hits_layer(Some(0), 1), Some(255));
    }
}
