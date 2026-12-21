//! Reminders card — master CSS `.remind`.
#![cfg(windows)]

use super::*;

mod pop;
pub(crate) use pop::paint_remind_add;

pub(crate) const RULES: &[(&str, &str)] = &[
    ("once", "一次性"),
    ("1m", "每 1 月"),
    ("1w", "每 1 周"),
    ("on15", "每月 15 日"),
];

pub(crate) const ITEMS_MAX_H: f32 = 88.0;
pub(crate) const ROW_GAP: f32 = 3.0;

pub(crate) fn next_rule(cur: &str) -> &'static str {
    let i = RULES.iter().position(|(id, _)| *id == cur).unwrap_or(0);
    RULES[(i + 1) % RULES.len()].0
}

pub(crate) fn paint_remind(ctx: &mut PaintCtx<'_>, x: f32, y: f32, w: f32) -> f32 {
    let x = x.round();
    let y0 = y.round();
    let w = w.round();
    fill_box(ctx.frame, x, y0, w, 1.0, 0.0, [26, 35, 50, 26]);
    let y = y0 + 6.0 + 1.0;
    let add_h = 20.0f32;
    let chip = "+ 待办";
    let chip_tw = measure_f(ctx.frame, chip, 9.0, 600, FACE_UI, 0.0);
    let add_w = (chip_tw + 14.0).max(36.0);
    let add_x = x + w - add_w;
    let label_y = y + ((add_h - 14.0) * 0.5).max(0.0);
    text_tracked(
        ctx.frame,
        x.round() as i32,
        label_y.round() as i32,
        40,
        14,
        "待办",
        INK_SOFT,
        8,
        600,
        false,
        0.1,
    );
    fill_box(ctx.frame, add_x, y, add_w, add_h, 5.0, [45, 106, 79, 31]);
    box_border(
        ctx.frame,
        add_x,
        y,
        add_w,
        add_h,
        5.0,
        [45, 106, 79, 89],
        false,
    );
    txt(
        ctx.frame,
        add_x,
        y + 4.0,
        add_w,
        "+ 待办",
        ACCENT,
        9.0,
        600,
        FACE_UI,
        A_CENTER,
        0.0,
        Some(12.0),
    );
    ctx.board.push_hit(Hit {
        x: add_x.round() as i32,
        y: y.round() as i32,
        w: add_w.round() as i32,
        h: add_h.round() as i32,
        action: Action::AddRemind,
    });
    let mut row_y = y + add_h + 4.0;
    let items_top = row_y;
    if ctx.data.remind.is_empty() {
        let col =
            if ctx
                .board
                .pointer_in(x.round() as i32, row_y.round() as i32, w.round() as i32, 16)
            {
                [26, 35, 50, 217]
            } else {
                [26, 35, 50, 140]
            };
        txt(
            ctx.frame,
            x,
            row_y,
            w,
            "暂无待办 · 点这里添加",
            col,
            10.0,
            500,
            FACE_UI,
            A_LEFT,
            0.0,
            Some(12.0),
        );
        ctx.board.push_hit(Hit {
            x: x.round() as i32,
            y: row_y.round() as i32,
            w: w.round() as i32,
            h: 16,
            action: Action::AddRemind,
        });
        return row_y + 16.0;
    }
    push_clip(ctx.frame, x, items_top, w, ITEMS_MAX_H);
    for item in ctx.data.remind.iter() {
        if row_y + 22.0 > items_top + ITEMS_MAX_H {
            break;
        }
        let row_h: f32 = 22.0;
        let ix = x.round() as i32;
        let iy = row_y.round() as i32;
        let iw = w.round() as i32;
        let row_rect = (ix, iy, iw, row_h.round() as i32);
        ctx.board.hit_dirty_override = Some(expand_rect(row_rect, 8));
        let row_hov = ctx.board.pointer_in(ix, iy, iw, row_rect.3);
        let rm_w = 14;
        let rm_x = ix + iw - rm_w;
        let rm_hov = row_hov && ctx.board.pointer_in(rm_x, iy, rm_w, row_rect.3);
        let title_col = if item.done { [26, 35, 50, 102] } else { INK };
        if item.done {
            fill_round_rect(ctx.frame, ix, iy + 2, 11, 11, 2, ACCENT);
        } else {
            stroke_inside_round_rect_f(
                ctx.frame,
                ix as f32,
                iy as f32 + 2.0,
                11.0,
                11.0,
                2.0,
                1.5,
                INK_SOFT,
                false,
            );
        }
        let title_x = x + 11.0 + 6.0;
        let title_w = w - 11.0 - 6.0 - rm_w as f32;
        txt(
            ctx.frame,
            title_x,
            row_y,
            title_w,
            &item.title,
            title_col,
            10.0,
            600,
            FACE_UI,
            A_LEFT,
            0.0,
            Some(12.0),
        );
        if item.done {
            let mid = row_y + 6.0;
            stroke_line(
                ctx.frame,
                title_x,
                mid,
                title_x + title_w.min(180.0),
                mid,
                1.0,
                [26, 35, 50, 90],
            );
        }
        txt(
            ctx.frame,
            title_x,
            row_y + 12.0,
            title_w,
            &item.rule_label,
            [107, 122, 140, 255],
            8.0,
            400,
            FACE_UI,
            A_LEFT,
            0.0,
            Some(9.0),
        );
        let rm_col = if rm_hov {
            [180, 83, 9, 255]
        } else if row_hov {
            [148, 163, 184, 255]
        } else {
            [148, 163, 184, 140]
        };
        txt(
            ctx.frame,
            rm_x as f32,
            row_y,
            rm_w as f32,
            "×",
            rm_col,
            11.0,
            400,
            FACE_UI,
            A_CENTER,
            0.0,
            Some(14.0),
        );
        ctx.board.push_hit(Hit {
            x: ix,
            y: iy,
            w: 17,
            h: row_h.round() as i32,
            action: Action::ToggleRemind(item.id.clone()),
        });
        ctx.board.push_hit(Hit {
            x: rm_x,
            y: iy,
            w: rm_w,
            h: row_h.round() as i32,
            action: Action::RemoveRemind(item.id.clone()),
        });
        ctx.board.hit_dirty_override = None;
        row_y += row_h + ROW_GAP;
    }
    pop_clip(ctx.frame);
    items_top + ITEMS_MAX_H.min(row_y - items_top)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_clip_to_css_max_height() {
        assert_eq!(ITEMS_MAX_H, 88.0);
        let rows = (ITEMS_MAX_H / (22.0 + ROW_GAP)).floor() as i32;
        assert!(
            rows <= 4,
            "original max-height 88px only fits a few compact rows, got {rows}"
        );
    }

    #[test]
    fn rule_cycle_matches_live_select() {
        assert_eq!(next_rule("once"), "1m");
        assert_eq!(next_rule("on15"), "once");
    }
}
