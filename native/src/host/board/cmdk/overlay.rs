use super::super::*;

pub(crate) fn paint_cmdk(
    ctx: &mut PaintCtx<'_>,
    css_w: i32,
    css_h: i32,
    query: &str,
    selected: usize,
) {
    use crate::plugin::cmdk::CmdkKind;
    let t = ctx.board.overlay_t();
    fill_rect(
        ctx.frame,
        0,
        0,
        css_w,
        css_h,
        [14, 18, 24, (71.0 * t).round() as u8],
    );
    ctx.board.push_hit(Hit {
        x: 0,
        y: 0,
        w: css_w,
        h: css_h,
        action: Action::CloseOverlay,
    });
    let contract = crate::plugin::contract::load();
    let b = bp(ctx.frame);
    let pw = (css_w as f32 * 0.90).min(440.0).max(160.0);
    let px = (css_w as f32 - pw) * 0.5;
    let py = css_h as f32 * 0.12;
    let max_h = css_h as f32 * 0.72;
    let searching = !query.trim().is_empty();

    let prompt_px = 16.0f32;
    let prompt_lh = lh_of(ctx.frame, prompt_px, FACE_CODE);
    let head_h = 20.0 + prompt_lh + b;
    let head_bottom = py + b + head_h;

    let row1_h = 20.14f32;
    let row2_h = 21.36f32;
    let edit_gap = 3.0f32;
    let chip_off = 7.93f32;
    let border_off = 65.31f32;
    let pill_h = 19.50f32;
    let builtin_h = b + 3.0 + pill_h;
    let card_h =
        b * 2.0 + 10.0 + row1_h + edit_gap + row2_h + edit_gap + chip_off + border_off + builtin_h;
    let composer_h = if searching { 0.0 } else { 4.0 + card_h };

    let items = ctx.board.cmdk_nav(query);
    let n = items.len();
    let selected = if n == 0 { 0 } else { selected.min(n - 1) };
    let title_lh = lh_of(ctx.frame, 13.0, FACE_UI);
    let sec_lh = lh_of(ctx.frame, 10.0, FACE_UI);
    let meta_lh = 10.0 * 1.35;

    // Build section/item rows: (optional group label, optional item index, height)
    let mut rows: Vec<(Option<String>, Option<usize>, f32)> = Vec::new();
    let mut last_group = String::new();
    let mut first_section = true;
    for (i, e) in items.iter().enumerate() {
        if e.group != last_group {
            let pad_top = if first_section { 4.0 } else { 10.0 };
            first_section = false;
            rows.push((Some(e.group.clone()), None, pad_top + sec_lh + 4.0));
            last_group = e.group.clone();
        }
        let h = match &e.kind {
            CmdkKind::Toggle { .. } => 14.0 + 20.0f32.max(title_lh),
            CmdkKind::Plugin { id, on, .. } => {
                let ch: f32 = if *on && id != "cmdk" { 22.0 } else { 20.0 };
                14.0 + ch.max(title_lh)
            }
            CmdkKind::Cmd { hint, .. } => {
                14.0 + title_lh + if hint.is_some() { 2.0 + meta_lh } else { 0.0 }
            }
        };
        rows.push((None, Some(i), h));
    }
    let list_nat = 4.0 + rows.iter().map(|r| r.2).sum::<f32>() + 6.0;
    let natural = b + head_h + composer_h + list_nat + b;
    let ph = natural.min(max_h);

    fill_box(ctx.frame, px, py, pw, ph, 10.0, [248, 250, 252, 235]);
    box_border(ctx.frame, px, py, pw, ph, 10.0, [26, 35, 50, 41], false);
    ctx.board.push_hit(Hit {
        x: px.round() as i32,
        y: py.round() as i32,
        w: pw.round() as i32,
        h: ph.round() as i32,
        action: Action::Noop,
    });

    // Head: › + input + kbd (Cascadia Code)
    let head_top = py + b + 10.0;
    txt(
        ctx.frame,
        px + b + 12.0,
        head_top,
        30.0,
        "›",
        ACCENT,
        prompt_px,
        600,
        FACE_CODE,
        A_LEFT,
        0.0,
        None,
    );
    let prompt_w = measure_f(ctx.frame, "›", prompt_px, 600, FACE_CODE, 0.0);
    let input_x = px + b + 12.0 + prompt_w + 8.0 + 1.6;

    let kbd_text = contract.cmdk.esc_kbd.as_str();
    let kbd_px = 10.0f32;
    let kbd_lh = lh_of(ctx.frame, kbd_px, FACE_MONO);
    let kbd_tw = measure_f(ctx.frame, kbd_text, kbd_px, 400, FACE_MONO, 0.0);
    let kbd_w = kbd_tw + 10.0 + b * 2.0;
    let kbd_h = kbd_lh + 2.0 + b * 2.0;
    let kbd_x = px + pw - b - 12.0 - kbd_w;
    let kbd_y = head_top + (prompt_lh - kbd_h) * 0.5;
    fill_box(
        ctx.frame,
        kbd_x,
        kbd_y,
        kbd_w,
        kbd_h,
        4.0,
        [255, 255, 255, 0],
    );
    box_border(
        ctx.frame,
        kbd_x,
        kbd_y,
        kbd_w,
        kbd_h,
        4.0,
        [26, 35, 50, 38],
        false,
    );
    txt_vc(
        ctx.frame,
        kbd_x,
        kbd_y,
        kbd_w,
        kbd_h,
        kbd_text,
        [26, 35, 50, 115],
        kbd_px,
        400,
        FACE_MONO,
        A_CENTER,
        0.0,
    );

    let input_lh = lh_of(ctx.frame, 13.0, FACE_CODE);
    let input_y = head_top + (prompt_lh - input_lh) * 0.5;
    let input_w = (kbd_x - 8.0 - input_x).max(20.0);
    let shown_q = if query.is_empty() {
        contract.cmdk.placeholder.as_str()
    } else {
        query
    };
    txt(
        ctx.frame, input_x, input_y, input_w, shown_q, INK, 13.0, 400, FACE_CODE, A_LEFT, 0.0, None,
    );
    fill_box(
        ctx.frame,
        px + b,
        head_bottom - b,
        pw - b * 2.0,
        b,
        0.0,
        [26, 35, 50, 26],
    );

    let list_top = if searching {
        head_bottom
    } else {
        super::composer::paint_cmdk_composer(ctx, px, pw, head_bottom)
    };
    let list_x = px + b;
    let list_w = pw - b * 2.0;
    let list_bottom = py + ph - b;
    let list_h = (list_bottom - list_top).max(0.0);

    if items.is_empty() {
        ctx.board.cmdk_list_rect = None;
        ctx.board.cmdk_scroll = 0.0;
        ctx.board.cmdk_scroll_max = 0.0;
        let y = list_top + 4.0 + 20.0;
        txt(
            ctx.frame,
            list_x,
            y,
            list_w,
            "无匹配",
            [26, 35, 50, 128],
            12.0,
            400,
            FACE_UI,
            A_CENTER,
            0.0,
            None,
        );
        return;
    }

    super::list::paint_cmdk_list(
        ctx, &items, &rows, selected, list_x, list_top, list_w, list_h, title_lh, meta_lh,
    );
}
