//! GitHub card.
#![cfg(windows)]

use super::*;

pub(crate) fn paint_github(ctx: &mut PaintCtx<'_>, x: f32, y: f32, w: f32) -> f32 {
    let github = ctx.data.github.clone();
    let snap = github.as_ref();
    let name = snap
        .map(|s| {
            if !s.name.is_empty() {
                s.name.clone()
            } else {
                s.login.clone()
            }
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "…".into());
    let login = snap.map(|s| s.login.clone()).unwrap_or_default();
    let handle = if login.is_empty() {
        "@…".into()
    } else {
        format!("@{login}")
    };
    let bio = snap
        .map(|s| {
            if s.bio.is_empty() {
                "—".into()
            } else {
                s.bio.clone()
            }
        })
        .unwrap_or_else(|| "加载 GitHub…".into());
    let letter = name
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .to_string();
    let b = bp(ctx.frame);
    let clip = ctx.board.paint_clip;

    // ── .profile: flex align-items center; height driven by .stats (33px)
    // Chromium lays the profile box out at 32.99 CSS (stats line boxes).
    let profile_h = layout::PROFILE_H;
    if section_visible(clip, layout::profile_rect(x, y, w)) {
        let stats_w = {
            let streak_s = snap
                .map(|s| s.streak.to_string())
                .unwrap_or_else(|| "—".into());
            let sw = measure_f(ctx.frame, &streak_s, 14.0, 500, FACE_MONO, 0.0);
            let dw = measure_f(ctx.frame, "day streak", 8.0, 400, FACE_UI, 0.0);
            sw.max(dw)
        };
        let name_lh = lh_of(ctx.frame, 12.0, FACE_UI);
        let bio_lh = lh_of(ctx.frame, 10.0, FACE_UI);
        let ptxt_h = name_lh + 1.0 + bio_lh;
        let ptxt_top = y + (profile_h - ptxt_h) * 0.5;
        let name_x = x + 36.0; // avatar 28 + gap 8

        // avatar (28 CSS, centered in profile)
        let av = tok("avatar", 28) as f32;
        let av_y = y + (profile_h - av) * 0.5;
        fill_box(ctx.frame, x, av_y, av, av, av * 0.5, ACCENT);
        if let Some(pic) = ctx.data.avatar.as_ref() {
            let key = format!(
                "avatar:{:p}:{:x}:{:x}",
                Arc::as_ptr(pic),
                pic.width(),
                sample_hash(pic)
            );
            blit_fit_f_cached(ctx.frame, &key, pic, x, av_y, av, av, av * 0.5);
        } else {
            let ab = av_y + av * 0.5 + base_of(ctx.frame, 11.0, FACE_UI, None)
                - lh_of(ctx.frame, 11.0, FACE_UI) * 0.5;
            txt_base(
                ctx.frame,
                x,
                av,
                ab,
                &letter,
                [255, 255, 255, 255],
                11.0,
                600,
                FACE_UI,
                A_CENTER,
                0.0,
            );
        }
        stroke_inside_round_rect_f(
            ctx.frame,
            x,
            av_y,
            av,
            av,
            av * 0.5,
            2.0 * b,
            [255, 255, 255, 128],
            false,
        );

        // name + handle (baseline aligned, gap 6)
        let name_w = measure_f(ctx.frame, &name, 12.0, 600, FACE_UI, 0.0);
        let name_baseline = ptxt_top + base_of(ctx.frame, 12.0, FACE_UI, None);
        txt(
            ctx.frame,
            name_x,
            ptxt_top,
            name_w + 4.0,
            &name,
            INK,
            12.0,
            600,
            FACE_UI,
            A_LEFT,
            0.0,
            None,
        );
        let stats_x = x + w - stats_w;
        let handle_x = name_x + name_w + 6.0;
        let handle_w = (stats_x - 8.0 - handle_x).max(16.0);
        txt_base(
            ctx.frame,
            handle_x,
            handle_w,
            name_baseline,
            &handle,
            INK_SOFT,
            10.0,
            400,
            FACE_MONO,
            A_LEFT,
            0.0,
        );

        // bio
        let bio_top = ptxt_top + name_lh + 1.0;
        txt(
            ctx.frame,
            name_x,
            bio_top,
            (stats_x - 8.0 - name_x).max(24.0),
            &bio,
            [90, 104, 120, 255],
            10.0,
            400,
            FACE_UI,
            A_LEFT,
            0.0,
            None,
        );

        // stats: b (14/500 mono, lh 1.1) + span (8px in 16px/1.1 strut line box)
        let streak_s = snap
            .map(|s| s.streak.to_string())
            .unwrap_or_else(|| "—".into());
        let b_lh = 14.0 * 1.1;
        txt(
            ctx.frame,
            stats_x,
            y,
            stats_w,
            &streak_s,
            ACCENT,
            14.0,
            500,
            FACE_MONO,
            A_RIGHT,
            0.0,
            Some(b_lh),
        );
        let span_line_top = y + b_lh;
        let span_baseline = span_line_top + base_of(ctx.frame, 16.0, FACE_UI, Some(16.0 * 1.1));
        txt_base(
            ctx.frame,
            stats_x,
            stats_w,
            span_baseline,
            "day streak",
            [107, 122, 140, 255],
            8.0,
            400,
            FACE_UI,
            A_RIGHT,
            0.0,
        );

        if !login.is_empty() {
            ctx.board.push_hit(Hit {
                x: x as i32,
                y: y as i32,
                w: w as i32,
                h: 33,
                action: Action::OpenUrl(format!("https://github.com/{login}")),
            });
        }
    }

    // ── .row-clock-wall: align-items center, gap 10, margin-bottom 8
    let row_top = y + profile_h + 8.0;
    let clock_w = layout::CLOCK_W;
    let clock_time_px = tok("clock.timeFont", 24) as f32;
    let date_px = tok("clock.dateFont", 8) as f32;
    let date_lh = lh_of(ctx.frame, date_px, FACE_UI);
    let streak_lh = lh_of(ctx.frame, 9.0, FACE_UI);
    let clock_h = clock_time_px + 3.0 + date_lh + 3.0 + streak_lh;
    let wall_meta_lh = lh_of(ctx.frame, 16.0, FACE_UI); // 16px strut, line-height normal
    let _cell = crate::ux_css::token("contrib.cell", 5.0);
    let _cgap = crate::ux_css::token("contrib.gap", 1.5);
    // Measured .grid height in Chromium (7*5 + 6*1.5 rounds to 43.96 CSS).
    let grid_h = 43.96f32;
    let wall_h = wall_meta_lh + 4.0 + grid_h;
    let row_h = clock_h.max(wall_h);
    let clock_top = row_top + (row_h - clock_h) * 0.5;
    let wall_x = x + clock_w + layout::CLOCK_WALL_GAP;
    let wall_w = w - clock_w - layout::CLOCK_WALL_GAP;
    ctx.board.clock_rect = Some(layout::clock_rect(x, y, row_h));

    if section_visible(clip, layout::clock_rect(x, y, row_h)) {
        // clock time: Cascadia Mono 24/500, tracking -0.06em, line-height 1
        let now = Local::now();
        let time = format!("{:02}:{:02}", now.hour(), now.minute());
        txt(
            ctx.frame,
            x,
            clock_top,
            clock_w,
            &time,
            INK,
            clock_time_px,
            500,
            FACE_MONO,
            A_LEFT,
            -0.06,
            Some(clock_time_px),
        );
        // date: 8/500 Segoe, tracking 0.1em, uppercase; margin-top 3
        let date = format!(
            "{} · {} {}",
            DAYS[now.weekday().num_days_from_sunday() as usize],
            MONTHS[now.month0() as usize],
            now.day()
        );
        let date_top = clock_top + clock_time_px + 3.0;
        txt(
            ctx.frame,
            x,
            date_top,
            clock_w + 12.0,
            &date,
            INK_SOFT,
            date_px,
            500,
            FACE_UI,
            A_LEFT,
            0.1,
            None,
        );
        // streak: 今年 <strong>N</strong>; strong is UA bold mono, baseline aligned
        let streak_top = date_top + date_lh + 3.0;
        txt(
            ctx.frame, x, streak_top, 80.0, "今年 ", INK_SOFT, 9.0, 400, FACE_UI, A_LEFT, 0.0, None,
        );
        let year = snap
            .map(|s| s.year_total.to_string())
            .unwrap_or_else(|| "—".into());
        let year_x = x + measure_f(ctx.frame, "今年 ", 9.0, 400, FACE_UI, 0.0);
        let streak_baseline = streak_top + base_of(ctx.frame, 9.0, FACE_UI, None);
        txt_base(
            ctx.frame,
            year_x,
            52.0,
            streak_baseline,
            &year,
            ACCENT,
            9.0,
            700,
            FACE_MONO,
            A_LEFT,
            0.0,
        );
    }

    if section_visible(clip, layout::wall_rect(x, y, w, row_h)) {
        // wall-meta: two spans sharing the 16px strut baseline; no literal space, span1
        // carries its trailing letter-spacing before span2 starts.
        let wall_baseline = row_top + asc_css(ctx.frame, 16.0, FACE_UI);
        let contrib_l = "CONTRIBUTIONS";
        let contrib_w = measure_f(ctx.frame, contrib_l, 8.0, 600, FACE_UI, 0.1);
        txt_base(
            ctx.frame,
            wall_x,
            contrib_w + 2.0,
            wall_baseline,
            contrib_l,
            INK_SOFT,
            8.0,
            600,
            FACE_UI,
            A_LEFT,
            0.1,
        );
        let hint = cache_sync_hint("github-cache.json");
        if !hint.is_empty() {
            let hx = wall_x + contrib_w;
            txt_base(
                ctx.frame,
                hx,
                (wall_x + wall_w - hx).max(8.0),
                wall_baseline,
                &hint,
                INK_SOFT,
                8.0,
                600,
                FACE_UI,
                A_LEFT,
                0.1,
            );
        }
        let grid_top = row_top + wall_meta_lh + 4.0;
        if !login.is_empty() {
            ctx.board.push_hit(Hit {
                x: wall_x as i32,
                y: row_top as i32,
                w: wall_w as i32,
                h: row_h as i32,
                action: Action::OpenUrl(format!("https://github.com/{login}")),
            });
        }
        if let Some(s) = snap {
            contrib::paint_contrib(ctx, wall_x, grid_top, wall_w, s);
        }
    }
    let pinned_top = row_top + row_h + 8.0;
    if section_visible(clip, layout::rest_rect(x, y, w, row_h)) {
        let pins_h = pins::paint_github_pins(ctx, snap, x, w, pinned_top);
        let label_lh = lh_of(ctx.frame, 8.0, FACE_UI);
        let pins_top = pinned_top + label_lh + 4.0;
        return langs::paint_github_langs(ctx, snap, x, w, pins_top + pins_h + 7.0);
    }
    ctx.board
        .left_boxes
        .iter()
        .find(|(id, _, _)| id == "github")
        .map(|(_, _, b)| *b)
        .unwrap_or(pinned_top)
}

mod contrib;
mod langs;
pub(crate) mod layout;
mod pins;
