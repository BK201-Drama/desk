use super::super::*;
use crate::plugin::cmdk::CmdkKind;

pub(crate) fn paint_cmdk_list(
    ctx: &mut PaintCtx<'_>,
    items: &[crate::plugin::cmdk::CmdkEntry],
    rows: &[(Option<String>, Option<usize>, f32)],
    selected: usize,
    list_x: f32,
    list_top: f32,
    list_w: f32,
    list_h: f32,
    title_lh: f32,
    meta_lh: f32,
) {
    let mut row_ys: Vec<(f32, f32)> = Vec::new();
    let mut ry = 4.0f32;
    for r in rows {
        row_ys.push((ry, r.2));
        ry += r.2;
    }
    let content_total = ry + 6.0;
    let max_scroll = (content_total - list_h).max(0.0);
    let mut scroll = ctx.board.cmdk_scroll.clamp(0.0, max_scroll);
    if ctx.board.cmdk_need_reveal {
        if let Some(sel_row) = rows.iter().position(|r| r.1 == Some(selected)) {
            let (top, h) = row_ys[sel_row];
            if top - scroll < 4.0 {
                scroll = (top - 4.0).max(0.0);
            }
            if top + h - scroll > list_h - 6.0 {
                scroll = top + h - (list_h - 6.0);
            }
        }
        ctx.board.cmdk_need_reveal = false;
    }
    scroll = scroll.clamp(0.0, max_scroll);
    ctx.board.cmdk_scroll = scroll;
    ctx.board.cmdk_scroll_max = max_scroll;
    ctx.board.cmdk_list_rect = Some((list_x, list_top, list_w, list_h));
    {
        let mut sum = 0.0f32;
        let mut cnt = 0u32;
        for r in rows {
            if r.1.is_some() {
                sum += r.2;
                cnt += 1;
            }
        }
        if cnt > 0 {
            ctx.board.cmdk_line_h = sum / cnt as f32;
        }
    }

    push_clip(ctx.frame, list_x, list_top, list_w, list_h);
    ctx.board.hit_clip = Some((
        list_x.floor() as i32,
        list_top.floor() as i32,
        list_w.ceil() as i32,
        list_h.ceil() as i32,
    ));
    for (k, row) in rows.iter().enumerate() {
        let (top, row_h) = row_ys[k];
        let row_top = list_top + top - scroll;
        if row_top + row_h <= list_top || row_top >= list_top + list_h {
            continue;
        }
        if let Some(label) = &row.0 {
            let shown = if label.chars().all(|c| c.is_ascii_alphabetic()) {
                label.to_uppercase()
            } else {
                label.clone()
            };
            let pad_top = if k == 0 { 4.0 } else { 10.0 };
            txt(
                ctx.frame,
                list_x + 6.0 + 10.0,
                row_top + pad_top,
                list_w - 32.0,
                &shown,
                [61, 74, 92, 140],
                10.0,
                600,
                FACE_UI,
                A_LEFT,
                0.06,
                None,
            );
            continue;
        }
        let Some(idx) = row.1 else { continue };
        let item = &items[idx];
        let item_x = list_x + 6.0;
        let item_w = list_w - 12.0;
        let hovered = ctx.board.hovering(
            item_x.round() as i32,
            row_top.round() as i32,
            item_w.round() as i32,
            row_h.round() as i32,
        );
        if idx == selected || hovered {
            fill_box(
                ctx.frame,
                item_x,
                row_top,
                item_w,
                row_h,
                6.0,
                [45, 106, 79, 31],
            );
        }
        let content_top = row_top + 7.0;
        let content_h = row_h - 14.0;
        match &item.kind {
            CmdkKind::Toggle { title, on, .. } | CmdkKind::Plugin { title, on, .. } => {
                txt_vc(
                    ctx.frame,
                    item_x + 10.0,
                    content_top,
                    item_w - 70.0,
                    content_h,
                    title,
                    INK,
                    13.0,
                    400,
                    FACE_UI,
                    A_LEFT,
                    0.0,
                );
                let switch_x = item_x + item_w - 10.0 - 34.0;
                let switch_y = content_top + (content_h - 20.0) * 0.5;
                if let CmdkKind::Plugin { id, on, .. } = &item.kind {
                    if *on && id != "cmdk" {
                        let ob_y = content_top;
                        let ox = switch_x - 12.0 - 46.0;
                        for (j, ch) in ["↑", "↓"].iter().enumerate() {
                            let bx = ox + j as f32 * 24.0;
                            fill_box(ctx.frame, bx, ob_y, 22.0, 22.0, 4.0, [255, 255, 255, 140]);
                            box_border(
                                ctx.frame,
                                bx,
                                ob_y,
                                22.0,
                                22.0,
                                4.0,
                                [26, 35, 50, 31],
                                false,
                            );
                            txt_vc(
                                ctx.frame, bx, ob_y, 22.0, 22.0, ch, INK, 11.0, 400, FACE_UI,
                                A_CENTER, 0.0,
                            );
                        }
                    }
                }
                paint_switch(
                    ctx.frame,
                    switch_x.round() as i32,
                    switch_y.round() as i32,
                    *on,
                );
            }
            CmdkKind::Cmd { title, hint, .. } => {
                txt(
                    ctx.frame,
                    item_x + 10.0,
                    content_top,
                    item_w - 20.0,
                    title,
                    INK,
                    13.0,
                    400,
                    FACE_UI,
                    A_LEFT,
                    0.0,
                    None,
                );
                if let Some(h) = hint {
                    txt(
                        ctx.frame,
                        item_x + 10.0,
                        content_top + title_lh + 2.0,
                        item_w - 20.0,
                        h,
                        [26, 35, 50, 140],
                        10.0,
                        400,
                        FACE_UI,
                        A_LEFT,
                        0.0,
                        Some(meta_lh),
                    );
                }
            }
        }
        ctx.board.push_hit(Hit {
            x: item_x.round() as i32,
            y: row_top.round() as i32,
            w: item_w.round() as i32,
            h: row_h.round() as i32,
            action: Action::CmdkRow(idx),
        });
    }
    ctx.board.hit_clip = None;
    pop_clip(ctx.frame);

    if content_total > list_h {
        let thumb_h = (list_h * list_h / content_total).max(20.0);
        let max_scroll = (content_total - list_h).max(1.0);
        let travel = (list_h - 22.0 - thumb_h).max(1.0);
        let thumb_y = list_top + 11.0 + travel * (scroll / max_scroll);
        fill_box(
            ctx.frame,
            list_x + list_w - 8.5,
            thumb_y,
            6.0,
            thumb_h,
            3.0,
            [139, 139, 139, 255],
        );
    }
}
