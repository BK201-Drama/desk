#![cfg(windows)]

use super::*;

impl Frame {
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
                    self.rt.DrawRoundedRectangle(&rr, &brush, t, Some(&style));
                    return;
                }
            }
            self.rt.DrawRoundedRectangle(&rr, &brush, t, None);
        }
    }

    pub fn stroke_round_rect_dashed(&self, x: i32, y: i32, w: i32, h: i32, r: i32, c: [u8; 4]) {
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
            cx as f32,
            cy as f32,
            r_outer as f32,
            r_inner as f32,
            start,
            sweep,
            c,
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
                let geo = self
                    .factory
                    .CreatePathGeometry()
                    .map_err(|e| e.to_string())?;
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

    pub(crate) fn round_stroke(
        &self,
    ) -> Option<windows::Win32::Graphics::Direct2D::ID2D1StrokeStyle> {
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
}
