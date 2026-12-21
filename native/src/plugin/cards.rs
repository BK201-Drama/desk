//! Bundled plugins that own paint/hit. Host only supplies slot geometry.

use super::{Caps, Plugin, Slot};

macro_rules! left_plugin {
    ($ty:ident, $id:literal, $paint:path, $clock:expr, $kick:ident) => {
        pub struct $ty;
        impl Plugin for $ty {
            fn id(&self) -> &'static str {
                $id
            }
            fn slot(&self) -> Slot {
                Slot::Left
            }
            fn wants_clock(&self) -> bool {
                $clock
            }
            fn on_clock(&mut self, _caps: Caps<'_>) {
                let _ = _caps;
                #[cfg(windows)]
                if $clock {
                    crate::plugin::fetch::mark_clock();
                }
            }
            fn on_data(&mut self, _caps: Caps<'_>) {
                let _ = _caps;
                #[cfg(windows)]
                crate::plugin::fetch::$kick();
            }
            #[cfg(windows)]
            fn paint_tree(
                &self,
                ctx: &mut crate::host::board::PaintCtx<'_>,
                g: crate::host::board::SlotGeom,
            ) -> f32 {
                if g.slot != Slot::Left {
                    return g.y;
                }
                $paint(ctx, g.x, g.y, g.w)
            }
        }
    };
}

left_plugin!(
    Github,
    "github",
    crate::host::board::github::paint_github,
    true,
    kick_github
);
left_plugin!(
    Token,
    "token-capsule",
    crate::host::board::token::paint_token,
    false,
    kick_token
);
left_plugin!(
    Multica,
    "multica",
    crate::host::board::multica::paint_multica,
    false,
    kick_multica
);
left_plugin!(
    Leetcode,
    "leetcode-daily",
    crate::host::board::leetcode::paint_leetcode,
    false,
    kick_leetcode
);
left_plugin!(
    Music,
    "qq-music",
    crate::host::board::music::paint_music,
    false,
    kick_music
);
left_plugin!(
    SysRes,
    "sys-res",
    crate::host::board::sys::paint_sys,
    false,
    kick_sys
);

pub struct Remind;
impl Plugin for Remind {
    fn id(&self) -> &'static str {
        "remind"
    }
    fn slot(&self) -> Slot {
        Slot::Left
    }
    fn on_data(&mut self, _caps: Caps<'_>) {
        let _ = _caps;
        #[cfg(windows)]
        crate::plugin::fetch::kick_remind();
    }
    #[cfg(windows)]
    fn paint_tree(
        &self,
        ctx: &mut crate::host::board::PaintCtx<'_>,
        g: crate::host::board::SlotGeom,
    ) -> f32 {
        use crate::host::board::Overlay;
        match g.slot {
            Slot::Left => crate::host::board::remind::paint_remind(ctx, g.x, g.y, g.w),
            Slot::Overlay => {
                if let Overlay::RemindAdd { title, rule } = ctx.board.overlay.clone() {
                    crate::host::board::remind::paint_remind_add(
                        ctx, g.css_w, g.css_h, &title, &rule,
                    );
                }
                g.y
            }
            Slot::Right => g.y,
        }
    }
}

pub struct Fence;
impl Plugin for Fence {
    fn id(&self) -> &'static str {
        "fence"
    }
    fn slot(&self) -> Slot {
        Slot::Right
    }
    fn on_data(&mut self, _caps: Caps<'_>) {
        let _ = _caps;
        #[cfg(windows)]
        crate::plugin::fetch::kick_fences();
    }
    #[cfg(windows)]
    fn paint_tree(
        &self,
        ctx: &mut crate::host::board::PaintCtx<'_>,
        g: crate::host::board::SlotGeom,
    ) -> f32 {
        use crate::host::board::Overlay;
        match g.slot {
            Slot::Right => {
                crate::host::board::fence::paint_fence(ctx, g.left_w, g.css_w, g.css_h);
                g.y
            }
            Slot::Overlay => {
                if let Overlay::Menu { x, y, path, id } = ctx.board.overlay.clone() {
                    crate::host::board::fence::paint_fence_menu(
                        ctx, g.css_w, g.css_h, x, y, path, id,
                    );
                }
                g.y
            }
            Slot::Left => g.y,
        }
    }
}

pub struct Cmdk;
impl Plugin for Cmdk {
    fn id(&self) -> &'static str {
        "cmdk"
    }
    fn slot(&self) -> Slot {
        Slot::Overlay
    }
    #[cfg(windows)]
    fn paint_tree(
        &self,
        ctx: &mut crate::host::board::PaintCtx<'_>,
        g: crate::host::board::SlotGeom,
    ) -> f32 {
        use crate::host::board::Overlay;
        if g.slot == Slot::Overlay {
            if let Overlay::Cmdk { query, selected } = ctx.board.overlay.clone() {
                crate::host::board::cmdk::overlay::paint_cmdk(
                    ctx, g.css_w, g.css_h, &query, selected,
                );
            }
        }
        g.y
    }
}

pub struct Clock;
impl Plugin for Clock {
    fn id(&self) -> &'static str {
        "clock"
    }
    fn slot(&self) -> Slot {
        Slot::Left
    }
    fn wants_clock(&self) -> bool {
        true
    }
    fn on_clock(&mut self, _caps: Caps<'_>) {
        let _ = _caps;
        #[cfg(windows)]
        crate::plugin::fetch::mark_clock();
    }
}
