//! Multica card.
#![cfg(windows)]

use super::*;

pub(crate) fn paint_multica(ctx: &mut PaintCtx<'_>, x: f32, y: f32, w: f32) -> f32 {
    let snap = ctx.data.multica.as_ref();
    let b = bp(ctx.frame);
    let pad_x = 7.0f32;
    let pad_top = 6.0f32;
    let pad_bot = 5.0f32;
    let stats_h = 20.0f32;
    let row_lh = lh_of(ctx.frame, 10.0, FACE_UI);
    let foot_lh = lh_of(ctx.frame, 9.0, FACE_UI);
    let issues: Vec<crate::domain::multica::MulticaIssueDto> = snap
        .map(|s| s.issues.iter().take(4).cloned().collect())
        .unwrap_or_default();
    let list_h = if issues.is_empty() {
        row_lh
    } else {
        issues.len() as f32 * row_lh + (issues.len() as f32 - 1.0) * 3.0
    };
    let box_h = b * 2.0 + pad_top + stats_h + 5.0 + list_h + 4.0 + foot_lh + pad_bot;
    fill_box(ctx.frame, x, y, w, box_h, 8.0, CARD);
    box_border(ctx.frame, x, y, w, box_h, 8.0, [26, 35, 50, 20], false);

    let cx = x + b + pad_x;
    let cw = w - 2.0 * (b + pad_x);
    let stats_top = y + b + pad_top;

    // ── .mc-stats pills
    let pill_h = lh_of(ctx.frame, 8.0, FACE_UI) + 4.0;
    let pill_top = stats_top + (stats_h - pill_h) * 0.5;
    let pills: [(String, String, [u8; 4], [u8; 4], [u8; 4]); 3] = [
        (
            snap.map(|s| s.inbox.to_string())
                .unwrap_or_else(|| "—".into()),
            "inbox".into(),
            [180, 83, 9, 31],
            [146, 64, 14, 255],
            [146, 64, 14, 255],
        ),
        (
            snap.map(|s| s.doing.to_string())
                .unwrap_or_else(|| "—".into()),
            "doing".into(),
            [45, 106, 79, 31],
            ACCENT,
            ACCENT,
        ),
        (
            snap.map(|s| s.review.to_string())
                .unwrap_or_else(|| "—".into()),
            "review".into(),
            [26, 35, 50, 15],
            INK_SOFT,
            INK,
        ),
    ];
    let mut px = cx;
    for (num, label, bg, strong_fg, pill_fg) in &pills {
        let num_w = measure_f(ctx.frame, num, 8.0, 600, FACE_UI, 0.0);
        let lab_s = format!(" {label}");
        let lab_w = measure_f(ctx.frame, &lab_s, 8.0, 400, FACE_UI, 0.0);
        let pw = 6.0 + num_w + lab_w + 6.0;
        fill_box(ctx.frame, px, pill_top, pw, pill_h, pill_h * 0.5, *bg);
        let line_top = pill_top + 2.0;
        txt(
            ctx.frame,
            px + 6.0,
            line_top,
            num_w + 2.0,
            num,
            *strong_fg,
            8.0,
            600,
            FACE_UI,
            A_LEFT,
            0.0,
            None,
        );
        txt(
            ctx.frame,
            px + 6.0 + num_w,
            line_top,
            lab_w + 2.0,
            &lab_s,
            *pill_fg,
            8.0,
            400,
            FACE_UI,
            A_LEFT,
            0.0,
            None,
        );
        px += pw + 4.0;
    }
    // .mc-open-icon
    if let Some(s) = snap {
        if !s.app_url.is_empty() {
            let bx = x + w - b - pad_x - 20.0;
            let by = stats_top;
            let hovered = ctx.board.hovering(bx as i32, by as i32, 20, 20);
            fill_box(
                ctx.frame,
                bx,
                by,
                20.0,
                20.0,
                6.0,
                if hovered {
                    [45, 106, 79, 31]
                } else {
                    [255, 255, 255, 115]
                },
            );
            box_border(
                ctx.frame,
                bx,
                by,
                20.0,
                20.0,
                6.0,
                if hovered {
                    [45, 106, 79, 89]
                } else {
                    [26, 35, 50, 26]
                },
                false,
            );
            paint_external_link(ctx.frame, bx.round() as i32, by.round() as i32, ACCENT);
            ctx.board.push_hit(Hit {
                x: bx as i32,
                y: by as i32,
                w: 20,
                h: 20,
                action: Action::OpenUrl(s.app_url.clone()),
            });
        }
    }

    // ── .mc-list
    let list_top = stats_top + stats_h + 5.0;
    if issues.is_empty() {
        txt(
            ctx.frame,
            cx,
            list_top,
            cw,
            "暂无进行中的 issue",
            [26, 35, 50, 140],
            10.0,
            400,
            FACE_UI,
            A_LEFT,
            0.0,
            None,
        );
    } else {
        let mut iy = list_top;
        let st_lh = lh_of(ctx.frame, 7.0, FACE_UI);
        let st_h = st_lh + 2.0;
        let who_lh = lh_of(ctx.frame, 9.0, FACE_UI);
        for issue in &issues {
            let hovered = ctx
                .board
                .hovering(x as i32, iy as i32, w as i32, row_lh as i32);
            if hovered {
                fill_box(
                    ctx.frame,
                    cx - 3.0,
                    iy - 2.0,
                    cw + 6.0,
                    row_lh + 4.0,
                    4.0,
                    [45, 106, 79, 26],
                );
            }
            let (bg, fg) = match issue.st.to_lowercase().as_str() {
                "doing" => ([45, 106, 79, 38], ACCENT),
                "review" => ([59, 130, 246, 31], [37, 99, 235, 255]),
                "inbox" => ([245, 158, 11, 38], [180, 83, 9, 255]),
                _ => ([26, 35, 50, 31], INK_SOFT),
            };
            let st = issue.st.to_uppercase();
            let st_tw = measure_f(ctx.frame, &st, 7.0, 700, FACE_UI, 0.04);
            let st_w = st_tw + 8.0;
            let st_top = iy + (row_lh - st_h) * 0.5;
            fill_box(ctx.frame, cx, st_top, st_w, st_h, 3.0, bg);
            txt(
                ctx.frame,
                cx + 4.0,
                st_top + 1.0,
                st_tw + 2.0,
                &st,
                fg,
                7.0,
                700,
                FACE_UI,
                A_LEFT,
                0.04,
                None,
            );
            let who_w = measure_f(ctx.frame, &issue.who, 9.0, 400, FACE_UI, 0.0);
            let title_x = cx + st_w + 6.0;
            let who_x = cx + cw - who_w;
            let title_w = (who_x - 6.0 - title_x).max(12.0);
            txt(
                ctx.frame,
                title_x,
                iy,
                title_w,
                &issue.title,
                if hovered { ACCENT } else { INK },
                10.0,
                400,
                FACE_UI,
                A_LEFT,
                0.0,
                None,
            );
            let who_top = iy + (row_lh - who_lh) * 0.5;
            txt(
                ctx.frame,
                who_x,
                who_top,
                who_w,
                &issue.who,
                [26, 35, 50, 140],
                9.0,
                400,
                FACE_UI,
                A_LEFT,
                0.0,
                None,
            );
            if let Some(s) = snap {
                if !s.app_url.is_empty() && !issue.id.is_empty() {
                    let url = format!("{}/issues/{}", s.app_url.trim_end_matches('/'), issue.id);
                    ctx.board.push_hit(Hit {
                        x: x as i32,
                        y: iy as i32,
                        w: w as i32,
                        h: row_lh as i32,
                        action: Action::OpenUrl(url),
                    });
                }
            }
            iy += row_lh + 3.0;
        }
    }

    // ── .mc-foot
    let foot_top = list_top + list_h + 4.0;
    let foot_baseline = foot_top + base_of(ctx.frame, 9.0, FACE_UI, None);
    let live_on = matches!(snap, Some(s) if s.runtime_online);
    let live_s = match snap {
        Some(s) if s.runtime_online => "runtime online",
        Some(_) => "runtime offline",
        None => "runtime …",
    };
    let xh9 = x_height_css(ctx.frame, 9.0, FACE_UI);
    let dot_cy = foot_baseline - xh9 * 0.5;
    fill_box(
        ctx.frame,
        cx,
        dot_cy - 2.5,
        5.0,
        5.0,
        2.5,
        if live_on {
            ACCENT
        } else {
            [148, 163, 184, 255]
        },
    );
    txt_base(
        ctx.frame,
        cx + 9.0,
        (cw - 9.0).max(24.0),
        foot_baseline,
        live_s,
        [107, 122, 140, 255],
        9.0,
        400,
        FACE_UI,
        A_LEFT,
        0.0,
    );
    if snap.is_some() {
        let mut hint = cache_sync_hint("multica-cache.json");
        if hint.is_empty() {
            hint = "本地实例".into();
        }
        txt_base(
            ctx.frame,
            cx,
            cw,
            foot_baseline,
            &hint,
            [107, 122, 140, 255],
            9.0,
            400,
            FACE_UI,
            A_RIGHT,
            0.0,
        );
    }
    if !issues.is_empty() {
        if let Some(s) = snap {
            if !s.app_url.is_empty() {
                // row links already pushed above
            }
        }
    }
    y + box_h + 7.0
}
