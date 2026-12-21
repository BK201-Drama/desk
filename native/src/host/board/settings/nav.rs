use super::super::*;
use super::VField;

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_settings_nav(
    ctx: &mut PaintCtx<'_>,
    items: &[(String, String)],
    views: &[VField],
    tab: usize,
    draft: &str,
    px: f32,
    b: f32,
    nav_w: f32,
    main_x: f32,
    main_w: f32,
    body_top: f32,
    body_h: f32,
    main_h: f32,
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
    sec_title_px: f32,
    sec_title_lh: f32,
) {
    // left nav (132px, padding 8, gap 4)
    fill_box(
        ctx.frame,
        main_x - b,
        body_top,
        b,
        body_h,
        0.0,
        [26, 35, 50, 26],
    );
    let item_x = px + b + 8.0;
    let item_w = nav_w - 16.0 - b;
    let nav_h = lh_of(ctx.frame, 12.0, FACE_CODE) + 14.0;
    ctx.board.settings_nav_line_h = nav_h;
    let nav_view_x = px + b;
    let nav_view_w = (main_x - b - nav_view_x).max(1.0);
    let nav_total = 8.0 + items.len() as f32 * (nav_h + 4.0);
    ctx.board.settings_nav_max = (nav_total - body_h).max(0.0);
    ctx.board.settings_nav_scroll = ctx
        .board
        .settings_nav_scroll
        .clamp(0.0, ctx.board.settings_nav_max);
    let nav_scroll = ctx.board.settings_nav_scroll;
    ctx.board.settings_nav_rect = Some((nav_view_x, body_top, nav_view_w, body_h));
    ctx.board.settings_main_rect = Some((main_x, body_top, main_w, body_h));
    ctx.board.settings_main_max = (main_h - body_h).max(0.0);
    ctx.board.settings_main_scroll = ctx
        .board
        .settings_main_scroll
        .clamp(0.0, ctx.board.settings_main_max);
    let main_scroll = ctx.board.settings_main_scroll;

    push_clip(ctx.frame, nav_view_x, body_top, nav_view_w, body_h);
    ctx.board.hit_clip = Some((
        nav_view_x.floor() as i32,
        body_top.floor() as i32,
        nav_view_w.ceil() as i32,
        body_h.ceil() as i32,
    ));
    let mut ny = body_top + 8.0 - nav_scroll;
    for (i, (_id, title)) in items.iter().enumerate() {
        if ny + nav_h > body_top && ny < body_top + body_h {
            let hov = ctx.board.pointer_in(
                item_x.round() as i32,
                ny.round() as i32,
                item_w.round() as i32,
                nav_h.round() as i32,
            );
            if i == tab || hov {
                fill_box(ctx.frame, item_x, ny, item_w, nav_h, 6.0, [45, 106, 79, 31]);
            }
            let col = if i == tab || hov {
                [26, 35, 50, 255]
            } else {
                [26, 35, 50, 179]
            };
            txt_vc(
                ctx.frame,
                item_x + 8.0,
                ny,
                item_w - 16.0,
                nav_h,
                title,
                col,
                12.0,
                400,
                FACE_CODE,
                A_LEFT,
                0.0,
            );
        }
        ctx.board.push_hit(Hit {
            x: item_x.round() as i32,
            y: ny.round() as i32,
            w: item_w.round() as i32,
            h: nav_h.round() as i32,
            action: Action::SettingsTab(i),
        });
        ny += nav_h + 4.0;
    }
    ctx.board.hit_clip = None;
    pop_clip(ctx.frame);

    push_clip(ctx.frame, main_x, body_top, main_w, body_h);
    super::fields::paint_settings_fields(
        ctx,
        &views,
        &items,
        tab,
        body_top + 12.0 - main_scroll,
        content_x,
        content_w,
        label_px,
        label_lh,
        status_px,
        status_lh,
        hint_px,
        hint_lh,
        input_h,
        input_px,
        btn_px,
        btn_h0,
        btn_hb,
        b,
        draft,
        sec_title_px,
        sec_title_lh,
    );
    pop_clip(ctx.frame);
}
