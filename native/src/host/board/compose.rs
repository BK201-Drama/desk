//! Host slot layout: glass + left column + fence + overlay.
#![cfg(windows)]

use super::*;

impl Board {
    pub fn frame_image(&self) -> Option<RgbaImage> {
        self.gpu.as_ref().map(|g| g.to_rgba_image())
    }

    pub fn frame_bgra(&self) -> Option<Vec<u8>> {
        self.gpu.as_ref().map(|g| g.to_premul_bgra())
    }

    pub fn frame_hdc(&self) -> Option<windows::Win32::Graphics::Gdi::HDC> {
        self.gpu.as_ref().map(|g| g.hdc())
    }

    pub fn has_partial_frame(&self) -> bool {
        self.can_partial()
    }

    pub fn take_present_rect(&mut self, include_anim: bool) -> Option<CssRect> {
        let mut r = self.partial_rect.take();
        if include_anim {
            if let Some(a) = self.anim_dirty_rect() {
                r = union_rect(r, a);
            }
        }
        r
    }

    pub fn compose(&mut self) -> Result<(), String> {
        dlog(&format!("compose: start {}x{}", self.w, self.h));
        self.need_full = false;
        self.partial_rect = None;
        self.paint_clip = None;
        self.partial_hits_layer = None;
        self.collect_hits = true;
        self.collect_layer = 255;
        self.hits_left.clear();
        self.hits_fence.clear();
        self.hits_overlay.clear();
        self.hit_clips_left.clear();
        self.hit_clips_fence.clear();
        self.hit_clips_overlay.clear();
        self.hit_dirty_left.clear();
        self.hit_dirty_fence.clear();
        self.hit_dirty_overlay.clear();
        self.hit_clip = None;
        let css_w = css_dim(self.w);
        let css_h = css_dim(self.h);
        let mut frame = match self.gpu.take() {
            Some(f) if f.hwnd_w == self.w && f.hwnd_h == self.h => f,
            _ => Frame::create(self.w, self.h, zoom())?,
        };
        dlog("compose: frame");
        frame.begin();
        frame.set_css_zoom();
        let left_w = ((css_w as f32) * 1.2 / 2.1).round() as i32;
        self.paint_static_backdrop(&mut frame, css_w, css_h, left_w);
        let live = self.live.lock().ok().map(|g| g.clone()).unwrap_or_default();
        dlog("compose: left");
        self.hit_layer = 0;
        self.hit_clip = None;
        self.paint_left(&mut frame, &live, left_w);
        dlog("compose: fence");
        self.hit_layer = 1;
        self.hit_clip = None;
        self.paint_fence(&mut frame, &live, left_w, css_w, css_h);
        dlog("compose: overlay");
        self.hit_layer = 2;
        self.hit_clip = None;
        self.paint_overlay(&mut frame, &live, css_w, css_h);
        self.hit_clip = None;

        stroke_round_rect(&mut frame, 0, 0, css_w, css_h, RADIUS, MIST);
        dlog("compose: end");
        frame.end()?;
        dlog("compose: punch");
        punch_round_alpha(&mut frame, RADIUS);
        // --compare sits over the wrong wallpaper; flatten so DWM cannot
        // see through leaked GDI alpha. Production is always-on-bottom:
        // leftover alpha is the frost (wallpaper showing through).
        if self.compare {
            force_opaque_interior(&mut frame);
        }
        dlog("compose: ok");
        self.gpu = Some(frame);
        self.hover_trail.clear_painted();
        Ok(())
    }

    pub(super) fn can_partial(&self) -> bool {
        matches!(&self.gpu, Some(f) if f.hwnd_w == self.w && f.hwnd_h == self.h)
    }

    fn glass_params(&self) -> GlassParams {
        GlassParams {
            theme: self.theme,
            tint: self.tint,
            tint_rgb: self.tint_rgb,
            width: self.w.max(1) as u32,
            height: self.h.max(1) as u32,
            zoom: zoom(),
        }
    }

    fn glass_key(&self) -> String {
        format!(
            "glass:{}:{}:{:?}:{}x{}:{:08x}",
            matches!(self.theme, Theme::Night),
            self.tint,
            self.tint_rgb,
            self.w,
            self.h,
            zoom().to_bits()
        )
    }

    fn bake_glass_pixels(&mut self, params: GlassParams) -> Option<RgbaImage> {
        if let Some(g) = self.glass.as_mut() {
            if g.ensure(params.clone()).is_some() {
                if let Some(px) = g.take_pixels() {
                    return Some(px);
                }
            }
        }
        let img = load_glass_crop(self.x, self.y, self.w, self.h, self.compare)?;
        match self.glass.as_mut() {
            Some(g) => g.replace_source(img),
            None => self.glass = Some(Glass::from_image(img)),
        }
        let g = self.glass.as_mut()?;
        g.ensure(params)?;
        g.take_pixels()
    }

    fn blit_frost(&mut self, frame: &mut Frame, css_w: i32, css_h: i32) {
        let gkey = self.glass_key();
        if frame.draw_glass_key(&gkey) {
            return;
        }
        let params = self.glass_params();
        if let Some(pixels) = self.bake_glass_pixels(params) {
            if pixels.width() > 0 {
                frame.forget_bitmaps_prefix("glass:");
                frame.draw_glass_cached(&pixels, &gkey);
                if let Some(g) = self.glass.as_mut() {
                    g.release_cpu();
                }
                crate::host::heap::compact_process_heap();
                return;
            }
        }
        // `.board { background: var(--glass) }` — keep alpha so DWM can
        // still show wallpaper if capture failed. Solid 255 is plastic.
        fill_rect(frame, 0, 0, css_w, css_h, GLASS);
    }

    fn paint_static_backdrop(
        &mut self,
        frame: &mut Frame,
        css_w: i32,
        css_h: i32,
        left_w: i32,
    ) {
        dlog("compose: glass draw");
        self.blit_frost(frame, css_w, css_h);
        fill_rect(frame, left_w, 0, css_w - left_w, css_h, RIGHT_BG);
        // .pane-info border-right: 1px solid rgba(26,35,50,0.1)
        fill_rect(frame, left_w - 1, 0, 1, css_h, [26, 35, 50, 26]);
    }

    pub fn compose_partial(&mut self, rect: CssRect) -> Result<(), String> {
        if self.need_full {
            self.need_full = false;
            return self.compose();
        }
        if !self.can_partial() {
            return self.compose();
        }
        let css_w = css_dim(self.w);
        let css_h = css_dim(self.h);
        let x0 = rect.0.max(0);
        let y0 = rect.1.max(0);
        let x1 = (rect.0 + rect.2).min(css_w);
        let y1 = (rect.1 + rect.3).min(css_h);
        if x1 <= x0 || y1 <= y0 {
            return Ok(());
        }
        let r: CssRect = (x0, y0, x1 - x0, y1 - y0);
        let mut frame = self.gpu.take().unwrap();

        let z = frame.zoom;
        let sx0 = (r.0 as f32 * z).floor() / z;
        let sy0 = (r.1 as f32 * z).floor() / z;
        let sx1 = ((r.0 + r.2) as f32 * z).ceil() / z;
        let sy1 = ((r.1 + r.3) as f32 * z).ceil() / z;
        frame.begin_keep();
        frame.set_css_zoom();
        frame.push_clip(sx0, sy0, sx1 - sx0, sy1 - sy0);
        let left_w = ((css_w as f32) * 1.2 / 2.1).round() as i32;
        self.paint_static_backdrop(&mut frame, css_w, css_h, left_w);
        let rebuild_layer = self.partial_hits_layer.take();
        if let Some(layer) = rebuild_layer {
            if layer == 0 || layer == 255 {
                Self::retain_hits_outside(
                    &mut self.hits_left,
                    &mut self.hit_clips_left,
                    &mut self.hit_dirty_left,
                    r,
                );
            }
            if layer == 1 || layer == 255 {
                Self::retain_hits_outside(
                    &mut self.hits_fence,
                    &mut self.hit_clips_fence,
                    &mut self.hit_dirty_fence,
                    r,
                );
            }
            if layer == 2 || layer == 255 {
                Self::retain_hits_outside(
                    &mut self.hits_overlay,
                    &mut self.hit_clips_overlay,
                    &mut self.hit_dirty_overlay,
                    r,
                );
            }
            self.collect_hits = true;
            self.collect_layer = layer;
        } else {
            self.collect_hits = false;
        }
        self.paint_clip = Some(r);
        let live = self.live.lock().ok().map(|g| g.clone()).unwrap_or_default();
        if rects_intersect(r, (0, 0, left_w, css_h)) {
            self.hit_layer = 0;
            self.hit_clip = None;
            self.paint_left(&mut frame, &live, left_w);
        }
        if rects_intersect(r, (left_w, 0, css_w - left_w, css_h)) {
            self.hit_layer = 1;
            self.hit_clip = None;
            self.paint_fence(&mut frame, &live, left_w, css_w, css_h);
        }
        if self.overlay_open() {
            self.hit_layer = 2;
            self.hit_clip = None;
            self.paint_overlay(&mut frame, &live, css_w, css_h);
        } else if rebuild_layer == Some(2) {
            // overlay closed; nothing to rebuild
        }
        self.hit_clip = None;
        self.paint_clip = None;
        self.collect_hits = true;
        self.collect_layer = 255;
        stroke_round_rect(&mut frame, 0, 0, css_w, css_h, RADIUS, MIST);
        frame.pop_clip();
        frame.end()?;
        let corner = RADIUS + 2;
        let touches_corner = (r.0 < corner && r.1 < corner)
            || (r.0 + r.2 > css_w - corner && r.1 < corner)
            || (r.0 < corner && r.1 + r.3 > css_h - corner)
            || (r.0 + r.2 > css_w - corner && r.1 + r.3 > css_h - corner);
        if touches_corner {
            frame.punch_round_alpha_rect(RADIUS, r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32);
        }
        if self.compare {
            frame.force_opaque_rect(r.0 as f32, r.1 as f32, r.2 as f32, r.3 as f32);
        }
        self.gpu = Some(frame);
        self.hover_trail.forget_painted(r);
        if self.need_full {
            self.need_full = false;
            return self.compose();
        }
        Ok(())
    }

    pub(super) fn paint_fence(
        &mut self,
        img: &mut Frame,
        live: &Live,
        left_w: i32,
        css_w: i32,
        css_h: i32,
    ) {
        self.drain_ready_icons();
        let mut ctx = self.paint_ctx(img, live);
        let geom = SlotGeom {
            slot: crate::plugin::Slot::Right,
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            left_w,
            css_w,
            css_h,
        };
        let _ = crate::plugin::catalog::by_id("fence").map(|p| p.paint_tree(&mut ctx, geom));
    }

    pub(super) fn paint_overlay(&mut self, img: &mut Frame, live: &Live, css_w: i32, css_h: i32) {
        let mut ctx = self.paint_ctx(img, live);
        overlay::paint_overlay(&mut ctx, css_w, css_h);
    }
}
