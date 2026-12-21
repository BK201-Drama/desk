//! Direct2D + DirectWrite frame. Coordinates are CSS px; the RT transform is zoom.
#![cfg(windows)]

use image::{Rgba, RgbaImage};
use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::{w, Interface};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{HANDLE, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN,
    D2D1_FILL_MODE_WINDING, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Brush, ID2D1DCRenderTarget, ID2D1Factory,
    ID2D1SolidColorBrush,     D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT,
    D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES,
    D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_DASH, D2D1_DASH_STYLE_SOLID,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_LINE_JOIN_ROUND,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_LINE_JOIN_MITER,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
    D2D1_RENDER_TARGET_USAGE_GDI_COMPATIBLE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout, IDWriteTextLayout1,
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM,
    DWRITE_FONT_WEIGHT_REGULAR, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_LINE_METRICS,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
};

/// CSS font metrics for the faces we draw. Chromium rounds ascent/descent to
/// whole device pixels after zoom; DWrite reports fractional DIPs. We use the
/// rounded values so baselines land where the master CSS puts them.
const SEGOE_ASC: f32 = 2210.0 / 2048.0;
const SEGOE_DESC: f32 = 514.0 / 2048.0;
const CASCADIA_ASC: f32 = 1900.0 / 2048.0;
const CASCADIA_DESC: f32 = 480.0 / 2048.0;

#[derive(Hash, PartialEq, Eq, Clone)]
struct TextKey {
    s: String,
    px: u32,
    weight: i32,
    face: u8,
    align: u8,
    tracking: u32,
    w: u32,
}

struct CachedText {
    layout: IDWriteTextLayout,
    baseline: f32,
}

#[derive(Hash, PartialEq, Eq, Clone)]
struct MeasureKey {
    s: String,
    px: u32,
    weight: i32,
    face: u8,
    tracking: u32,
}

pub struct Frame {
    factory: ID2D1Factory,
    dw: IDWriteFactory,
    rt: ID2D1DCRenderTarget,
    hdc: HDC,
    hbmp: HBITMAP,
    old: windows::Win32::Graphics::Gdi::HGDIOBJ,
    bits: *mut u8,
    pub hwnd_w: i32,
    pub hwnd_h: i32,
    pub zoom: f32,
    formats: HashMap<(u32, i32, u8, u8), IDWriteTextFormat>,
    layouts: RefCell<HashMap<TextKey, CachedText>>,
    measures: RefCell<HashMap<MeasureKey, f32>>,
    baselines: RefCell<HashMap<MeasureKey, f32>>,
    brushes: RefCell<HashMap<[u8; 4], ID2D1SolidColorBrush>>,
    stroke: RefCell<Option<windows::Win32::Graphics::Direct2D::ID2D1StrokeStyle>>,
    bitmaps: RefCell<HashMap<String, ID2D1Bitmap>>,
}

unsafe impl Send for Frame {}

impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
            let _ = SelectObject(self.hdc, self.old);
            let _ = DeleteObject(self.hbmp);
            let _ = DeleteDC(self.hdc);
        }
    }
}

impl Frame {
    pub fn create(hwnd_w: i32, hwnd_h: i32, zoom: f32) -> Result<Self, String> {
        let hwnd_w = hwnd_w.max(1);
        let hwnd_h = hwnd_h.max(1);
        unsafe {
            let factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                    .map_err(|e| e.to_string())?;
            let dw: IDWriteFactory =
                DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).map_err(|e| e.to_string())?;
            let dpi = 96.0 * zoom.max(0.1);
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi,
                dpiY: dpi,
                usage: D2D1_RENDER_TARGET_USAGE_GDI_COMPATIBLE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt = factory
                .CreateDCRenderTarget(&props)
                .map_err(|e| e.to_string())?;

            let hdc = CreateCompatibleDC(None);
            if hdc.is_invalid() {
                return Err("CreateCompatibleDC failed".into());
            }
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: hwnd_w,
                biHeight: -hwnd_h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            };
            let hbmp = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, HANDLE::default(), 0)
                .map_err(|e| e.to_string())?;
            let old = SelectObject(hdc, hbmp);
            let rc = RECT {
                left: 0,
                top: 0,
                right: hwnd_w,
                bottom: hwnd_h,
            };
            rt.BindDC(hdc, &rc).map_err(|e| e.to_string())?;
            rt.SetDpi(dpi, dpi);
            Ok(Self {
                factory,
                dw,
                rt,
                hdc,
                hbmp,
                old,
                bits: bits as *mut u8,
                hwnd_w,
                hwnd_h,
                zoom: zoom.max(0.1),
                formats: HashMap::new(),
                layouts: RefCell::new(HashMap::new()),
                measures: RefCell::new(HashMap::new()),
                baselines: RefCell::new(HashMap::new()),
                brushes: RefCell::new(HashMap::new()),
                stroke: RefCell::new(None),
                bitmaps: RefCell::new(HashMap::new()),
            })
        }
    }

    pub fn begin(&self) {
        unsafe {
            self.rt.BeginDraw();
            let _ = self.rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            // Master Chromium renders text on a composited/transparent backdrop
            // layer with grayscale AA (no LCD fringes); match that look.
            let _ = self.rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            self.set_identity();
            self.rt.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
        }
    }

    /// Begin drawing over the existing DIB contents (no Clear) for partial repaint.
    pub fn begin_keep(&self) {
        unsafe {
            self.rt.BeginDraw();
            let _ = self.rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            let _ = self.rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            self.set_identity();
        }
    }

    pub fn push_clip(&self, x: f32, y: f32, w: f32, h: f32) {
        let rc = D2D_RECT_F {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        unsafe {
            self.rt
                .PushAxisAlignedClip(&rc, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }

    pub fn pop_clip(&self) {
        unsafe {
            self.rt.PopAxisAlignedClip();
        }
    }

    pub fn set_identity(&self) {
        unsafe {
            let _ = self.rt.SetTransform(&Matrix3x2 {
                M11: 1.0,
                M12: 0.0,
                M21: 0.0,
                M22: 1.0,
                M31: 0.0,
                M32: 0.0,
            });
        }
    }

    /// CSS coordinates are DIPs; DPI already maps them to HWND pixels.
    pub fn set_css_zoom(&self) {
        self.set_identity();
    }

    /// CSS-space scale around (cx, cy). DPI handles board zoom.
    pub fn set_css_scale_at(&self, cx: i32, cy: i32, scale: f32) {
        let dx = (cx as f32) * (1.0 - scale);
        let dy = (cy as f32) * (1.0 - scale);
        unsafe {
            let _ = self.rt.SetTransform(&Matrix3x2 {
                M11: scale,
                M12: 0.0,
                M21: 0.0,
                M22: scale,
                M31: dx,
                M32: dy,
            });
        }
    }

    /// CSS-space affine: p' = scale * p + (dx, dy).
    pub fn set_css_affine(&self, scale: f32, dx: f32, dy: f32) {
        unsafe {
            let _ = self.rt.SetTransform(&Matrix3x2 {
                M11: scale,
                M12: 0.0,
                M21: 0.0,
                M22: scale,
                M31: dx,
                M32: dy,
            });
        }
    }

    pub fn hdc(&self) -> HDC {
        self.hdc
    }

    fn dev_rect(&self, x: f32, y: f32, w: f32, h: f32) -> (i32, i32, i32, i32) {
        let x0 = (x * self.zoom).floor().max(0.0) as i32;
        let y0 = (y * self.zoom).floor().max(0.0) as i32;
        let x1 = ((x + w) * self.zoom).ceil().min(self.hwnd_w as f32) as i32;
        let y1 = ((y + h) * self.zoom).ceil().min(self.hwnd_h as f32) as i32;
        (x0, y0, x1.max(x0), y1.max(y0))
    }

    /// Copy the current BGRA pixels (device px, top-down) into `out`.
    pub fn copy_bgra_into(&self, out: &mut Vec<u8>) {
        let n = (self.hwnd_w.max(0) as usize) * (self.hwnd_h.max(0) as usize) * 4;
        out.resize(n, 0);
        if !self.bits.is_null() && n > 0 {
            unsafe {
                std::ptr::copy_nonoverlapping(self.bits, out.as_mut_ptr(), n);
            }
        }
    }

    /// Restore a CSS rect from a previously captured BGRA frame.
    pub fn restore_rect_bgra(&self, bg: &[u8], x: f32, y: f32, w: f32, h: f32) {
        let (x0, y0, x1, y1) = self.dev_rect(x, y, w, h);
        let full_w = self.hwnd_w.max(0) as usize;
        let n = full_w * self.hwnd_h.max(0) as usize * 4;
        if self.bits.is_null() || bg.len() < n || x1 <= x0 || y1 <= y0 {
            return;
        }
        let row_bytes = (x1 - x0) as usize * 4;
        unsafe {
            for row in y0..y1 {
                let off = (row as usize * full_w + x0 as usize) * 4;
                std::ptr::copy_nonoverlapping(
                    bg.as_ptr().add(off),
                    self.bits.add(off),
                    row_bytes,
                );
            }
        }
    }

    /// Force opaque interior only over a CSS rect (debug/perf-friendly).
    pub fn force_opaque_rect(&self, x: f32, y: f32, w: f32, h: f32) {
        let (x0, y0, x1, y1) = self.dev_rect(x, y, w, h);
        if self.bits.is_null() || x1 <= x0 || y1 <= y0 {
            return;
        }
        let full_w = self.hwnd_w as usize;
        unsafe {
            for row in y0..y1 {
                let start = (row as usize * full_w + x0 as usize) * 4;
                let end = (row as usize * full_w + x1 as usize) * 4;
                let slice = std::slice::from_raw_parts_mut(self.bits.add(start), end - start);
                for i in (0..slice.len()).step_by(4) {
                    let a = slice[i + 3] as u16;
                    if a == 0 || a == 255 {
                        continue;
                    }
                    let un = |c: u8| -> u8 { ((c as u16 * 255) / a).min(255) as u8 };
                    slice[i] = un(slice[i]);
                    slice[i + 1] = un(slice[i + 1]);
                    slice[i + 2] = un(slice[i + 2]);
                }
            }
        }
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

    pub fn end(&self) -> Result<(), String> {
        unsafe { self.rt.EndDraw(None, None).map_err(|e| e.to_string()) }
    }

    fn brush(&self, c: [u8; 4]) -> Result<ID2D1SolidColorBrush, String> {
        if let Some(b) = self.brushes.borrow().get(&c) {
            return Ok(b.clone());
        }
        let color = D2D1_COLOR_F {
            r: c[0] as f32 / 255.0,
            g: c[1] as f32 / 255.0,
            b: c[2] as f32 / 255.0,
            a: c[3] as f32 / 255.0,
        };
        let b = unsafe {
            self.rt
                .CreateSolidColorBrush(&color, None)
                .map_err(|e| e.to_string())?
        };
        self.brushes.borrow_mut().insert(c, b.clone());
        Ok(b)
    }

    pub fn fill_rect(&self, x: i32, y: i32, w: i32, h: i32, c: [u8; 4]) {
        if w <= 0 || h <= 0 {
            return;
        }
        let Ok(brush) = self.brush(c) else { return };
        let rc = D2D_RECT_F {
            left: x as f32,
            top: y as f32,
            right: (x + w) as f32,
            bottom: (y + h) as f32,
        };
        unsafe { self.rt.FillRectangle(&rc, &brush) };
    }

    pub fn overlay(&self, c: [u8; 4]) {
        let css_w = (self.hwnd_w as f32 / self.zoom).ceil() as i32;
        let css_h = (self.hwnd_h as f32 / self.zoom).ceil() as i32;
        self.fill_rect(0, 0, css_w, css_h, c);
    }

    pub fn fill_round_rect(&self, x: i32, y: i32, w: i32, h: i32, r: i32, c: [u8; 4]) {
        self.fill_round_rect_f(x as f32, y as f32, w as f32, h as f32, r.max(0) as f32, c);
    }

    pub fn fill_round_rect_f(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: [u8; 4]) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let Ok(brush) = self.brush(c) else { return };
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            radiusX: r.max(0.0),
            radiusY: r.max(0.0),
        };
        unsafe { self.rt.FillRoundedRectangle(&rr, &brush) };
    }

    pub fn stroke_round_rect_w(
        &self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        r: i32,
        thickness: i32,
        c: [u8; 4],
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        let Ok(brush) = self.brush(c) else { return };
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x as f32 + 0.5,
                top: y as f32 + 0.5,
                right: (x + w) as f32 - 0.5,
                bottom: (y + h) as f32 - 0.5,
            },
            radiusX: r.max(0) as f32,
            radiusY: r.max(0) as f32,
        };
        unsafe {
            self.rt
                .DrawRoundedRectangle(&rr, &brush, thickness.max(1) as f32, None)
        };
    }

    pub fn stroke_round_rect(&self, x: i32, y: i32, w: i32, h: i32, r: i32, c: [u8; 4]) {
        self.stroke_round_rect_w(x, y, w, h, r, 1, c);
    }

    /// CSS border-box inset stroke. `thickness` in CSS px (1 device px = 1/zoom).
    #[allow(clippy::too_many_arguments)]
    pub fn stroke_inside_round_rect_f(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        thickness: f32,
        c: [u8; 4],
        dashed: bool,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let t = thickness.max(0.4);
        let half = t * 0.5;
        let Ok(brush) = self.brush(c) else { return };
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x + half,
                top: y + half,
                right: x + w - half,
                bottom: y + h - half,
            },
            radiusX: (r - half).max(0.0),
            radiusY: (r - half).max(0.0),
        };
        unsafe {
            if dashed {
                let props = D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_FLAT,
                    endCap: D2D1_CAP_STYLE_FLAT,
                    dashCap: D2D1_CAP_STYLE_FLAT,
                    lineJoin: D2D1_LINE_JOIN_MITER,
                    miterLimit: 10.0,
                    dashStyle: D2D1_DASH_STYLE_DASH,
                    dashOffset: 0.0,
                };
                if let Ok(style) = self.factory.CreateStrokeStyle(&props, None) {
                    self.rt
                        .DrawRoundedRectangle(&rr, &brush, t, Some(&style));
                    return;
                }
            }
            self.rt.DrawRoundedRectangle(&rr, &brush, t, None);
        }
    }

    pub fn stroke_round_rect_dashed(
        &self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        r: i32,
        c: [u8; 4],
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        let Ok(brush) = self.brush(c) else { return };
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x as f32 + 0.5,
                top: y as f32 + 0.5,
                right: (x + w) as f32 - 0.5,
                bottom: (y + h) as f32 - 0.5,
            },
            radiusX: r.max(0) as f32,
            radiusY: r.max(0) as f32,
        };
        let props = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_FLAT,
            endCap: D2D1_CAP_STYLE_FLAT,
            dashCap: D2D1_CAP_STYLE_FLAT,
            lineJoin: D2D1_LINE_JOIN_MITER,
            miterLimit: 10.0,
            dashStyle: D2D1_DASH_STYLE_DASH,
            dashOffset: 0.0,
        };
        unsafe {
            if let Ok(style) = self.factory.CreateStrokeStyle(&props, None) {
                self.rt.DrawRoundedRectangle(&rr, &brush, 1.0, Some(&style));
            } else {
                self.rt.DrawRoundedRectangle(&rr, &brush, 1.0, None);
            }
        }
    }

    pub fn fill_ring(
        &self,
        cx: i32,
        cy: i32,
        r_outer: i32,
        r_inner: i32,
        start: f32,
        sweep: f32,
        c: [u8; 4],
    ) {
        self.fill_ring_f(
            cx as f32, cy as f32, r_outer as f32, r_inner as f32, start, sweep, c,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn fill_ring_f(
        &self,
        cx: f32,
        cy: f32,
        r_outer: f32,
        r_inner: f32,
        start: f32,
        sweep: f32,
        c: [u8; 4],
    ) {
        if r_outer <= 0.0 || sweep <= 0.0 {
            return;
        }
        let Ok(brush) = self.brush(c) else { return };
        let sweep = sweep.clamp(0.0, 1.0);
        let width = (r_outer - r_inner).max(0.6);
        let radius = (r_outer + r_inner) * 0.5;
        let ellipse = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: radius,
            radiusY: radius,
        };
        if sweep >= 0.999 {
            unsafe { self.rt.DrawEllipse(&ellipse, &brush, width, None) };
            return;
        }
        let a0 = -std::f32::consts::FRAC_PI_2 + start * std::f32::consts::TAU;
        let a1 = a0 + sweep * std::f32::consts::TAU;
        let ok = (|| -> Result<(), String> {
            unsafe {
                let geo = self.factory.CreatePathGeometry().map_err(|e| e.to_string())?;
                let sink = geo.Open().map_err(|e| e.to_string())?;
                let _ = sink.SetFillMode(D2D1_FILL_MODE_WINDING);
                let p0 = D2D_POINT_2F {
                    x: cx + r_outer * a0.cos(),
                    y: cy + r_outer * a0.sin(),
                };
                sink.BeginFigure(p0, D2D1_FIGURE_BEGIN_FILLED);
                let large = if sweep > 0.5 {
                    windows::Win32::Graphics::Direct2D::D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                };
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: D2D_POINT_2F {
                        x: cx + r_outer * a1.cos(),
                        y: cy + r_outer * a1.sin(),
                    },
                    size: windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F {
                        width: r_outer,
                        height: r_outer,
                    },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                    arcSize: large,
                });
                sink.AddLine(D2D_POINT_2F {
                    x: cx + r_inner * a1.cos(),
                    y: cy + r_inner * a1.sin(),
                });
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: D2D_POINT_2F {
                        x: cx + r_inner * a0.cos(),
                        y: cy + r_inner * a0.sin(),
                    },
                    size: windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F {
                        width: r_inner.max(0.6),
                        height: r_inner.max(0.6),
                    },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                    arcSize: large,
                });
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                sink.Close().map_err(|e| e.to_string())?;
                self.rt.FillGeometry(&geo, &brush, None::<&ID2D1Brush>);
            }
            Ok(())
        })();
        let _ = ok;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn stroke_polyline_f(&self, pts: &[[f32; 2]], thickness: f32, c: [u8; 4]) {
        for w in pts.windows(2) {
            self.stroke_line(w[0][0], w[0][1], w[1][0], w[1][1], thickness, c);
        }
    }

    /// Stroke an open polyline as one path so corners get a real round join.
    pub fn stroke_path_f(&self, pts: &[[f32; 2]], thickness: f32, c: [u8; 4]) {
        if pts.len() < 2 {
            return;
        }
        let Ok(brush) = self.brush(c) else { return };
        let style = self.round_stroke();
        let ok = (|| -> Result<(), String> {
            unsafe {
                let geo = self.factory.CreatePathGeometry().map_err(|e| e.to_string())?;
                let sink = geo.Open().map_err(|e| e.to_string())?;
                let _ = sink.SetFillMode(D2D1_FILL_MODE_WINDING);
                sink.BeginFigure(
                    D2D_POINT_2F { x: pts[0][0], y: pts[0][1] },
                    D2D1_FIGURE_BEGIN_HOLLOW,
                );
                for p in &pts[1..] {
                    sink.AddLine(D2D_POINT_2F { x: p[0], y: p[1] });
                }
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                sink.Close().map_err(|e| e.to_string())?;
                self.rt
                    .DrawGeometry(&geo, &brush, thickness.max(0.6), style.as_ref());
            }
            Ok(())
        })();
        let _ = ok;
    }

    /// Stroke a circular arc; angles are screen-space radians (y-down, positive = clockwise).
    #[allow(clippy::too_many_arguments)]
    pub fn stroke_arc_f(
        &self,
        cx: f32,
        cy: f32,
        r: f32,
        a0: f32,
        a1: f32,
        thickness: f32,
        c: [u8; 4],
    ) {
        let delta = a1 - a0;
        if r <= 0.0 || thickness <= 0.0 || delta.abs() < 1e-4 {
            return;
        }
        let Ok(brush) = self.brush(c) else { return };
        let style = self.round_stroke();
        let large = if delta.abs() > std::f32::consts::PI {
            D2D1_ARC_SIZE_LARGE
        } else {
            D2D1_ARC_SIZE_SMALL
        };
        let dir = if delta >= 0.0 {
            D2D1_SWEEP_DIRECTION_CLOCKWISE
        } else {
            D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
        };
        let ok = (|| -> Result<(), String> {
            unsafe {
                let geo = self.factory.CreatePathGeometry().map_err(|e| e.to_string())?;
                let sink = geo.Open().map_err(|e| e.to_string())?;
                let _ = sink.SetFillMode(D2D1_FILL_MODE_WINDING);
                sink.BeginFigure(
                    D2D_POINT_2F {
                        x: cx + r * a0.cos(),
                        y: cy + r * a0.sin(),
                    },
                    D2D1_FIGURE_BEGIN_HOLLOW,
                );
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: D2D_POINT_2F {
                        x: cx + r * a1.cos(),
                        y: cy + r * a1.sin(),
                    },
                    size: D2D_SIZE_F { width: r, height: r },
                    rotationAngle: 0.0,
                    sweepDirection: dir,
                    arcSize: large,
                });
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                sink.Close().map_err(|e| e.to_string())?;
                self.rt
                    .DrawGeometry(&geo, &brush, thickness.max(0.6), style.as_ref());
            }
            Ok(())
        })();
        let _ = ok;
    }

    pub fn fill_polygon(&self, pts: &[[f32; 2]], c: [u8; 4]) {
        if pts.len() < 3 {
            return;
        }
        let Ok(brush) = self.brush(c) else { return };
        let ok = (|| -> Result<(), String> {
            unsafe {
                let geo = self.factory.CreatePathGeometry().map_err(|e| e.to_string())?;
                let sink = geo.Open().map_err(|e| e.to_string())?;
                let _ = sink.SetFillMode(D2D1_FILL_MODE_WINDING);
                sink.BeginFigure(
                    D2D_POINT_2F {
                        x: pts[0][0],
                        y: pts[0][1],
                    },
                    D2D1_FIGURE_BEGIN_FILLED,
                );
                for p in &pts[1..] {
                    sink.AddLine(D2D_POINT_2F { x: p[0], y: p[1] });
                }
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                sink.Close().map_err(|e| e.to_string())?;
                self.rt.FillGeometry(&geo, &brush, None::<&ID2D1Brush>);
            }
            Ok(())
        })();
        let _ = ok;
    }

    pub fn fill_triangle(&self, cx: i32, cy: i32, w: i32, h: i32, dir: i32, c: [u8; 4]) {
        let Ok(brush) = self.brush(c) else { return };
        let tip_x = if dir < 0 {
            (cx - w / 2) as f32
        } else {
            (cx + w / 2) as f32
        };
        let base_x = if dir < 0 {
            (cx + w / 2) as f32
        } else {
            (cx - w / 2) as f32
        };
        let ok = (|| -> Result<(), String> {
            unsafe {
                let geo = self.factory.CreatePathGeometry().map_err(|e| e.to_string())?;
                let sink = geo.Open().map_err(|e| e.to_string())?;
                sink.BeginFigure(
                    D2D_POINT_2F {
                        x: tip_x,
                        y: cy as f32,
                    },
                    D2D1_FIGURE_BEGIN_FILLED,
                );
                sink.AddLine(D2D_POINT_2F {
                    x: base_x,
                    y: (cy - h / 2) as f32,
                });
                sink.AddLine(D2D_POINT_2F {
                    x: base_x,
                    y: (cy + h / 2) as f32,
                });
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                sink.Close().map_err(|e| e.to_string())?;
                self.rt.FillGeometry(&geo, &brush, None::<&ID2D1Brush>);
            }
            Ok(())
        })();
        let _ = ok;
    }

    fn weight_key(w: i32) -> i32 {
        if w >= 700 {
            700
        } else if w >= 600 {
            600
        } else if w >= 500 {
            500
        } else {
            400
        }
    }

    fn dwrite_weight(w: i32) -> DWRITE_FONT_WEIGHT {
        match Self::weight_key(w) {
            700 => DWRITE_FONT_WEIGHT_BOLD,
            600 => DWRITE_FONT_WEIGHT_SEMI_BOLD,
            500 => DWRITE_FONT_WEIGHT_MEDIUM,
            _ => DWRITE_FONT_WEIGHT_REGULAR,
        }
    }

    fn text_format(
        &mut self,
        px: f32,
        weight: i32,
        face: u8,
        align: u8,
    ) -> Option<IDWriteTextFormat> {
        let px = px.max(1.0);
        let key = (px.to_bits(), Self::weight_key(weight), face, align);
        if let Some(f) = self.formats.get(&key) {
            return Some(f.clone());
        }
        let family = match face {
            1 => w!("Cascadia Mono"),
            2 => w!("Cascadia Code"),
            3 => w!("Segoe UI Symbol"),
            _ => w!("Segoe UI"),
        };
        unsafe {
            // Segoe UI has no Medium (500); CSS 500 resolves to Regular,
            // while DirectWrite's default matching lands on semibold.
            let dw_weight = if (face == 0 || face == 3) && Self::weight_key(weight) == 500 {
                DWRITE_FONT_WEIGHT_REGULAR
            } else {
                Self::dwrite_weight(weight)
            };
            let fmt: IDWriteTextFormat = self
                .dw
                .CreateTextFormat(
                    family,
                    None,
                    dw_weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    px,
                    w!("zh-cn"),
                )
                .ok()?;
            let text_align = match align {
                1 => DWRITE_TEXT_ALIGNMENT_CENTER,
                2 => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_LEADING,
            };
            let _ = fmt.SetTextAlignment(text_align);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if face == 0 || face == 3 {
                let trimming = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let sign = self.dw.CreateEllipsisTrimmingSign(&fmt).ok();
                let _ = fmt.SetTrimming(&trimming, sign.as_ref());
            }
            self.formats.insert(key, fmt.clone());
            Some(fmt)
        }
    }

    /// CSS ascent/descent in device pixels. Chromium rounds each to an integer
    /// device pixel after `zoom`; DWrite reports fractional DIPs. Using the
    /// rounded values makes our baselines land where master CSS puts them.
    fn metrics_dev(&self, px: f32, face: u8) -> (f32, f32) {
        let (a, d) = if face == 0 || face == 3 {
            (SEGOE_ASC, SEGOE_DESC)
        } else {
            (CASCADIA_ASC, CASCADIA_DESC)
        };
        let fs_dev = px.max(0.0) * self.zoom;
        ((fs_dev * a).round(), (fs_dev * d).round())
    }

    /// CSS normal line-height in CSS px (content box height).
    pub fn line_height_normal(&self, px: f32, face: u8) -> f32 {
        let (a, d) = self.metrics_dev(px, face);
        (a + d) / self.zoom
    }

    /// Baseline offset from the line-box top, matching Chromium's half-leading.
    /// `line_height`: explicit CSS line-height in px; None = normal.
    pub fn baseline_offset(&self, px: f32, face: u8, line_height: Option<f32>) -> f32 {
        let (a, d) = self.metrics_dev(px, face);
        let content = (a + d) / self.zoom;
        let line = line_height.unwrap_or(content);
        (a + (line - content) * self.zoom * 0.5) / self.zoom
    }

    pub fn asc_css(&self, px: f32, face: u8) -> f32 {
        self.metrics_dev(px, face).0 / self.zoom
    }

    pub fn x_height_css(&self, px: f32, face: u8) -> f32 {
        let ratio = if face == 0 { 1024.0 / 2048.0 } else { 1060.0 / 2048.0 };
        px * ratio
    }

    /// Whole-string layout. CSS letter-spacing is applied via
    /// IDWriteTextLayout1::SetCharacterSpacing (trailing spacing, like CSS);
    /// the returned layout must stay alive until DrawTextLayout returns.
    fn make_layout(
        &self,
        s: &str,
        fmt: &IDWriteTextFormat,
        px: f32,
        tracking_em: f32,
        w: f32,
        h: f32,
    ) -> Option<IDWriteTextLayout> {
        // Single-line API: HTML/CSS collapses CR/LF/TAB to spaces (normal/nowrap).
        // DWrite treats CR/LF as a hard line break, which also makes
        // GetLineMetrics fail when we only ask for one line.
        let clean: String = s
            .chars()
            .map(|c| if matches!(c, '\r' | '\n' | '\t') { ' ' } else { c })
            .collect();
        let wide: Vec<u16> = clean.encode_utf16().collect();
        if wide.is_empty() {
            return None;
        }
        let layout_w = if w > 0.0 { w } else { 4096.0 };
        let layout_h = if h > 0.0 { h } else { px * 3.0 };
        unsafe {
            let layout: IDWriteTextLayout =
                self.dw.CreateTextLayout(&wide, fmt, layout_w, layout_h).ok()?;
            if tracking_em.abs() > 0.00001 {
                if let Ok(l1) = layout.cast::<IDWriteTextLayout1>() {
                    let spacing = tracking_em * px;
                    let _ = l1.SetCharacterSpacing(
                        0.0,
                        spacing,
                        0.0,
                        DWRITE_TEXT_RANGE {
                            startPosition: 0,
                            length: wide.len() as u32,
                        },
                    );
                }
            }
            Some(layout)
        }
    }

    fn measure_f(&mut self, s: &str, px: f32, weight: i32, face: u8, tracking_em: f32) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        let key = MeasureKey {
            s: s.to_string(),
            px: px.to_bits(),
            weight,
            face,
            tracking: tracking_em.to_bits(),
        };
        if let Some(w) = self.measures.borrow().get(&key) {
            return *w;
        }
        let rough = (s.chars().count() as f32) * px * 0.5;
        let Some(fmt) = self.text_format(px, weight, face, 0) else {
            return rough;
        };
        let Some(layout) = self.make_layout(s, &fmt, px, tracking_em, 4096.0, px * 3.0) else {
            return rough;
        };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        let w = unsafe {
            if layout.GetMetrics(&mut metrics).is_err() {
                rough
            } else {
                metrics.widthIncludingTrailingWhitespace
            }
        };
        let mut m = self.measures.borrow_mut();
        if m.len() > 8192 {
            m.clear();
        }
        m.insert(key, w);
        w
    }

    fn baseline_f(&mut self, s: &str, px: f32, weight: i32, face: u8) -> f32 {
        let probe = if s.is_empty() { "A" } else { s };
        let key = MeasureKey {
            s: probe.to_string(),
            px: px.to_bits(),
            weight,
            face,
            tracking: 0,
        };
        if let Some(b) = self.baselines.borrow().get(&key) {
            return *b;
        }
        let rough = px * 0.8;
        let Some(fmt) = self.text_format(px, weight, face, 0) else {
            return rough;
        };
        let Some(layout) = self.make_layout(probe, &fmt, px, 0.0, 4096.0, px * 3.0) else {
            return rough;
        };
        let mut lines = [DWRITE_LINE_METRICS::default()];
        let mut count = 0u32;
        let b = unsafe {
            if layout.GetLineMetrics(Some(&mut lines), &mut count).is_err() || count == 0 {
                rough
            } else {
                lines[0].baseline
            }
        };
        let mut m = self.baselines.borrow_mut();
        if m.len() > 8192 {
            m.clear();
        }
        m.insert(key, b);
        b
    }

    pub fn measure(&mut self, s: &str, px: i32, weight: i32, mono: bool) -> f32 {
        self.measure_f(s, px as f32, weight, if mono { 1 } else { 0 }, 0.0)
    }

    pub fn measure_f_face(
        &mut self,
        s: &str,
        px: f32,
        weight: i32,
        face: u8,
        tracking_em: f32,
    ) -> f32 {
        self.measure_f(s, px, weight, face, tracking_em)
    }

    pub fn measure_tracked(
        &mut self,
        s: &str,
        px: f32,
        weight: i32,
        mono: bool,
        tracking_em: f32,
    ) -> f32 {
        self.measure_f(s, px, weight, if mono { 1 } else { 0 }, tracking_em)
    }

    pub fn baseline(&mut self, s: &str, px: i32, weight: i32, mono: bool) -> f32 {
        self.baseline_f(s, px as f32, weight, if mono { 1 } else { 0 })
    }

    pub fn baseline_px(&mut self, s: &str, px: f32, weight: i32, mono: bool) -> f32 {
        self.baseline_f(s, px, weight, if mono { 1 } else { 0 })
    }

    pub fn text(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        color: [u8; 4],
        px: i32,
        semibold: bool,
    ) {
        let weight = if semibold { 600 } else { 400 };
        self.draw_text(
            x as f32, y as f32, w as f32, h as f32, s, color, px as f32, weight, 0, 0, 0.0,
            None, None,
        );
    }

    pub fn text_w(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        color: [u8; 4],
        px: i32,
        weight: i32,
    ) {
        self.draw_text(
            x as f32, y as f32, w as f32, h as f32, s, color, px as f32, weight, 0, 0, 0.0,
            None, None,
        );
    }

    pub fn text_center(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        color: [u8; 4],
        px: i32,
        semibold: bool,
    ) {
        let weight = if semibold { 600 } else { 400 };
        self.draw_text(
            x as f32, y as f32, w as f32, h as f32, s, color, px as f32, weight, 0, 1, 0.0,
            None, None,
        );
    }

    pub fn text_mono(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        color: [u8; 4],
        px: i32,
        semibold: bool,
    ) {
        let weight = if semibold { 600 } else { 400 };
        self.draw_text(
            x as f32, y as f32, w as f32, h as f32, s, color, px as f32, weight, 1, 0, 0.0,
            None, None,
        );
    }

    pub fn text_mono_w(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        color: [u8; 4],
        px: i32,
        weight: i32,
    ) {
        self.draw_text(
            x as f32, y as f32, w as f32, h as f32, s, color, px as f32, weight, 1, 0, 0.0,
            None, None,
        );
    }

    pub fn text_tracked(
        &mut self,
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
        self.draw_text(
            x as f32, y as f32, w as f32, h as f32, s, color, px as f32, weight,
            if mono { 1 } else { 0 }, 0, tracking_em, None, None,
        );
    }

    /// CSS-px float variant. `face`: 0 Segoe UI, 1 Cascadia Mono, 2 Cascadia Code.
    pub fn text_f(
        &mut self,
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
        self.draw_text(
            x, y, w, h, s, color, px, weight, face, if center { 1 } else { 0 }, tracking_em,
            None, None,
        );
    }

    /// Full CSS-text control: float px, align 0/1/2, optional line-height
    /// (CSS px, None = normal) and optional explicit baseline y (CSS px).
    #[allow(clippy::too_many_arguments)]
    pub fn text_ex(
        &mut self,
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
        self.draw_text(
            x, line_top, w, (px * 4.0 + 32.0).max(48.0), s, color, px, weight, face, align,
            tracking_em, line_height, baseline_y,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        _h: f32,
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
        if w <= 0.0 || s.is_empty() {
            return;
        }
        let key = TextKey {
            s: s.to_string(),
            px: px.max(1.0).to_bits(),
            weight: Self::weight_key(weight),
            face,
            align,
            tracking: tracking_em.to_bits(),
            w: w.to_bits(),
        };
        let (layout, dw_baseline) = {
            let cached = self.layouts.borrow().get(&key).map(|c| (c.layout.clone(), c.baseline));
            if let Some(v) = cached {
                v
            } else {
                let Some(fmt) = self.text_format(px, weight, face, align) else {
                    return;
                };
                let Some(layout) = self.make_layout(s, &fmt, px, tracking_em, w, 0.0) else {
                    return;
                };
                let mut lines = [DWRITE_LINE_METRICS::default()];
                let mut count = 0u32;
                let dw_baseline = unsafe {
                    if layout.GetLineMetrics(Some(&mut lines), &mut count).is_ok() && count > 0 {
                        lines[0].baseline
                    } else {
                        px * 0.8
                    }
                };
                let mut map = self.layouts.borrow_mut();
                if map.len() > 8192 {
                    map.clear();
                }
                map.insert(
                    key,
                    CachedText {
                        layout: layout.clone(),
                        baseline: dw_baseline,
                    },
                );
                (layout, dw_baseline)
            }
        };
        let Ok(brush) = self.brush(color) else { return };
        let target_baseline = baseline_y
            .unwrap_or_else(|| y + self.baseline_offset(px, face, line_height));
        let origin = D2D_POINT_2F {
            x,
            y: target_baseline - dw_baseline,
        };
        unsafe {
            self.rt.DrawTextLayout(
                origin,
                &layout,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
        }
    }

    fn round_stroke(&self) -> Option<windows::Win32::Graphics::Direct2D::ID2D1StrokeStyle> {
        if let Some(s) = self.stroke.borrow().as_ref() {
            return Some(s.clone());
        }
        let props = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            miterLimit: 10.0,
            dashStyle: D2D1_DASH_STYLE_SOLID,
            dashOffset: 0.0,
        };
        let s = unsafe { self.factory.CreateStrokeStyle(&props, None).ok() }?;
        *self.stroke.borrow_mut() = Some(s.clone());
        Some(s)
    }

    pub fn stroke_line(&self, x0: f32, y0: f32, x1: f32, y1: f32, thickness: f32, c: [u8; 4]) {
        let Ok(brush) = self.brush(c) else { return };
        let style = self.round_stroke();
        unsafe {
            self.rt.DrawLine(
                D2D_POINT_2F { x: x0, y: y0 },
                D2D_POINT_2F { x: x1, y: y1 },
                &brush,
                thickness.max(0.6),
                style.as_ref(),
            );
        }
    }

    pub fn stroke_lines(&self, pts: &[[f32; 2]], thickness: f32, c: [u8; 4]) {
        for w in pts.windows(2) {
            self.stroke_line(w[0][0], w[0][1], w[1][0], w[1][1], thickness, c);
        }
    }

    pub fn stroke_ellipse(&self, cx: f32, cy: f32, rx: f32, ry: f32, thickness: f32, c: [u8; 4]) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let Ok(brush) = self.brush(c) else { return };
        let style = self.round_stroke();
        let ellipse = D2D1_ELLIPSE {
            point: D2D_POINT_2F { x: cx, y: cy },
            radiusX: rx,
            radiusY: ry,
        };
        unsafe {
            self.rt
                .DrawEllipse(&ellipse, &brush, thickness.max(0.6), style.as_ref());
        }
    }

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
            self.bitmaps.borrow_mut().insert(key.to_string(), bmp.clone());
            bmp
        };
        self.draw_bitmap_full(&bmp);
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
        let size = D2D_SIZE_U { width: w, height: h };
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
