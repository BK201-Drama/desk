//! Cursor token-capsule card.
#![cfg(windows)]

use super::*;

pub(crate) fn paint_token(ctx: &mut PaintCtx<'_>, x: f32, y: f32, w: f32) -> f32 {
    let b = bp(ctx.frame);
    let pad_x = 6.0f32;
    let pad_top = 5.0f32;
    let pad_bot = 6.0f32;
    let row_title_lh = lh_of(ctx.frame, 10.0, FACE_UI);
    let bar_h = 3.0f32;
    let row_h = row_title_lh + 3.0 + bar_h;
    let gap = 6.0f32;
    let ok_usage = matches!(ctx.data.cursor.as_ref(), Some(u) if u.ok);
    let content_h = if ok_usage {
        row_h * 2.0 + gap
    } else {
        lh_of(ctx.frame, 10.0, FACE_UI) + 4.0
    };
    let h = b * 2.0 + pad_top + pad_bot + content_h;
    let hovered = ctx.board.hovering(x as i32, y as i32, w as i32, h as i32);
    fill_box(ctx.frame, x, y, w, h, 7.0, CARD);
    let border = if hovered {
        [45, 106, 79, 71]
    } else {
        [26, 35, 50, 20]
    };
    box_border(ctx.frame, x, y, w, h, 7.0, border, false);
    ctx.board.push_hit(Hit {
        x: x as i32,
        y: y as i32,
        w: w as i32,
        h: h as i32,
        action: Action::OpenUrl("https://cursor.com/dashboard?tab=usage".into()),
    });
    let cx = x + b + pad_x;
    let cw = w - 2.0 * (b + pad_x);
    let ry = y + b + pad_top;
    match ctx.data.cursor.as_ref() {
        Some(u) if u.ok => {
            let used = if u.used_pct > 0.0 {
                u.used_pct
            } else {
                u.auto_pct_used
            };
            paint_bar_row(ctx.frame, cx, ry, cw, "Cursor Models", used);
            paint_bar_row(
                ctx.frame,
                cx,
                ry + row_h + gap,
                cw,
                "Other Models",
                u.api_pct_used,
            );
        }
        Some(u) => {
            let hint = if u.hint.is_empty() {
                "无法读取用量"
            } else {
                u.hint.as_str()
            };
            txt(
                ctx.frame,
                cx,
                ry + 2.0,
                cw,
                hint,
                INK_SOFT,
                10.0,
                400,
                FACE_UI,
                A_LEFT,
                0.0,
                None,
            );
        }
        None => {
            txt(
                ctx.frame,
                cx,
                ry + 2.0,
                cw,
                "Cursor 用量…",
                INK_SOFT,
                10.0,
                400,
                FACE_UI,
                A_LEFT,
                0.0,
                None,
            );
        }
    }
    y + h
}
