#![cfg(windows)]

use windows::core::w;
use windows::Win32::Foundation::ERROR_ALREADY_EXISTS;
use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, WIN32_ERROR};
use windows::Win32::System::Threading::CreateMutexW;

pub const MUTEX_NAME: &str = r"Local\com.opc.desk.native";
pub const MUTEX_COMPARE: &str = r"Local\com.opc.desk.native.compare";

pub struct InstanceMutex {
    handle: HANDLE,
}

impl InstanceMutex {
    pub fn acquire(compare: bool) -> Result<Self, String> {
        unsafe {
            let name = if compare {
                w!("Local\\com.opc.desk.native.compare")
            } else {
                w!("Local\\com.opc.desk.native")
            };
            let handle = CreateMutexW(None, true, name).map_err(|e| e.to_string())?;
            if GetLastError() == WIN32_ERROR(ERROR_ALREADY_EXISTS.0) {
                let _ = CloseHandle(handle);
                return Err(if compare {
                    "desk-native --compare already running".into()
                } else {
                    "desk-native already running".into()
                });
            }
            Ok(Self { handle })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_uses_a_separate_mutex() {
        assert_ne!(MUTEX_NAME, MUTEX_COMPARE);
        assert!(MUTEX_COMPARE.ends_with(".compare"));
    }
}

impl Drop for InstanceMutex {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}
