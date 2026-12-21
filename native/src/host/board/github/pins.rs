use super::super::*;

pub(crate) fn paint_github_pins(
    ctx: &mut PaintCtx<'_>,
    snap: Option<&GithubSnapshotDto>,
    x: f32,
    w: f32,
    pinned_top: f32,
) -> f32 {
    let label_lh = lh_of(ctx.frame, 8.0, FACE_UI);
    let b = bp(ctx.frame);
    txt(
        ctx.frame, x, pinned_top, w, "PINNED", INK_SOFT, 8.0, 600, FACE_UI, A_LEFT, 0.1, None,
    );
    let pins_top = pinned_top + label_lh + 4.0;
    let pin_gap = tok("pin.gap", 4) as f32;
    let pin_pad_x = tok("pin.padX", 6) as f32;
    let pin_pad_y = tok("pin.padY", 4) as f32;
    let pin_r = tok("pin.radius", 6) as f32;
    let repo_lh = lh_of(ctx.frame, 10.0, FACE_UI);
    let desc_lh = lh_of(ctx.frame, 8.0, FACE_UI);
    let meta_lh = lh_of(ctx.frame, 8.0, FACE_UI);
    let pin_h = b * 2.0 + pin_pad_y * 2.0 + repo_lh + 1.0 + desc_lh + 2.0 + meta_lh;
    let mut rows = 0.0f32;
    if let Some(s) = snap {
        let n = s.pins.len().min(4);
        let col_w = (w - pin_gap) * 0.5;
        for (i, pin) in s.pins.iter().take(4).enumerate() {
            let px = x + (i % 2) as f32 * (col_w + pin_gap);
            let iy = pins_top + (i / 2) as f32 * (pin_h + pin_gap);
            fill_box(ctx.frame, px, iy, col_w, pin_h, pin_r, [255, 255, 255, 115]);
            box_border(
                ctx.frame,
                px,
                iy,
                col_w,
                pin_h,
                pin_r,
                [26, 35, 50, 20],
                false,
            );
            let cx = px + b + pin_pad_x;
            let cy = iy + b + pin_pad_y;
            let cw = col_w - 2.0 * (b + pin_pad_x);
            txt(
                ctx.frame, cx, cy, cw, &pin.repo, INK, 10.0, 600, FACE_UI, A_LEFT, 0.0, None,
            );
            let desc_y = cy + repo_lh + 1.0;
            let desc = if pin.desc.is_empty() {
                "—"
            } else {
                pin.desc.as_str()
            };
            txt(
                ctx.frame,
                cx,
                desc_y,
                cw,
                desc,
                [90, 104, 120, 255],
                8.0,
                400,
                FACE_UI,
                A_LEFT,
                0.0,
                None,
            );
            let meta_y = desc_y + desc_lh + 2.0;
            let meta_baseline = meta_y + base_of(ctx.frame, 8.0, FACE_UI, None);
            let lc = parse_hex(&pin.lang);
            let xh = x_height_css(ctx.frame, 8.0, FACE_UI);
            let dot_cy = meta_baseline - xh * 0.5;
            fill_box(ctx.frame, cx, dot_cy - 2.5, 5.0, 5.0, 2.5, lc);
            let lang_x = cx + 7.0;
            txt_base(
                ctx.frame,
                lang_x,
                (cx + cw - lang_x).max(10.0),
                meta_baseline,
                &pin.lang_name,
                [107, 122, 140, 255],
                8.0,
                400,
                FACE_UI,
                A_LEFT,
                0.0,
            );
            let lang_w = measure_f(ctx.frame, &pin.lang_name, 8.0, 400, FACE_UI, 0.0);
            let star_x = lang_x + lang_w + 5.0;
            let stars = format!("★ {}", pin.stars);
            txt_base(
                ctx.frame,
                star_x,
                (cx + cw - star_x).max(10.0),
                meta_baseline,
                &stars,
                [107, 122, 140, 255],
                8.0,
                400,
                FACE_UI,
                A_LEFT,
                0.0,
            );
            if snap.map(|s| !s.login.is_empty()).unwrap_or(false) {
                ctx.board.push_hit(Hit {
                    x: px as i32,
                    y: iy as i32,
                    w: col_w as i32,
                    h: pin_h as i32,
                    action: Action::OpenUrl(format!("https://github.com/{}", pin.repo)),
                });
            }
        }
        if n > 0 {
            let r = ((n + 1) / 2) as f32;
            rows = r;
        }
    }
    let pins_h = if rows > 0.0 {
        rows * pin_h + (rows - 1.0) * pin_gap
    } else {
        0.0
    };
    pins_h
}
