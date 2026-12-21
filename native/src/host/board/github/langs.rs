use super::super::*;

pub(crate) fn paint_github_langs(
    ctx: &mut PaintCtx<'_>,
    snap: Option<&GithubSnapshotDto>,
    x: f32,
    w: f32,
    langs_lbl_top: f32,
) -> f32 {
    let label_lh = lh_of(ctx.frame, 8.0, FACE_UI);
    txt(
        ctx.frame,
        x,
        langs_lbl_top,
        w,
        "LANGUAGES",
        INK_SOFT,
        8.0,
        600,
        FACE_UI,
        A_LEFT,
        0.1,
        None,
    );
    let langs_top = langs_lbl_top + label_lh + 4.0;
    let mut langs_h = 8.0f32;
    if let Some(s) = snap {
        let bar_h = tok("lang.bar", 4) as f32;
        fill_box(
            ctx.frame,
            x,
            langs_top,
            w,
            bar_h,
            bar_h * 0.5,
            [26, 35, 50, 20],
        );
        let mut lx = x;
        for lang in &s.langs {
            let lw = (w * (lang.pct as f32) / 100.0).max(0.0);
            if lw > 0.0 {
                let color = parse_hex(&lang.color);
                fill_box(ctx.frame, lx, langs_top, lw, bar_h, 0.0, color);
                lx += lw;
            }
        }
        let legend_top = langs_top + bar_h + 4.0;
        let legend_lh = lh_of(ctx.frame, 8.0, FACE_UI);
        let xh = x_height_css(ctx.frame, 8.0, FACE_UI);
        let mut lx = x;
        let mut ly = legend_top;
        let mut legend_rows = 1;
        for lang in &s.langs {
            let label = format!("{} {}%", lang.name, lang.pct);
            let tw = measure_f(ctx.frame, &label, 8.0, 400, FACE_UI, 0.0);
            let item_w = 7.0 + tw;
            if lx > x && lx + item_w > x + w {
                lx = x;
                ly += legend_lh + 2.0;
                legend_rows += 1;
            }
            let lb = ly + base_of(ctx.frame, 8.0, FACE_UI, None);
            let color = parse_hex(&lang.color);
            let dot_cy = lb - xh * 0.5;
            fill_box(ctx.frame, lx, dot_cy - 2.0, 4.0, 4.0, 2.0, color);
            txt_base(
                ctx.frame,
                lx + 7.0,
                tw + 2.0,
                lb,
                &label,
                [90, 104, 120, 255],
                8.0,
                400,
                FACE_UI,
                A_LEFT,
                0.0,
            );
            lx += item_w + 8.0;
        }
        langs_h = bar_h + 4.0 + legend_rows as f32 * legend_lh + (legend_rows - 1) as f32 * 2.0;
    }
    langs_top + langs_h + 7.0
}
