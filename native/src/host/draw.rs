//! Paint helpers over Direct2D Frame. Coordinates are CSS px.

#![cfg(windows)]

use super::d2d::Frame;
use image::RgbaImage;

pub const FACE_UI: u8 = 0;
pub const FACE_MONO: u8 = 1;
pub const FACE_CODE: u8 = 2;
pub const FACE_SYMBOL: u8 = 3;

pub const INK: [u8; 4] = [0x1a, 0x23, 0x32, 255];
pub const INK_SOFT: [u8; 4] = [0x3d, 0x4a, 0x5c, 255];
pub const ACCENT: [u8; 4] = [0x2d, 0x6a, 0x4f, 255];
pub const GLASS: [u8; 4] = [248, 250, 252, 184];
pub const MIST: [u8; 4] = [255, 255, 255, 102];
pub const CARD: [u8; 4] = [255, 255, 255, 107];
/// `#slot-right { background: rgba(255,255,255,0.22) }`.
/// Do not stack `.pane-fences` 0.22 on top — that veil is the same column
/// in Chromium's captured computed style (`layout.json` bg 0.22). Stacking
/// 0.39 over already-baked 0.72 frost turns the pane into plastic white.
pub const RIGHT_BG: [u8; 4] = [255, 255, 255, 56];

pub fn push_clip(frame: &Frame, x: f32, y: f32, w: f32, h: f32) {
    frame.push_clip(x, y, w, h);
}

pub fn pop_clip(frame: &Frame) {
    frame.pop_clip();
}

pub fn fill_rect(frame: &mut Frame, x: i32, y: i32, w: i32, h: i32, c: [u8; 4]) {
    frame.fill_rect(x, y, w, h, c);
}

pub fn fill_round_rect(frame: &mut Frame, x: i32, y: i32, w: i32, h: i32, r: i32, c: [u8; 4]) {
    frame.fill_round_rect(x, y, w, h, r, c);
}

pub fn fill_round_rect_f(frame: &mut Frame, x: f32, y: f32, w: f32, h: f32, r: f32, c: [u8; 4]) {
    frame.fill_round_rect_f(x, y, w, h, r, c);
}

pub fn stroke_round_rect(frame: &mut Frame, x: i32, y: i32, w: i32, h: i32, r: i32, c: [u8; 4]) {
    frame.stroke_round_rect(x, y, w, h, r, c);
}

pub fn stroke_round_rect_w(
    frame: &mut Frame,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    r: i32,
    thickness: i32,
    c: [u8; 4],
) {
    frame.stroke_round_rect_w(x, y, w, h, r, thickness, c);
}

#[allow(clippy::too_many_arguments)]
pub fn stroke_inside_round_rect_f(
    frame: &Frame,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    thickness: f32,
    c: [u8; 4],
    dashed: bool,
) {
    frame.stroke_inside_round_rect_f(x, y, w, h, r, thickness, c, dashed);
}

#[allow(clippy::too_many_arguments)]
pub fn fill_ring_f(
    frame: &mut Frame,
    cx: f32,
    cy: f32,
    r_outer: f32,
    r_inner: f32,
    start: f32,
    sweep: f32,
    c: [u8; 4],
) {
    frame.fill_ring_f(cx, cy, r_outer, r_inner, start, sweep, c);
}

pub fn stroke_round_rect_dashed(
    frame: &mut Frame,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    r: i32,
    c: [u8; 4],
) {
    frame.stroke_round_rect_dashed(x, y, w, h, r, c);
}

pub fn punch_round_alpha(frame: &mut Frame, r: i32) {
    frame.punch_round_alpha(r);
}

pub fn force_opaque_interior(frame: &mut Frame) {
    frame.force_opaque_interior();
}

pub fn fill_ring(
    frame: &mut Frame,
    cx: i32,
    cy: i32,
    r_outer: i32,
    r_inner: i32,
    start: f32,
    sweep: f32,
    c: [u8; 4],
) {
    frame.fill_ring(cx, cy, r_outer, r_inner, start, sweep, c);
}

pub fn stroke_polyline_f(frame: &mut Frame, pts: &[[f32; 2]], thickness: f32, c: [u8; 4]) {
    frame.stroke_polyline_f(pts, thickness, c);
}

pub fn stroke_path_f(frame: &mut Frame, pts: &[[f32; 2]], thickness: f32, c: [u8; 4]) {
    frame.stroke_path_f(pts, thickness, c);
}

#[allow(clippy::too_many_arguments)]
pub fn stroke_arc_f(
    frame: &mut Frame,
    cx: f32,
    cy: f32,
    r: f32,
    a0: f32,
    a1: f32,
    thickness: f32,
    c: [u8; 4],
) {
    frame.stroke_arc_f(cx, cy, r, a0, a1, thickness, c);
}

#[allow(clippy::too_many_arguments)]
pub fn stroke_arc_butt_f(
    frame: &mut Frame,
    cx: f32,
    cy: f32,
    r: f32,
    a0: f32,
    a1: f32,
    thickness: f32,
    c: [u8; 4],
) {
    frame.stroke_arc_butt_f(cx, cy, r, a0, a1, thickness, c);
}

pub fn fill_polygon(frame: &mut Frame, pts: &[[f32; 2]], c: [u8; 4]) {
    frame.fill_polygon(pts, c);
}

pub fn fill_triangle(frame: &mut Frame, cx: i32, cy: i32, w: i32, h: i32, dir: i32, c: [u8; 4]) {
    frame.fill_triangle(cx, cy, w, h, dir, c);
}

pub fn blit_round(frame: &mut Frame, src: &RgbaImage, x: i32, y: i32, r: i32) {
    frame.blit_round(src, x, y, r);
}

pub fn blit_fit(frame: &mut Frame, src: &RgbaImage, x: i32, y: i32, w: i32, h: i32, r: i32) {
    frame.blit_fit(src, x, y, w, h, r);
}

pub fn blit(frame: &mut Frame, src: &RgbaImage, x: i32, y: i32) {
    frame.blit(src, x, y);
}

pub fn overlay_rgba(frame: &mut Frame, c: [u8; 4]) {
    frame.overlay(c);
}

pub fn text(
    frame: &mut Frame,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    s: &str,
    color: [u8; 4],
    px: i32,
    semibold: bool,
) {
    frame.text(x, y, w, h, s, color, px, semibold);
}

pub fn text_w(
    frame: &mut Frame,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    s: &str,
    color: [u8; 4],
    px: i32,
    weight: i32,
) {
    frame.text_w(x, y, w, h, s, color, px, weight);
}

pub fn text_mono(
    frame: &mut Frame,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    s: &str,
    color: [u8; 4],
    px: i32,
    semibold: bool,
) {
    frame.text_mono(x, y, w, h, s, color, px, semibold);
}

pub fn text_mono_w(
    frame: &mut Frame,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    s: &str,
    color: [u8; 4],
    px: i32,
    weight: i32,
) {
    frame.text_mono_w(x, y, w, h, s, color, px, weight);
}

pub fn text_center(
    frame: &mut Frame,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    s: &str,
    color: [u8; 4],
    px: i32,
    semibold: bool,
) {
    frame.text_center(x, y, w, h, s, color, px, semibold);
}

pub fn measure(frame: &mut Frame, s: &str, px: i32, weight: i32, mono: bool) -> i32 {
    frame.measure(s, px, weight, mono).ceil() as i32
}

pub fn measure_f(
    frame: &mut Frame,
    s: &str,
    px: f32,
    weight: i32,
    face: u8,
    tracking_em: f32,
) -> f32 {
    frame.measure_f_face(s, px, weight, face, tracking_em)
}

pub fn line_height_normal(frame: &Frame, px: f32, face: u8) -> f32 {
    frame.line_height_normal(px, face)
}

pub fn baseline_offset(frame: &Frame, px: f32, face: u8, line_height: Option<f32>) -> f32 {
    frame.baseline_offset(px, face, line_height)
}

pub fn asc_css(frame: &Frame, px: f32, face: u8) -> f32 {
    frame.asc_css(px, face)
}

pub fn x_height_css(frame: &Frame, px: f32, face: u8) -> f32 {
    frame.x_height_css(px, face)
}

pub fn baseline_px(frame: &mut Frame, s: &str, px: f32, weight: i32, mono: bool) -> f32 {
    frame.baseline_px(s, px, weight, mono)
}

/// CSS-px float text draw. `face`: FACE_UI / FACE_MONO / FACE_CODE.
#[allow(clippy::too_many_arguments)]
pub fn text_css(
    frame: &mut Frame,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    s: &str,
    color: [u8; 4],
    px: f32,
    weight: i32,
    face: u8,
    center: bool,
    tracking_em: f32,
) {
    frame.text_f(x, y, w, h, s, color, px, weight, face, center, tracking_em);
}

/// Full CSS text control. `align`: 0 left, 1 center, 2 right.
#[allow(clippy::too_many_arguments)]
pub fn text_ex(
    frame: &mut Frame,
    x: f32,
    line_top: f32,
    w: f32,
    s: &str,
    color: [u8; 4],
    px: f32,
    weight: i32,
    face: u8,
    align: u8,
    tracking_em: f32,
    line_height: Option<f32>,
    baseline_y: Option<f32>,
) {
    frame.text_ex(
        x,
        line_top,
        w,
        s,
        color,
        px,
        weight,
        face,
        align,
        tracking_em,
        line_height,
        baseline_y,
    );
}

pub fn baseline(frame: &mut Frame, s: &str, px: i32, weight: i32, mono: bool) -> f32 {
    frame.baseline(s, px, weight, mono)
}

pub fn stroke_line(
    frame: &mut Frame,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    thickness: f32,
    c: [u8; 4],
) {
    frame.stroke_line(x0, y0, x1, y1, thickness, c);
}

pub fn stroke_lines(frame: &mut Frame, pts: &[[f32; 2]], thickness: f32, c: [u8; 4]) {
    frame.stroke_lines(pts, thickness, c);
}

pub fn stroke_ellipse(
    frame: &mut Frame,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    thickness: f32,
    c: [u8; 4],
) {
    frame.stroke_ellipse(cx, cy, rx, ry, thickness, c);
}

pub fn text_tracked(
    frame: &mut Frame,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    s: &str,
    color: [u8; 4],
    px: i32,
    weight: i32,
    mono: bool,
    tracking_em: f32,
) {
    frame.text_tracked(x, y, w, h, s, color, px, weight, mono, tracking_em);
}
