//! QQ music card.
#![cfg(windows)]

use super::*;

pub(crate) fn paint_music(ctx: &mut PaintCtx<'_>, x: f32, y: f32, w: f32) -> f32 {
    let b = bp(ctx.frame);
    let margin_top = 6.0f32;
    let card_y = y + margin_top;
    let art = tok("qqm.art", 44) as f32;
    let pad_y = tok("qqm.padY", 5) as f32;
    let pad_x = tok("qqm.padX", 6) as f32;
    let card_h = b * 2.0 + pad_y * 2.0 + art;
    let (title, artist, playing) = match ctx.data.music.as_ref() {
        Some(m) if m.active => (
            if m.title.is_empty() {
                "未知曲目".into()
            } else {
                m.title.clone()
            },
            if m.artist.is_empty() {
                if m.album.is_empty() {
                    "QQ 音乐".into()
                } else {
                    m.album.clone()
                }
            } else {
                m.artist.clone()
            },
            m.status == "playing",
        ),
        Some(m) => (
            "未在播放".into(),
            if m.hint.is_empty() {
                "连接 QQ 音乐中…".into()
            } else {
                m.hint.clone()
            },
            false,
        ),
        None => (
            "未在播放".into(),
            "在 QQ 音乐里点播放，这里会显示曲目".into(),
            false,
        ),
    };
    let (card_bg, card_border) = if playing {
        ([45, 106, 79, 20], [45, 106, 79, 51])
    } else {
        ([255, 255, 255, 56], [26, 35, 50, 20])
    };
    fill_box(ctx.frame, x, card_y, w, card_h, 12.0, card_bg);
    box_border(ctx.frame, x, card_y, w, card_h, 12.0, card_border, false);
    let content_x = x + b + pad_x;
    let content_y = card_y + b + pad_y;
    // .qqm-art: 44×44, radius 9; CSS gradient fallback + box-shadow ring.
    if let Some(pic) = ctx.data.music_art.as_ref() {
        let key = format!(
            "music_art:{:p}:{:x}:{:x}",
            Arc::as_ptr(pic),
            pic.width(),
            sample_hash(pic)
        );
        blit_fit_f_cached(ctx.frame, &key, pic, content_x, content_y, art, art, 9.0);
    } else {
        let grad = music_art_gradient();
        blit_fit_f_cached(
            ctx.frame,
            "music_grad",
            grad,
            content_x,
            content_y,
            art,
            art,
            9.0,
        );
        txt_vc(
            ctx.frame,
            content_x,
            content_y - 0.9,
            art,
            art,
            "♪",
            [45, 106, 79, 128],
            14.0,
            400,
            FACE_SYMBOL,
            A_CENTER,
            0.0,
        );
    }
    let art_hover =
        ctx.board
            .pointer_in(content_x as i32, content_y as i32, art as i32, art as i32);
    box_border(
        ctx.frame,
        content_x,
        content_y,
        art,
        art,
        9.0,
        if art_hover {
            [45, 106, 79, 71]
        } else {
            [26, 35, 50, 15]
        },
        false,
    );

    // .qqm-transport: inline-flex, padding 2px, gap 0, border 1px.
    let play = tok("qqm.play", 26) as f32;
    let ctrl = tok("qqm.ctrl", 24) as f32;
    let tr_h = play + 4.0 + b * 2.0;
    let tr_w = ctrl * 2.0 + play + 4.0 + b * 2.0;
    let tx = x + w - b - pad_x - tr_w;
    let ty = content_y + (art - tr_h) * 0.5;
    fill_box(ctx.frame, tx, ty, tr_w, tr_h, tr_h * 0.5, [26, 35, 50, 15]);
    box_border(
        ctx.frame,
        tx,
        ty,
        tr_w,
        tr_h,
        tr_h * 0.5,
        [26, 35, 50, 13],
        false,
    );
    let inner_y = ty + b + 2.0;
    let prev_x = tx + b + 2.0;
    let play_x = prev_x + ctrl;
    let next_x = play_x + play;
    let side_y = inner_y + (play - ctrl) * 0.5;

    let prev_hover = ctx
        .board
        .pointer_in(prev_x as i32, side_y as i32, ctrl as i32, ctrl as i32);
    if prev_hover {
        fill_box(
            ctx.frame,
            prev_x,
            side_y,
            ctrl,
            ctrl,
            ctrl * 0.5,
            [255, 255, 255, 140],
        );
    }
    let side_ink = if prev_hover { INK } else { INK_SOFT };
    paint_qq_icon(
        ctx.frame,
        QqIcon::Prev,
        prev_x,
        side_y,
        ctrl,
        11.0,
        side_ink,
    );

    let play_hover = ctx
        .board
        .pointer_in(play_x as i32, inner_y as i32, play as i32, play as i32);
    // box-shadow: 0 2px 6px rgba(45,106,79,0.25) — soft stack, no blur filter available.
    for k in 0..4 {
        let pad = 1.5 + k as f32 * 1.6;
        fill_box(
            ctx.frame,
            play_x - pad,
            inner_y + 2.0 - pad,
            play + pad * 2.0,
            play + pad * 2.0,
            (play + pad * 2.0) * 0.5,
            [45, 106, 79, 7],
        );
    }
    let play_c = if playing {
        [27, 67, 50, 255]
    } else if play_hover {
        [36, 90, 67, 255]
    } else {
        ACCENT
    };
    fill_box(ctx.frame, play_x, inner_y, play, play, play * 0.5, play_c);
    paint_qq_icon(
        ctx.frame,
        if playing { QqIcon::Pause } else { QqIcon::Play },
        play_x,
        inner_y,
        play,
        10.0,
        [248, 250, 252, 255],
    );

    let next_hover = ctx
        .board
        .pointer_in(next_x as i32, side_y as i32, ctrl as i32, ctrl as i32);
    if next_hover {
        fill_box(
            ctx.frame,
            next_x,
            side_y,
            ctrl,
            ctrl,
            ctrl * 0.5,
            [255, 255, 255, 140],
        );
    }
    let next_ink = if next_hover { INK } else { INK_SOFT };
    paint_qq_icon(
        ctx.frame,
        QqIcon::Next,
        next_x,
        side_y,
        ctrl,
        11.0,
        next_ink,
    );

    // title / artist: grid col 2, rows 1fr/1fr with 2px row-gap.
    let title_x = content_x + art + 8.0;
    let mid_w = (tx - 8.0 - title_x).max(24.0);
    let title_lh = 12.0 * 1.15;
    let artist_lh = 10.0 * 1.15;
    let row_h = (art - 2.0) * 0.5;
    let title_top = content_y + row_h - title_lh;
    let artist_top = content_y + row_h + 2.0;
    txt(
        ctx.frame,
        title_x,
        title_top,
        mid_w,
        &title,
        INK,
        12.0,
        600,
        FACE_UI,
        A_LEFT,
        -0.01,
        Some(title_lh),
    );
    txt(
        ctx.frame,
        title_x,
        artist_top,
        mid_w,
        &artist,
        [61, 74, 92, 191],
        10.0,
        400,
        FACE_UI,
        A_LEFT,
        0.0,
        Some(artist_lh),
    );
    ctx.board.push_hit(Hit {
        x: content_x as i32,
        y: content_y as i32,
        w: art as i32,
        h: art as i32,
        action: Action::MusicLaunch,
    });
    ctx.board.push_hit(Hit {
        x: prev_x as i32,
        y: side_y as i32,
        w: ctrl as i32,
        h: ctrl as i32,
        action: Action::MusicPrev,
    });
    ctx.board.push_hit(Hit {
        x: play_x as i32,
        y: inner_y as i32,
        w: play as i32,
        h: play as i32,
        action: Action::MusicToggle,
    });
    ctx.board.push_hit(Hit {
        x: next_x as i32,
        y: side_y as i32,
        w: ctrl as i32,
        h: ctrl as i32,
        action: Action::MusicNext,
    });
    y + margin_top + card_h
}
