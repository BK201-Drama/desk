#![cfg(windows)]

use super::*;

pub(crate) fn tb_pt(bx: i32, by: i32, btn: i32, vx: f32, vy: f32) -> (f32, f32) {
    let size = 13.0;
    let s = size / 16.0;
    let ox = bx as f32 + (btn as f32 - size) / 2.0;
    let oy = by as f32 + (btn as f32 - size) / 2.0;
    (ox + vx * s, oy + vy * s)
}

pub(crate) fn paint_tb_search(img: &mut Frame, bx: i32, by: i32, btn: i32, ink: [u8; 4]) {
    let s = 13.0 / 16.0;
    let stroke = 1.6 * s;
    let (cx, cy) = tb_pt(bx, by, btn, 6.5, 6.5);
    stroke_ellipse(img, cx, cy, 4.2 * s, 4.2 * s, stroke, ink);
    let (x0, y0) = tb_pt(bx, by, btn, 9.8, 9.8);
    let (x1, y1) = tb_pt(bx, by, btn, 13.2, 13.2);
    stroke_line(img, x0, y0, x1, y1, stroke, ink);
}

/// `M8 2.2v5.2` + `M5.05 4.35a4.2 4.2 0 1 0 5.9 0` — stroke 1.6, open ring + stem.
pub(crate) fn paint_tb_power(img: &mut Frame, bx: i32, by: i32, btn: i32, ink: [u8; 4]) {
    let s = 13.0 / 16.0;
    let stroke = 1.6 * s;
    let (x0, y0) = tb_pt(bx, by, btn, 8.0, 2.2);
    let (x1, y1) = tb_pt(bx, by, btn, 8.0, 7.4);
    stroke_line(img, x0, y0, x1, y1, stroke, ink);
    let (cx, cy, a0, delta) = svg_arc(5.05, 4.35, 10.95, 4.35, 4.2, true, false);
    let (scx, scy) = tb_pt(bx, by, btn, cx, cy);
    stroke_arc_f(img, scx, scy, 4.2 * s, a0, a0 + delta, stroke, ink);
}

/// `M4.2 6.2A4.2 4.2 0 1 1 3.8 9` + `M4.2 3.2v3.2H7.4` — counter-clockwise arc + corner arrow.
pub(crate) fn paint_tb_undo(img: &mut Frame, bx: i32, by: i32, btn: i32, ink: [u8; 4]) {
    let s = 13.0 / 16.0;
    let stroke = 1.6 * s;
    let (cx, cy, a0, delta) = svg_arc(4.2, 6.2, 3.8, 9.0, 4.2, true, true);
    let (scx, scy) = tb_pt(bx, by, btn, cx, cy);
    stroke_arc_f(img, scx, scy, 4.2 * s, a0, a0 + delta, stroke, ink);
    let (ax, ay) = tb_pt(bx, by, btn, 4.2, 3.2);
    let (mx, my) = tb_pt(bx, by, btn, 4.2, 6.4);
    let (rx, ry) = tb_pt(bx, by, btn, 7.4, 6.4);
    stroke_path_f(img, &[[ax, ay], [mx, my], [rx, ry]], stroke, ink);
}

/// `M3 4.5h10 M3 8h7 M3 11.5h10` — stroke 1.5, middle line shorter.
pub(crate) fn paint_tb_menu(img: &mut Frame, bx: i32, by: i32, btn: i32, ink: [u8; 4]) {
    let s = 13.0 / 16.0;
    let stroke = 1.5 * s;
    for (y0, x1) in [(4.5, 13.0), (8.0, 10.0), (11.5, 13.0)] {
        let (sx, sy) = tb_pt(bx, by, btn, 3.0, y0);
        let (ex, ey) = tb_pt(bx, by, btn, x1, y0);
        stroke_line(img, sx, sy, ex, ey, stroke, ink);
    }
}

/// 5px round-join chevron. CSS box is 7px with `d="M1.7 3 4 5.4 6.3 3"` in
/// an 8×8 viewBox; the old 1.2-stroke polyline read as a chunky V.
pub(crate) fn paint_caret_f(img: &mut Frame, x: f32, y: f32, closed: bool, ink: [u8; 4]) {
    let s = 5.0 / 8.0;
    let pts: [[f32; 2]; 3] = if closed {
        // rotate -90° around (4,4): (x,y) → (y, 8-x)
        [
            [x + 3.0 * s, y + 6.3 * s],
            [x + 5.4 * s, y + 4.0 * s],
            [x + 3.0 * s, y + 1.7 * s],
        ]
    } else {
        [
            [x + 1.7 * s, y + 3.0 * s],
            [x + 4.0 * s, y + 5.4 * s],
            [x + 6.3 * s, y + 3.0 * s],
        ]
    };
    stroke_path_f(img, &pts, 0.85, ink);
}

pub(crate) fn dashed_hline(img: &mut Frame, x: f32, y: f32, w: f32, th: f32, color: [u8; 4]) {
    let dash = 3.0f32;
    let gap = 2.0f32;
    let mut cx = x;
    while cx < x + w {
        let dw = (x + w - cx).min(dash);
        fill_box(img, cx, y, dw, th, 0.0, color);
        cx += dash + gap;
    }
}

pub(crate) fn paint_lines(
    img: &mut Frame,
    x: f32,
    y: f32,
    w: f32,
    lines: &[String],
    line_h: f32,
    px: f32,
    weight: i32,
    face: u8,
    tracking_em: f32,
    color: [u8; 4],
) {
    for (i, line) in lines.iter().enumerate() {
        txt(
            img,
            x,
            y + i as f32 * line_h,
            w,
            line,
            color,
            px,
            weight,
            face,
            A_LEFT,
            tracking_em,
            Some(line_h),
        );
    }
}

#[derive(Clone, Copy)]
pub(crate) enum QqIcon {
    Prev,
    Next,
    Play,
    Pause,
}

/// QQ music control glyphs: SVG viewBox 24 scaled to 11px (side) / 10px (play).
pub(crate) fn paint_qq_icon(
    img: &mut Frame,
    icon: QqIcon,
    bx: f32,
    by: f32,
    btn: f32,
    svg: f32,
    ink: [u8; 4],
) {
    let ox = bx + (btn - svg) * 0.5;
    let oy = by + (btn - svg) * 0.5;
    let s = svg / 24.0;
    let p = |vx: f32, vy: f32| [ox + vx * s, oy + vy * s];
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| -> [[f32; 2]; 4] {
        [p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)]
    };
    match icon {
        QqIcon::Prev => {
            fill_polygon(img, &rect(6.0, 6.0, 8.0, 18.0), ink);
            fill_polygon(img, &[p(9.5, 12.0), p(18.0, 6.0), p(18.0, 18.0)], ink);
        }
        QqIcon::Next => {
            fill_polygon(img, &rect(16.0, 6.0, 18.0, 18.0), ink);
            fill_polygon(img, &[p(6.0, 6.0), p(6.0, 18.0), p(14.5, 12.0)], ink);
        }
        QqIcon::Play => {
            fill_polygon(img, &[p(8.0, 5.0), p(8.0, 19.0), p(19.0, 12.0)], ink);
        }
        QqIcon::Pause => {
            fill_polygon(img, &rect(6.0, 5.0, 10.0, 19.0), ink);
            fill_polygon(img, &rect(14.0, 5.0, 18.0, 19.0), ink);
        }
    }
}

/// CSS `linear-gradient(160deg, rgba(45,106,79,0.2), rgba(26,35,50,0.08))` for .qqm-art.
pub(crate) fn music_art_gradient() -> &'static RgbaImage {
    static GRAD: std::sync::OnceLock<RgbaImage> = std::sync::OnceLock::new();
    GRAD.get_or_init(|| {
        let n = 96u32;
        let mut img = RgbaImage::new(n, n);
        let ang = 160.0f32.to_radians();
        let dx = ang.sin();
        let dy = -ang.cos();
        let half = ((dx * n as f32).abs() + (dy * n as f32).abs()) * 0.5;
        let a = [45.0f32, 106.0, 79.0, 51.0];
        let b = [26.0f32, 35.0, 50.0, 20.0];
        let cx = n as f32 * 0.5;
        let cy = n as f32 * 0.5;
        for yy in 0..n {
            for xx in 0..n {
                let t = (((xx as f32 + 0.5 - cx) * dx + (yy as f32 + 0.5 - cy) * dy) / half)
                    .clamp(0.0, 1.0);
                let mut px = [0u8; 4];
                for i in 0..4 {
                    px[i] = (a[i] + (b[i] - a[i]) * t).round() as u8;
                }
                img.put_pixel(xx, yy, image::Rgba(px));
            }
        }
        img
    })
}

pub(crate) fn paint_external_link(img: &mut Frame, bx: i32, by: i32, ink: [u8; 4]) {
    let s = 11.0 / 16.0;
    let ox = bx as f32 + (20.0 - 11.0) / 2.0;
    let oy = by as f32 + (20.0 - 11.0) / 2.0;
    let p = |x: f32, y: f32| [ox + x * s, oy + y * s];
    stroke_lines(
        img,
        &[
            p(6.5, 3.5),
            p(4.2, 3.5),
            p(3.0, 4.7),
            p(3.0, 11.8),
            p(4.2, 13.0),
            p(11.3, 13.0),
            p(12.5, 11.8),
            p(12.5, 9.5),
        ],
        1.2,
        ink,
    );
    stroke_lines(img, &[p(9.0, 3.5), p(12.5, 3.5), p(12.5, 7.0)], 1.2, ink);
    stroke_line(
        img,
        p(12.5, 3.5)[0],
        p(12.5, 3.5)[1],
        p(8.0, 8.0)[0],
        p(8.0, 8.0)[1],
        1.2,
        ink,
    );
}

pub(crate) fn paint_switch(img: &mut Frame, x: i32, y: i32, on: bool) {
    let bg = if on { ACCENT } else { [26, 35, 50, 46] };
    fill_round_rect(img, x, y, 34, 20, 10, bg);
    let kx = if on { x + 16 } else { x + 2 };
    fill_round_rect(img, kx, y + 2, 16, 16, 8, [255, 255, 255, 255]);
}
