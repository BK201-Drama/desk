use super::super::*;
use super::VField;

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_settings_fields(
    ctx: &mut PaintCtx<'_>,
    views: &[VField],
    items: &[(String, String)],
    tab: usize,
    mut y: f32,
    content_x: f32,
    content_w: f32,
    label_px: f32,
    label_lh: f32,
    status_px: f32,
    status_lh: f32,
    hint_px: f32,
    hint_lh: f32,
    input_h: f32,
    input_px: f32,
    btn_px: f32,
    btn_h0: f32,
    btn_hb: f32,
    b: f32,
    draft: &str,
    sec_title_px: f32,
    sec_title_lh: f32,
) {
    txt(
        ctx.frame,
        content_x,
        y,
        content_w,
        &items[tab].1,
        INK,
        sec_title_px,
        600,
        FACE_CODE,
        A_LEFT,
        0.0,
        None,
    );
    y += sec_title_lh + 12.0;
    for v in views {
        match v {
            VField::Status { label, lines, ok } => {
                txt(
                    ctx.frame,
                    content_x,
                    y,
                    content_w,
                    label,
                    [26, 35, 50, 166],
                    label_px,
                    400,
                    FACE_CODE,
                    A_LEFT,
                    0.0,
                    None,
                );
                y += label_lh + 6.0;
                let col = if *ok {
                    [45, 106, 79, 255]
                } else {
                    [155, 34, 38, 255]
                };
                paint_lines(
                    ctx.frame, content_x, y, content_w, lines, status_lh, status_px, 400,
                    FACE_CODE, 0.0, col,
                );
                y += lines.len() as f32 * status_lh + 16.0;
            }
            VField::Secret {
                label,
                placeholder,
                hint1,
                hint2,
                adopt,
            } => {
                txt(
                    ctx.frame,
                    content_x,
                    y,
                    content_w,
                    label,
                    [26, 35, 50, 166],
                    label_px,
                    400,
                    FACE_CODE,
                    A_LEFT,
                    0.0,
                    None,
                );
                y += label_lh + 6.0;
                txt(
                    ctx.frame,
                    content_x,
                    y,
                    content_w,
                    hint1,
                    [26, 35, 50, 140],
                    hint_px,
                    400,
                    FACE_CODE,
                    A_LEFT,
                    0.0,
                    Some(hint_lh),
                );
                y += hint_lh + 8.0;
                if let Some(lines) = hint2 {
                    paint_lines(
                        ctx.frame,
                        content_x,
                        y,
                        content_w,
                        lines,
                        hint_lh,
                        hint_px,
                        400,
                        FACE_CODE,
                        0.0,
                        [26, 35, 50, 140],
                    );
                    y += lines.len() as f32 * hint_lh + 8.0;
                }
                fill_box(
                    ctx.frame,
                    content_x,
                    y,
                    content_w,
                    input_h,
                    6.0,
                    [255, 255, 255, 140],
                );
                box_border(
                    ctx.frame,
                    content_x,
                    y,
                    content_w,
                    input_h,
                    6.0,
                    [26, 35, 50, 41],
                    false,
                );
                let (shown, col) = if draft.is_empty() {
                    (placeholder.as_str(), [117, 117, 117, 255])
                } else {
                    (draft, INK)
                };
                txt_vc(
                    ctx.frame,
                    content_x + b + 8.0,
                    y,
                    content_w - b * 2.0 - 16.0,
                    input_h,
                    shown,
                    col,
                    input_px,
                    400,
                    FACE_CODE,
                    A_LEFT,
                    0.0,
                );
                y += input_h + 8.0;
                let actions_h = if adopt.is_some() { btn_hb } else { btn_h0 };
                let save_w = measure_f(ctx.frame, "保存", btn_px, 400, FACE_CODE, 0.0) + 24.0;
                fill_box(ctx.frame, content_x, y, save_w, actions_h, 6.0, ACCENT);
                txt_vc(
                    ctx.frame,
                    content_x,
                    y,
                    save_w,
                    actions_h,
                    "保存",
                    [248, 255, 251, 255],
                    btn_px,
                    400,
                    FACE_CODE,
                    A_CENTER,
                    0.0,
                );
                if let Some(adopt_label) = adopt {
                    let sw = measure_f(ctx.frame, adopt_label, btn_px, 400, FACE_CODE, 0.0) + 24.0;
                    let sx = content_x + save_w + 8.0;
                    let hov = ctx.board.pointer_in(
                        sx.round() as i32,
                        y.round() as i32,
                        sw.round() as i32,
                        actions_h.round() as i32,
                    );
                    box_border(
                        ctx.frame,
                        sx,
                        y,
                        sw,
                        actions_h,
                        6.0,
                        if hov {
                            [26, 35, 50, 90]
                        } else {
                            [26, 35, 50, 46]
                        },
                        false,
                    );
                    txt_vc(
                        ctx.frame,
                        sx,
                        y,
                        sw,
                        actions_h,
                        adopt_label,
                        [26, 35, 50, 255],
                        btn_px,
                        400,
                        FACE_CODE,
                        A_CENTER,
                        0.0,
                    );
                    ctx.board.push_hit(Hit {
                        x: sx.round() as i32,
                        y: y.round() as i32,
                        w: sw.round() as i32,
                        h: actions_h.round() as i32,
                        action: Action::Noop,
                    });
                }
                y += actions_h + 16.0;
            }
            VField::Strings(fields) => {
                for (label, placeholder, _id) in fields {
                    txt(
                        ctx.frame,
                        content_x,
                        y,
                        content_w,
                        label,
                        [26, 35, 50, 166],
                        label_px,
                        400,
                        FACE_CODE,
                        A_LEFT,
                        0.0,
                        None,
                    );
                    y += label_lh + 6.0;
                    fill_box(
                        ctx.frame,
                        content_x,
                        y,
                        content_w,
                        input_h,
                        6.0,
                        [255, 255, 255, 140],
                    );
                    box_border(
                        ctx.frame,
                        content_x,
                        y,
                        content_w,
                        input_h,
                        6.0,
                        [26, 35, 50, 41],
                        false,
                    );
                    if !placeholder.is_empty() {
                        txt_vc(
                            ctx.frame,
                            content_x + b + 8.0,
                            y,
                            content_w - b * 2.0 - 16.0,
                            input_h,
                            placeholder,
                            [117, 117, 117, 255],
                            input_px,
                            400,
                            FACE_CODE,
                            A_LEFT,
                            0.0,
                        );
                    }
                    y += input_h + 16.0;
                }
                y += 4.0;
                let save_w = measure_f(ctx.frame, "保存", btn_px, 400, FACE_CODE, 0.0) + 24.0;
                fill_box(ctx.frame, content_x, y, save_w, btn_h0, 6.0, ACCENT);
                txt_vc(
                    ctx.frame,
                    content_x,
                    y,
                    save_w,
                    btn_h0,
                    "保存",
                    [248, 255, 251, 255],
                    btn_px,
                    400,
                    FACE_CODE,
                    A_CENTER,
                    0.0,
                );
                y += btn_h0;
            }
        }
    }
}

pub(crate) fn paint_chip_track(
    frame: &mut Frame,
    x0: f32,
    y: f32,
    ids: &[String],
    dim: bool,
) -> f32 {
    use crate::plugin::cmdk::chip_label;
    let chip_h = 15.41f32;
    let bg = if dim {
        [45, 106, 79, 16]
    } else {
        [45, 106, 79, 31]
    };
    let fg = if dim { [26, 35, 50, 128] } else { INK };
    let sep_col = if dim {
        [26, 35, 50, 45]
    } else {
        [26, 35, 50, 89]
    };
    let mut x = x0;
    for (i, id) in ids.iter().enumerate() {
        if i > 0 {
            x += 3.0;
            let sep_w = measure_f(frame, "›", 9.0, 400, FACE_UI, 0.0);
            txt_vc(
                frame,
                x,
                y,
                sep_w.max(1.0),
                chip_h,
                "›",
                sep_col,
                9.0,
                400,
                FACE_UI,
                A_LEFT,
                0.0,
            );
            x += sep_w;
        }
        let label = chip_label(id);
        let tw = measure_f(frame, &label, 10.0, 600, FACE_UI, 0.0);
        let cw = tw + 12.0;
        fill_box(frame, x, y, cw, chip_h, chip_h * 0.5, bg);
        txt_vc(
            frame,
            x + 6.0,
            y,
            tw.max(1.0),
            chip_h,
            &label,
            fg,
            10.0,
            600,
            FACE_UI,
            A_LEFT,
            0.0,
        );
        x += cw;
    }
    x
}
