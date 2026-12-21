//! `.todo-pop` at the board bottom. No list layout.
#![cfg(windows)]

use super::super::*;
use super::{next_rule, RULES};

pub(crate) fn paint_remind_add(
    ctx: &mut PaintCtx<'_>,
    css_w: i32,
    css_h: i32,
    title: &str,
    rule: &str,
) {
    let pad = 10.0f32;
    let pw = (css_w as f32 - 20.0).max(200.0);
    let px = 10.0;
    let field_h = 28.0;
    let btn_h = 24.0;
    let pop_h = pad + 12.0 + field_h + 6.0 + 12.0 + field_h + 6.0 + btn_h + pad;
    let py = (css_h as f32 - 8.0 - pop_h).max(8.0);
    fill_box(ctx.frame, px, py, pw, pop_h, 10.0, [255, 255, 255, 245]);
    box_border(ctx.frame, px, py, pw, pop_h, 10.0, [26, 35, 50, 31], false);
    let mut y = py + pad;
    txt(
        ctx.frame,
        px + pad,
        y,
        pw - pad * 2.0,
        "待办",
        INK_SOFT,
        8.0,
        600,
        FACE_UI,
        A_LEFT,
        0.08,
        Some(10.0),
    );
    y += 12.0;
    fill_box(
        ctx.frame,
        px + pad,
        y,
        pw - pad * 2.0,
        field_h,
        6.0,
        [255, 255, 255, 255],
    );
    box_border(
        ctx.frame,
        px + pad,
        y,
        pw - pad * 2.0,
        field_h,
        6.0,
        [26, 35, 50, 38],
        false,
    );
    let shown = if title.is_empty() {
        "例如：买洗洁精"
    } else {
        title
    };
    let shown_col = if title.is_empty() { INK_SOFT } else { INK };
    txt(
        ctx.frame,
        px + pad + 8.0,
        y + 6.0,
        pw - pad * 2.0 - 16.0,
        shown,
        shown_col,
        12.0,
        400,
        FACE_UI,
        A_LEFT,
        0.0,
        Some(16.0),
    );
    y += field_h + 6.0;
    let col_w = (pw - pad * 2.0 - 6.0) * 0.5;
    txt(
        ctx.frame,
        px + pad,
        y,
        col_w,
        "周期",
        INK_SOFT,
        8.0,
        600,
        FACE_UI,
        A_LEFT,
        0.08,
        Some(10.0),
    );
    txt(
        ctx.frame,
        px + pad + col_w + 6.0,
        y,
        col_w,
        "提示",
        INK_SOFT,
        8.0,
        600,
        FACE_UI,
        A_LEFT,
        0.08,
        Some(10.0),
    );
    y += 12.0;
    let rule_label = RULES
        .iter()
        .find(|(id, _)| *id == rule)
        .map(|(_, l)| *l)
        .unwrap_or("一次性");
    fill_box(
        ctx.frame,
        px + pad,
        y,
        col_w,
        field_h,
        6.0,
        [255, 255, 255, 255],
    );
    box_border(
        ctx.frame,
        px + pad,
        y,
        col_w,
        field_h,
        6.0,
        [26, 35, 50, 38],
        false,
    );
    txt(
        ctx.frame,
        px + pad + 8.0,
        y + 6.0,
        col_w - 16.0,
        rule_label,
        INK,
        12.0,
        400,
        FACE_UI,
        A_LEFT,
        0.0,
        Some(16.0),
    );
    let next = next_rule(rule);
    ctx.board.push_hit(Hit {
        x: (px + pad).round() as i32,
        y: y.round() as i32,
        w: col_w.round() as i32,
        h: field_h.round() as i32,
        action: Action::RemindPickRule(next.into()),
    });
    fill_box(
        ctx.frame,
        px + pad + col_w + 6.0,
        y,
        col_w,
        field_h,
        6.0,
        [255, 255, 255, 255],
    );
    box_border(
        ctx.frame,
        px + pad + col_w + 6.0,
        y,
        col_w,
        field_h,
        6.0,
        [26, 35, 50, 38],
        false,
    );
    txt(
        ctx.frame,
        px + pad + col_w + 14.0,
        y + 6.0,
        col_w - 16.0,
        "到期 09:00 系统通知",
        INK,
        12.0,
        400,
        FACE_UI,
        A_LEFT,
        0.0,
        Some(16.0),
    );
    y += field_h + 6.0;
    let cancel_w = (measure_f(ctx.frame, "取消", 11.0, 400, FACE_UI, 0.0) + 20.0).max(40.0);
    let ok_w = (measure_f(ctx.frame, "添加", 11.0, 600, FACE_UI, 0.0) + 20.0).max(40.0);
    let ok_x = px + pw - pad - ok_w;
    let cancel_x = ok_x - 6.0 - cancel_w;
    fill_box(
        ctx.frame,
        cancel_x,
        y,
        cancel_w,
        btn_h,
        5.0,
        [26, 35, 50, 13],
    );
    box_border(
        ctx.frame,
        cancel_x,
        y,
        cancel_w,
        btn_h,
        5.0,
        [26, 35, 50, 31],
        false,
    );
    txt(
        ctx.frame,
        cancel_x,
        y + 4.0,
        cancel_w,
        "取消",
        INK,
        11.0,
        400,
        FACE_UI,
        A_CENTER,
        0.0,
        Some(16.0),
    );
    ctx.board.push_hit(Hit {
        x: cancel_x.round() as i32,
        y: y.round() as i32,
        w: cancel_w.round() as i32,
        h: btn_h.round() as i32,
        action: Action::CloseOverlay,
    });
    fill_box(ctx.frame, ok_x, y, ok_w, btn_h, 5.0, ACCENT);
    txt(
        ctx.frame,
        ok_x,
        y + 4.0,
        ok_w,
        "添加",
        [255, 255, 255, 255],
        11.0,
        600,
        FACE_UI,
        A_CENTER,
        0.0,
        Some(16.0),
    );
    ctx.board.push_hit(Hit {
        x: ok_x.round() as i32,
        y: y.round() as i32,
        w: ok_w.round() as i32,
        h: btn_h.round() as i32,
        action: Action::RemindSubmit,
    });
}
