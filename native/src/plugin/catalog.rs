use super::cards::{Clock, Cmdk, Fence, Github, Leetcode, Multica, Music, Remind, SysRes, Token};
use super::settings::SettingsPlugin;
use super::{Plugin, Slot};

pub const CATALOG_IDS: &[&str] = &[
    "clock",
    "cmdk",
    "desk-tidy",
    "event-tape",
    "fence",
    "github",
    "hello",
    "leetcode-daily",
    "multica",
    "ops-hud",
    "qq-music",
    "remind",
    "stock",
    "sys-res",
    "token-capsule",
    "weather-brief",
];

pub struct StubPlugin {
    id: &'static str,
    slot: Slot,
    wants_clock: bool,
}

impl Plugin for StubPlugin {
    fn id(&self) -> &'static str {
        self.id
    }
    fn slot(&self) -> Slot {
        self.slot
    }
    fn wants_clock(&self) -> bool {
        self.wants_clock
    }
}

fn stub(id: &'static str, slot: Slot, wants_clock: bool) -> Box<dyn Plugin> {
    Box::new(StubPlugin {
        id,
        slot,
        wants_clock,
    })
}

fn make(id: &str) -> Option<Box<dyn Plugin>> {
    Some(match id {
        "clock" => Box::new(Clock),
        "cmdk" => Box::new(Cmdk),
        "desk-tidy" => stub("desk-tidy", Slot::Left, false),
        "event-tape" => stub("event-tape", Slot::Overlay, false),
        "fence" => Box::new(Fence),
        "github" => Box::new(Github),
        "hello" => stub("hello", Slot::Left, false),
        "leetcode-daily" => Box::new(Leetcode),
        "multica" => Box::new(Multica),
        "ops-hud" => stub("ops-hud", Slot::Overlay, false),
        "qq-music" => Box::new(Music),
        "remind" => Box::new(Remind),
        "stock" => stub("stock", Slot::Left, false),
        "sys-res" => Box::new(SysRes),
        "token-capsule" => Box::new(Token),
        "weather-brief" => stub("weather-brief", Slot::Left, false),
        "settings" => Box::new(SettingsPlugin),
        _ => return None,
    })
}

#[cfg(test)]
thread_local! {
    static CATALOG_BUILDS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

pub fn catalog() -> Vec<Box<dyn Plugin>> {
    #[cfg(test)]
    CATALOG_BUILDS.with(|c| c.set(c.get() + 1));
    CATALOG_IDS
        .iter()
        .copied()
        .chain(std::iter::once("settings"))
        .filter_map(make)
        .collect()
}

pub fn by_id(id: &str) -> Option<Box<dyn Plugin>> {
    make(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn by_id_does_not_clone_catalog() {
        let before = CATALOG_BUILDS.with(|c| c.get());
        assert_eq!(by_id("github").unwrap().id(), "github");
        assert_eq!(by_id("settings").unwrap().id(), "settings");
        assert!(by_id("nope").is_none());
        for id in CATALOG_IDS {
            assert_eq!(by_id(id).unwrap().id(), *id);
        }
        assert_eq!(
            CATALOG_BUILDS.with(|c| c.get()),
            before,
            "by_id must not allocate the full catalog"
        );
    }
}
