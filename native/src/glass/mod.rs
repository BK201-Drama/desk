//! Wallpaper crop → blur → saturate → optional tint. Recompute only after invalidate.

use crate::store::Theme;
use image::{imageops, Rgba, RgbaImage};

pub const DAY_BLUR: f32 = 24.0;
pub const NIGHT_BLUR: f32 = 28.0;
pub const DAY_SAT: f32 = 1.35;
pub const NIGHT_SAT: f32 = 1.55;
pub const DAY_TINT_ALPHA: f32 = 0.20;
pub const NIGHT_TINT_ALPHA: f32 = 0.12;

#[derive(Debug, Clone, PartialEq)]
pub struct GlassParams {
    pub theme: Theme,
    pub tint: bool,
    pub tint_rgb: (u8, u8, u8),
    pub width: u32,
    pub height: u32,
    pub zoom: f32,
}

#[derive(Debug, Clone)]
pub struct Prepared {
    pub blur_px: f32,
    pub sat: f32,
    pub tint_alpha: f32,
    pub pixels: RgbaImage,
}

pub struct Glass {
    source: Option<RgbaImage>,
    generation: u64,
    last_gen: Option<u64>,
    last_params: Option<GlassParams>,
    last: Option<Prepared>,
    blur_count: u32,
}

impl Glass {
    pub fn from_image(source: RgbaImage) -> Self {
        Self {
            source: Some(source),
            generation: 1,
            last_gen: None,
            last_params: None,
            last: None,
            blur_count: 0,
        }
    }

    pub fn invalidate(&mut self) {
        self.generation = self.generation.saturating_add(1);
    }

    pub fn blur_count(&self) -> u32 {
        self.blur_count
    }

    /// Wallpaper crop + baked CPU pixels. Zero after `release_cpu`.
    pub fn cpu_bytes(&self) -> usize {
        let src = self
            .source
            .as_ref()
            .map(|i| i.as_raw().len())
            .unwrap_or(0);
        let baked = self
            .last
            .as_ref()
            .map(|p| p.pixels.as_raw().len())
            .unwrap_or(0);
        src + baked
    }

    /// Drop the wallpaper crop and baked CPU copy. The D2D bitmap stays.
    pub fn release_cpu(&mut self) {
        self.source = None;
        if let Some(p) = self.last.as_mut() {
            p.pixels = RgbaImage::new(0, 0);
        }
    }

    pub fn take_pixels(&mut self) -> Option<RgbaImage> {
        let p = self.last.as_mut()?;
        if p.pixels.width() == 0 {
            return None;
        }
        Some(std::mem::replace(&mut p.pixels, RgbaImage::new(0, 0)))
    }

    pub fn replace_source(&mut self, source: RgbaImage) {
        self.source = Some(source);
        self.invalidate();
    }

    /// `None` if a bake is needed but the wallpaper crop was already dropped.
    pub fn ensure(&mut self, params: GlassParams) -> Option<&Prepared> {
        if self.last.is_some()
            && self.last_gen == Some(self.generation)
            && self.last_params.as_ref() == Some(&params)
        {
            return self.last.as_ref();
        }
        let prepared = {
            let source = self.source.as_ref()?;
            prepare(source, &params)
        };
        self.source = None;
        self.blur_count += 1;
        self.last_gen = Some(self.generation);
        self.last_params = Some(params);
        self.last = Some(prepared);
        self.last.as_ref()
    }
}

pub fn params_for(theme: Theme, tint: bool) -> (f32, f32, f32) {
    match theme {
        Theme::Day => (DAY_BLUR, DAY_SAT, if tint { DAY_TINT_ALPHA } else { 0.0 }),
        Theme::Night => (
            NIGHT_BLUR,
            NIGHT_SAT,
            if tint { NIGHT_TINT_ALPHA } else { 0.0 },
        ),
    }
}

fn prepare(source: &RgbaImage, params: &GlassParams) -> Prepared {
    let (blur_px, sat, tint_alpha) = params_for(params.theme, params.tint);
    let w = params.width.max(1);
    let h = params.height.max(1);
    let cropped = if source.width() == w && source.height() == h {
        source.clone()
    } else {
        imageops::resize(source, w, h, imageops::FilterType::Triangle)
    };
    // CSS backdrop-filter blur(24px) is a Gaussian in CSS px; the baked
    // bitmap is in device px, so scale by zoom.
    let sigma = (blur_px * params.zoom.max(1.0)).clamp(4.0, 80.0);
    let mut pixels = imageops::fast_blur(&cropped, sigma);
    // backdrop-filter: saturate(1.35) on Day / 1.55 on Night — do not clamp.
    saturate(&mut pixels, sat);
    if tint_alpha > 0.0 {
        overlay_tint(&mut pixels, params.tint_rgb, tint_alpha);
    }
    // `.board { background: rgba(248,250,252,0.72) }` (Night: rgba(8,12,20,0.38)).
    let (fr, fg, fb, fa) = match params.theme {
        Theme::Day => (248u8, 250u8, 252u8, 0.72),
        Theme::Night => (8u8, 12u8, 20u8, 0.38),
    };
    for p in pixels.pixels_mut() {
        p.0[0] = mix(p.0[0], fr, fa);
        p.0[1] = mix(p.0[1], fg, fa);
        p.0[2] = mix(p.0[2], fb, fa);
        p.0[3] = 255;
    }
    Prepared {
        blur_px,
        sat,
        tint_alpha,
        pixels,
    }
}

fn saturate(img: &mut RgbaImage, sat: f32) {
    for p in img.pixels_mut() {
        let r = p.0[0] as f32 / 255.0;
        let g = p.0[1] as f32 / 255.0;
        let b = p.0[2] as f32 / 255.0;
        let gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let nr = (gray + (r - gray) * sat).clamp(0.0, 1.0);
        let ng = (gray + (g - gray) * sat).clamp(0.0, 1.0);
        let nb = (gray + (b - gray) * sat).clamp(0.0, 1.0);
        p.0[0] = (nr * 255.0).round() as u8;
        p.0[1] = (ng * 255.0).round() as u8;
        p.0[2] = (nb * 255.0).round() as u8;
    }
}

fn overlay_tint(img: &mut RgbaImage, rgb: (u8, u8, u8), alpha: f32) {
    for p in img.pixels_mut() {
        p.0[0] = mix(p.0[0], rgb.0, alpha);
        p.0[1] = mix(p.0[1], rgb.1, alpha);
        p.0[2] = mix(p.0[2], rgb.2, alpha);
    }
}

fn mix(base: u8, over: u8, a: f32) -> u8 {
    ((base as f32) * (1.0 - a) + (over as f32) * a).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_wall() -> RgbaImage {
        RgbaImage::from_fn(64, 64, |x, y| {
            Rgba([(x * 4) as u8, (y * 3) as u8, 180, 255])
        })
    }

    #[test]
    fn day_night_radius_sat_and_tint() {
        let mut g = Glass::from_image(fake_wall());
        let day = g
            .ensure(GlassParams {
                theme: Theme::Day,
                tint: true,
                tint_rgb: (20, 80, 160),
                width: 32,
                height: 32,
                zoom: 1.0,
            })
            .expect("day bake");
        assert_eq!(day.blur_px, DAY_BLUR);
        assert_eq!(day.sat, DAY_SAT);
        assert_eq!(day.tint_alpha, DAY_TINT_ALPHA);

        g.replace_source(fake_wall());
        let night = g
            .ensure(GlassParams {
                theme: Theme::Night,
                tint: true,
                tint_rgb: (20, 80, 160),
                width: 32,
                height: 32,
                zoom: 1.0,
            })
            .expect("night bake");
        assert_eq!(night.blur_px, NIGHT_BLUR);
        assert_eq!(night.sat, NIGHT_SAT);
        assert_eq!(night.tint_alpha, NIGHT_TINT_ALPHA);
    }

    #[test]
    fn ensure_twice_without_invalidate_does_not_reblur() {
        let mut g = Glass::from_image(fake_wall());
        let p = GlassParams {
            theme: Theme::Day,
            tint: false,
            tint_rgb: (0, 0, 0),
            width: 24,
            height: 24,
            zoom: 1.0,
        };
        g.ensure(p.clone()).expect("first bake");
        let n = g.blur_count();
        g.ensure(p).expect("cache hit");
        assert_eq!(g.blur_count(), n);
        g.replace_source(fake_wall());
        g.ensure(GlassParams {
            theme: Theme::Day,
            tint: false,
            tint_rgb: (0, 0, 0),
            width: 24,
            height: 24,
            zoom: 1.0,
        })
        .expect("rebake");
        assert_eq!(g.blur_count(), n + 1);
    }

    fn day_params(w: u32, h: u32) -> GlassParams {
        GlassParams {
            theme: Theme::Day,
            tint: false,
            tint_rgb: (0, 0, 0),
            width: w,
            height: h,
            zoom: 1.0,
        }
    }

    #[test]
    fn ensure_drops_wallpaper_crop_after_bake() {
        let mut g = Glass::from_image(fake_wall());
        g.ensure(day_params(24, 24)).expect("bake");
        assert_eq!(
            g.cpu_bytes(),
            24 * 24 * 4,
            "wallpaper crop must not stay beside prepared pixels"
        );
    }

    #[test]
    fn release_cpu_drops_source_and_prepared_pixels() {
        let mut g = Glass::from_image(fake_wall());
        g.ensure(day_params(24, 24)).expect("source");
        assert_eq!(g.cpu_bytes(), 24 * 24 * 4, "prepared still held before release");
        g.release_cpu();
        assert_eq!(g.cpu_bytes(), 0);
        let n = g.blur_count();
        g.ensure(day_params(24, 24)).expect("cache hit after release");
        assert_eq!(g.blur_count(), n, "same params must not rebake after release_cpu");
        assert_eq!(g.cpu_bytes(), 0);
    }

    #[test]
    fn rebake_after_release_needs_a_new_source() {
        let mut g = Glass::from_image(fake_wall());
        g.ensure(day_params(24, 24)).expect("source");
        g.release_cpu();
        g.invalidate();
        assert!(
            g.ensure(day_params(24, 24)).is_none(),
            "no source after release+invalidate"
        );
        g.replace_source(fake_wall());
        let n = g.blur_count();
        g.ensure(day_params(24, 24)).expect("replaced source");
        assert_eq!(g.blur_count(), n + 1);
    }

    #[test]
    fn day_frost_keeps_wallpaper_chroma() {
        let src = RgbaImage::from_pixel(48, 48, Rgba([40, 80, 180, 255]));
        let out = prepare(
            &src,
            &GlassParams {
                theme: Theme::Day,
                tint: false,
                tint_rgb: (0, 0, 0),
                width: 48,
                height: 48,
                zoom: 1.0,
            },
        );
        let px = out.pixels.get_pixel(24, 24).0;
        // dest-over 0.72 of #f8fafc on (40,80,180) → still blue, not milk.
        assert!(px[2] > px[0], "frost lost wallpaper chroma: {px:?}");
        assert!(px[0] < 230, "frost washed to white: {px:?}");
        assert_eq!(px[3], 255);
    }
}
