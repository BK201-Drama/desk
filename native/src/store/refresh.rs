//! Refresh intervals live in `State.refresh`. Floors are host policy, not plugin constants.

use std::collections::BTreeSet;
use std::time::Duration;

pub const LOCAL_FLOOR_MS: u64 = 3000;
/// sys-res 普查已是一次 NtQuery，1s 跟得上环，不必跟其它本地插件共用 3s 地板。
pub const SYS_RES_MS: u64 = 1_000;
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

pub fn clamp_data_ms(id: &str, requested: u64) -> u64 {
    if requested == 0 {
        return 0;
    }
    let floor = if id == "sys-res" {
        SYS_RES_MS
    } else {
        Lane::for_data_id(id).floor_ms()
    };
    requested.max(floor)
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
    15_000
}

pub fn default_zorder_ms() -> u64 {
    15_000
}

pub fn default_data_ms() -> std::collections::BTreeMap<String, u64> {
    let mut m = std::collections::BTreeMap::new();
    m.insert("github".into(), 300_000);
    m.insert("qq-music".into(), 15_000);
    m.insert("stock".into(), 300_000);
    m.insert("token-capsule".into(), 300_000);
    m.insert("multica".into(), 300_000);
    m.insert("leetcode-daily".into(), 3_600_000);
    m.insert("weather-brief".into(), 300_000);
    m.insert("desk-tidy".into(), 60_000);
    m.insert("sys-res".into(), SYS_RES_MS);
    m.insert("remind".into(), 60_000);
    m
}

/// Old factory bundle (pre idle-elegance). Customizing any of the four keys skips this.
const OLD_FACTORY_CLOCK_MS: u64 = 3000;
const OLD_FACTORY_ZORDER_MS: u64 = 4000;
const OLD_FACTORY_MUSIC_MS: u64 = 3000;
const OLD_FACTORY_SYS_MS: u64 = 3000;

/// If refresh still matches the old factory tuple, lift to the new defaults. Returns true if changed.
pub fn migrate_old_factory_refresh(r: &mut crate::store::Refresh) -> bool {
    let music = r
        .data
        .get("qq-music")
        .copied()
        .unwrap_or(OLD_FACTORY_MUSIC_MS);
    let sys = r.data.get("sys-res").copied().unwrap_or(OLD_FACTORY_SYS_MS);
    if r.clock_ms != OLD_FACTORY_CLOCK_MS
        || r.zorder_ms != OLD_FACTORY_ZORDER_MS
        || music != OLD_FACTORY_MUSIC_MS
        || sys != OLD_FACTORY_SYS_MS
    {
        return false;
    }
    r.clock_ms = default_clock_ms();
    r.zorder_ms = default_zorder_ms();
    r.data.insert("qq-music".into(), 15_000);
    r.data.insert("sys-res".into(), SYS_RES_MS);
    true
}

/// Idle-elegance set sys-res to 30s. Human: that interval is unusable.
pub fn migrate_idle_sys_res(r: &mut crate::store::Refresh) -> bool {
    if r.data.get("sys-res").copied() != Some(30_000) {
        return false;
    }
    r.data.insert("sys-res".into(), SYS_RES_MS);
    true
}

/// 3s factory after the last migrate. NtQuery census is cheap enough for 1s.
pub fn migrate_sys_res_1s(r: &mut crate::store::Refresh) -> bool {
    if r.data.get("sys-res").copied() != Some(3_000) {
        return false;
    }
    r.data.insert("sys-res".into(), SYS_RES_MS);
    true
}

pub fn known_data_ids() -> BTreeSet<&'static str> {
    LOCAL_DATA
        .iter()
        .chain(NETWORK_DATA.iter())
        .copied()
        .collect()
}

pub fn effective_data_ms(id: &str, requested: u64) -> Option<Duration> {
    let ms = clamp_data_ms(id, requested);
    if ms == 0 {
        None
    } else {
        Some(Duration::from_millis(ms))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Refresh;

    fn old_factory() -> Refresh {
        let mut r = Refresh::default();
        r.clock_ms = OLD_FACTORY_CLOCK_MS;
        r.zorder_ms = OLD_FACTORY_ZORDER_MS;
        r.data.insert("qq-music".into(), OLD_FACTORY_MUSIC_MS);
        r.data.insert("sys-res".into(), OLD_FACTORY_SYS_MS);
        r
    }

    #[test]
    fn factory_idle_defaults() {
        let r = Refresh::default();
        assert_eq!(r.clock_ms, 15_000);
        assert_eq!(r.zorder_ms, 15_000);
        assert_eq!(r.data.get("qq-music").copied(), Some(15_000));
        assert_eq!(r.data.get("sys-res").copied(), Some(1_000));
        assert_eq!(r.data.get("github").copied(), Some(300_000));
    }

    #[test]
    fn clamp_still_lifts_below_floor() {
        assert_eq!(clamp_ms(Lane::Local, 1000), 3000);
        assert_eq!(clamp_ms(Lane::Network, 60_000), 300_000);
        assert_eq!(clamp_ms(Lane::Local, 0), 0);
        assert_eq!(clamp_data_ms("sys-res", 500), 1_000);
        assert_eq!(clamp_data_ms("sys-res", 1_000), 1_000);
        assert_eq!(clamp_data_ms("remind", 1_000), 3_000);
    }

    #[test]
    fn migrate_old_factory_tuple() {
        let mut r = old_factory();
        assert!(migrate_old_factory_refresh(&mut r));
        assert_eq!(r.clock_ms, 15_000);
        assert_eq!(r.zorder_ms, 15_000);
        assert_eq!(r.data.get("qq-music").copied(), Some(15_000));
        assert_eq!(r.data.get("sys-res").copied(), Some(1_000));
        assert!(
            !migrate_old_factory_refresh(&mut r),
            "second pass is a no-op"
        );
    }

    #[test]
    fn migrate_idle_30s_sys_res_to_floor() {
        let mut r = Refresh::default();
        r.data.insert("sys-res".into(), 30_000);
        assert!(migrate_idle_sys_res(&mut r));
        assert_eq!(r.data.get("sys-res").copied(), Some(1_000));
        assert!(!migrate_idle_sys_res(&mut r));
    }

    #[test]
    fn migrate_3s_sys_res_to_1s() {
        let mut r = Refresh::default();
        r.data.insert("sys-res".into(), 3_000);
        assert!(migrate_sys_res_1s(&mut r));
        assert_eq!(r.data.get("sys-res").copied(), Some(1_000));
        assert!(!migrate_sys_res_1s(&mut r));
    }

    #[test]
    fn migrate_skips_custom_clock() {
        let mut r = old_factory();
        r.clock_ms = 6000;
        assert!(!migrate_old_factory_refresh(&mut r));
        assert_eq!(r.clock_ms, 6000);
        assert_eq!(r.data.get("qq-music").copied(), Some(3000));
    }
}
