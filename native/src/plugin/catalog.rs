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

pub fn catalog() -> Vec<Box<dyn Plugin>> {
    vec![
        stub("clock", Slot::Left, true),
        stub("cmdk", Slot::Overlay, false),
        stub("desk-tidy", Slot::Left, false),
        stub("event-tape", Slot::Overlay, false),
        stub("fence", Slot::Right, false),
        stub("github", Slot::Left, true),
        stub("hello", Slot::Left, false),
        stub("leetcode-daily", Slot::Left, false),
        stub("multica", Slot::Left, false),
        stub("ops-hud", Slot::Overlay, false),
        stub("qq-music", Slot::Left, false),
        stub("remind", Slot::Left, false),
        stub("stock", Slot::Left, false),
        stub("sys-res", Slot::Left, false),
        stub("token-capsule", Slot::Left, false),
        stub("weather-brief", Slot::Left, false),
    ]
}
