use super::super::*;

pub(crate) fn paint_cmdk_composer(
    ctx: &mut PaintCtx<'_>,
    px: f32,
    pw: f32,
    head_bottom: f32,
) -> f32 {
    let b = bp(ctx.frame);
    let max_schemes = crate::store::layout::MAX_SCHEMES;
    let count = ctx.board.schemes.len().min(max_schemes);
    let card_x = px + b + 8.0;
    let card_y = head_bottom + 4.0;
    let card_w = pw - 2.0 * (b + 8.0);
    let content_x = card_x + b + 7.0;
    let content_w = card_w - 2.0 * (b + 7.0);
    let content_top = card_y + b + 5.0;
    let row1_h = 20.14f32;
    let row2_h = 21.36f32;
    let input_h = 20.10f32;
    let pill_h = 19.50f32;
    let edit_gap = 3.0f32;
    let chip_off = 7.93f32;
    let border_off = 65.31f32;
    let builtin_h = b + 3.0 + pill_h;
    let card_h =
        b * 2.0 + 10.0 + row1_h + edit_gap + row2_h + edit_gap + chip_off + border_off + builtin_h;
    fill_box(
        ctx.frame,
        card_x,
        card_y,
        card_w,
        card_h,
        8.0,
        [255, 255, 255, 148],
    );
    box_border(
        ctx.frame,
        card_x,
        card_y,
        card_w,
        card_h,
        8.0,
        [26, 35, 50, 31],
        false,
    );

    let chips: Vec<String> =
        crate::plugin::ids_from_snapshot(&ctx.board.disabled, &ctx.board.order)
            .into_iter()
            .filter(|id| crate::plugin::is_left_slot(id) || id == "fence")
            .collect();
    let active_scheme = ctx
        .board
        .schemes
        .iter()
        .find(|s| ctx.board.active_scheme_id.as_deref() == Some(s.id.as_str()));
    let on_scheme = ctx.board.active_preset == "scheme" && active_scheme.is_some();
    let saved: Vec<String> = active_scheme
        .map(|s| {
            crate::plugin::ids_from_snapshot(&s.disabled, &s.order)
                .into_iter()
                .filter(|id| crate::plugin::is_left_slot(id) || id == "fence")
                .collect()
        })
        .unwrap_or_default();
    let draft = on_scheme && active_scheme.is_some() && saved != chips;
    let can_create = count < max_schemes;
    let name: String = active_scheme.map(|s| s.name.clone()).unwrap_or_default();

    // Row 1: 方案 label + scheme tabs + + 新建
    let row1_y = content_top;
    let label_text = format!("方案 {}/{}", count, max_schemes);
    txt_vc(
        ctx.frame,
        content_x,
        row1_y,
        80.0,
        row1_h,
        &label_text,
        [61, 74, 92, 158],
        10.0,
        600,
        FACE_UI,
        A_LEFT,
        0.04,
    );
    let label_w = measure_f(ctx.frame, &label_text, 10.0, 600, FACE_UI, 0.04);
    let mut tx = content_x + label_w + 6.0;
    for s in &ctx.board.schemes {
        let active = ctx.board.active_preset == "scheme"
            && ctx.board.active_scheme_id.as_deref() == Some(s.id.as_str());
        let dot = active && draft;
        let tw = measure_f(ctx.frame, &s.name, 10.0, 600, FACE_UI, 0.0);
        let bw = tw + 16.0 + b * 2.0 + if dot { 8.0 } else { 0.0 };
        let (bg, border, fg) = if active {
            ([45, 106, 79, 36], [45, 106, 79, 115], ACCENT)
        } else {
            ([255, 255, 255, 179], [26, 35, 50, 36], INK_SOFT)
        };
        fill_box(ctx.frame, tx, row1_y, bw, row1_h, row1_h * 0.5, bg);
        box_border(
            ctx.frame,
            tx,
            row1_y,
            bw,
            row1_h,
            row1_h * 0.5,
            border,
            false,
        );
        let text_x = if dot {
            fill_box(
                ctx.frame,
                tx + b + 8.0,
                row1_y + row1_h * 0.5 - 2.5,
                5.0,
                5.0,
                2.5,
                [180, 83, 9, 255],
            );
            tx + b + 8.0 + 5.0 + 3.0
        } else {
            tx + b + 8.0
        };
        txt_vc(
            ctx.frame,
            text_x,
            row1_y,
            tw.max(1.0),
            row1_h,
            &s.name,
            fg,
            10.0,
            600,
            FACE_UI,
            A_LEFT,
            0.0,
        );
        tx += bw + 4.0;
    }
    let new_text = "+ 新建";
    let new_w = measure_f(ctx.frame, new_text, 10.0, 700, FACE_UI, 0.0) + 14.0 + b * 2.0;
    let nx = content_x + content_w - new_w;
    let new_hov = can_create
        && ctx.board.pointer_in(
            nx.round() as i32,
            row1_y.round() as i32,
            new_w.round() as i32,
            row1_h.round() as i32,
        );
    let (nbg, nborder, nfg) = if can_create {
        (
            if new_hov {
                [45, 106, 79, 41]
            } else {
                [45, 106, 79, 20]
            },
            [45, 106, 79, 115],
            [45, 106, 79, 255],
        )
    } else {
        ([45, 106, 79, 7], [45, 106, 79, 40], [45, 106, 79, 89])
    };
    fill_box(ctx.frame, nx, row1_y, new_w, row1_h, 6.0, nbg);
    box_border(ctx.frame, nx, row1_y, new_w, row1_h, 6.0, nborder, true);
    txt_vc(
        ctx.frame, nx, row1_y, new_w, row1_h, new_text, nfg, 10.0, 700, FACE_UI, A_CENTER, 0.0,
    );
    if can_create {
        ctx.board.push_hit(Hit {
            x: nx.round() as i32,
            y: row1_y.round() as i32,
            w: new_w.round() as i32,
            h: row1_h.round() as i32,
            action: Action::Noop,
        });
    }

    // Row 2: name input + 保存/放弃/删除
    let row2_y = content_top + row1_h + 3.0;
    let btn_labels = ["保存", "放弃", "删除"];
    let mut btn_ws = [0.0f32; 3];
    let mut actions_w = 0.0f32;
    for (i, lab) in btn_labels.iter().enumerate() {
        let w = measure_f(ctx.frame, lab, 10.0, 600, FACE_UI, 0.0) + 16.0 + b * 2.0;
        btn_ws[i] = w;
        actions_w += w;
        if i < 2 {
            actions_w += 4.0;
        }
    }
    let actions_x = content_x + content_w - actions_w;
    let input_w = (content_w - 6.0 - actions_w).max(40.0);
    let input_y = row2_y + (row2_h - input_h) * 0.5;
    fill_box(
        ctx.frame,
        content_x,
        input_y,
        input_w,
        input_h,
        6.0,
        [255, 255, 255, 217],
    );
    box_border(
        ctx.frame,
        content_x,
        input_y,
        input_w,
        input_h,
        6.0,
        [26, 35, 50, 36],
        false,
    );
    let (shown_name, name_col) = if name.is_empty() {
        ("方案名称", [117, 117, 117, 255])
    } else {
        (name.as_str(), INK)
    };
    txt_vc(
        ctx.frame,
        content_x + b + 7.0,
        input_y - 0.9,
        input_w - 2.0 * (b + 7.0),
        input_h,
        shown_name,
        name_col,
        11.0,
        400,
        FACE_UI,
        A_LEFT,
        0.0,
    );
    let mut bx = actions_x;
    for (i, lab) in btn_labels.iter().enumerate() {
        let disabled = match i {
            0 => !(on_scheme || count < max_schemes),
            1 => !draft,
            _ => !on_scheme,
        };
        let w = btn_ws[i];
        let hov = !disabled
            && ctx.board.pointer_in(
                bx.round() as i32,
                row2_y.round() as i32,
                w.round() as i32,
                row2_h.round() as i32,
            );
        let (mut bg, mut border, mut fg) = match i {
            0 => (
                if hov { [36, 90, 66, 255] } else { ACCENT },
                ACCENT,
                [255, 255, 255, 255],
            ),
            2 => (
                if hov {
                    [155, 34, 38, 20]
                } else {
                    [255, 255, 255, 191]
                },
                if hov {
                    [155, 34, 38, 89]
                } else {
                    [155, 34, 38, 64]
                },
                [155, 34, 38, 255],
            ),
            _ => (
                if hov {
                    [45, 106, 79, 26]
                } else {
                    [255, 255, 255, 191]
                },
                if hov {
                    [45, 106, 79, 89]
                } else {
                    [26, 35, 50, 36]
                },
                INK,
            ),
        };
        if disabled {
            let f = 0.38f32;
            for c in [&mut bg, &mut border] {
                for k in 0..4 {
                    c[k] = (c[k] as f32 * f).round() as u8;
                }
            }
            fg[3] = (fg[3] as f32 * f).round() as u8;
        }
        fill_box(ctx.frame, bx, row2_y, w, row2_h, 6.0, bg);
        box_border(ctx.frame, bx, row2_y, w, row2_h, 6.0, border, false);
        txt_vc(
            ctx.frame, bx, row2_y, w, row2_h, lab, fg, 10.0, 600, FACE_UI, A_CENTER, 0.0,
        );
        if !disabled {
            ctx.board.push_hit(Hit {
                x: bx.round() as i32,
                y: row2_y.round() as i32,
                w: w.round() as i32,
                h: row2_h.round() as i32,
                action: Action::Noop,
            });
        }
        bx += w + 4.0;
    }

    super::scheme::paint_cmdk_scheme_edit(
        ctx,
        content_x,
        content_w,
        content_top,
        row1_h,
        edit_gap,
        row2_h,
        chip_off,
        &chips,
        draft,
        &saved,
        on_scheme,
        border_off,
        pill_h,
        b,
        card_y,
        card_h,
    )
}
