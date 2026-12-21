//! Right slot: desktop fence.
#![cfg(windows)]

use super::*;

pub(crate) fn paint_fence(ctx: &mut PaintCtx<'_>, left_w: i32, css_w: i32, css_h: i32) {
    let b = bp(ctx.frame);
    let row_h = tok("fence.row", 42) as f32;
    ctx.board.fence_row_h = row_h;
    let x0 = left_w as f32 + 5.0;
    let y0 = 4.0f32;
    let inner_w = css_w as f32 - left_w as f32 - 10.0;
    let toolbar_bottom = toolbar::paint_fence_toolbar(ctx, x0, y0, inner_w);
    if let Overlay::FenceSearch { query, selected } = ctx.board.overlay.clone() {
        ctx.board.hit_clip = None;
        toolbar::paint_fence_search(
            ctx,
            x0.round() as i32,
            toolbar_bottom.round() as i32,
            inner_w.round() as i32,
            css_h,
            &query,
            selected,
        );
        return;
    }
    if let Overlay::ConfirmRestore = ctx.board.overlay {
        ctx.board.hit_clip = None;
        toolbar::paint_confirm_restore(
            ctx,
            x0.round() as i32,
            toolbar_bottom.round() as i32,
            inner_w.round() as i32,
        );
        return;
    }
    let recent_items: Vec<FenceItemDto> = if ctx.data.recent.is_empty() {
        Vec::new()
    } else {
        ctx.data
            .recent
            .iter()
            .filter_map(|id| {
                ctx.data
                    .fences
                    .iter()
                    .flat_map(|f| f.items.iter())
                    .find(|it| &it.id == id)
                    .cloned()
            })
            .collect()
    };
    let fences = ctx.data.fences.clone();
    let mut total = 0.0f32;
    if !recent_items.is_empty() {
        total += fence_block_box_h(b, row_h, recent_items.len(), 1, false) + 6.0;
    }
    for fence in &fences {
        let rows = fence_rows(&fence.name, fence.rows);
        total += fence_block_box_h(b, row_h, fence.items.len(), rows, fence.collapsed) + 6.0;
    }
    let visible_top = toolbar_bottom;
    let visible_h = (css_h as f32 - visible_top).max(0.0);
    let max_scroll = (total - visible_h).max(0.0);
    ctx.board.fence_scroll_max = max_scroll;
    if ctx.board.fence_scroll_y < 0.0 {
        ctx.board.fence_scroll_y = 0.0;
    }
    if ctx.board.fence_scroll_y > max_scroll {
        ctx.board.fence_scroll_y = max_scroll;
    }
    let scroll = ctx.board.fence_scroll_y;
    ctx.board.fence_scroll_area = Some((
        left_w,
        visible_top.floor() as i32,
        css_w - left_w,
        (css_h as f32 - visible_top).ceil() as i32,
    ));
    let clip_top = visible_top;
    let clip_h = (css_h as f32 - visible_top).max(0.0);
    push_clip(
        ctx.frame,
        left_w as f32,
        clip_top,
        css_w as f32 - left_w as f32,
        clip_h,
    );
    ctx.board.hit_clip = Some((
        left_w,
        visible_top.floor() as i32,
        css_w - left_w,
        (css_h as f32 - visible_top).ceil() as i32,
    ));
    let mut y = visible_top - scroll;
    if !recent_items.is_empty() {
        let bh = fence_block_box_h(b, row_h, recent_items.len(), 1, false);
        let paint_ok = ctx
            .board
            .paint_clip
            .map(|c| {
                rects_intersect(
                    (
                        x0.round() as i32,
                        y.round() as i32,
                        inner_w.round() as i32,
                        bh.round() as i32,
                    ),
                    c,
                )
            })
            .unwrap_or(true);
        if paint_ok && y + bh > clip_top && y < css_h as f32 {
            y = item::paint_fence_block(ctx, "最近", &recent_items, 1, false, x0, y, inner_w, true);
        } else {
            y += bh + 6.0;
        }
    }
    for fence in &fences {
        let rows = fence_rows(&fence.name, fence.rows);
        let bh = fence_block_box_h(b, row_h, fence.items.len(), rows, fence.collapsed);
        let paint_ok = ctx
            .board
            .paint_clip
            .map(|c| {
                rects_intersect(
                    (
                        x0.round() as i32,
                        y.round() as i32,
                        inner_w.round() as i32,
                        bh.round() as i32,
                    ),
                    c,
                )
            })
            .unwrap_or(true);
        if paint_ok && y + bh > clip_top && y < css_h as f32 {
            y = item::paint_fence_block(
                ctx,
                &fence.name,
                &fence.items,
                rows,
                fence.collapsed,
                x0,
                y,
                inner_w,
                false,
            );
        } else {
            y += bh + 6.0;
        }
    }
    ctx.board.hit_clip = None;
    pop_clip(ctx.frame);
}

pub(crate) fn paint_fence_menu(
    ctx: &mut PaintCtx<'_>,
    css_w: i32,
    css_h: i32,
    x: i32,
    y: i32,
    path: String,
    id: String,
) {
    let mw = 120;
    let mh = 66;
    let mx = x.min(css_w - mw - 4).max(4);
    let my = y.min(css_h - mh - 4).max(4);
    fill_round_rect(ctx.frame, mx, my, mw, mh, 6, [248, 250, 252, 240]);
    stroke_round_rect(ctx.frame, mx, my, mw, mh, 6, [26, 35, 50, 40]);
    text(
        ctx.frame,
        mx + 10,
        my + 8,
        mw - 16,
        16,
        "打开",
        INK,
        11,
        false,
    );
    text(
        ctx.frame,
        mx + 10,
        my + 28,
        mw - 16,
        16,
        "打开所在位置",
        INK,
        11,
        false,
    );
    text(
        ctx.frame,
        mx + 10,
        my + 48,
        mw - 16,
        16,
        "取消",
        INK_SOFT,
        11,
        false,
    );
    ctx.board.push_hit(Hit {
        x: mx,
        y: my + 6,
        w: mw,
        h: 20,
        action: Action::Launch {
            path: path.clone(),
            id,
        },
    });
    ctx.board.push_hit(Hit {
        x: mx,
        y: my + 26,
        w: mw,
        h: 20,
        action: Action::Reveal(path),
    });
}

mod item;
mod toolbar;
