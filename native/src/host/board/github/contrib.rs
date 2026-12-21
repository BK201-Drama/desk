use super::super::*;

pub(crate) fn contrib_day_url(login: &str, date: &str) -> String {
    format!("https://github.com/{login}?from={date}&to={date}")
}

pub(crate) fn paint_contrib(
    ctx: &mut PaintCtx<'_>,
    x: f32,
    y: f32,
    w: f32,
    snap: &GithubSnapshotDto,
) {
    let cell = crate::ux_css::token("contrib.cell", 5.0);
    let gap = crate::ux_css::token("contrib.gap", 1.5);
    let stride = cell + gap;
    let n = snap.weeks.len();
    if n == 0 {
        return;
    }
    // CSS grid renders every week right-aligned and `.wall { overflow: hidden }`
    // clips the old weeks on the left. Position columns from the right edge and
    // clip exactly at the wall box.
    let grid_w = n as f32 * stride - gap;
    let ox = x + w - grid_w;
    let grid_h = 7.0 * cell + 6.0 * gap;
    push_clip(ctx.frame, x, y, w, grid_h);
    for (wi, week) in snap.weeks.iter().enumerate() {
        let cx = ox + wi as f32 * stride;
        if cx + cell <= x || cx >= x + w {
            continue;
        }
        for (d, lv) in week.iter().take(7).enumerate() {
            let cy = y + d as f32 * stride;
            let idx = wi * 7 + d;
            let has_day = snap
                .contrib_cells
                .get(idx)
                .map(|c| !c.date.is_empty())
                .unwrap_or(false);
            let cw = cell.round().max(1.0) as i32;
            let ch = cell.round().max(1.0) as i32;
            let rx = cx.round() as i32;
            let ry = cy.round() as i32;
            if let Some(c) = ctx.board.paint_clip {
                if !rects_intersect(expand_rect((rx, ry, cw, ch), 2), c) {
                    continue;
                }
            }
            if has_day {
                let date = snap
                    .contrib_cells
                    .get(idx)
                    .map(|c| c.date.as_str())
                    .unwrap_or("");
                let action = if snap.login.is_empty() || date.is_empty() {
                    Action::Noop
                } else {
                    Action::OpenUrl(contrib_day_url(&snap.login, date))
                };
                ctx.board.push_hit(Hit {
                    x: rx,
                    y: ry,
                    w: cw,
                    h: ch,
                    action,
                });
            }
            let hov = has_day && ctx.board.pointer_in(rx, ry, cw, ch);
            let c = CONTRIB[(*lv as usize).min(4)];
            if hov {
                let cx_c = cx + cell * 0.5;
                let cy_c = cy + cell * 0.5;
                let scale = 1.35f32;
                ctx.frame
                    .set_css_affine(scale, cx_c * (1.0 - scale), cy_c * (1.0 - scale));
                fill_round_rect_f(
                    ctx.frame,
                    cx - 1.0,
                    cy - 1.0,
                    cell + 2.0,
                    cell + 2.0,
                    2.0,
                    [45, 106, 79, 89],
                );
                fill_round_rect_f(ctx.frame, cx, cy, cell, cell, 1.0, c);
                ctx.frame.set_css_zoom();
            } else {
                fill_round_rect_f(ctx.frame, cx, cy, cell, cell, 1.0, c);
            }
        }
    }
    pop_clip(ctx.frame);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrib_day_opens_github_from_to() {
        assert_eq!(
            contrib_day_url("alice", "2026-12-21"),
            "https://github.com/alice?from=2026-12-21&to=2026-12-21"
        );
        assert!(Action::OpenUrl(contrib_day_url("alice", "2026-12-21")).uses_pointer());
        assert!(!Action::Noop.uses_pointer());
    }
}
