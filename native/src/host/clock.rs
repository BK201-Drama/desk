use chrono::{DateTime, Local, TimeZone};
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Local>;
    fn unix_ms(&self) -> u64;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Local> {
        Local::now()
    }

    fn unix_ms(&self) -> u64 {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

pub struct FakeClock {
    ms: AtomicI64,
}

impl FakeClock {
    pub fn new(ms: u64) -> Self {
        Self {
            ms: AtomicI64::new(ms as i64),
        }
    }

    pub fn advance(&self, d: Duration) {
        self.ms
            .fetch_add(d.as_millis() as i64, Ordering::SeqCst);
    }

    pub fn set(&self, ms: u64) {
        self.ms.store(ms as i64, Ordering::SeqCst);
    }
}

impl Clock for FakeClock {
    fn now(&self) -> DateTime<Local> {
        let ms = self.unix_ms() as i64;
        Local
            .timestamp_millis_opt(ms)
            .single()
            .unwrap_or_else(Local::now)
    }

    fn unix_ms(&self) -> u64 {
        self.ms.load(Ordering::SeqCst).max(0) as u64
    }
}
