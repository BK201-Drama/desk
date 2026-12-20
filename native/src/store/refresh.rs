//! Refresh intervals live in `State.refresh`. Floors are host policy, not plugin constants.

use std::collections::BTreeSet;
use std::time::Duration;

pub const LOCAL_FLOOR_MS: u64 = 3000;
pub const NETWORK_FLOOR_MS: u64 = 300_000;
pub const FLUSH_DEBOUNCE_MS: u64 = 300;

const LOCAL_DATA: &[&str] = &["qq-music", "sys-res", "remind", "desk-tidy"];
const NETWORK_DATA: &[&str] = &[
    "github",
    "stock",
    "token-capsule",
    "multica",
    "leetcode-daily",
    "weather-brief",
];

pub fn is_network_plugin(id: &str) -> bool {
    NETWORK_DATA.contains(&id)
}

pub fn is_local_plugin(id: &str) -> bool {
    LOCAL_DATA.contains(&id)
}

/// `0` disables. Positive values below the lane floor are clamped up.
pub fn clamp_ms(kind: Lane, requested: u64) -> u64 {
    if requested == 0 {
        return 0;
    }
    requested.max(kind.floor_ms())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Local,
    Network,
}

impl Lane {
    pub fn floor_ms(self) -> u64 {
        match self {
            Lane::Local => LOCAL_FLOOR_MS,
            Lane::Network => NETWORK_FLOOR_MS,
        }
    }

    pub fn for_data_id(id: &str) -> Lane {
        if is_network_plugin(id) {
            Lane::Network
        } else {
            Lane::Local
        }
    }
}

pub fn default_clock_ms() -> u64 {
    3000
}

pub fn default_zorder_ms() -> u64 {
    4000
}

pub fn default_data_ms() -> std::collections::BTreeMap<String, u64> {
    let mut m = std::collections::BTreeMap::new();
    m.insert("github".into(), 300_000);
    m.insert("qq-music".into(), 3000);
    m.insert("stock".into(), 300_000);
    m.insert("token-capsule".into(), 300_000);
    m.insert("multica".into(), 300_000);
    m.insert("leetcode-daily".into(), 3_600_000);
    m.insert("weather-brief".into(), 300_000);
    m.insert("desk-tidy".into(), 60_000);
    m.insert("sys-res".into(), 3000);
    m.insert("remind".into(), 60_000);
    m
}

pub fn known_data_ids() -> BTreeSet<&'static str> {
    LOCAL_DATA.iter().chain(NETWORK_DATA.iter()).copied().collect()
}

pub fn effective_data_ms(id: &str, requested: u64) -> Option<Duration> {
    let ms = clamp_ms(Lane::for_data_id(id), requested);
    if ms == 0 {
        None
    } else {
        Some(Duration::from_millis(ms))
    }
}
