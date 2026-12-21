//! Return freed Vec pages to the OS after frost bake.

#![cfg(windows)]

use windows::Win32::System::Memory::{GetProcessHeap, HeapCompact, HEAP_NONE};

/// Rust's Windows allocator uses the process heap. Compact after dropping
/// the wallpaper crop / Gaussian temps so idle working set can fall.
pub fn compact_process_heap() {
    unsafe {
        let Ok(heap) = GetProcessHeap() else {
            return;
        };
        let _ = HeapCompact(heap, HEAP_NONE);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn compact_does_not_panic() {
        super::compact_process_heap();
    }
}
