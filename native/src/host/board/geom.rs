//! CSS-space rectangles. No drawing.
#![cfg(windows)]

use image::RgbaImage;

pub type CssRect = (i32, i32, i32, i32);

pub(super) fn union_rect(a: Option<CssRect>, b: CssRect) -> Option<CssRect> {
    Some(match a {
        None => b,
        Some(x) => {
            let x0 = x.0.min(b.0);
            let y0 = x.1.min(b.1);
            let x1 = (x.0 + x.2).max(b.0 + b.2);
            let y1 = (x.1 + x.3).max(b.1 + b.3);
            (x0, y0, x1 - x0, y1 - y0)
        }
    })
}

pub(super) fn expand_rect(r: CssRect, pad: i32) -> CssRect {
    (r.0 - pad, r.1 - pad, r.2 + pad * 2, r.3 + pad * 2)
}

pub(super) fn rects_intersect(a: CssRect, b: CssRect) -> bool {
    a.0 < b.0 + b.2 && a.0 + a.2 > b.0 && a.1 < b.1 + b.3 && a.1 + a.3 > b.1
}

pub(super) fn section_visible(clip: Option<CssRect>, section: CssRect) -> bool {
    match clip {
        None => true,
        Some(c) => rects_intersect(c, section),
    }
}

pub(super) fn rect_contains(outer: CssRect, inner: CssRect) -> bool {
    inner.0 >= outer.0
        && inner.1 >= outer.1
        && inner.0 + inner.2 <= outer.0 + outer.2
        && inner.1 + inner.3 <= outer.1 + outer.3
}

pub(super) fn crop_to_window(src: &RgbaImage, x: i32, y: i32, w: i32, h: i32) -> RgbaImage {
    use image::imageops;
    let screen_w = screen_px().0.max(1) as f32;
    let screen_h = screen_px().1.max(1) as f32;
    let src_w = src.width().max(1) as f32;
    let src_h = src.height().max(1) as f32;
    let cover = (screen_w / src_w).max(screen_h / src_h);
    let disp_w = src_w * cover;
    let disp_h = src_h * cover;
    let ox = (disp_w - screen_w) * 0.5;
    let oy = (disp_h - screen_h) * 0.5;
    let sx = ((x as f32 + ox) / cover).floor().max(0.0);
    let sy = ((y as f32 + oy) / cover).floor().max(0.0);
    let sw = ((w as f32) / cover).ceil().max(1.0);
    let sh = ((h as f32) / cover).ceil().max(1.0);
    let cx = (sx as u32).min(src.width().saturating_sub(1));
    let cy = (sy as u32).min(src.height().saturating_sub(1));
    let cw = (sw as u32).min(src.width().saturating_sub(cx)).max(1);
    let ch = (sh as u32).min(src.height().saturating_sub(cy)).max(1);
    let cropped = imageops::crop_imm(src, cx, cy, cw, ch).to_image();
    if cropped.width() == w as u32 && cropped.height() == h as u32 {
        cropped
    } else {
        imageops::resize(
            &cropped,
            w.max(1) as u32,
            h.max(1) as u32,
            imageops::FilterType::Lanczos3,
        )
    }
}

fn screen_px() -> (u32, u32) {
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        (
            GetSystemMetrics(SM_CXSCREEN).max(1) as u32,
            GetSystemMetrics(SM_CYSCREEN).max(1) as u32,
        )
    }
}
