pub mod budget;
pub mod bus;
pub mod clock;
pub mod lru;
#[cfg(windows)]
pub mod heap;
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
pub mod d2d;
#[cfg(windows)]
pub mod draw;

use crate::app::App;
use crate::host::bus::MemBus;
use crate::host::clock::{Clock, SystemClock};
use crate::host::notify::NullNotify;
use crate::host::tick::{PluginSched, Tick, TickHub};
use crate::host::tray::NullTray;
use crate::plugin::{enabled, with_caps, KeyboardMode, Plugin, Surface};
use crate::store::{Cache, Store};

struct ShellSurface;

impl Surface for ShellSurface {
    fn mark_dirty(&mut self, id: &str) {
        #[cfg(windows)]
        {
            if id == "clock" {
                crate::plugin::fetch::mark_clock();
            } else {
                crate::plugin::fetch::mark_plugin(id);
            }
        }
        #[cfg(not(windows))]
        let _ = id;
    }
    fn set_keyboard(&mut self, _mode: KeyboardMode) {}
}

fn sched_from(app: &App, disabled: &[String]) -> Vec<PluginSched> {
    app.plugins
        .iter()
        .map(|p| PluginSched {
            id: p.id().to_string(),
            enabled: enabled(p.id(), disabled),
            wants_clock: p.wants_clock(),
        })
        .collect()
}

fn invoke(
    plugins: &mut [Box<dyn Plugin>],
    id: &str,
    clock: &SystemClock,
    store: &mut Store,
    surface: &mut ShellSurface,
    bus: &MemBus,
    notify: &NullNotify,
    tray: &NullTray,
    cache: &mut Cache,
    lane: Lane,
) {
    let Some(p) = plugins.iter_mut().find(|p| p.id() == id) else {
        return;
    };
    with_caps(
        clock,
        store,
        surface,
        bus,
        notify,
        tray,
        cache,
        |caps| match lane {
            Lane::Clock => p.on_clock(caps),
            Lane::Data => p.on_data(caps),
        },
    );
}

#[derive(Clone, Copy)]
enum Lane {
    Clock,
    Data,
}

/// Compose one frame to PNG (no HWND, no mutex). For visual check without covering the desktop.
#[cfg(windows)]
pub fn dump_png(path: &std::path::Path) -> Result<(), String> {
    let state = board::load_state_readonly();
    let (x, y, w, h) = window::place_rect()?;
    let mut board = board::Board::boot(x, y, w, h, &state, false);
    board.compose()?;
    board
        .frame_image()
        .ok_or_else(|| "compose produced no frame".to_string())?
        .save(path)
        .map_err(|e| e.to_string())?;
    board.open_cmdk();
    let cmdk = path.with_file_name("cmdk-dump.png");
    board.compose()?;
    board
        .frame_image()
        .ok_or_else(|| "compose produced no frame".to_string())?
        .save(&cmdk)
        .map_err(|e| e.to_string())?;
    board.run(board::Action::OpenSettings);
    let settings = path.with_file_name("settings-dump.png");
    board.compose()?;
    board
        .frame_image()
        .ok_or_else(|| "compose produced no frame".to_string())?
        .save(&settings)
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Isolated mutex so leftover `desk.exe` can coexist. `--takeover` is ignored.
#[cfg(windows)]
pub fn run_shell(_takeover: bool, compare: bool) -> Result<(), String> {
    let _mutex = mutex::InstanceMutex::acquire(compare)?;
    let dir = crate::paths::app_data_dir()?;
    let (mut app, mut store, mut cache) = App::compose(&dir)?;
    let state = store.get().clone();
    let (x, y, w, h) = window::place_rect()?;
    let x = if compare { x + w + 24 } else { x };
    let board = board::Board::boot(x, y, w, h, &state, compare);
    let window = window::DeskWindow::create(board)?;

    crate::plugin::fetch::kick_host_watchers();
    let clock = SystemClock;
    let bus = MemBus::default();
    let notify = NullNotify;
    let tray = NullTray::default();
    let mut surface = ShellSurface;
    let disabled = store.get().layout.disabled.clone();
    for p in &mut app.plugins {
        if enabled(p.id(), &disabled) {
            with_caps(
                &clock,
                &mut store,
                &mut surface,
                &bus,
                &notify,
                &tray,
                &mut cache,
                |caps| p.on_data(caps),
            );
        }
    }

    let plugins = sched_from(&app, &store.get().layout.disabled);
    let mut hub = TickHub::new(store.get(), plugins, clock.unix_ms());

    loop {
        let now_instant = std::time::Instant::now();
        store.flush_if_due(now_instant)?;
        let now = clock.unix_ms();
        let mut timeout = wait::plan(&hub, now, store.debounce_remaining(now_instant));
        if window::is_dirty() {
            timeout = timeout.min(std::time::Duration::from_millis(16));
        } else if let Some(d) = window::next_anim_delay() {
            timeout = timeout.min(d);
        }
        if !window::pump_once(timeout.as_millis().min(u32::MAX as u128) as u32) {
            break;
        }
        let ticks = hub.poll(clock.unix_ms());
        for t in ticks {
            match t {
                Tick::ZOrder => {
                    let t0 = std::time::Instant::now();
                    if !compare {
                        zorder::sink_if_needed(window.hwnd_isize());
                    }
                    if window::profile_enabled() {
                        eprintln!("zorder_ms={:.2}", t0.elapsed().as_secs_f64() * 1000.0);
                    }
                }
                Tick::Clock(id) => invoke(
                    &mut app.plugins,
                    &id,
                    &clock,
                    &mut store,
                    &mut surface,
                    &bus,
                    &notify,
                    &tray,
                    &mut cache,
                    Lane::Clock,
                ),
                Tick::Data(id) => invoke(
                    &mut app.plugins,
                    &id,
                    &clock,
                    &mut store,
                    &mut surface,
                    &bus,
                    &notify,
                    &tray,
                    &mut cache,
                    Lane::Data,
                ),
            }
        }
        window.present_if_dirty();
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn run_shell(_takeover: bool, _compare: bool) -> Result<(), String> {
    Err("desk-native is Windows-only".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::catalog::catalog;

    #[test]
    fn sched_from_uses_injected_plugins() {
        let dir = tempfile::tempdir().unwrap();
        let (app, store, _cache) = App::compose(dir.path()).unwrap();
        let sched = sched_from(&app, &store.get().layout.disabled);
        let mut ids: Vec<_> = sched.iter().map(|s| s.id.as_str()).collect();
        ids.sort_unstable();
        let mut catalog_ids: Vec<_> = catalog().into_iter().map(|p| p.id()).collect();
        catalog_ids.sort_unstable();
        assert_eq!(ids, catalog_ids);
        assert!(
            sched.iter().any(|s| s.id == "github" && s.wants_clock),
            "github must keep wants_clock"
        );
        assert!(
            sched.iter().any(|s| s.id == "github" && s.enabled),
            "coder preset enables github"
        );
    }
}
