#![cfg(windows)]

use windows::core::w;
use windows::Win32::Foundation::ERROR_ALREADY_EXISTS;
use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, WIN32_ERROR};
use windows::Win32::System::Threading::CreateMutexW;

pub const MUTEX_NAME: &str = r"Local\com.opc.desk.native";

pub struct InstanceMutex {
    handle: HANDLE,
}

impl InstanceMutex {
    pub fn acquire() -> Result<Self, String> {
        unsafe {
            let handle = CreateMutexW(None, true, w!("Local\\com.opc.desk.native"))
                .map_err(|e| e.to_string())?;
            if GetLastError() == WIN32_ERROR(ERROR_ALREADY_EXISTS.0) {
                let _ = CloseHandle(handle);
                return Err("desk-native already running".into());
            }
            Ok(Self { handle })
        }
    }
}

impl Drop for InstanceMutex {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}
