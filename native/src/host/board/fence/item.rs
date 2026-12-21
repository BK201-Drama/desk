#![cfg(windows)]

use super::super::*;

pub(crate) fn paint_fence_block(
    ctx: &mut PaintCtx<'_>,
    name: &str,
    items: &[FenceItemDto],
    rows: u32,
    collapsed: bool,
    x0: f32,
    y: f32,
    inner_w: f32,
    recent: bool,
) -> f32 {
    let b = bp(ctx.frame);
    let visible = if collapsed { 0 } else { (rows as usize) * 4 };
    let row_h = tok("fence.row", 42) as f32;
    let box_h = fence_block_box_h(b, row_h, items.len(), rows, collapsed);
    let title_h = 15.0f32; // padding 3+2 + line-height 10
    let (bg, border, dashed) = if recent {
        ([45, 106, 79, 20], [45, 106, 79, 51], false)
    } else {
        ([255, 255, 255, 107], [26, 35, 50, 36], true)
    };
    fill_box(ctx.frame, x0, y, inner_w, box_h, 8.0, bg);
    box_border(ctx.frame, x0, y, inner_w, box_h, 8.0, border, dashed);

    // .fence-title: padding 3px 4px 2px; line-height 1.25 (10px); font 8/500 tracking .04em
    let title_line_top = y + b + 2.0 + 3.0;
    let title_baseline = title_line_top + base_of(ctx.frame, 8.0, FACE_UI, Some(10.0));
    let title_x = x0 + b + 3.0 + 4.0;
    let title_right = x0 + inner_w - b - 3.0 - 4.0;
    txt(
        ctx.frame,
        title_x,
        title_line_top,
        (title_right - title_x).max(12.0),
        name,
        INK_SOFT,
        8.0,
        500,
        FACE_UI,
        A_LEFT,
        0.04,
        Some(10.0),
    );
    // em: 7/400 #8b9cb3; caret 5px + 2px gap (recent has count only, no toggle)
    let count = items.len().to_string();
    let count_w = measure_f(ctx.frame, &count, 7.0, 400, FACE_UI, 0.04);
    let caret_slot = if recent { 0.0 } else { 7.0 };
    let count_x = title_right - caret_slot - count_w;
    txt_base(
        ctx.frame,
        count_x,
        count_w + 2.0,
        title_baseline,
        &count,
        [139, 156, 179, 255],
        7.0,
        400,
        FACE_UI,
        A_LEFT,
        0.04,
    );
    if !recent {
        let caret_x = title_right - 5.0;
        let xh = x_height_css(ctx.frame, 8.0, FACE_UI);
        let caret_cy = title_baseline - xh * 0.5;
        paint_caret_f(
            ctx.frame,
            caret_x,
            caret_cy - 2.5,
            collapsed,
            [176, 188, 204, 180],
        );
    }

    // .fence-grid: padding 3px; columns (content - 3*4)/4; rows 42 + gap 3 (+3 col gap)
    if !collapsed {
        let grid_x = x0 + b + 3.0;
        let grid_w = inner_w - 2.0 * (b + 3.0);
        let grid_top = y + b + 2.0 + title_h;
        let col_gap = 4.0f32;
        let col_w = (grid_w - 6.0 - col_gap * 3.0) / 4.0;
        for (i, item) in items.iter().take(visible).enumerate() {
            let col = (i % 4) as f32;
            let row = (i / 4) as f32;
            let ix = grid_x + 3.0 + col * (col_w + col_gap);
            let iy = grid_top + 3.0 + row * (row_h + 3.0);
            paint_fence_item(ctx, item, ix, iy, col_w);
        }
    }

    // click target for title row (recent header is not interactive)
    if !recent {
        ctx.board.push_hit(Hit {
            x: x0.round() as i32,
            y: y.round() as i32,
            w: inner_w.round() as i32,
            h: 16,
            action: Action::ToggleFence(name.to_string()),
        });
    }
    y + box_h + 6.0
}

pub(crate) fn paint_fence_item(
    ctx: &mut PaintCtx<'_>,
    item: &FenceItemDto,
    x: f32,
    y: f32,
    w: f32,
) {
    let face = tok("fence.face", 24) as f32;
    let row_h = tok("fence.row", 42) as f32;
    let hx = x.round() as i32;
    let hy = y.round() as i32;
    let hw = w.round() as i32;
    let hr = row_h.round() as i32;
    let rect = (hx, hy, hw, hr);
    let hovered = ctx.board.hover_trail.is_current(rect) || ctx.board.hovering(hx, hy, hw, hr);
    let leaving = ctx.board.hover_trail.is_stale(rect);
    if let Some(c) = ctx.board.paint_clip {
        if !hovered && !leaving && !rects_intersect(expand_rect(rect, HOVER_PAD), c) {
            ctx.board.hit_dirty_override = Some(expand_rect(rect, HOVER_PAD));
            ctx.board.push_hit(Hit {
                x: hx,
                y: hy,
                w: hw,
                h: hr,
                action: Action::Launch {
                    path: item.path.clone(),
                    id: item.id.clone(),
                },
            });
            ctx.board.hit_dirty_override = None;
            return;
        }
    }
    let pressed = ctx.board.pressed_rect == Some(rect);
    let released = ctx.board.released_rect == Some(rect);
    let now = Instant::now();
    // Exclusive: abandoned cells snap idle in the same frame. Scale/shadow
    // on the ctx.data cell are full on first present so hover isn't a frame late.
    let h_ease = if hovered { 1.0 } else { 0.0 };
    let active = if pressed {
        ctx.board.press_ease(now)
    } else if released {
        ctx.board.release_ease(now)
    } else {
        0.0
    };
    let si = 1.0 - 0.04 * active;
    let sf = 1.0 + 0.04 * h_ease * (1.0 - active);

    let label_lh = 8.0 * 1.15;
    let content_h = face + 2.0 + label_lh;
    let inner_h = row_h - 6.0; // padding 3px top/bottom
    let face_y = y + 3.0 + (inner_h - content_h) * 0.5;
    let face_x = x + (w - face) * 0.5;
    let ci_x = x + w * 0.5;
    let ci_y = y + row_h * 0.5;
    let cf_x = face_x + face * 0.5;
    let cf_y = face_y + face * 0.5;

    let item_dx = ci_x * (1.0 - si);
    let item_dy = ci_y * (1.0 - si);
    let need_item = (si - 1.0).abs() > 0.0005;
    if need_item {
        ctx.frame.set_css_affine(si, item_dx, item_dy);
    }

    let hover_a = fence_hover_bg_alpha(hovered && active <= 0.0005);
    let base_bg = [255u8, 255, 255, hover_a];
    let bg = if active > 0.0005 {
        blend_rgba([255, 255, 255, 0], [45, 106, 79, 41], active)
    } else {
        base_bg
    };
    if bg[3] > 0 {
        fill_box(ctx.frame, x, y, w, row_h, 8.0, bg);
    }

    let total_scale = si * sf;
    let face_dx = ci_x * (1.0 - si) + si * cf_x * (1.0 - sf);
    let face_dy = ci_y * (1.0 - si) + si * cf_y * (1.0 - sf);
    if (total_scale - 1.0).abs() > 0.0005 {
        ctx.frame.set_css_affine(total_scale, face_dx, face_dy);
    }
    let shadow_amt = h_ease * (1.0 - active);
    if shadow_amt > 0.005 {
        // CSS: box-shadow: 0 2px 6px rgba(26,35,50,0.16)
        let a_outer = (18.0 * shadow_amt).round().clamp(0.0, 255.0) as u8;
        let a_inner = (28.0 * shadow_amt).round().clamp(0.0, 255.0) as u8;
        fill_box(
            ctx.frame,
            face_x - 2.0,
            face_y + 1.0,
            face + 4.0,
            face + 6.0,
            8.0,
            [26, 35, 50, a_outer],
        );
        fill_box(
            ctx.frame,
            face_x - 0.5,
            face_y + 2.0,
            face + 1.0,
            face + 3.0,
            6.5,
            [26, 35, 50, a_inner],
        );
    }
    fill_box(
        ctx.frame,
        face_x,
        face_y,
        face,
        face,
        6.0,
        [255, 255, 255, 64],
    );
    let icon_path = item.icon.clone();
    let mut drew_icon = false;
    if let Some(path) = icon_path.as_deref() {
        let fw = face.round() as i32;
        let px = (24.0 * crate::ux_css::zoom()).round().max(24.0) as u32;
        let key = format!("icon:{path}:{fw}:{fw}:6:{px}:{px}");
        if blit_cached_dest_f(ctx.frame, &key, face_x, face_y, face, face) {
            drew_icon = true;
        } else if let Some(icon) = ctx.board.icons.get_mut(path).and_then(Option::take) {
            blit_fit_f_cached(ctx.frame, &key, &icon, face_x, face_y, face, face, 6.0);
            drew_icon = true;
        } else {
            crate::host::board::icon_load::enqueue(path);
            ctx.board.icons.insert(path.to_string(), None);
        }
    }
    if !drew_icon {
        let ch = item.label.chars().next().unwrap_or('?').to_string();
        let line_top = face_y + (face - lh_of(ctx.frame, 10.0, FACE_UI)) * 0.5;
        txt(
            ctx.frame, face_x, line_top, face, &ch, INK, 10.0, 600, FACE_UI, A_CENTER, 0.0, None,
        );
    }
    stroke_inside_round_rect_f(
        ctx.frame,
        face_x,
        face_y,
        face,
        face,
        6.0,
        bp(ctx.frame),
        [255, 255, 255, 102],
        false,
    );

    if need_item {
        ctx.frame.set_css_affine(si, item_dx, item_dy);
    } else {
        ctx.frame.set_css_zoom();
    }
    let label_y = face_y + face + 2.0;
    let label_col = if hovered || active > 0.001 {
        INK
    } else {
        INK_SOFT
    };
    txt(
        ctx.frame,
        x + 3.0,
        label_y,
        (w - 6.0).max(4.0),
        &item.label,
        label_col,
        8.0,
        400,
        FACE_UI,
        A_CENTER,
        0.0,
        Some(label_lh),
    );
    ctx.frame.set_css_zoom();
    ctx.board.hit_dirty_override = Some(expand_rect(rect, HOVER_PAD));
    ctx.board.push_hit(Hit {
        x: hx,
        y: hy,
        w: hw,
        h: hr,
        action: Action::Launch {
            path: item.path.clone(),
            id: item.id.clone(),
        },
    });
    ctx.board.hit_dirty_override = None;
}
