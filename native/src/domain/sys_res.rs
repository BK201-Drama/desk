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
        self.sys
            .refresh_processes_specifics(ProcessesToUpdate::All, true, panel_process_refresh());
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

const SPARK_CAP: usize = 28;
const SPARK_H: i32 = 36;

#[derive(Clone, Debug, PartialEq, Eq)]
struct SysPaintKey {
    cpu: i32,
    mem: i32,
    mem_sub: String,
    dl: String,
    ul: String,
    mem_apps: Vec<(String, String)>,
    cpu_apps: Vec<(String, i32)>,
    spark_down: SparkKey,
    spark_up: SparkKey,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum SparkKey {
    Flat,
    Bins(Vec<i32>),
}

fn push_cap(prev: &[f64], v: f64, cap: usize) -> Vec<f64> {
    let mut s = prev.to_vec();
    s.push(v);
    if s.len() > cap {
        s.remove(0);
    }
    s
}

fn format_bytes(n: u64) -> String {
    if n == 0 {
        return "0 B".into();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0usize;
    while v >= 1024.0 && i + 1 < units.len() {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 || v >= 10.0 {
        format!("{:.0} {}", v, units[i])
    } else {
        format!("{:.1} {}", v, units[i])
    }
}

fn format_mem_sub(used: u64, total: u64) -> String {
    let g = |n: u64| {
        let v = n as f64 / 1024.0 / 1024.0 / 1024.0;
        if v >= 10.0 {
            format!("{:.0}", v)
        } else {
            format!("{:.1}", v)
        }
    };
    format!("{}/{}G", g(used), g(total))
}

fn format_rate(bps: f64) -> String {
    if !bps.is_finite() || bps < 0.0 {
        return "0".into();
    }
    if bps < 1000.0 {
        return format!("{}", bps.round() as i64);
    }
    if bps < 1_000_000.0 {
        let k = bps / 1000.0;
        if k >= 10.0 {
            format!("{}K", k.round() as i64)
        } else {
            format!("{k:.1}K")
        }
    } else {
        let m = bps / 1_000_000.0;
        if m >= 10.0 {
            format!("{}M", m.round() as i64)
        } else {
            format!("{m:.1}M")
        }
    }
}

fn spark_peak(vals: &[f64]) -> f64 {
    let mut s: Vec<f64> = vals
        .iter()
        .copied()
        .filter(|n| n.is_finite() && *n >= 0.0)
        .collect();
    if s.is_empty() {
        return 1.0;
    }
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let peak = *s.last().unwrap_or(&0.0);
    if peak <= 0.0 {
        return 1.0;
    }
    let rank = if s.len() >= 2 {
        ((s.len() - 1) as f64 * 0.85).floor() as usize
    } else {
        0
    }
    .min(s.len().saturating_sub(2));
    let high = s[rank];
    (high * 1.35).max(peak * 0.45).max(1.0)
}

fn spark_key(series: &[f64]) -> SparkKey {
    if series.iter().all(|v| !v.is_finite() || *v <= 0.0) {
        return SparkKey::Flat;
    }
    let max = spark_peak(series);
    SparkKey::Bins(
        series
            .iter()
            .map(|v| {
                let clipped = v.clamp(0.0, max);
                ((clipped / max) * f64::from(SPARK_H)).round() as i32
            })
            .collect(),
    )
}

fn sys_paint_key(snap: &SysResSnapshotDto, down: &[f64], up: &[f64]) -> SysPaintKey {
    let mem = if snap.mem_total_bytes == 0 {
        0
    } else {
        ((snap.mem_used_bytes as f32 / snap.mem_total_bytes as f32) * 100.0).round() as i32
    };
    let mut mem_apps: Vec<&SysResAppDto> = snap.apps.iter().collect();
    mem_apps.sort_by(|a, b| b.mem_bytes.cmp(&a.mem_bytes));
    let mut cpu_apps: Vec<&SysResAppDto> = snap.apps.iter().collect();
    cpu_apps.sort_by(|a, b| {
        b.cpu_pct
            .partial_cmp(&a.cpu_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    SysPaintKey {
        cpu: snap.cpu_pct.round() as i32,
        mem,
        mem_sub: format_mem_sub(snap.mem_used_bytes, snap.mem_total_bytes),
        dl: format_rate(snap.net_down_bps),
        ul: format_rate(snap.net_up_bps),
        mem_apps: mem_apps
            .into_iter()
            .take(3)
            .map(|a| (a.name.clone(), format_bytes(a.mem_bytes)))
            .collect(),
        cpu_apps: cpu_apps
            .into_iter()
            .take(3)
            .map(|a| (a.name.clone(), a.cpu_pct.round() as i32))
            .collect(),
        spark_down: spark_key(down),
        spark_up: spark_key(up),
    }
}

/// Display-rounded equality. Sampling still runs; caller skips dirty if true.
pub fn sys_unchanged(
    prev: Option<&SysResSnapshotDto>,
    next: &SysResSnapshotDto,
    prev_down: &[f64],
    prev_up: &[f64],
) -> bool {
    let Some(prev) = prev else {
        return false;
    };
    let next_down = push_cap(prev_down, next.net_down_bps, SPARK_CAP);
    let next_up = push_cap(prev_up, next.net_up_bps, SPARK_CAP);
    sys_paint_key(prev, prev_down, prev_up) == sys_paint_key(next, &next_down, &next_up)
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

    fn sample_snap(
        cpu: f32,
        mem_used: u64,
        mem_total: u64,
        down: f64,
        up: f64,
        apps: Vec<SysResAppDto>,
    ) -> SysResSnapshotDto {
        SysResSnapshotDto {
            mem_used_bytes: mem_used,
            mem_total_bytes: mem_total,
            cpu_pct: cpu,
            net_down_bps: down,
            net_up_bps: up,
            apps,
            fetched_at: 0,
        }
    }

    #[test]
    fn sys_first_frame_never_skips() {
        let next = sample_snap(10.0, 8 << 30, 16 << 30, 0.0, 0.0, vec![]);
        assert!(!sys_unchanged(None, &next, &[], &[]));
    }

    #[test]
    fn sys_rounded_cpu_percent_skips() {
        let a = sample_snap(23.2, 8 << 30, 16 << 30, 0.0, 0.0, vec![]);
        let b = sample_snap(23.4, 8 << 30, 16 << 30, 0.0, 0.0, vec![]);
        assert!(sys_unchanged(Some(&a), &b, &[], &[]));
    }

    #[test]
    fn sys_cpu_percent_tick_paints() {
        let a = sample_snap(23.4, 8 << 30, 16 << 30, 0.0, 0.0, vec![]);
        let b = sample_snap(23.6, 8 << 30, 16 << 30, 0.0, 0.0, vec![]);
        assert!(!sys_unchanged(Some(&a), &b, &[], &[]));
    }

    #[test]
    fn sys_flat_zero_spark_skips() {
        let series = vec![0.0; 28];
        let a = sample_snap(1.0, 8 << 30, 16 << 30, 0.0, 0.0, vec![]);
        let b = sample_snap(1.0, 8 << 30, 16 << 30, 0.0, 0.0, vec![]);
        assert!(sys_unchanged(Some(&a), &b, &series, &series));
    }

    #[test]
    fn sys_spark_window_slide_paints() {
        let series: Vec<f64> = (0..28).map(|i| i as f64 * 1000.0).collect();
        let a = sample_snap(1.0, 8 << 30, 16 << 30, series[27], 0.0, vec![]);
        let b = sample_snap(1.0, 8 << 30, 16 << 30, 30_000.0, 0.0, vec![]);
        assert!(!sys_unchanged(Some(&a), &b, &series, &[0.0; 28]));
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
