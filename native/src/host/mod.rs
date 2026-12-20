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

#[cfg(windows)]
pub mod board;
#[cfg(windows)]
pub mod draw;
#[cfg(windows)]
pub mod jobs;

use crate::host::clock::{Clock, SystemClock};
use crate::host::tick::{PluginSched, TickHub};
use crate::plugin::catalog::catalog;
use crate::plugin::enabled;
use crate::store::State;

/// Compose one frame to PNG (no HWND, no mutex). For visual check without covering the desktop.
#[cfg(windows)]
pub fn dump_png(path: &std::path::Path) -> Result<(), String> {
    let state = board::load_state_readonly();
    let (x, y, w, h) = window::place_rect()?;
    let mut board = board::Board::boot(x, y, w, h, &state);
    let img = board.compose();
    img.save(path).map_err(|e| e.to_string())?;
    Ok(())
}

/// Isolated shell. `--takeover` is ignored until T12.
#[cfg(windows)]
pub fn run_shell(_takeover: bool) -> Result<(), String> {
    let _mutex = mutex::InstanceMutex::acquire()?;
    let state = board::load_state_readonly();
    let (x, y, w, h) = window::place_rect()?;
    let board = board::Board::boot(x, y, w, h, &state);
    let live = board.live.clone();
    jobs::kick_boot_fetches(live.clone());

    let window = window::DeskWindow::create(board)?;
    let clock = SystemClock;
    let plugins = sched_from(&state);
    let mut hub = TickHub::new(&state, plugins, clock.unix_ms());

    loop {
        let now = clock.unix_ms();
        let timeout = wait::plan(&hub, now, None);
        if !window::pump_once(timeout.as_millis().min(u32::MAX as u128) as u32) {
            break;
        }
        let ticks = hub.poll(clock.unix_ms());
        for t in ticks {
            if matches!(t, tick::Tick::ZOrder) {
                zorder::sink_if_needed(window.hwnd_isize());
            }
            jobs::on_tick(&t, live.clone());
        }
        window.present_if_dirty();
    }
    Ok(())
}

fn sched_from(state: &State) -> Vec<PluginSched> {
    catalog()
        .into_iter()
        .map(|p| PluginSched {
            id: p.id().to_string(),
            enabled: enabled(p.id(), &state.layout.disabled),
            wants_clock: p.wants_clock(),
        })
        .collect()
}

#[cfg(not(windows))]
pub fn run_shell(_takeover: bool) -> Result<(), String> {
    Err("desk-native is Windows-only".into())
}
