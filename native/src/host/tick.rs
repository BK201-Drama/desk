//! TickHub: one poll of due Clock / Data / ZOrder lanes. Intervals come from State.refresh.

use crate::store::refresh::{clamp_data_ms, clamp_ms, Lane};
use crate::store::State;
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tick {
    Clock(String),
    Data(String),
    ZOrder,
}

#[derive(Debug, Clone)]
pub struct PluginSched {
    pub id: String,
    pub enabled: bool,
    pub wants_clock: bool,
}

#[derive(Debug, Clone)]
pub struct TickHub {
    clock_ms: u64,
    zorder_ms: u64,
    data_ms: BTreeMap<String, u64>,
    plugins: Vec<PluginSched>,
    next_clock: u64,
    next_zorder: u64,
    next_data: BTreeMap<String, u64>,
}

impl TickHub {
    pub fn new(state: &State, plugins: Vec<PluginSched>, now_ms: u64) -> Self {
        let clock_ms = clamp_ms(Lane::Local, state.refresh.clock_ms);
        let zorder_ms = clamp_ms(Lane::Local, state.refresh.zorder_ms);
        let mut data_ms = BTreeMap::new();
        for p in plugins.iter().filter(|p| p.enabled) {
            let raw = state.refresh.data.get(&p.id).copied().unwrap_or(0);
            let ms = clamp_data_ms(&p.id, raw);
            if ms > 0 {
                data_ms.insert(p.id.clone(), ms);
            }
        }
        let mut next_data = BTreeMap::new();
        for (id, period) in &data_ms {
            next_data.insert(id.clone(), now_ms.saturating_add(stagger_ms(id, *period)));
        }
        let any_clock = plugins.iter().any(|p| p.enabled && p.wants_clock);
        Self {
            next_clock: if clock_ms == 0 || !any_clock {
                u64::MAX
            } else {
                now_ms.saturating_add(clock_ms)
            },
            next_zorder: if zorder_ms == 0 {
                u64::MAX
            } else {
                now_ms.saturating_add(zorder_ms)
            },
            clock_ms,
            zorder_ms,
            data_ms,
            plugins,
            next_data,
        }
    }

    pub fn poll(&mut self, now_ms: u64) -> Vec<Tick> {
        let mut out = Vec::new();
        if self.clock_ms > 0 && now_ms >= self.next_clock {
            for p in &self.plugins {
                if p.enabled && p.wants_clock {
                    out.push(Tick::Clock(p.id.clone()));
                }
            }
            self.next_clock = now_ms.saturating_add(self.clock_ms);
        }
        if self.zorder_ms > 0 && now_ms >= self.next_zorder {
            out.push(Tick::ZOrder);
            self.next_zorder = now_ms.saturating_add(self.zorder_ms);
        }
        let due: Vec<String> = self
            .next_data
            .iter()
            .filter(|(_, t)| now_ms >= **t)
            .map(|(id, _)| id.clone())
            .collect();
        for id in due {
            out.push(Tick::Data(id.clone()));
            let period = self.data_ms.get(&id).copied().unwrap_or(0);
            self.next_data
                .insert(id, now_ms.saturating_add(period.max(1)));
        }
        out
    }

    pub fn next_deadline_ms(&self, now_ms: u64) -> Option<u64> {
        let mut t = u64::MAX;
        if self.clock_ms > 0 {
            t = t.min(self.next_clock);
        }
        if self.zorder_ms > 0 {
            t = t.min(self.next_zorder);
        }
        for due in self.next_data.values() {
            t = t.min(*due);
        }
        if t == u64::MAX {
            None
        } else {
            Some(t.saturating_sub(now_ms))
        }
    }

    pub fn first_data_deadline(&self, id: &str) -> Option<u64> {
        self.next_data.get(id).copied()
    }
}

pub fn stagger_ms(id: &str, period_ms: u64) -> u64 {
    if period_ms == 0 {
        return 0;
    }
    let cap = period_ms.min(30_000);
    if cap == 0 {
        return 0;
    }
    fnv1a(id) % cap
}

fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

pub fn wait_timeout(hub: &TickHub, now_ms: u64, flush_remaining: Option<Duration>) -> Duration {
    let mut ms = hub.next_deadline_ms(now_ms).unwrap_or(4_000);
    if let Some(flush) = flush_remaining {
        ms = ms.min(flush.as_millis() as u64);
    }
    Duration::from_millis(ms.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::clock::{Clock, FakeClock};
    use crate::store::State;
    use std::time::Duration as StdDuration;

    fn plugins(rows: &[(&str, bool, bool)]) -> Vec<PluginSched> {
        rows.iter()
            .map(|(id, enabled, wants_clock)| PluginSched {
                id: (*id).into(),
                enabled: *enabled,
                wants_clock: *wants_clock,
            })
            .collect()
    }

    #[test]
    fn clock_ms_from_state_notifies_wants_clock_only() {
        let mut state = State::default();
        state.refresh.clock_ms = 6000;
        let clock = FakeClock::new(0);
        let mut hub = TickHub::new(
            &state,
            plugins(&[("clock", true, true), ("stock", true, false)]),
            clock.unix_ms(),
        );
        clock.advance(StdDuration::from_millis(3000));
        let ticks = hub.poll(clock.unix_ms());
        assert!(
            !ticks.iter().any(|t| matches!(t, Tick::Clock(_))),
            "3s must not fire a 6s clock"
        );
        clock.advance(StdDuration::from_millis(3000));
        let ticks = hub.poll(clock.unix_ms());
        assert!(ticks
            .iter()
            .any(|t| matches!(t, Tick::Clock(id) if id == "clock")));
        assert!(!ticks
            .iter()
            .any(|t| matches!(t, Tick::Clock(id) if id == "stock")));
    }

    #[test]
    fn disabled_plugin_never_in_poll() {
        let mut state = State::default();
        state.refresh.data.insert("stock".into(), 3000);
        let mut hub = TickHub::new(&state, plugins(&[("stock", false, false)]), 0);
        let ticks = hub.poll(60_000);
        assert!(!ticks
            .iter()
            .any(|t| matches!(t, Tick::Data(id) if id == "stock")));
    }

    #[test]
    fn github_data_override_10min() {
        let mut state = State::default();
        state.refresh.data.insert("github".into(), 10 * 60 * 1000);
        let mut hub = TickHub::new(&state, plugins(&[("github", true, true)]), 0);
        let first = hub.first_data_deadline("github").unwrap();
        assert!(
            first < 30_000,
            "first fire is a stagger, not the full period"
        );
        let ticks = hub.poll(first);
        assert!(ticks
            .iter()
            .any(|t| matches!(t, Tick::Data(id) if id == "github")));
        let ticks = hub.poll(first + 5 * 60 * 1000);
        assert!(
            !ticks
                .iter()
                .any(|t| matches!(t, Tick::Data(id) if id == "github")),
            "5min default must not fire when override is 10min"
        );
        let ticks = hub.poll(first + 10 * 60 * 1000);
        assert!(ticks
            .iter()
            .any(|t| matches!(t, Tick::Data(id) if id == "github")));
    }

    #[test]
    fn local_refresh_below_3000ms_clamped() {
        let mut state = State::default();
        state.refresh.clock_ms = 1000;
        let mut hub = TickHub::new(&state, plugins(&[("clock", true, true)]), 0);
        assert!(hub.poll(1000).iter().all(|t| !matches!(t, Tick::Clock(_))));
        assert!(hub
            .poll(3000)
            .iter()
            .any(|t| matches!(t, Tick::Clock(id) if id == "clock")));
    }

    #[test]
    fn sys_res_1s_is_not_clamped_to_3s() {
        let mut state = State::default();
        state.refresh.data.insert("sys-res".into(), 1_000);
        let mut hub = TickHub::new(&state, plugins(&[("sys-res", true, false)]), 0);
        let first = hub.first_data_deadline("sys-res").unwrap();
        hub.poll(first);
        let ticks = hub.poll(first + 1_000);
        assert!(
            ticks
                .iter()
                .any(|t| matches!(t, Tick::Data(id) if id == "sys-res")),
            "sys-res 1s must fire; not lifted to 3s"
        );
    }

    #[test]
    fn network_refresh_below_5min_clamped() {
        let mut state = State::default();
        state.refresh.data.insert("github".into(), 60_000);
        let mut hub = TickHub::new(&state, plugins(&[("github", true, false)]), 0);
        let first = hub.first_data_deadline("github").unwrap();
        hub.poll(first);
        let ticks = hub.poll(first + 60_000);
        assert!(
            !ticks
                .iter()
                .any(|t| matches!(t, Tick::Data(id) if id == "github")),
            "60s request must clamp to 5min"
        );
        let ticks = hub.poll(first + 300_000);
        assert!(ticks
            .iter()
            .any(|t| matches!(t, Tick::Data(id) if id == "github")));
    }

    #[test]
    fn factory_clock_is_15s() {
        let state = State::default();
        let mut hub = TickHub::new(&state, plugins(&[("clock", true, true)]), 0);
        assert!(
            hub.poll(14_000)
                .iter()
                .all(|t| !matches!(t, Tick::Clock(_))),
            "factory clock must not fire before 15s"
        );
        assert!(hub
            .poll(15_000)
            .iter()
            .any(|t| matches!(t, Tick::Clock(id) if id == "clock")));
    }

    #[test]
    fn refresh_zero_disables_that_lane() {
        let mut state = State::default();
        state.refresh.clock_ms = 0;
        state.refresh.data.insert("github".into(), 0);
        let mut hub = TickHub::new(
            &state,
            plugins(&[("clock", true, true), ("github", true, false)]),
            0,
        );
        let ticks = hub.poll(3_600_000);
        assert!(!ticks.iter().any(|t| matches!(t, Tick::Clock(_))));
        assert!(!ticks
            .iter()
            .any(|t| matches!(t, Tick::Data(id) if id == "github")));
    }

    #[test]
    fn network_plugins_deadlines_staggered() {
        let state = State::default();
        let hub = TickHub::new(
            &state,
            plugins(&[("github", true, false), ("stock", true, false)]),
            0,
        );
        let a = hub.first_data_deadline("github").unwrap();
        let b = hub.first_data_deadline("stock").unwrap();
        let delta = a.abs_diff(b);
        assert!(
            delta > 0,
            "github and stock must not share a first deadline"
        );
        assert!(delta < 30_000, "stagger stays under 30s, got {delta}");
    }
}
