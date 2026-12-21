//! Pointer: hover trail, hit-test, cursor. No paint.
#![cfg(windows)]

use super::*;

/// Exclusive hover plus abandoned cells that still need an idle redraw.
/// Fast sweeps used to leave several white cells because only one `anim_prev`
/// was tracked and the first animation frame painted the old cell at full hover.
pub(super) struct HoverTrail {
    current: Option<CssRect>,
    stale: Vec<CssRect>,
}

impl HoverTrail {
    pub(super) fn new() -> Self {
        Self {
            current: None,
            stale: Vec::new(),
        }
    }

    pub(super) fn move_to(&mut self, next: Option<CssRect>) -> bool {
        if self.current == next {
            return false;
        }
        if let Some(old) = self.current {
            if Some(old) != next && !self.stale.iter().any(|s| *s == old) {
                self.stale.push(old);
            }
        }
        if let Some(n) = next {
            self.stale.retain(|s| *s != n);
        }
        self.current = next;
        const CAP: usize = 16;
        if self.stale.len() > CAP {
            let extra = self.stale.len() - CAP;
            self.stale.drain(0..extra);
        }
        true
    }

    pub(super) fn is_current(&self, r: CssRect) -> bool {
        self.current == Some(r)
    }

    pub(super) fn is_stale(&self, r: CssRect) -> bool {
        self.stale.iter().any(|s| *s == r)
    }

    pub(super) fn dirty(&self) -> Option<CssRect> {
        let mut r = self.current.map(|c| expand_rect(c, HOVER_PAD));
        for s in &self.stale {
            r = union_rect(r, expand_rect(*s, HOVER_PAD));
        }
        r
    }

    pub(super) fn forget_painted(&mut self, clip: CssRect) {
        self.stale
            .retain(|s| !rect_contains(clip, expand_rect(*s, HOVER_PAD)));
    }

    pub(super) fn clear_painted(&mut self) {
        self.stale.clear();
    }
}

#[derive(Clone)]
pub enum Action {
    Launch {
        path: String,
        id: String,
    },
    OpenUrl(String),
    ToggleRemind(String),
    RemoveRemind(String),
    AddRemind,
    RemindPickRule(String),
    RemindSubmit,
    ToggleFence(String),
    CmdkRow(usize),
    Reveal(String),
    MusicToggle,
    MusicNext,
    MusicPrev,
    MusicLaunch,
    OpenCmdk,
    OpenSearch,
    ConfirmRestore,
    RestoreDesktop,
    CloseOverlay,
    OpenSettings,
    SettingsTab(usize),
    ToggleTheme,
    ToggleTint,
    ToggleEdit,
    TogglePlugin(String),
    ApplyPreset(String),
    GithubSync,
    ToggleDesktopIcons,
    /// Pointer cursor, no click. Sys-res ring segments re-paint as the pointer moves.
    Hover,
    Noop,
}

impl Action {
    /// Master CSS `cursor: pointer` vs `default`. Backdrop / chrome stay arrow.
    pub fn uses_pointer(&self) -> bool {
        !matches!(self, Action::Noop | Action::CloseOverlay)
    }
}

#[derive(Clone)]
pub struct Hit {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub action: Action,
}

impl Board {
    pub(super) fn hit_layers(&self) -> [(&Vec<Hit>, &Vec<Option<CssRect>>); 3] {
        [
            (&self.hits_overlay, &self.hit_clips_overlay),
            (&self.hits_fence, &self.hit_clips_fence),
            (&self.hits_left, &self.hit_clips_left),
        ]
    }

    pub(super) fn hit_dirty_layers(&self) -> [&Vec<Option<CssRect>>; 3] {
        [
            &self.hit_dirty_overlay,
            &self.hit_dirty_fence,
            &self.hit_dirty_left,
        ]
    }

    pub(super) fn hit_contains(h: &Hit, clip: Option<CssRect>, px: i32, py: i32) -> bool {
        if px < h.x || py < h.y || px >= h.x + h.w || py >= h.y + h.h {
            return false;
        }
        match clip {
            Some(c) => px >= c.0 && py >= c.1 && px < c.0 + c.2 && py < c.1 + c.3,
            None => true,
        }
    }

    pub(super) fn find_hover_hit(
        &self,
        px: i32,
        py: i32,
    ) -> Option<(CssRect, bool, CssRect, bool)> {
        let dirty_layers = self.hit_dirty_layers();
        for (li, (layer, clips)) in self.hit_layers().iter().enumerate() {
            for i in (0..layer.len()).rev() {
                let h = &layer[i];
                let clip = clips.get(i).copied().flatten();
                if Self::hit_contains(h, clip, px, py) {
                    let barrier = (matches!(h.action, Action::CloseOverlay)
                        || matches!(h.action, Action::Noop))
                        && h.w > 200
                        && h.h > 200;
                    if barrier {
                        return None;
                    }
                    let fence_item = li == 1 && matches!(h.action, Action::Launch { .. });
                    let r = (h.x, h.y, h.w, h.h);
                    let d = dirty_layers[li]
                        .get(i)
                        .copied()
                        .flatten()
                        .unwrap_or_else(|| expand_rect(r, 10));
                    let live = matches!(h.action, Action::Hover);
                    return Some((r, fence_item, d, live));
                }
            }
        }
        None
    }

    pub(super) fn rect_is_fence_item(&self, rect: CssRect) -> bool {
        self.hits_fence
            .iter()
            .any(|h| (h.x, h.y, h.w, h.h) == rect && matches!(h.action, Action::Launch { .. }))
    }

    pub(super) fn mark_partial(&mut self, rect: CssRect) {
        let clamped = (
            rect.0.max(-16),
            rect.1.max(-16),
            rect.2.max(0),
            rect.3.max(0),
        );
        self.partial_rect = union_rect(self.partial_rect, clamped);
    }

    pub fn set_hover_css(&mut self, px: i32, py: i32) -> bool {
        self.hover_pos = Some((px, py));
        let found = self.find_hover_hit(px, py);
        let next = found.map(|(r, _, _, _)| r);
        let live = found.map(|(_, _, _, live)| live).unwrap_or(false);
        if next != self.hover_rect {
            let old = self.hover_rect;
            self.hover_trail.move_to(next);
            self.hover_rect = next;
            self.hover_dirty = found.map(|(_, _, d, _)| d);
            if let Some(d) = self.hover_trail.dirty() {
                self.mark_partial(d);
            }
            if let Some(d) = self.hover_dirty {
                self.mark_partial(d);
            }
            let old_fence = old.map(|r| self.rect_is_fence_item(r)).unwrap_or(false);
            let new_fence = found.map(|(_, f, _, _)| f).unwrap_or(false);
            if !old_fence && !new_fence && self.anim_pending() && self.anim_dirty_rect().is_none() {
                self.anim_step = 0;
            }
            true
        } else if live {
            if let Some((_, _, d, _)) = found {
                self.mark_partial(d);
            }
            true
        } else {
            false
        }
    }

    pub fn clear_hover(&mut self) -> bool {
        self.hover_pos = None;
        let old_dirty = self.hover_dirty.take();
        if let Some(old) = self.hover_rect.take() {
            self.hover_trail.move_to(None);
            if let Some(d) = self.hover_trail.dirty() {
                self.mark_partial(d);
            }
            if let Some(d) = old_dirty {
                self.mark_partial(d);
            } else {
                self.mark_partial(expand_rect(old, HOVER_PAD));
            }
            true
        } else if !self.hover_trail.stale.is_empty() {
            self.hover_trail.move_to(None);
            if let Some(d) = self.hover_trail.dirty() {
                self.mark_partial(d);
            }
            true
        } else {
            false
        }
    }

    pub fn set_pressed_css(&mut self, px: i32, py: i32) -> bool {
        let found = self.find_hover_hit(px, py);
        let Some((rect, fence_item, _, _)) = found else {
            return false;
        };
        if !fence_item {
            return false;
        }
        let now = Instant::now();
        self.pressed_rect = Some(rect);
        self.pressed_at = now;
        self.released_rect = None;
        self.mark_partial(expand_rect(rect, 10));
        self.kick_anim(now);
        true
    }

    pub fn clear_pressed(&mut self) -> bool {
        let Some(rect) = self.pressed_rect.take() else {
            return false;
        };
        let now = Instant::now();
        self.released_rect = Some(rect);
        self.released_at = now;
        self.mark_partial(expand_rect(rect, 10));
        if self.rect_is_fence_item(rect) {
            self.kick_anim(now);
        }
        true
    }

    pub fn clear_all_pressed(&mut self) {
        self.pressed_rect = None;
        self.released_rect = None;
    }

    pub(super) fn hovering(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        self.hover_rect == Some((x, y, w, h))
    }

    pub(super) fn pointer_in(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        matches!(self.hover_pos, Some((px, py)) if px >= x && py >= y && px < x + w && py < y + h)
    }

    pub(super) fn pointer_css(&self) -> Option<(i32, i32)> {
        self.hover_pos
    }

    pub(super) fn press_ease(&self, now: Instant) -> f32 {
        if self.pressed_rect.is_some() {
            ease_out(now.duration_since(self.pressed_at).as_secs_f32() / 0.12)
        } else {
            0.0
        }
    }

    pub(super) fn release_ease(&self, now: Instant) -> f32 {
        if let Some(_) = self.released_rect {
            let p = now.duration_since(self.released_at).as_secs_f32() / 0.12;
            if p < 1.0 {
                1.0 - ease_out(p)
            } else {
                0.0
            }
        } else {
            0.0
        }
    }

    pub(super) fn anim_dirty_rect(&self) -> Option<CssRect> {
        let now = Instant::now();
        let mut r = self.hover_trail.dirty();
        let running = self.anim_step > 0;
        if let Some(rect) = self.pressed_rect {
            if running || now.duration_since(self.pressed_at) < Duration::from_millis(120) {
                r = union_rect(r, expand_rect(rect, HOVER_PAD));
            }
        }
        if self.released_rect.is_some()
            && (running || now.duration_since(self.released_at) < Duration::from_millis(120))
        {
            if let Some(rect) = self.released_rect {
                r = union_rect(r, expand_rect(rect, HOVER_PAD));
            }
        }
        r
    }

    pub(super) fn retain_hits_outside(
        hits: &mut Vec<Hit>,
        clips: &mut Vec<Option<CssRect>>,
        dirty: &mut Vec<Option<CssRect>>,
        clip: CssRect,
    ) {
        let mut i = 0;
        while i < hits.len() {
            let h = &hits[i];
            if rects_intersect((h.x, h.y, h.w, h.h), clip) {
                hits.remove(i);
                if i < clips.len() {
                    clips.remove(i);
                }
                if i < dirty.len() {
                    dirty.remove(i);
                }
            } else {
                i += 1;
            }
        }
    }

    pub(super) fn push_hit(&mut self, h: Hit) {
        if !self.collect_hits {
            return;
        }
        if self.collect_layer != 255 && self.hit_layer != self.collect_layer {
            return;
        }
        let clip = self.hit_clip;
        let dirty = self.hit_dirty_override;
        match self.hit_layer {
            0 => {
                self.hits_left.push(h);
                self.hit_clips_left.push(clip);
                self.hit_dirty_left.push(dirty);
            }
            1 => {
                self.hits_fence.push(h);
                self.hit_clips_fence.push(clip);
                self.hit_dirty_fence.push(dirty);
            }
            _ => {
                self.hits_overlay.push(h);
                self.hit_clips_overlay.push(clip);
                self.hit_dirty_overlay.push(dirty);
            }
        }
    }

    pub fn pointer_cursor_at(&self, px: i32, py: i32) -> bool {
        self.hit(px, py).is_some_and(|a| a.uses_pointer())
    }

    pub fn hit(&self, px: i32, py: i32) -> Option<Action> {
        for (layer, clips) in self.hit_layers() {
            for i in (0..layer.len()).rev() {
                let h = &layer[i];
                let clip = clips.get(i).copied().flatten();
                if Self::hit_contains(h, clip, px, py) {
                    return Some(h.action.clone());
                }
            }
        }
        None
    }
    pub fn hit_item(&self, px: i32, py: i32) -> Option<(String, String)> {
        for (layer, clips) in self.hit_layers() {
            for i in (0..layer.len()).rev() {
                let h = &layer[i];
                let clip = clips.get(i).copied().flatten();
                if Self::hit_contains(h, clip, px, py) {
                    if let Action::Launch { path, id } = &h.action {
                        return Some((path.clone(), id.clone()));
                    }
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod hover_trail_tests;
