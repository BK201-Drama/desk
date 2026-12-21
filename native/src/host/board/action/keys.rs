use super::super::*;

impl Board {
    pub fn overlay_key(&mut self, key: OverlayKey) {
        if matches!(key, OverlayKey::Esc) {
            self.close_overlay();
            return;
        }
        if matches!(
            (&self.overlay, key),
            (Overlay::FenceSearch { .. }, OverlayKey::Enter)
        ) {
            let (query, selected) = match &self.overlay {
                Overlay::FenceSearch { query, selected } => (query.clone(), *selected),
                _ => (String::new(), 0),
            };
            let q = query.trim().to_lowercase();
            let live = self.live.lock().ok().map(|g| g.clone()).unwrap_or_default();
            let mut hits = Vec::new();
            for f in &live.fences {
                for it in &f.items {
                    if it.label.to_lowercase().contains(&q) {
                        hits.push(it.clone());
                    }
                }
            }
            if let Some(item) = hits.get(selected) {
                self.run(Action::Launch {
                    path: item.path.clone(),
                    id: item.id.clone(),
                });
            }
            return;
        }
        if matches!(
            (&self.overlay, key),
            (Overlay::Cmdk { .. }, OverlayKey::Enter)
        ) {
            let row = match self.overlay {
                Overlay::Cmdk { selected, .. } => selected,
                _ => 0,
            };
            self.activate_cmdk_row(row);
            return;
        }
        if matches!(
            (&self.overlay, key),
            (Overlay::RemindAdd { .. }, OverlayKey::Enter)
        ) {
            self.submit_remind();
            return;
        }
        match (&mut self.overlay, key) {
            (Overlay::Cmdk { query, selected }, OverlayKey::Char(c)) => {
                query.push(c);
                *selected = 0;
                self.cmdk_scroll = 0.0;
                self.cmdk_need_reveal = true;
            }
            (Overlay::Cmdk { query, selected }, OverlayKey::Backspace) => {
                query.pop();
                *selected = 0;
                self.cmdk_scroll = 0.0;
                self.cmdk_need_reveal = true;
            }
            (Overlay::Cmdk { selected, .. }, OverlayKey::Up) => {
                *selected = selected.saturating_sub(1);
                self.cmdk_need_reveal = true;
            }
            (Overlay::Cmdk { selected, .. }, OverlayKey::Down) => {
                *selected = selected.saturating_add(1);
                self.cmdk_need_reveal = true;
            }
            (Overlay::RemindAdd { title, .. }, OverlayKey::Char(c)) => title.push(c),
            (Overlay::RemindAdd { title, .. }, OverlayKey::Backspace) => {
                title.pop();
            }
            (Overlay::FenceSearch { query, selected }, OverlayKey::Char(c)) => {
                query.push(c);
                *selected = 0;
            }
            (Overlay::FenceSearch { query, selected }, OverlayKey::Backspace) => {
                query.pop();
                *selected = 0;
            }
            (Overlay::FenceSearch { selected, .. }, OverlayKey::Up) => {
                *selected = selected.saturating_sub(1);
            }
            (Overlay::FenceSearch { selected, .. }, OverlayKey::Down) => {
                *selected = selected.saturating_add(1);
            }
            (Overlay::Settings { draft, .. }, OverlayKey::Char(c)) => draft.push(c),
            (Overlay::Settings { draft, .. }, OverlayKey::Backspace) => {
                draft.pop();
            }
            _ => {}
        }
    }

    /// Route a wheel event (CSS coordinates) to the scrollable box under the pointer.
    pub fn wheel(&mut self, px: i32, py: i32, delta: i32, lines: f32) -> bool {
        if delta == 0 || lines == 0.0 {
            return false;
        }
        let notches = delta as f32 / 120.0;
        let in_f = |x: f32, y: f32, w: f32, h: f32| -> bool {
            let fx = px as f32;
            let fy = py as f32;
            fx >= x && fy >= y && fx < x + w && fy < y + h
        };
        if matches!(&self.overlay, Overlay::Cmdk { .. }) {
            if let Some((lx, ly, lw, lh)) = self.cmdk_list_rect {
                if in_f(lx, ly, lw, lh) {
                    let row_h = self.cmdk_line_h.max(1.0);
                    let n = if lines < 0.0 { lh / row_h } else { lines };
                    let next =
                        (self.cmdk_scroll - notches * n * row_h).clamp(0.0, self.cmdk_scroll_max);
                    if (next - self.cmdk_scroll).abs() > 0.01 {
                        self.cmdk_scroll = next;
                        self.cmdk_need_reveal = false;
                        self.partial_hits_layer = Some(2);
                        self.mark_partial((
                            lx.floor() as i32 - 2,
                            ly.floor() as i32 - 2,
                            lw.ceil() as i32 + 4,
                            lh.ceil() as i32 + 4,
                        ));
                        return true;
                    }
                }
            }
            return false;
        }
        if matches!(&self.overlay, Overlay::Settings { .. }) {
            if let Some((nx, ny, nw, nh)) = self.settings_nav_rect {
                if in_f(nx, ny, nw, nh) {
                    let row_h = self.settings_nav_line_h.max(1.0);
                    let n = if lines < 0.0 { nh / row_h } else { lines };
                    let next = (self.settings_nav_scroll - notches * n * row_h)
                        .clamp(0.0, self.settings_nav_max);
                    if (next - self.settings_nav_scroll).abs() > 0.01 {
                        self.settings_nav_scroll = next;
                        self.partial_hits_layer = Some(2);
                        self.mark_partial((
                            nx.floor() as i32 - 1,
                            ny.floor() as i32 - 1,
                            nw.ceil() as i32 + 2,
                            nh.ceil() as i32 + 2,
                        ));
                        return true;
                    }
                }
            }
            if let Some((mx, my, mw, mh)) = self.settings_main_rect {
                if in_f(mx, my, mw, mh) {
                    let row_h = 30.0f32;
                    let n = if lines < 0.0 { mh / row_h } else { lines };
                    let next = (self.settings_main_scroll - notches * n * row_h)
                        .clamp(0.0, self.settings_main_max);
                    if (next - self.settings_main_scroll).abs() > 0.01 {
                        self.settings_main_scroll = next;
                        self.partial_hits_layer = Some(2);
                        self.mark_partial((
                            mx.floor() as i32 - 1,
                            my.floor() as i32 - 1,
                            mw.ceil() as i32 + 2,
                            mh.ceil() as i32 + 2,
                        ));
                        return true;
                    }
                }
            }
            return false;
        }
        if !matches!(&self.overlay, Overlay::None) {
            return false;
        }
        if let Some((fx, fy, fw, fh)) = self.fence_scroll_area {
            if in_f(fx as f32, fy as f32, fw as f32, fh as f32) {
                let row_h = self.fence_row_h.max(1.0);
                let n = if lines < 0.0 {
                    fh as f32 / row_h
                } else {
                    lines
                };
                let next =
                    (self.fence_scroll_y - notches * n * row_h).clamp(0.0, self.fence_scroll_max);
                if (next - self.fence_scroll_y).abs() > 0.01 {
                    self.fence_scroll_y = next;
                    self.partial_hits_layer = Some(1);
                    self.mark_partial((fx, fy, fw, fh));
                    return true;
                }
            }
        }
        false
    }
}
