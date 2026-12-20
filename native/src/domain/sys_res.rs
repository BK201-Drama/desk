//! 本机内存 / CPU / 网络速率 + 按进程名合并的应用占用
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{
    CpuRefreshKind, MemoryRefreshKind, Networks, ProcessRefreshKind, ProcessesToUpdate, System,
};

#[derive(Debug, Clone, Serialize)]
pub struct SysResAppDto {
    pub name: String,
    pub mem_bytes: u64,
    pub cpu_pct: f32,
    pub process_count: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct SysResSnapshotDto {
    pub mem_used_bytes: u64,
    pub mem_total_bytes: u64,
    pub cpu_pct: f32,
    /// 下行 bytes/s（整机非 loopback）
    pub net_down_bps: f64,
    /// 上行 bytes/s
    pub net_up_bps: f64,
    pub apps: Vec<SysResAppDto>,
    pub fetched_at: u64,
}

#[derive(Debug, Clone)]
struct ProcRow {
    name: String,
    mem_bytes: u64,
    cpu_pct: f32,
}

struct NetPrev {
    rx: u64,
    tx: u64,
    at: Instant,
}

/// 进程表要逐个 `GetProcessTimes`。每 2 秒扫一次大约占掉十分之一个核，
/// 而环上的应用占比不需要那么密。整机 CPU / 内存 / 网速仍跟着前端轮询走。
const PROCESS_REFRESH_EVERY: Duration = Duration::from_secs(10);

/// 面板活多久，这份采样器就活多久。CPU% 是两次读数的差，基线留在这里，
/// 轮询间隔（前端 2s）本身就大于 sysinfo 要求的最小窗口。
struct Sampler {
    sys: System,
    /// 第一次的旧值是 0，差出来的是「开机至今」而不是一小段窗口。暖机后再读一次。
    cpu_ready: bool,
    networks: Networks,
    net_prev: Option<NetPrev>,
    last_process_refresh: Option<Instant>,
}

static SAMPLER: Mutex<Option<Sampler>> = Mutex::new(None);

/// 环上只用进程名、工作集、CPU%。
/// `refresh_processes` 的默认还会为每个进程读 exe 和磁盘计数；再配上每次 `System::new()`，
/// 这两项会在每一拍里对全机进程重做一遍。
fn panel_process_refresh() -> ProcessRefreshKind {
    ProcessRefreshKind::nothing().with_memory().with_cpu()
}

impl Sampler {
    fn new() -> Self {
        Self {
            sys: System::new(),
            cpu_ready: false,
            networks: Networks::new_with_refreshed_list(),
            net_prev: None,
            last_process_refresh: None,
        }
    }

    fn refresh_overview(&mut self) {
        self.sys
            .refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        self.sys
            .refresh_cpu_specifics(CpuRefreshKind::nothing().with_cpu_usage());
    }

    fn refresh_processes(&mut self) {
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            panel_process_refresh(),
        );
        self.last_process_refresh = Some(Instant::now());
    }

    fn processes_due(&self) -> bool {
        match self.last_process_refresh {
            Some(at) => at.elapsed() >= PROCESS_REFRESH_EVERY,
            None => true,
        }
    }

    fn refresh_for_reading(&mut self) {
        self.refresh_overview();
        let prime = !self.cpu_ready;
        if prime || self.processes_due() {
            self.refresh_processes();
        }
        if !prime {
            return;
        }
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        self.refresh_overview();
        self.refresh_processes();
        self.cpu_ready = true;
    }

    /// 相对上次采样的上下行速率（B/s）。首次返回 0。
    fn net_rates(&mut self) -> (f64, f64) {
        self.networks.refresh(false);
        let mut rx: u64 = 0;
        let mut tx: u64 = 0;
        for (name, data) in &self.networks {
            if skip_iface(name) {
                continue;
            }
            rx = rx.saturating_add(data.total_received());
            tx = tx.saturating_add(data.total_transmitted());
        }
        let now = Instant::now();
        let rates = if let Some(prev) = self.net_prev.as_ref() {
            let dt = now.duration_since(prev.at).as_secs_f64().max(0.05);
            let down = if rx >= prev.rx {
                (rx - prev.rx) as f64 / dt
            } else {
                0.0
            };
            let up = if tx >= prev.tx {
                (tx - prev.tx) as f64 / dt
            } else {
                0.0
            };
            (down, up)
        } else {
            (0.0, 0.0)
        };
        self.net_prev = Some(NetPrev { rx, tx, at: now });
        rates
    }
}

fn display_name(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return "unknown".into();
    }
    // Windows: chrome.exe → chrome
    t.strip_suffix(".exe")
        .or_else(|| t.strip_suffix(".EXE"))
        .unwrap_or(t)
        .to_string()
}

fn skip_iface(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("loopback") || n == "lo" || n.starts_with("lo:")
}

fn aggregate_apps(rows: &[ProcRow]) -> Vec<SysResAppDto> {
    let mut map: HashMap<String, SysResAppDto> = HashMap::new();
    for r in rows {
        let e = map.entry(r.name.clone()).or_insert(SysResAppDto {
            name: r.name.clone(),
            mem_bytes: 0,
            cpu_pct: 0.0,
            process_count: 0,
        });
        e.mem_bytes = e.mem_bytes.saturating_add(r.mem_bytes);
        e.cpu_pct += r.cpu_pct;
        e.process_count += 1;
    }
    let mut apps: Vec<_> = map.into_values().collect();
    apps.sort_by(|a, b| b.mem_bytes.cmp(&a.mem_bytes));
    apps
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn take_snapshot() -> SysResSnapshotDto {
    let mut guard = SAMPLER.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(Sampler::new());
    }
    let sampler = guard.as_mut().expect("sampler just inserted");
    let (net_down_bps, net_up_bps) = sampler.net_rates();
    sampler.refresh_for_reading();

    // sysinfo 进程 cpu_usage = 「单核 %」(满载一核≈100)；除以逻辑核数 → 整机占比 0–100
    let ncpus = sampler.sys.cpus().len().max(1) as f32;

    let mut rows = Vec::new();
    for (_pid, proc_) in sampler.sys.processes() {
        let name = display_name(&proc_.name().to_string_lossy());
        rows.push(ProcRow {
            name,
            mem_bytes: proc_.memory(),
            cpu_pct: proc_.cpu_usage() / ncpus,
        });
    }
    let apps = aggregate_apps(&rows);

    SysResSnapshotDto {
        mem_used_bytes: sampler.sys.used_memory(),
        mem_total_bytes: sampler.sys.total_memory(),
        cpu_pct: sampler.sys.global_cpu_usage(),
        net_down_bps,
        net_up_bps,
        apps,
        fetched_at: now_secs(),
    }
}

pub fn sys_res_snapshot_now() -> SysResSnapshotDto {
    take_snapshot()
}

pub async fn sys_res_snapshot() -> Result<SysResSnapshotDto, String> {
    crate::compat::spawn_blocking(take_snapshot)
        .await
        .map_err(|e| format!("sys_res join: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregate_sums_same_name() {
        let rows = vec![
            ProcRow {
                name: "chrome".into(),
                mem_bytes: 100,
                cpu_pct: 1.0,
            },
            ProcRow {
                name: "chrome".into(),
                mem_bytes: 50,
                cpu_pct: 2.5,
            },
            ProcRow {
                name: "code".into(),
                mem_bytes: 200,
                cpu_pct: 0.5,
            },
        ];
        let apps = aggregate_apps(&rows);
        let chrome = apps.iter().find(|a| a.name == "chrome").unwrap();
        assert_eq!(chrome.mem_bytes, 150);
        assert!((chrome.cpu_pct - 3.5).abs() < 0.01);
        assert_eq!(chrome.process_count, 2);
        assert_eq!(apps[0].name, "code"); // sorted by mem
    }

    #[test]
    fn display_name_strips_exe() {
        assert_eq!(display_name("chrome.exe"), "chrome");
        assert_eq!(display_name("  "), "unknown");
    }

    #[test]
    fn skip_loopback() {
        assert!(skip_iface("Loopback Pseudo-Interface 1"));
        assert!(skip_iface("lo"));
        assert!(!skip_iface("Ethernet"));
    }

    #[test]
    fn panel_refresh_skips_exe_and_disk() {
        use sysinfo::UpdateKind;
        let kind = panel_process_refresh();
        assert!(kind.cpu());
        assert!(kind.memory());
        assert!(!kind.disk_usage());
        assert_eq!(kind.exe(), UpdateKind::Never);
        assert_eq!(kind.cmd(), UpdateKind::Never);
    }

    /// 暖机那一次允许睡一个最小 CPU 窗口。稳态再睡 200ms、再扫第二遍，就是原来那份占用。
    #[test]
    fn steady_snapshot_does_not_sleep() {
        let _warm = take_snapshot();
        let started = Instant::now();
        let snap = take_snapshot();
        let elapsed = started.elapsed();
        assert!(snap.mem_total_bytes > 0, "memory total should be readable");
        assert!(
            elapsed < std::time::Duration::from_millis(200),
            "steady snapshot took {elapsed:?}"
        );
    }
}
