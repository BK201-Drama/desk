//! Command palette overlay.
#![cfg(windows)]

use super::*;

impl Board {
    pub(super) fn cmdk_nav(&self, query: &str) -> Vec<crate::plugin::cmdk::CmdkEntry> {
        crate::plugin::cmdk::collect_nav(
            query,
            &self.disabled,
            matches!(self.theme, Theme::Night),
            self.tint,
        )
    }

    pub(super) fn cmdk_action(
        &self,
        action: crate::plugin::cmdk::CmdkAction,
        live: &Live,
    ) -> Action {
        use crate::plugin::cmdk::CmdkAction as A;
        match action {
            A::ToggleNight => Action::ToggleTheme,
            A::ToggleTint => Action::ToggleTint,
            A::OpenSettings => Action::OpenSettings,
            A::OpenSearch => Action::OpenSearch,
            A::ToggleEdit => Action::ToggleEdit,
            A::AddRemind => Action::AddRemind,
            A::GithubSync => Action::GithubSync,
            A::OpenMultica => {
                let url = live
                    .multica
                    .as_ref()
                    .map(|m| m.app_url.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "https://multica.app".into());
                Action::OpenUrl(url)
            }
            A::ToggleDesktopIcons => Action::ToggleDesktopIcons,
            A::TogglePlugin(id) => Action::TogglePlugin(id),
            A::ApplyPreset(id) => Action::ApplyPreset(id),
            A::OpenSettingsPlugin(id) => {
                let tab = crate::plugin::contract::load()
                    .settings
                    .nav
                    .iter()
                    .position(|n| n.plugin_id == id)
                    .unwrap_or(0);
                Action::SettingsTab(tab)
            }
            A::ReloadPlugins => Action::CloseOverlay,
        }
    }
}

pub(crate) mod composer;
pub(crate) mod list;
pub(crate) mod overlay;
pub(crate) mod scheme;
