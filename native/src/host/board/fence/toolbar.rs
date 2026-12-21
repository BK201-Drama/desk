#![cfg(windows)]

use super::super::*;

pub(crate) fn paint_fence_toolbar(ctx: &mut PaintCtx<'_>, x0: f32, y: f32, inner_w: f32) -> f32 {
    let btn = 22.0f32;
    let gap = 4.0f32;
    let total = btn * 4.0 + gap * 3.0;
    let mut bx = x0 + inner_w - total;
    let actions: [Option<Action>; 4] = [
        Some(Action::OpenSearch),
        None, // autostart: visual only in preview
        Some(Action::ConfirmRestore),
        Some(Action::OpenCmdk),
    ];
    for (i, action) in actions.into_iter().enumerate() {
        let on = match i {
            0 => matches!(ctx.board.overlay, Overlay::FenceSearch { .. }),
            1 => ctx.board.autostart,
            _ => false,
        };
        let hx = bx.round() as i32;
        let hy = y.round() as i32;
        let hovered = ctx.board.hovering(hx, hy, btn as i32, btn as i32);
        if on {
            fill_box(ctx.frame, bx, y, btn, btn, 6.0, [45, 106, 79, 46]);
            box_border(ctx.frame, bx, y, btn, btn, 6.0, [45, 106, 79, 115], false);
        } else if hovered {
            fill_box(ctx.frame, bx, y, btn, btn, 6.0, [255, 255, 255, 217]);
            box_border(ctx.frame, bx, y, btn, btn, 6.0, [26, 35, 50, 31], false);
        } else {
            fill_box(ctx.frame, bx, y, btn, btn, 6.0, [255, 255, 255, 128]);
            box_border(ctx.frame, bx, y, btn, btn, 6.0, [26, 35, 50, 31], false);
        }
        let ink = if on {
            ACCENT
        } else if hovered {
            INK
        } else {
            INK_SOFT
        };
        let bxi = bx.round() as i32;
        let byi = y.round() as i32;
        match i {
            0 => paint_tb_search(ctx.frame, bxi, byi, btn as i32, ink),
            1 => paint_tb_power(ctx.frame, bxi, byi, btn as i32, ink),
            2 => paint_tb_undo(ctx.frame, bxi, byi, btn as i32, ink),
            _ => paint_tb_menu(ctx.frame, bxi, byi, btn as i32, ink),
        }
        if let Some(action) = action {
            ctx.board.push_hit(Hit {
                x: hx,
                y: hy,
                w: btn as i32,
                h: btn as i32,
                action,
            });
        }
        bx += btn + gap;
    }
    y + btn + 4.0
}

pub(crate) fn paint_fence_search(
    ctx: &mut PaintCtx<'_>,
    x0: i32,
    y: i32,
    inner_w: i32,
    css_h: i32,
    query: &str,
    selected: usize,
) {
    fill_round_rect(ctx.frame, x0, y, inner_w, 28, 6, [255, 255, 255, 140]);
    stroke_round_rect(ctx.frame, x0, y, inner_w, 28, 6, [45, 106, 79, 115]);
    let shown = if query.is_empty() {
        "搜索图标…  /".into()
    } else {
        format!("{query}|")
    };
    text(
        ctx.frame,
        x0 + 8,
        y + 6,
        inner_w - 16,
        16,
        &shown,
        INK,
        10,
        false,
    );
    let q = query.trim().to_lowercase();
    let mut hits: Vec<(String, FenceItemDto)> = Vec::new();
    if !q.is_empty() {
        for f in &ctx.data.fences {
            for it in &f.items {
                if it.label.to_lowercase().contains(&q) {
                    hits.push((f.name.clone(), it.clone()));
                }
            }
        }
    }
    let mut iy = y + 36;
    if q.is_empty() {
        text(
            ctx.frame,
            x0 + 8,
            iy + 20,
            inner_w - 16,
            16,
            "输入关键字搜索图标",
            INK_SOFT,
            10,
            false,
        );
        return;
    }
    if hits.is_empty() {
        text(
            ctx.frame,
            x0 + 8,
            iy + 20,
            inner_w - 16,
            16,
            &format!("无匹配「{}」", query.trim()),
            INK_SOFT,
            10,
            false,
        );
        return;
    }
    text(
        ctx.frame,
        x0 + 8,
        iy,
        inner_w - 16,
        14,
        &format!("{} 个结果", hits.len()),
        ACCENT,
        9,
        true,
    );
    iy += 16;
    for (i, (cat, item)) in hits.iter().take(10).enumerate() {
        if iy + 36 > css_h {
            break;
        }
        let hot = i == selected;
        fill_round_rect(
            ctx.frame,
            x0,
            iy,
            inner_w,
            34,
            8,
            if hot {
                [45, 106, 79, 31]
            } else {
                [255, 255, 255, 210]
            },
        );
        super::item::paint_fence_item(ctx, item, (x0 + 4) as f32, (iy + 2) as f32, 42.0);
        text(
            ctx.frame,
            x0 + 50,
            iy + 6,
            inner_w - 60,
            14,
            &item.label,
            INK,
            10,
            true,
        );
        text(
            ctx.frame,
            x0 + 50,
            iy + 18,
            inner_w - 60,
            12,
            cat,
            INK_SOFT,
            8,
            false,
        );
        iy += 38;
    }
}

pub(crate) fn paint_confirm_restore(ctx: &mut PaintCtx<'_>, x0: i32, y: i32, inner_w: i32) {
    fill_round_rect(ctx.frame, x0, y, inner_w, 90, 10, CARD);
    stroke_round_rect(ctx.frame, x0, y, inner_w, 90, 10, [26, 35, 50, 40]);
    text(
        ctx.frame,
        x0 + 10,
        y + 12,
        inner_w - 20,
        18,
        "把图标还原回系统桌面？",
        INK,
        12,
        true,
    );
    fill_round_rect(ctx.frame, x0 + 10, y + 48, 70, 26, 6, [26, 35, 50, 20]);
    text(
        ctx.frame,
        x0 + 10,
        y + 52,
        70,
        18,
        "取消",
        INK_SOFT,
        10,
        true,
    );
    fill_round_rect(ctx.frame, x0 + inner_w - 80, y + 48, 70, 26, 6, ACCENT);
    text(
        ctx.frame,
        x0 + inner_w - 80,
        y + 52,
        70,
        18,
        "还原",
        [248, 250, 252, 255],
        10,
        true,
    );
    ctx.board.push_hit(Hit {
        x: x0 + 10,
        y: y + 48,
        w: 70,
        h: 26,
        action: Action::CloseOverlay,
    });
    ctx.board.push_hit(Hit {
        x: x0 + inner_w - 80,
        y: y + 48,
        w: 70,
        h: 26,
        action: Action::RestoreDesktop,
    });
}
