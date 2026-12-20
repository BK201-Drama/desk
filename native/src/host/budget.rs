//! Process-group samples for the isolated native bin. Never attach to the user's desk.exe.

#![cfg(windows)]

use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_VM_READ,
};

const BASELINE_ONE_CORE_PCT: f64 = 8.2;
pub const CPU_BUDGET_ONE_CORE_PCT: f64 = BASELINE_ONE_CORE_PCT / 10.0;
pub const IDLE_PRIVATE_WS_BYTES: u64 = 40 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Sample {
    pub private_ws: u64,
    pub cpu_100ns: u64,
    pub webview2_children: u32,
}

pub fn sample_pid(pid: u32) -> Result<Sample, String> {
    Ok(Sample {
        private_ws: private_ws(pid)?,
        cpu_100ns: cpu_100ns(pid)?,
        webview2_children: count_webview2_children(pid)?,
    })
}

fn open(pid: u32) -> Result<windows::Win32::Foundation::HANDLE, String> {
    unsafe {
        OpenProcess(
            PROCESS_QUERY_INFORMATION | PROCESS_VM_READ | PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            pid,
        )
        .or_else(|_| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid))
        .map_err(|e| e.to_string())
    }
}

fn private_ws(pid: u32) -> Result<u64, String> {
    unsafe {
        let h = open(pid)?;
        let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = GetProcessMemoryInfo(
            h,
            &mut counters as *mut _ as *mut _,
            counters.cb,
        );
        let _ = CloseHandle(h);
        ok.map_err(|e| e.to_string())?;
        Ok(counters.PrivateUsage as u64)
    }
}

fn filetime_100ns(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64
}

fn cpu_100ns(pid: u32) -> Result<u64, String> {
    unsafe {
        let h = open(pid)?;
        let mut create = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let ok = GetProcessTimes(h, &mut create, &mut exit, &mut kernel, &mut user);
        let _ = CloseHandle(h);
        ok.map_err(|e| e.to_string())?;
        Ok(filetime_100ns(kernel).saturating_add(filetime_100ns(user)))
    }
}

fn count_webview2_children(parent: u32) -> Result<u32, String> {
    unsafe {
        let snap =
            CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(|e| e.to_string())?;
        let mut pe = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut n = 0u32;
        if Process32FirstW(snap, &mut pe).is_ok() {
            loop {
                if pe.th32ParentProcessID == parent {
                    let name = String::from_utf16_lossy(
                        pe.szExeFile
                            .iter()
                            .take_while(|c| **c != 0)
                            .copied()
                            .collect::<Vec<_>>()
                            .as_slice(),
                    );
                    if name.eq_ignore_ascii_case("msedgewebview2.exe") {
                        n += 1;
                    }
                }
                if Process32NextW(snap, &mut pe).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        Ok(n)
    }
}

/// Wall-clock percent of one logical core over `dt`.
pub fn cpu_one_core_pct(cpu_100ns_delta: u64, wall: std::time::Duration) -> f64 {
    let wall_100ns = wall.as_nanos() as f64 / 100.0;
    if wall_100ns <= 0.0 {
        return 0.0;
    }
    (cpu_100ns_delta as f64) * 100.0 / wall_100ns
}
