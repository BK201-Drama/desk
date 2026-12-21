//! 一次 `NtQuerySystemInformation` 缓冲里取出进程名 / 工作集 / 内核+用户时间。
//! 不 `OpenProcess`、不 `GetProcessTimes`。

use std::collections::HashMap;
use std::time::Instant;

/// `Δ(kernel+user)` 是 100ns。除以 `wall × ncpus × 1e7` 得整机份额 0–100。
pub(crate) fn machine_cpu_pct(delta_100ns: u64, wall_secs: f64, ncpus: u32) -> f32 {
    if wall_secs <= 0.0 || ncpus == 0 {
        return 0.0;
    }
    let ticks = wall_secs * f64::from(ncpus) * 10_000_000.0;
    if ticks <= 0.0 {
        return 0.0;
    }
    ((delta_100ns as f64) / ticks * 100.0) as f32
}

/// windows crate 把 Create/User/Kernel 时间塞进 `Reserved1[48]`。
/// 布局与 ntapi `SYSTEM_PROCESS_INFORMATION` 前 56 字节一致：
/// `[32..40]=UserTime`，`[40..48]=KernelTime`（各 8 字节 LE i64）。
pub(crate) fn times_from_reserved1(reserved1: &[u8; 48]) -> (u64, u64) {
    let user = i64::from_le_bytes(reserved1[32..40].try_into().expect("user")) as u64;
    let kernel = i64::from_le_bytes(reserved1[40..48].try_into().expect("kernel")) as u64;
    (kernel, user)
}

pub(crate) struct NamedShare {
    pub name: String,
    pub mem_bytes: u64,
    pub cpu_pct: f32,
}

struct RawProc {
    pid: usize,
    name: String,
    times: u64,
    ws: u64,
}

#[derive(Default)]
pub(crate) struct ProcCensus {
    prev: HashMap<usize, u64>,
    prev_at: Option<Instant>,
}

impl ProcCensus {
    pub(crate) fn take(&mut self, ncpus: u32) -> Vec<NamedShare> {
        let rows = query_raw();
        let now = Instant::now();
        let wall = self
            .prev_at
            .map(|t| now.duration_since(t).as_secs_f64())
            .unwrap_or(0.0);
        let mut next = HashMap::with_capacity(rows.len());
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            next.insert(r.pid, r.times);
            let cpu = if wall > 0.05 {
                self.prev
                    .get(&r.pid)
                    .map(|prev| machine_cpu_pct(r.times.saturating_sub(*prev), wall, ncpus))
                    .unwrap_or(0.0)
            } else {
                0.0
            };
            out.push(NamedShare {
                name: r.name,
                mem_bytes: r.ws,
                cpu_pct: cpu,
            });
        }
        self.prev = next;
        self.prev_at = Some(now);
        out
    }
}

#[cfg(windows)]
fn query_raw() -> Vec<RawProc> {
    query_raw_nt()
}

#[cfg(not(windows))]
fn query_raw() -> Vec<RawProc> {
    Vec::new()
}

#[cfg(windows)]
fn query_raw_nt() -> Vec<RawProc> {
    use std::ptr;
    use windows::Wdk::System::SystemInformation::{
        NtQuerySystemInformation, SystemProcessInformation,
    };
    use windows::Win32::Foundation::STATUS_INFO_LENGTH_MISMATCH;
    use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESS_INFORMATION;

    let mut buffer_size: usize = 512 * 1024;
    let mut buf: Vec<u8> = Vec::new();
    unsafe {
        loop {
            buf.reserve(buffer_size);
            let mut needed: u32 = 0;
            let status = NtQuerySystemInformation(
                SystemProcessInformation,
                buf.as_mut_ptr() as *mut _,
                buffer_size as u32,
                &mut needed,
            );
            match status.ok() {
                Ok(()) => {
                    let n = if needed > 0 {
                        needed as usize
                    } else {
                        buffer_size
                    };
                    buf.set_len(n.min(buf.capacity()));
                    break;
                }
                Err(err) if err.code() == STATUS_INFO_LENGTH_MISMATCH.to_hresult() => {
                    buffer_size = if needed == 0 {
                        buffer_size.saturating_mul(2)
                    } else {
                        needed as usize + 10 * 1024
                    };
                    continue;
                }
                Err(_) => return Vec::new(),
            }
        }
    }

    let mut rows = Vec::with_capacity(256);
    let mut offset = 0usize;
    loop {
        let header = std::mem::size_of::<SYSTEM_PROCESS_INFORMATION>();
        if offset.saturating_add(header) > buf.len() {
            break;
        }
        let pi = unsafe {
            ptr::read_unaligned(buf.as_ptr().add(offset) as *const SYSTEM_PROCESS_INFORMATION)
        };
        let pid = pi.UniqueProcessId.0 as isize as usize;
        if pid != 0 {
            let (kernel, user) = times_from_reserved1(&pi.Reserved1);
            rows.push(RawProc {
                pid,
                name: utf16_name(&pi.ImageName),
                times: kernel.saturating_add(user),
                ws: pi.WorkingSetSize as u64,
            });
        }
        if pi.NextEntryOffset == 0 {
            break;
        }
        let next = offset.saturating_add(pi.NextEntryOffset as usize);
        if next <= offset {
            break;
        }
        offset = next;
    }
    rows
}

#[cfg(windows)]
fn utf16_name(us: &windows::Win32::Foundation::UNICODE_STRING) -> String {
    if us.Buffer.0.is_null() || us.Length == 0 {
        return String::new();
    }
    let n = (us.Length as usize) / 2;
    let slice = unsafe { std::slice::from_raw_parts(us.Buffer.0, n) };
    String::from_utf16_lossy(slice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_core_full_is_machine_share() {
        let p = machine_cpu_pct(10_000_000, 1.0, 8);
        assert!((p - 12.5).abs() < 0.01);
    }

    #[test]
    fn all_cores_full_is_100() {
        let p = machine_cpu_pct(80_000_000, 1.0, 8);
        assert!((p - 100.0).abs() < 0.01);
    }

    #[test]
    fn zero_window_is_zero() {
        assert_eq!(machine_cpu_pct(10_000_000, 0.0, 8), 0.0);
        assert_eq!(machine_cpu_pct(10_000_000, 1.0, 0), 0.0);
    }

    #[test]
    fn user_kernel_times_sit_in_reserved1_tail() {
        let mut r = [0u8; 48];
        r[32..40].copy_from_slice(&1i64.to_le_bytes());
        r[40..48].copy_from_slice(&2i64.to_le_bytes());
        assert_eq!(times_from_reserved1(&r), (2, 1));
    }

    #[cfg(windows)]
    #[test]
    fn nt_census_lists_named_working_sets() {
        let mut c = ProcCensus::default();
        let _first = c.take(8);
        std::thread::sleep(std::time::Duration::from_millis(80));
        let second = c.take(8);
        assert!(
            second.iter().any(|a| a.mem_bytes > 0 && !a.name.is_empty()),
            "NtQuery should yield at least one named process with a working set"
        );
    }
}
