#![cfg(windows)]

use super::*;

impl Frame {
    pub fn blit(&self, src: &RgbaImage, x: i32, y: i32) {
        self.blit_sized_key(None, src, x, y, src.width() as i32, src.height() as i32, 0);
    }

    pub fn blit_round(&self, src: &RgbaImage, x: i32, y: i32, r: i32) {
        self.blit_sized_key(None, src, x, y, src.width() as i32, src.height() as i32, r);
    }

    pub fn blit_fit(&self, src: &RgbaImage, x: i32, y: i32, w: i32, h: i32, r: i32) {
        self.blit_sized_key(None, src, x, y, w, h, r);
    }

    /// Keyed variant: reuse the converted/clipped D2D bitmap across frames.
    pub fn blit_fit_cached(
        &self,
        key: &str,
        src: &RgbaImage,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        r: i32,
    ) {
        self.blit_sized_key(Some(key), src, x, y, w, h, r);
    }

    pub fn has_bitmap(&self, key: &str) -> bool {
        self.bitmaps.borrow().contains_key(key)
    }

    /// Draw a previously uploaded bitmap. False = cache miss, need CPU pixels.
    pub fn blit_cached_dest(&self, key: &str, x: i32, y: i32, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 {
            return false;
        }
        let Some(bmp) = self.bitmaps.borrow().get(key).cloned() else {
            return false;
        };
        let dest = D2D_RECT_F {
            left: x as f32,
            top: y as f32,
            right: (x + w) as f32,
            bottom: (y + h) as f32,
        };
        unsafe {
            self.rt.DrawBitmap(
                &bmp,
                Some(&dest),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
        true
    }

    fn blit_sized_key(
        &self,
        key: Option<&str>,
        src: &RgbaImage,
        x: i32,
        y: i32,
        dw: i32,
        dh: i32,
        r: i32,
    ) {
        if dw <= 0 || dh <= 0 {
            return;
        }
        let bmp = if let Some(k) = key {
            let hit = self.bitmaps.borrow().get(k).cloned();
            if let Some(b) = hit {
                b
            } else {
                let clipped = if r > 0 {
                    Some(round_clip_rgba(src, r, dw, dh))
                } else {
                    None
                };
                let src2 = clipped.as_ref().unwrap_or(src);
                let Some(bmp) = self.bitmap_from_rgba(src2) else {
                    return;
                };
                self.bitmaps.borrow_mut().insert(k.to_string(), bmp.clone());
                bmp
            }
        } else {
            let clipped = if r > 0 {
                Some(round_clip_rgba(src, r, dw, dh))
            } else {
                None
            };
            let src2 = clipped.as_ref().unwrap_or(src);
            let Some(bmp) = self.bitmap_from_rgba(src2) else {
                return;
            };
            bmp
        };
        let dest = D2D_RECT_F {
            left: x as f32,
            top: y as f32,
            right: (x + dw) as f32,
            bottom: (y + dh) as f32,
        };
        unsafe {
            self.rt.DrawBitmap(
                &bmp,
                Some(&dest),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }

    pub fn draw_glass(&self, pixels: &RgbaImage) {
        let Some(bmp) = self.bitmap_from_rgba(pixels) else {
            return;
        };
        self.draw_bitmap_full(&bmp);
    }

    pub fn draw_glass_cached(&self, pixels: &RgbaImage, key: &str) {
        let hit = self.bitmaps.borrow().get(key).cloned();
        let bmp = if let Some(b) = hit {
            b
        } else {
            let Some(bmp) = self.bitmap_from_rgba(pixels) else {
                return;
            };
            self.bitmaps
                .borrow_mut()
                .insert(key.to_string(), bmp.clone());
            bmp
        };
        self.draw_bitmap_full(&bmp);
    }

    /// Draw a previously uploaded frost bitmap. False = cache miss, bake again.
    pub fn draw_glass_key(&self, key: &str) -> bool {
        let Some(bmp) = self.bitmaps.borrow().get(key).cloned() else {
            return false;
        };
        self.draw_bitmap_full(&bmp);
        true
    }

    pub fn forget_bitmaps_prefix(&self, prefix: &str) {
        self.bitmaps.borrow_mut().retain(|k, _| !k.starts_with(prefix));
    }

    pub fn draw_hwnd_bitmap(&self, pixels: &RgbaImage) {
        let Some(bmp) = self.bitmap_from_rgba(pixels) else {
            return;
        };
        let dest = D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: self.hwnd_w as f32,
            bottom: self.hwnd_h as f32,
        };
        unsafe {
            self.rt.DrawBitmap(
                &bmp,
                Some(&dest),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }

    fn draw_bitmap_full(&self, bmp: &ID2D1Bitmap) {
        let dest = D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: (self.hwnd_w as f32) / self.zoom,
            bottom: (self.hwnd_h as f32) / self.zoom,
        };
        unsafe {
            self.rt.DrawBitmap(
                bmp,
                Some(&dest),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }

    /// Layered window is over the wrong wallpaper in --compare; keep baked glass, no see-through.
    pub fn force_opaque_interior(&self) {
        let w = self.hwnd_w;
        let h = self.hwnd_h;
        if w <= 0 || h <= 0 || self.bits.is_null() {
            return;
        }
        unsafe {
            let n = (w as usize) * (h as usize) * 4;
            let slice = std::slice::from_raw_parts_mut(self.bits, n);
            for i in (0..n).step_by(4) {
                let a = slice[i + 3] as u16;
                if a == 0 || a == 255 {
                    continue;
                }
                let un = |c: u8| -> u8 { ((c as u16 * 255) / a).min(255) as u8 };
                slice[i] = un(slice[i]);
                slice[i + 1] = un(slice[i + 1]);
                slice[i + 2] = un(slice[i + 2]);
                slice[i + 3] = 255;
            }
        }
    }

    /// Punch rounded corners only within the given CSS rect (partial repaint).
    pub fn punch_round_alpha_rect(&self, css_r: i32, x: f32, y: f32, w: f32, h: f32) {
        let r = ((css_r as f32) * self.zoom).round().max(1.0) as i32;
        let full_w = self.hwnd_w;
        let full_h = self.hwnd_h;
        if full_w <= 0 || full_h <= 0 || self.bits.is_null() {
            return;
        }
        let (x0, y0, x1, y1) = self.dev_rect(x, y, w, h);
        let n = (full_w as usize) * (full_h as usize) * 4;
        let slice = unsafe { std::slice::from_raw_parts_mut(self.bits, n) };
        let rr = r.max(1);
        let mut punch_px = |px: i32, py: i32| {
            if px < x0 || py < y0 || px >= x1 || py >= y1 {
                return;
            }
            let cover = round_cover(px, py, full_w, full_h, r);
            if cover >= 0.999 {
                return;
            }
            let i = ((py * full_w + px) * 4) as usize;
            if cover <= 0.01 {
                slice[i] = 0;
                slice[i + 1] = 0;
                slice[i + 2] = 0;
                slice[i + 3] = 0;
            } else {
                slice[i] = (slice[i] as f32 * cover).round() as u8;
                slice[i + 1] = (slice[i + 1] as f32 * cover).round() as u8;
                slice[i + 2] = (slice[i + 2] as f32 * cover).round() as u8;
                slice[i + 3] = (slice[i + 3] as f32 * cover).round() as u8;
            }
        };
        for cy in 0..rr {
            for cx in 0..rr {
                punch_px(cx, cy);
                punch_px(full_w - 1 - cx, cy);
                punch_px(cx, full_h - 1 - cy);
                punch_px(full_w - 1 - cx, full_h - 1 - cy);
            }
        }
    }

    pub fn punch_round_alpha(&self, css_r: i32) {
        let r = ((css_r as f32) * self.zoom).round().max(1.0) as i32;
        let w = self.hwnd_w;
        let h = self.hwnd_h;
        if w <= 0 || h <= 0 || self.bits.is_null() {
            return;
        }
        unsafe {
            let n = (w as usize) * (h as usize) * 4;
            let slice = std::slice::from_raw_parts_mut(self.bits, n);
            let rr = r.max(1);
            let mut punch_px = |x: i32, y: i32| {
                let cover = round_cover(x, y, w, h, r);
                if cover >= 0.999 {
                    return;
                }
                let i = ((y * w + x) * 4) as usize;
                if cover <= 0.01 {
                    slice[i] = 0;
                    slice[i + 1] = 0;
                    slice[i + 2] = 0;
                    slice[i + 3] = 0;
                } else {
                    slice[i] = (slice[i] as f32 * cover).round() as u8;
                    slice[i + 1] = (slice[i + 1] as f32 * cover).round() as u8;
                    slice[i + 2] = (slice[i + 2] as f32 * cover).round() as u8;
                    slice[i + 3] = (slice[i + 3] as f32 * cover).round() as u8;
                }
            };
            for y in 0..rr {
                for x in 0..rr {
                    punch_px(x, y);
                    punch_px(w - 1 - x, y);
                    punch_px(x, h - 1 - y);
                    punch_px(w - 1 - x, h - 1 - y);
                }
            }
        }
    }

    fn bitmap_from_rgba(&self, src: &RgbaImage) -> Option<ID2D1Bitmap> {
        let w = src.width();
        let h = src.height();
        if w == 0 || h == 0 {
            return None;
        }
        let mut bgra = Vec::with_capacity((w * h * 4) as usize);
        for p in src.pixels() {
            let a = p.0[3] as u16;
            bgra.push(((p.0[2] as u16 * a) / 255) as u8);
            bgra.push(((p.0[1] as u16 * a) / 255) as u8);
            bgra.push(((p.0[0] as u16 * a) / 255) as u8);
            bgra.push(p.0[3]);
        }
        let dpi = 96.0 * self.zoom;
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: dpi,
            dpiY: dpi,
        };
        let size = D2D_SIZE_U {
            width: w,
            height: h,
        };
        unsafe {
            self.rt
                .CreateBitmap(size, Some(bgra.as_ptr() as *const _), w * 4, &props)
                .ok()
        }
    }

    pub fn to_premul_bgra(&self) -> Vec<u8> {
        let n = (self.hwnd_w as usize) * (self.hwnd_h as usize) * 4;
        let mut out = vec![0u8; n];
        unsafe {
            if !self.bits.is_null() {
                std::ptr::copy_nonoverlapping(self.bits, out.as_mut_ptr(), n);
            }
        }
        out
    }

    pub fn to_rgba_image(&self) -> RgbaImage {
        let w = self.hwnd_w.max(1) as u32;
        let h = self.hwnd_h.max(1) as u32;
        let bgra = self.to_premul_bgra();
        let mut img = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let b = bgra[i] as u16;
                let g = bgra[i + 1] as u16;
                let r = bgra[i + 2] as u16;
                let a = bgra[i + 3] as u16;
                let un = |c: u16| -> u8 {
                    if a == 0 {
                        0
                    } else {
                        ((c * 255) / a).min(255) as u8
                    }
                };
                img.put_pixel(x, y, Rgba([un(r), un(g), un(b), a as u8]));
            }
        }
        img
    }
}

fn round_clip_rgba(src: &RgbaImage, r_css: i32, dw: i32, dh: i32) -> RgbaImage {
    let sw = src.width().max(1);
    let sh = src.height().max(1);
    let mut out = src.clone();
    let rx = ((r_css as f32) * (sw as f32) / (dw.max(1) as f32)).round() as i32;
    let ry = ((r_css as f32) * (sh as f32) / (dh.max(1) as f32)).round() as i32;
    let r = rx.min(ry);
    for y in 0..sh {
        for x in 0..sw {
            let cover = round_cover(x as i32, y as i32, sw as i32, sh as i32, r);
            if cover >= 0.999 {
                continue;
            }
            let p = out.get_pixel_mut(x, y);
            if cover <= 0.01 {
                p.0 = [0, 0, 0, 0];
            } else {
                p.0[3] = ((p.0[3] as f32) * cover).round() as u8;
            }
        }
    }
    out
}

fn round_cover(x: i32, y: i32, w: i32, h: i32, r: i32) -> f32 {
    if r <= 0 {
        return 1.0;
    }
    let r = r as f32;
    let fx = x as f32 + 0.5;
    let fy = y as f32 + 0.5;
    let cx = if fx < r {
        r - fx
    } else if fx > w as f32 - r {
        fx - (w as f32 - r)
    } else {
        0.0
    };
    let cy = if fy < r {
        r - fy
    } else if fy > h as f32 - r {
        fy - (h as f32 - r)
    } else {
        0.0
    };
    if cx == 0.0 || cy == 0.0 {
        return 1.0;
    }
    let d = (cx * cx + cy * cy).sqrt();
    (r + 0.5 - d).clamp(0.0, 1.0)
}

#[allow(dead_code)]
fn _keep_hwnd(h: HWND) {
    let _ = h;
}

#[cfg(test)]
mod alpha_leak {
    use super::super::Frame;

    #[test]
    fn translucent_white_over_color_is_not_solid_white() {
        let f = Frame::create(8, 8, 1.0).expect("d2d");
        f.begin();
        f.fill_rect(0, 0, 8, 8, [80, 40, 200, 255]);
        f.fill_rect(0, 0, 8, 8, [255, 255, 255, 107]);
        f.end().expect("end");
        let buf = f.to_premul_bgra();
        let (b, g, r, a) = (buf[0], buf[1], buf[2], buf[3]);
        // Dest-over: rgb = 107 + dest*(148/255), a=255.
        // Leak+premul-only: (107,107,107,107).
        eprintln!("BGRA after translucent white: {b},{g},{r},{a}");
        assert!(
            !(r > 240 && g > 240 && b > 240 && a == 255),
            "translucent white flattened to solid white BGRA={b},{g},{r},{a}"
        );
    }

    #[test]
    fn force_opaque_does_not_wash_to_white() {
        let f = Frame::create(8, 8, 1.0).expect("d2d");
        f.begin();
        f.fill_rect(0, 0, 8, 8, [80, 40, 200, 255]);
        f.end().expect("end");
        let mut bg = Vec::new();
        f.copy_bgra_into(&mut bg);
        f.begin_keep();
        f.fill_rect(0, 0, 8, 8, [255, 255, 255, 107]);
        f.end().expect("end");
        f.force_opaque_interior();
        let buf = f.to_premul_bgra();
        let (b, g, r, a) = (buf[0], buf[1], buf[2], buf[3]);
        eprintln!(
            "BGRA after force_opaque: {b},{g},{r},{a}  glass was {} {} {} {}",
            bg[0], bg[1], bg[2], bg[3]
        );
        assert_eq!(a, 255);
        assert!(
            !(r > 240 && g > 240 && b > 240),
            "force_opaque washed frost to white BGRA={b},{g},{r},{a}"
        );
        // Wallpaper hue must survive: dest blue channel was 200.
        assert!(
            b > r.saturating_sub(10) || b > 140,
            "lost dest color in B channel BGRA={b},{g},{r},{a}"
        );
    }
}
