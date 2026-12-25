//! Clicks, keys, wheel. No drawing.
#![cfg(windows)]

use super::*;

fn zorder_keyboard(on: bool) {
    crate::host::zorder::set_keyboard_input_mode(crate::host::window::hwnd_raw(), on);
}

#[derive(Clone, Copy)]
pub enum OverlayKey {
    Char(char),
    Backspace,
    Enter,
    Esc,
    Up,
    Down,
}

impl Board {
    pub fn anim_pending(&self) -> bool {
        self.anim_step > 0
    }

    pub fn overlay_animating(&self) -> bool {
        !matches!(self.overlay, Overlay::None)
            && self.overlay_at.elapsed() < Duration::from_millis(180)
    }

    pub fn animating(&self) -> bool {
        self.anim_pending() || self.overlay_animating()
    }

    pub fn anim_due(&self, now: Instant) -> bool {
        self.anim_step > 0 && now >= self.anim_next
    }

    pub fn anim_delay(&self, now: Instant) -> Option<Duration> {
        if self.anim_step > 0 {
            Some(self.anim_next.saturating_duration_since(now))
        } else {
            None
        }
    }

    pub fn advance_anim(&mut self, now: Instant) {
        if self.anim_step == 0 {
            return;
        }
        let end = self.anim_t0 + Duration::from_millis(120);
        if self.anim_step >= 2 || now >= end {
            self.anim_step = 0;
        } else {
            self.anim_step = 2;
            self.anim_next = end;
        }
    }

    pub(super) fn kick_anim(&mut self, now: Instant) {
        self.anim_t0 = now;
        self.anim_step = 1;
        self.anim_next = now + Duration::from_millis(40);
    }

    pub(super) fn overlay_t(&self) -> f32 {
        let p = (self.overlay_at.elapsed().as_secs_f32() / 0.18).clamp(0.0, 1.0);
        p * p * (3.0 - 2.0 * p)
    }
    pub fn run(&mut self, action: Action) {
        match action {
            Action::Launch { path, id } => {
                let _ = crate::domain::fence::fence_launch(path);
                if !id.is_empty() {
                    if let Ok(ids) = crate::domain::recent::recent_push(id) {
                        if let Ok(mut live) = self.live.lock() {
                            live.recent = ids;
                        }
                    }
                }
                self.overlay = Overlay::None;
                zorder_keyboard(false);
            }
            Action::OpenUrl(url) => {
                let _ = crate::domain::fence::fence_launch(url);
                self.overlay = Overlay::None;
                zorder_keyboard(false);
            }
            Action::ToggleRemind(id) => {
                if let Ok(items) = crate::domain::remind::remind_toggle(id) {
                    if let Ok(mut live) = self.live.lock() {
                        live.remind = items;
                    }
                }
            }
            Action::AddRemind => {
                self.overlay = Overlay::RemindAdd {
                    title: String::new(),
                    rule: "once".into(),
                };
                zorder_keyboard(true);
            }
            Action::RemindPickRule(rule) => {
                if let Overlay::RemindAdd { title, .. } = &self.overlay {
                    let title = title.clone();
                    self.overlay = Overlay::RemindAdd { title, rule };
                }
            }
            Action::RemindSubmit => self.submit_remind(),
            Action::RemoveRemind(id) => {
                if let Ok(items) = crate::domain::remind::remind_remove(id) {
                    if let Ok(mut live) = self.live.lock() {
                        live.remind = items;
                    }
                }
            }
            Action::ToggleFence(name) => {
                let collapsed = self
                    .live
                    .lock()
                    .ok()
                    .and_then(|g| {
                        g.fences
                            .iter()
                            .find(|f| f.name == name)
                            .map(|f| f.collapsed)
                    })
                    .unwrap_or(false);
                if let Ok(fences) =
                    crate::domain::fence::fence_save_ui(name, Some(!collapsed), None)
                {
                    if let Ok(mut live) = self.live.lock() {
                        live.fences = fences;
                    }
                }
            }
            Action::CmdkRow(row) => self.activate_cmdk_row(row),
            Action::Reveal(path) => {
                let _ = crate::domain::fence::ops::fence_reveal(path);
                self.overlay = Overlay::None;
            }
            Action::MusicToggle => {
                crate::plugin::fetch::control_music(crate::plugin::fetch::MusicControl::Toggle);
            }
            Action::MusicNext => {
                crate::plugin::fetch::control_music(crate::plugin::fetch::MusicControl::Next);
            }
            Action::MusicPrev => {
                crate::plugin::fetch::control_music(crate::plugin::fetch::MusicControl::Prev);
            }
            Action::MusicLaunch => {
                let _ = crate::domain::qqmusic::qqmusic_launch();
            }
            Action::OpenCmdk => self.open_cmdk(),
            Action::OpenSettings => {
                self.overlay = Overlay::Settings {
                    tab: 0,
                    draft: String::new(),
                };
                self.settings_nav_scroll = 0.0;
                self.settings_main_scroll = 0.0;
                self.overlay_at = Instant::now();
                zorder_keyboard(true);
            }
            Action::SettingsTab(tab) => {
                if let Overlay::Settings { tab: t, draft } = &self.overlay {
                    let draft = draft.clone();
                    let _ = t;
                    self.overlay = Overlay::Settings { tab, draft };
                    self.settings_main_scroll = 0.0;
                }
            }
            Action::OpenSearch => {
                self.overlay = Overlay::FenceSearch {
                    query: String::new(),
                    selected: 0,
                };
                zorder_keyboard(true);
            }
            Action::ConfirmRestore => {
                self.overlay = Overlay::ConfirmRestore;
            }
            Action::RestoreDesktop => {
                // Preview must not write production desktop / HideIcons.
                self.overlay = Overlay::None;
            }
            Action::CloseOverlay => self.close_overlay(),
            Action::ToggleTheme => {
                self.theme = match self.theme {
                    Theme::Night => Theme::Day,
                    Theme::Day => Theme::Night,
                };
            }
            Action::ToggleTint => {
                self.tint = !self.tint;
            }
            Action::ToggleEdit => {
                self.editing = !self.editing;
                self.close_overlay();
            }
            Action::TogglePlugin(id) => {
                if let Some(i) = self.disabled.iter().position(|d| d == &id) {
                    self.disabled.remove(i);
                } else {
                    self.disabled.push(id);
                }
            }
            Action::ApplyPreset(id) => {
                self.active_preset = id.clone();
                self.disabled = match id.as_str() {
                    "minimal" => crate::store::layout::minimal_disabled(),
                    "fence" => crate::store::layout::fence_only_disabled(),
                    _ => crate::store::coder_disabled(),
                };
            }
            Action::GithubSync => {
                crate::plugin::fetch::kick_github_on(self.live.clone());
                self.close_overlay();
            }
            Action::ToggleDesktopIcons => {
                // Preview must not write HideIcons.
                self.close_overlay();
            }
            Action::Hover => {}
            Action::Noop => {}
        }
    }

    pub fn open_cmdk(&mut self) {
        self.overlay = Overlay::Cmdk {
            query: String::new(),
            selected: 0,
        };
        self.cmdk_scroll = 0.0;
        self.cmdk_need_reveal = true;
        self.overlay_at = Instant::now();
        zorder_keyboard(true);
    }

    pub fn close_overlay(&mut self) {
        self.overlay = Overlay::None;
        zorder_keyboard(false);
    }

    fn submit_remind(&mut self) {
        let (title, rule) = match &self.overlay {
            Overlay::RemindAdd { title, rule } => (title.trim().to_string(), rule.clone()),
            _ => return,
        };
        if title.is_empty() {
            return;
        }
        if let Ok(items) = crate::domain::remind::remind_add(title, rule) {
            if let Ok(mut live) = self.live.lock() {
                live.remind = items;
            }
        }
        self.close_overlay();
    }

    pub fn overlay_open(&self) -> bool {
        !matches!(self.overlay, Overlay::None)
    }

    pub fn open_menu(&mut self, x: i32, y: i32, path: String, id: String) {
        self.overlay = Overlay::Menu { x, y, path, id };
    }

    fn activate_cmdk_row(&mut self, row: usize) {
        let live = self.live.lock().ok().map(|g| g.clone()).unwrap_or_default();
        let Overlay::Cmdk { query, .. } = &self.overlay else {
            return;
        };
        let items = self.cmdk_nav(query);
        let Some(entry) = items.get(row) else {
            return;
        };
        use crate::plugin::cmdk::CmdkKind;
        match &entry.kind {
            CmdkKind::Toggle { id, .. } => {
                if id == "night" {
                    self.run(Action::ToggleTheme);
                } else {
                    self.run(Action::ToggleTint);
                }
            }
            CmdkKind::Plugin { id, .. } => {
                self.run(Action::TogglePlugin(id.clone()));
            }
            CmdkKind::Cmd { action, .. } => {
                use crate::plugin::cmdk::CmdkAction as A;
                match action {
                    A::OpenSettingsPlugin(pid) => {
                        let tab = crate::plugin::contract::load()
                            .settings
                            .nav
                            .iter()
                            .position(|n| n.plugin_id == *pid)
                            .unwrap_or(0);
                        self.overlay = Overlay::Settings {
                            tab,
                            draft: String::new(),
                        };
                        self.settings_nav_scroll = 0.0;
                        self.settings_main_scroll = 0.0;
                        zorder_keyboard(true);
                    }
                    A::ReloadPlugins => self.close_overlay(),
                    other => {
                        let mapped = self.cmdk_action(other.clone(), &live);
                        if !matches!(
                            mapped,
                            Action::ToggleTheme
                                | Action::ToggleTint
                                | Action::TogglePlugin(_)
                                | Action::ApplyPreset(_)
                        ) {
                            if !matches!(
                                mapped,
                                Action::OpenSettings | Action::OpenSearch | Action::AddRemind
                            ) {
                                self.close_overlay();
                            }
                        }
                        self.run(mapped);
                    }
                }
            }
        }
    }
}

mod keys;
