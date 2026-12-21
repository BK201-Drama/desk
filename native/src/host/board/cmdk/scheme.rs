use super::super::*;

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_cmdk_scheme_edit(
    ctx: &mut PaintCtx<'_>,
    content_x: f32,
    content_w: f32,
    content_top: f32,
    row1_h: f32,
    edit_gap: f32,
    row2_h: f32,
    chip_off: f32,
    chips: &[String],
    draft: bool,
    saved: &[String],
    on_scheme: bool,
    border_off: f32,
    pill_h: f32,
    b: f32,
    card_y: f32,
    card_h: f32,
) -> f32 {
    // Scheme edit: 面板 + chip tracks + status
    let edit_top = content_top + row1_h + edit_gap + row2_h + edit_gap;
    let chip_y0 = edit_top + chip_off;
    let chip_y1 = chip_y0 + 24.41;
    let status_y = chip_y0 + 47.13;
    txt(
        ctx.frame,
        content_x,
        edit_top + 7.32,
        60.0,
        "面板",
        [61, 74, 92, 140],
        9.0,
        600,
        FACE_UI,
        A_LEFT,
        0.04,
        None,
    );
    let sub_w = measure_f(ctx.frame, "面板", 9.0, 600, FACE_UI, 0.04);
    crate::host::board::settings::fields::paint_chip_track(
        ctx.frame,
        content_x + sub_w + 6.0,
        chip_y0,
        &chips,
        false,
    );
    if draft {
        crate::host::board::settings::fields::paint_chip_track(
            ctx.frame, content_x, chip_y1, &saved, true,
        );
    }
    let (status_text, status_col, status_weight) = if !on_scheme {
        ("改插件后新建/保存", INK_SOFT, 400)
    } else if draft {
        ("● 未保存", [180, 83, 9, 255], 600)
    } else {
        ("✓ 已保存", ACCENT, 600)
    };
    txt(
        ctx.frame,
        content_x + 6.0,
        status_y,
        content_w - 6.0,
        status_text,
        status_col,
        10.0,
        status_weight,
        FACE_UI,
        A_LEFT,
        0.0,
        None,
    );

    // 内置 presets row
    let builtin_border_y = chip_y0 + border_off;
    dashed_hline(
        ctx.frame,
        content_x,
        builtin_border_y,
        content_w,
        b,
        [26, 35, 50, 31],
    );
    let pills_y = builtin_border_y + b + 3.0;
    let builtin_label = "内置";
    txt_vc(
        ctx.frame,
        content_x,
        pills_y,
        40.0,
        pill_h,
        builtin_label,
        [61, 74, 92, 140],
        10.0,
        600,
        FACE_UI,
        A_LEFT,
        0.04,
    );
    let builtin_label_w = measure_f(ctx.frame, builtin_label, 10.0, 600, FACE_UI, 0.04);
    let contract = crate::plugin::contract::load();
    let mut pill_x = content_x + builtin_label_w + 6.0;
    for p in &contract.cmdk.presets {
        let on = ctx.board.active_preset == p.id;
        let w = measure_f(ctx.frame, &p.name, 10.0, 600, FACE_UI, 0.0) + 14.0 + b * 2.0;
        let hov = ctx.board.pointer_in(
            pill_x.round() as i32,
            pills_y.round() as i32,
            w.round() as i32,
            pill_h.round() as i32,
        );
        let (bg, border, fg) = if on {
            ([45, 106, 79, 36], [45, 106, 79, 115], ACCENT)
        } else if hov {
            ([255, 255, 255, 179], [45, 106, 79, 71], INK)
        } else {
            ([255, 255, 255, 179], [26, 35, 50, 31], INK_SOFT)
        };
        fill_box(ctx.frame, pill_x, pills_y, w, pill_h, pill_h * 0.5, bg);
        box_border(
            ctx.frame,
            pill_x,
            pills_y,
            w,
            pill_h,
            pill_h * 0.5,
            border,
            false,
        );
        txt_vc(
            ctx.frame, pill_x, pills_y, w, pill_h, &p.name, fg, 10.0, 600, FACE_UI, A_CENTER, 0.0,
        );
        ctx.board.push_hit(Hit {
            x: pill_x.round() as i32,
            y: pills_y.round() as i32,
            w: w.round() as i32,
            h: pill_h.round() as i32,
            action: Action::ApplyPreset(p.id.clone()),
        });
        pill_x += w + 4.0;
    }
    card_y + card_h
}
