#![cfg(windows)]

use super::*;

impl Frame {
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
                let geo = self
                    .factory
                    .CreatePathGeometry()
                    .map_err(|e| e.to_string())?;
                let sink = geo.Open().map_err(|e| e.to_string())?;
                let _ = sink.SetFillMode(D2D1_FILL_MODE_WINDING);
                sink.BeginFigure(
                    D2D_POINT_2F {
                        x: pts[0][0],
                        y: pts[0][1],
                    },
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
                let geo = self
                    .factory
                    .CreatePathGeometry()
                    .map_err(|e| e.to_string())?;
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
                    size: D2D_SIZE_F {
                        width: r,
                        height: r,
                    },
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

    /// SVG `stroke-linecap: butt` arc. Debug GDI-compatible RT fills pie
    /// wedges via `FillGeometry`; stroking the centreline matches Chromium.
    #[allow(clippy::too_many_arguments)]
    pub fn stroke_arc_butt_f(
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
        let width = thickness.max(0.6);
        if delta.abs() >= std::f32::consts::TAU * 0.999 {
            let ellipse = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: r,
                radiusY: r,
            };
            unsafe { self.rt.DrawEllipse(&ellipse, &brush, width, None) };
            return;
        }
        let props = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_FLAT,
            endCap: D2D1_CAP_STYLE_FLAT,
            dashCap: D2D1_CAP_STYLE_FLAT,
            lineJoin: D2D1_LINE_JOIN_MITER,
            miterLimit: 10.0,
            dashStyle: D2D1_DASH_STYLE_SOLID,
            dashOffset: 0.0,
        };
        let style = unsafe { self.factory.CreateStrokeStyle(&props, None).ok() };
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
                let geo = self
                    .factory
                    .CreatePathGeometry()
                    .map_err(|e| e.to_string())?;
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
                    size: D2D_SIZE_F {
                        width: r,
                        height: r,
                    },
                    rotationAngle: 0.0,
                    sweepDirection: dir,
                    arcSize: large,
                });
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                sink.Close().map_err(|e| e.to_string())?;
                self.rt.DrawGeometry(&geo, &brush, width, style.as_ref());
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
                let geo = self
                    .factory
                    .CreatePathGeometry()
                    .map_err(|e| e.to_string())?;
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
                let geo = self
                    .factory
                    .CreatePathGeometry()
                    .map_err(|e| e.to_string())?;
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
}
