//! Direct2D + DirectWrite frame. Coordinates are CSS px; the RT transform is zoom.
#![cfg(windows)]

pub(crate) use image::{Rgba, RgbaImage};
use crate::host::lru::{Lru, TEXT_CACHE_CAP};
use std::cell::RefCell;
use std::collections::HashMap;
pub(crate) use windows::core::{w, Interface};
pub(crate) use windows::Foundation::Numerics::Matrix3x2;
pub(crate) use windows::Win32::Foundation::{HANDLE, HWND, RECT};
pub(crate) use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_FILL_MODE_WINDING,
    D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
pub(crate) use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Brush, ID2D1DCRenderTarget, ID2D1Factory,
    ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE,
    D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES,
    D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_DASH, D2D1_DASH_STYLE_SOLID,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_LINE_JOIN_MITER, D2D1_LINE_JOIN_ROUND,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
    D2D1_RENDER_TARGET_USAGE_GDI_COMPATIBLE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
pub(crate) use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout, IDWriteTextLayout1,
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM,
    DWRITE_FONT_WEIGHT_REGULAR, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_LINE_METRICS,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
pub(crate) use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
pub(crate) use windows::Win32::Graphics::Gdi::{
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
    layouts: RefCell<Lru<TextKey, CachedText>>,
    measures: RefCell<Lru<MeasureKey, f32>>,
    baselines: RefCell<Lru<MeasureKey, f32>>,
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
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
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
                layouts: RefCell::new(Lru::new(TEXT_CACHE_CAP)),
                measures: RefCell::new(Lru::new(TEXT_CACHE_CAP)),
                baselines: RefCell::new(Lru::new(TEXT_CACHE_CAP)),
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
            let _ = self
                .rt
                .SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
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
            let _ = self
                .rt
                .SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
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
                std::ptr::copy_nonoverlapping(bg.as_ptr().add(off), self.bits.add(off), row_bytes);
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
}

mod blit;
mod fill;
mod path;
mod text;
