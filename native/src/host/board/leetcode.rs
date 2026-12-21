//! LeetCode daily card.
#![cfg(windows)]

use super::*;

pub(crate) fn paint_leetcode(ctx: &mut PaintCtx<'_>, x: f32, y: f32, w: f32) -> f32 {
    let b = bp(ctx.frame);
    let title_lh = lh_of(ctx.frame, 11.0, FACE_UI);
    let row_h = title_lh + 2.0; // .lc-row padding 1px 0
    let empty_lh = lh_of(ctx.frame, 9.0, FACE_UI) + 4.0; // .lc-empty font 9 + padding 2px 0
    let inner_h = match ctx.data.leetcode.as_ref() {
        Some(_) => row_h,
        None => empty_lh,
    };
    let h = b * 2.0 + 8.0 + inner_h;
    fill_box(ctx.frame, x, y, w, h, 7.0, CARD);
    box_border(ctx.frame, x, y, w, h, 7.0, [26, 35, 50, 20], false);
    let cx = x + b + 6.0;
    let cw = w - 2.0 * (b + 6.0);
    match ctx.data.leetcode.as_ref() {
        Some(d) => {
            let title = if d.frontend_id.is_empty() {
                d.title_cn.clone()
            } else {
                format!("{}. {}", d.frontend_id, d.title_cn)
            };
            let diff = match d.difficulty.to_uppercase().as_str() {
                "EASY" => ("【简单】", ACCENT),
                "MEDIUM" => ("【中等】", [176, 137, 0, 255]),
                "HARD" => ("【困难】", [155, 34, 38, 255]),
                _ => ("【—】", INK_SOFT),
            };
            let line_top = y + b + 4.0 + 1.0;
            let baseline = line_top + base_of(ctx.frame, 11.0, FACE_UI, None);
            let diff_w = measure_f(ctx.frame, diff.0, 10.0, 600, FACE_UI, 0.0);
            let title_w = (cw - 6.0 - diff_w).max(12.0);
            txt(
                ctx.frame, cx, line_top, title_w, &title, INK, 11.0, 700, FACE_UI, A_LEFT, 0.0,
                None,
            );
            txt_base(
                ctx.frame, cx, cw, baseline, diff.0, diff.1, 10.0, 700, FACE_UI, A_RIGHT, 0.0,
            );
            ctx.board.push_hit(Hit {
                x: x as i32,
                y: y as i32,
                w: w as i32,
                h: h as i32,
                action: Action::OpenUrl(format!("https://leetcode.cn/problems/{}/", d.title_slug)),
            });
        }
        None => {
            txt(
                ctx.frame,
                cx,
                y + b + 4.0 + 2.0,
                cw,
                "加载中…",
                INK_SOFT,
                9.0,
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
