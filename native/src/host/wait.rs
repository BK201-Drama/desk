//! Single wait timeout: min(next clock, next data, zorder, flush remainder).

use super::tick::{wait_timeout, TickHub};
use std::time::Duration;

pub fn plan(hub: &TickHub, now_ms: u64, flush_remaining: Option<Duration>) -> Duration {
    wait_timeout(hub, now_ms, flush_remaining)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::tick::{PluginSched, TickHub};
    use crate::store::State;

    #[test]
    fn wait_picks_soonest_lane() {
        let mut state = State::default();
        state.refresh.clock_ms = 3000;
        state.refresh.zorder_ms = 4000;
        let hub = TickHub::new(
            &state,
            vec![PluginSched {
                id: "clock".into(),
                enabled: true,
                wants_clock: true,
            }],
            0,
        );
        let t = plan(&hub, 0, None);
        assert_eq!(t, Duration::from_millis(3000));
        let t = plan(&hub, 0, Some(Duration::from_millis(120)));
        assert_eq!(t, Duration::from_millis(120));
    }
}
