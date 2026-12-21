//! System resource card.
#![cfg(windows)]

use super::*;

pub(crate) fn paint_sys(ctx: &mut PaintCtx<'_>, x: f32, y: f32, w: f32) -> f32 {
    let b = bp(ctx.frame);
    let pad_x = tok("sys.padX", 6) as f32;
    let pad_y = tok("sys.padY", 3) as f32;
    let ring = tok("sys.ring", 48) as f32;
    let h = b * 2.0 + pad_y * 2.0 + ring;
    fill_box(ctx.frame, x, y, w, h, 8.0, [255, 255, 255, 97]);
    box_border(ctx.frame, x, y, w, h, 8.0, [26, 35, 50, 31], false);
    let Some(s) = ctx.data.sys.as_ref() else {
        txt(
            ctx.frame,
            x + b + pad_x,
            y + b + pad_y + 2.0,
            w - 2.0 * (b + pad_x),
            "采样中…",
            INK_SOFT,
            9.0,
            400,
            FACE_UI,
            A_LEFT,
            0.0,
            None,
        );
        return y + h;
    };
    let cx0 = x + b + pad_x;
    let cy0 = y + b + pad_y;
    let cw = w - 2.0 * (b + pad_x);
    push_clip(ctx.frame, x, y, w, h);
    let mem_pct = if s.mem_total_bytes == 0 {
        0.0
    } else {
        (s.mem_used_bytes as f32 / s.mem_total_bytes as f32) * 100.0
    };
    let cpu = s.cpu_pct.clamp(0.0, 100.0);
    let ring1_x = cx0;
    let ring2_x = cx0 + ring + 4.0;
    let ring_y = cy0;
    let mem_segs = mem_ring_segs(s);
    let cpu_segs = cpu_ring_segs(s, cpu);
    paint_sys_ring_segs(
        ctx,
        ring1_x,
        ring_y,
        ring,
        &mem_segs,
        &format!("{}%", mem_pct.round() as i32),
        &format_mem_sub(s.mem_used_bytes, s.mem_total_bytes),
    );
    paint_sys_ring_segs(
        ctx,
        ring2_x,
        ring_y,
        ring,
        &cpu_segs,
        &format!("{}%", cpu.round() as i32),
        "CPU",
    );

    // `.sys-res-net { margin-left: auto }` — spare width sits between rings and chart.
    let chart_w = tok("sys.chartW", 72) as f32;
    let chart_h = tok("sys.chartH", 36) as f32;
    let rates_w = 3.2 * 9.5;
    let net_x = sys_net_x(cx0, cw, ring, chart_w, rates_w);
    let chart_x = net_x + 8.0;
    let chart_y = cy0 + (ring - chart_h) * 0.5;
    // border-left 1px rgba(26,35,50,0.1), height = chart height
    fill_box(ctx.frame, net_x, chart_y, b, chart_h, 0.0, [26, 35, 50, 26]);
    paint_spark(
        ctx.frame,
        chart_x,
        chart_y,
        chart_w,
        chart_h,
        &ctx.data.net_down,
        &ctx.data.net_up,
    );
    let rates_x = chart_x + chart_w + 6.0;
    let rates_y = cy0 + (ring - (9.5 * 2.0 + 4.0)) * 0.5;
    let arrow_w = 0.85 * 9.5;
    let dl_s = format_rate(s.net_down_bps);
    let ul_s = format_rate(s.net_up_bps);
    // dl: Cascadia Code 9.5 / 700 accent
    txt(
        ctx.frame,
        rates_x,
        rates_y,
        arrow_w + 1.0,
        "↓",
        [45, 106, 79, 217],
        9.5,
        700,
        FACE_CODE,
        A_LEFT,
        0.0,
        Some(9.5),
    );
    txt(
        ctx.frame,
        rates_x + arrow_w + 2.0,
        rates_y,
        (rates_w - arrow_w - 2.0).max(8.0),
        &dl_s,
        ACCENT,
        9.5,
        700,
        FACE_CODE,
        A_LEFT,
        0.0,
        Some(9.5),
    );
    // ul: alpha .72 accent, weight 600
    let ul_top = rates_y + 9.5 + 4.0;
    txt(
        ctx.frame,
        rates_x,
        ul_top,
        arrow_w + 1.0,
        "↑",
        [45, 106, 79, 156],
        9.5,
        600,
        FACE_CODE,
        A_LEFT,
        0.0,
        Some(9.5),
    );
    txt(
        ctx.frame,
        rates_x + arrow_w + 2.0,
        ul_top,
        (rates_w - arrow_w - 2.0).max(8.0),
        &ul_s,
        [45, 106, 79, 184],
        9.5,
        600,
        FACE_CODE,
        A_LEFT,
        0.0,
        Some(9.5),
    );
    pop_clip(ctx.frame);
    y + h
}

const APP_COLORS: [[u8; 4]; 3] = [
    [45, 106, 79, 255],
    [82, 183, 136, 255],
    [149, 213, 178, 255],
];
const REST_C: [u8; 4] = [26, 35, 50, 36];

fn mem_ring_segs(s: &SysResSnapshotDto) -> Vec<RingSeg> {
    let mut segs = Vec::new();
    if s.mem_total_bytes > 0 {
        let mut apps: Vec<&crate::domain::sys_res::SysResAppDto> = s.apps.iter().collect();
        apps.sort_by(|a, b| b.mem_bytes.cmp(&a.mem_bytes));
        let mut used = 0.0f32;
        for (i, a) in apps.iter().take(3).enumerate() {
            let p = (a.mem_bytes as f32 / s.mem_total_bytes as f32 * 100.0).clamp(0.0, 100.0);
            if p > 0.0 {
                segs.push(RingSeg {
                    pct: p,
                    color: APP_COLORS[i.min(2)],
                    name: a.name.clone(),
                    label: format_bytes(a.mem_bytes),
                    kind_app: true,
                });
                used += p;
            }
        }
        let rest = (100.0 - used).max(0.0);
        if rest > 0.0 || segs.is_empty() {
            segs.push(RingSeg {
                pct: rest.max(if segs.is_empty() { 100.0 } else { 0.0 }),
                color: REST_C,
                name: "其他/空闲".into(),
                label: format_bytes(((s.mem_total_bytes as f32) * rest / 100.0).round() as u64),
                kind_app: false,
            });
        }
    } else {
        segs.push(RingSeg {
            pct: 100.0,
            color: REST_C,
            name: "其他/空闲".into(),
            label: "0 B".into(),
            kind_app: false,
        });
    }
    segs
}

fn cpu_ring_segs(s: &SysResSnapshotDto, cpu: f32) -> Vec<RingSeg> {
    let mut segs = Vec::new();
    let mut apps: Vec<&crate::domain::sys_res::SysResAppDto> = s.apps.iter().collect();
    apps.sort_by(|a, b| {
        b.cpu_pct
            .partial_cmp(&a.cpu_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let top: Vec<_> = apps.iter().take(3).copied().collect();
    let weights: Vec<f32> = top.iter().map(|a| a.cpu_pct.max(0.0)).collect();
    let wsum: f32 = weights.iter().sum();
    if cpu > 0.0 && wsum > 0.0 {
        for (i, (app, wt)) in top.iter().zip(weights.iter()).enumerate() {
            let p = wt / wsum * cpu;
            if p > 0.0 {
                segs.push(RingSeg {
                    pct: p,
                    color: APP_COLORS[i.min(2)],
                    name: app.name.clone(),
                    label: format!("{}%", p.round() as i32),
                    kind_app: true,
                });
            }
        }
    }
    let rest = (100.0 - cpu).max(0.0);
    if rest > 0.0 || segs.is_empty() {
        segs.push(RingSeg {
            pct: rest.max(if segs.is_empty() { 100.0 } else { 0.0 }),
            color: REST_C,
            name: "其他/空闲".into(),
            label: format!("{}%", rest.round() as i32),
            kind_app: false,
        });
    }
    segs
}

/// Right-align the net block; never overlap the CPU ring.
pub(crate) fn sys_net_x(cx0: f32, cw: f32, ring: f32, chart_w: f32, rates_w: f32) -> f32 {
    let gap = 4.0;
    let rings_right = cx0 + ring + gap + ring;
    let net_w = 8.0 + chart_w + 6.0 + rates_w;
    let right = cx0 + cw - net_w;
    right.max(rings_right + gap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn net_block_uses_margin_left_auto() {
        let cx0 = 6.0;
        let ring = 48.0;
        let chart_w = 72.0;
        let rates_w = 3.2 * 9.5;
        let packed = cx0 + ring + 4.0 + ring + 4.0;
        let wide = sys_net_x(cx0, 400.0, ring, chart_w, rates_w);
        assert!(
            wide > packed + 40.0,
            "wide card must push net to the right edge, got {wide} packed {packed}"
        );
        let net_w = 8.0 + chart_w + 6.0 + rates_w;
        assert!((wide + net_w - (cx0 + 400.0)).abs() < 0.2);
        let tight = sys_net_x(cx0, 220.0, ring, chart_w, rates_w);
        assert!(
            tight >= packed - 0.1,
            "must not slide net under the CPU ring"
        );
    }

    #[test]
    fn format_bytes_matches_original_model() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(800), "800 B");
        assert_eq!(format_bytes(12 * 1024), "12 KB");
        assert_eq!(format_bytes((1.5 * 1024.0 * 1024.0) as u64), "1.5 MB");
    }

    #[test]
    fn short_app_name_matches_original() {
        assert_eq!(short_app_name("msedgewebview2.exe"), "edge");
        assert_eq!(short_app_name("cursor"), "Cursor");
        assert_eq!(short_app_name("verylongname"), "verylon…");
    }
}
