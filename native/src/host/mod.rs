pub mod budget;
pub mod bus;
pub mod clock;
pub mod mutex;
pub mod notify;
pub mod tick;
pub mod tray;
pub mod wait;
pub mod window;
pub mod zorder;

use crate::host::clock::{Clock, SystemClock};
use crate::host::tick::TickHub;
use crate::host::wait::plan;
use crate::store::State;
use std::time::Duration;

/// Isolated zero-plugin shell. `--takeover` is ignored until T12.
#[cfg(windows)]
pub fn run_shell(_takeover: bool) -> Result<(), String> {
    let _mutex = mutex::InstanceMutex::acquire()?;
    let window = window::DeskWindow::create()?;
    let state = State::default();
    let clock = SystemClock;
    let mut hub = TickHub::new(&state, Vec::new(), clock.unix_ms());

    loop {
        let now = clock.unix_ms();
        let timeout = plan(&hub, now, None);
        if !window::pump_once(timeout.as_millis().min(u32::MAX as u128) as u32) {
            break;
        }
        let ticks = hub.poll(clock.unix_ms());
        for t in ticks {
            if matches!(t, tick::Tick::ZOrder) {
                zorder::sink_if_needed(window.hwnd_isize());
            }
        }
        let _ = Duration::from_millis(0);
        let _ = window::DeskWindow::is_dirty();
    }
    Ok(())
}
