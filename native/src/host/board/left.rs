//! Left slot: host flex. Each plugin paints its own card via `paint_tree`.
#![cfg(windows)]

use super::*;
use crate::plugin::catalog::by_id;
use crate::plugin::Slot;

impl Board {
    pub(super) fn paint_left(&mut self, img: &mut Frame, live: &Live, left_w: i32) {
        let mut y: f32 = 10.0;
        let x: f32 = 11.0;
        let inner = left_w as f32 - 22.0 - bp(img);
        let gap = tok("left.gap", 6) as f32;
        let list: Vec<String> = ids_from_snapshot(&self.disabled, &self.order)
            .into_iter()
            .filter(|id| is_left_slot(id) && enabled(id, &self.disabled))
            .collect();
        let clip = self.paint_clip;
        let cached_ok = clip.is_some()
            && self.left_boxes.len() == list.len()
            && self
                .left_boxes
                .iter()
                .zip(list.iter())
                .all(|((cid, _, _), id)| cid == id);
        let cached: Vec<Option<(f32, f32)>> = if cached_ok {
            self.left_boxes
                .iter()
                .map(|(_, top, bottom)| Some((*top, *bottom)))
                .collect()
        } else {
            vec![None; list.len()]
        };
        let mut new_boxes: Vec<(String, f32, f32)> = Vec::with_capacity(list.len());
        let mut ctx = self.paint_ctx(img, live);
        for (idx, id) in list.iter().enumerate() {
            let top = y;
            let next: f32 = if let (Some(c), Some((b_top, b_bottom))) = (clip, cached[idx]) {
                let brect = (
                    0,
                    b_top.floor() as i32,
                    left_w,
                    (b_bottom - b_top).ceil() as i32,
                );
                if !rects_intersect(brect, c) {
                    y = if b_bottom > b_top + 0.001 {
                        b_bottom + gap
                    } else {
                        b_top
                    };
                    new_boxes.push((id.clone(), b_top, b_bottom));
                    continue;
                } else {
                    paint_left_plugin(&mut ctx, id, x, y, inner, left_w)
                }
            } else {
                paint_left_plugin(&mut ctx, id, x, y, inner, left_w)
            };
            if next != y {
                if let Some((_, b_bottom)) = cached[idx] {
                    if (next - b_bottom).abs() > 0.5 {
                        ctx.board.need_full = true;
                    }
                }
                new_boxes.push((id.clone(), top, next));
                y = next + gap;
            } else {
                new_boxes.push((id.clone(), top, top));
            }
        }
        if clip.is_none() || !cached_ok {
            ctx.board.left_boxes = new_boxes;
        }
    }
}

fn paint_left_plugin(
    ctx: &mut PaintCtx<'_>,
    id: &str,
    x: f32,
    y: f32,
    inner: f32,
    left_w: i32,
) -> f32 {
    let geom = SlotGeom {
        slot: Slot::Left,
        x,
        y,
        w: inner,
        h: 0.0,
        left_w,
        css_w: 0,
        css_h: 0,
    };
    by_id(id).map(|p| p.paint_tree(ctx, geom)).unwrap_or(y)
}
