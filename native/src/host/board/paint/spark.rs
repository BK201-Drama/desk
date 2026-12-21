#![cfg(windows)]

use super::*;

pub(crate) struct RingSeg {
    pub pct: f32,
    pub color: [u8; 4],
    pub name: String,
    pub label: String,
    pub kind_app: bool,
}

/// SVG `.sys-res-seg`: r=30, stroke 6.5, rotate -90, linecap butt.
pub(crate) fn paint_sys_ring_segs(
    ctx: &mut PaintCtx<'_>,
    ring_x: f32,
    ring_y: f32,
    ring: f32,
    segs: &[RingSeg],
    overview_pct: &str,
    overview_sub: &str,
) {
    let scale = ring / 78.0;
    let radius = 30.0 * scale;
    let stroke = 6.5 * scale;
    let hot_stroke = 8.0 * scale;
    let cx = ring_x + ring * 0.5;
    let cy = ring_y + ring * 0.5;
    let ix = ring_x.round() as i32;
    let iy = ring_y.round() as i32;
    let iw = ring.round() as i32;
    ctx.board.hit_dirty_override = Some(expand_rect((ix, iy, iw, iw), 8));
    ctx.board.push_hit(Hit {
        x: ix,
        y: iy,
        w: iw,
        h: iw,
        action: Action::Hover,
    });
    ctx.board.hit_dirty_override = None;

    let active = ring_active_seg(ctx.board.pointer_css(), cx, cy, radius, stroke, segs);
    let mut start = 0.0f32;
    for (i, seg) in segs.iter().enumerate() {
        let sweep = (seg.pct / 100.0).clamp(0.0, 1.0);
        if sweep <= 0.0 {
            continue;
        }
        let mut c = seg.color;
        let mut w = stroke;
        if let Some(ai) = active {
            if ai == i {
                w = hot_stroke;
            } else {
                c[3] = ((c[3] as f32) * 0.35).round() as u8;
            }
        }
        let a0 = -std::f32::consts::FRAC_PI_2 + start * std::f32::consts::TAU;
        let a1 = a0 + sweep * std::f32::consts::TAU;
        stroke_arc_butt_f(ctx.frame, cx, cy, radius, a0, a1, w, c);
        start += sweep;
    }

    let (pct_text, sub_text, sub_is_app) = match active.and_then(|i| segs.get(i)) {
        Some(seg) if seg.kind_app => (seg.label.clone(), short_app_name(&seg.name), true),
        Some(seg) => (format!("{}%", seg.pct.round() as i32), "空闲".into(), false),
        None => (overview_pct.to_string(), overview_sub.to_string(), false),
    };

    let inset = ring_x + 7.0;
    let cw = ring - 14.0;
    let pct_lh = 10.0 * 1.05;
    let sub_lh = 7.0 * 1.05;
    let block_h = pct_lh + sub_lh;
    let inner_top = ring_y + 7.0;
    let pct_top = inner_top + (ring - 14.0 - block_h) * 0.5;
    txt(
        ctx.frame,
        inset,
        pct_top,
        cw,
        &pct_text,
        INK,
        10.0,
        700,
        FACE_CODE,
        A_CENTER,
        0.0,
        Some(pct_lh),
    );
    let (sub_color, sub_weight) = if sub_is_app {
        (ACCENT, 600)
    } else {
        ([26, 35, 50, 115], 400)
    };
    txt(
        ctx.frame,
        inset,
        pct_top + pct_lh,
        cw,
        &sub_text,
        sub_color,
        7.0,
        sub_weight,
        FACE_CODE,
        A_CENTER,
        0.0,
        Some(sub_lh),
    );
}

fn ring_active_seg(
    pointer: Option<(i32, i32)>,
    cx: f32,
    cy: f32,
    radius: f32,
    stroke: f32,
    segs: &[RingSeg],
) -> Option<usize> {
    let (px, py) = pointer?;
    let dx = px as f32 + 0.5 - cx;
    let dy = py as f32 + 0.5 - cy;
    let dist = dx.hypot(dy);
    let inner = radius - stroke * 0.7;
    let outer = radius + stroke * 0.9;
    if dist < inner || dist > outer {
        return None;
    }
    let t = (dy.atan2(dx) + std::f32::consts::FRAC_PI_2).rem_euclid(std::f32::consts::TAU)
        / std::f32::consts::TAU;
    let mut acc = 0.0f32;
    for (i, seg) in segs.iter().enumerate() {
        let sweep = (seg.pct / 100.0).clamp(0.0, 1.0);
        if t < acc + sweep || i + 1 == segs.len() {
            return Some(i);
        }
        acc += sweep;
    }
    None
}

pub(crate) fn soft_max(vals: &[f64]) -> f64 {
    let mut s: Vec<f64> = vals
        .iter()
        .copied()
        .filter(|n| n.is_finite() && *n >= 0.0)
        .collect();
    if s.is_empty() {
        return 1.0;
    }
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let peak = *s.last().unwrap_or(&0.0);
    if peak <= 0.0 {
        return 1.0;
    }
    let rank = if s.len() >= 2 {
        ((s.len() - 1) as f64 * 0.85).floor() as usize
    } else {
        0
    }
    .min(s.len().saturating_sub(2));
    let high = s[rank];
    (high * 1.35).max(peak * 0.45).max(1.0)
}

pub(crate) fn smooth_series(series: &[f64]) -> Vec<f64> {
    if series.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(series.len());
    let mut prev = series[0].max(0.0);
    for v in series {
        let n = if v.is_finite() { v.max(0.0) } else { 0.0 };
        prev = prev * 0.65 + n * 0.35;
        out.push(prev);
    }
    out
}

pub(crate) fn spark_points(series: &[f64], w: f32, h: f32, pad_y: f32, max: f64) -> Vec<[f32; 2]> {
    if series.is_empty() {
        return Vec::new();
    }
    let n = series.len();
    let usable = (h - pad_y * 2.0).max(1.0);
    let step = if n <= 1 { 0.0 } else { w / (n as f32 - 1.0) };
    series
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let clipped = v.clamp(0.0, max);
            [
                if n <= 1 { w * 0.5 } else { i as f32 * step },
                h - pad_y - (clipped / max) as f32 * usable,
            ]
        })
        .collect()
}

pub(crate) fn out_last(v: &[[f32; 2]]) -> &[f32; 2] {
    v.last().unwrap_or(&[0.0, 0.0])
}

/// Midpoint quadratic sample (same geometry as the SVG path in sys-res/model.ts).
pub(crate) fn sample_smooth_line(pts: &[[f32; 2]]) -> Vec<[f32; 2]> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    let sub = 6;
    let n = pts.len();
    for i in 1..n - 1 {
        let p = pts[i];
        let nx = pts[i + 1];
        let mid = [(p[0] + nx[0]) * 0.5, (p[1] + nx[1]) * 0.5];
        let end = if i == n - 2 { nx } else { mid };
        let start = *out_last(&out);
        for k in 1..=sub {
            let t = k as f32 / sub as f32;
            let u = 1.0 - t;
            let x = u * u * start[0] + 2.0 * u * t * p[0] + t * t * end[0];
            let y = u * u * start[1] + 2.0 * u * t * p[1] + t * t * end[1];
            out.push([x, y]);
        }
        if i != n - 2 {
            let last = *out_last(&out);
            if (last[0] - mid[0]).abs() > 0.01 || (last[1] - mid[1]).abs() > 0.01 {
                out.push(mid);
            }
        }
    }
    out
}

pub(crate) fn paint_spark(
    img: &mut Frame,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    down: &[f64],
    up: &[f64],
) {
    let base_y = h - 3.0;
    stroke_line(img, x, y + base_y, x + w, y + base_y, 1.0, [26, 35, 50, 26]);
    let down_s = smooth_series(down);
    let up_s = smooth_series(up);
    if down_s.is_empty() && up_s.is_empty() {
        return;
    }
    let mut all = down_s.clone();
    all.extend(up_s.iter().copied());
    let max = soft_max(&all);
    let dn = spark_points(&down_s, w, h, 3.0, max);
    let un = spark_points(&up_s, w, h, 3.0, max);
    if dn.len() >= 1 {
        let line = sample_smooth_line(&dn);
        if line.len() >= 2 {
            let mut poly = Vec::with_capacity(line.len() + 2);
            for p in &line {
                poly.push([x + p[0], y + p[1]]);
            }
            let first = line[0];
            let last = *line.last().unwrap();
            poly.push([x + last[0], y + base_y]);
            poly.push([x + first[0], y + base_y]);
            fill_polygon(img, &poly, [45, 106, 79, 41]);
            let stroked: Vec<[f32; 2]> = line.iter().map(|p| [x + p[0], y + p[1]]).collect();
            stroke_polyline_f(img, &stroked, 1.6, [45, 106, 79, 255]);
        }
    }
    if un.len() >= 1 {
        let line = sample_smooth_line(&un);
        if line.len() >= 2 {
            let stroked: Vec<[f32; 2]> = line.iter().map(|p| [x + p[0], y + p[1]]).collect();
            stroke_polyline_f(img, &stroked, 1.35, [82, 183, 136, 230]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_zero_start_is_svg_negative_y() {
        let a0 = -std::f32::consts::FRAC_PI_2;
        assert!((a0.sin() + 1.0).abs() < 1e-5);
        assert!(a0.cos().abs() < 1e-5);
    }

    #[test]
    fn pointer_on_top_hits_first_segment() {
        let segs = [
            RingSeg {
                pct: 50.0,
                color: [0; 4],
                name: "a".into(),
                label: "1".into(),
                kind_app: true,
            },
            RingSeg {
                pct: 50.0,
                color: [0; 4],
                name: "b".into(),
                label: "2".into(),
                kind_app: false,
            },
        ];
        let i = ring_active_seg(Some((24, 6)), 24.0, 24.0, 18.46, 4.0, &segs);
        assert_eq!(i, Some(0));
    }
}
