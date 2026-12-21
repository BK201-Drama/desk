//! Settings overlay. Nav/fields come from `ux-contract.json`, not from Board.

use super::contract::{load, SettingsNav};
use super::{Command, Plugin, Slot};

pub fn contributions() -> Vec<SettingsNav> {
    load().settings.nav
}

pub fn host_pref_keys() -> Vec<String> {
    load().settings.host_prefs
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn id(&self) -> &'static str {
        "settings"
    }
    fn slot(&self) -> Slot {
        Slot::Overlay
    }
    fn commands(&self) -> &'static [Command] {
        &[Command {
            id: "open",
            title: "设置",
            hint: None,
            group: Some("宿主"),
        }]
    }
    #[cfg(windows)]
    fn paint_tree(
        &self,
        ctx: &mut crate::host::board::PaintCtx<'_>,
        g: crate::host::board::SlotGeom,
    ) -> f32 {
        use crate::host::board::Overlay;
        if g.slot == Slot::Overlay {
            if let Overlay::Settings { tab, draft } = ctx.board.overlay.clone() {
                crate::host::board::settings::paint_settings(ctx, g.css_w, g.css_h, tab, &draft);
            }
        }
        g.y
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::contract::load;
    use crate::store::coder_disabled;

    #[test]
    fn settings_id_not_in_coder_disabled() {
        assert!(!coder_disabled().iter().any(|d| d == "settings"));
        assert!(!load().settings.in_disabled_list);
    }

    #[test]
    fn contributions_match_contract_nav() {
        let nav = contributions();
        let expected = load().settings.nav;
        assert_eq!(nav.len(), expected.len());
        for (a, b) in nav.iter().zip(expected.iter()) {
            assert_eq!(a.plugin_id, b.plugin_id);
            assert_eq!(a.title, b.title);
            assert_eq!(a.fields.len(), b.fields.len());
            for (fa, fb) in a.fields.iter().zip(b.fields.iter()) {
                assert_eq!(fa.id, fb.id);
                assert_eq!(fa.kind, fb.kind);
                assert_eq!(fa.label, fb.label);
            }
        }
    }

    #[test]
    fn plugin_declares_open_command() {
        let p = SettingsPlugin;
        assert_eq!(p.commands()[0].title, load().settings.title);
    }
}
