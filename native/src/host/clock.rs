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
        self.ms.fetch_add(d.as_millis() as i64, Ordering::SeqCst);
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

/// Digits + date painted in the GitHub clock cell. Seconds never appear.
pub fn wall_clock_key(now: DateTime<Local>) -> String {
    use chrono::{Datelike, Timelike};
    format!(
        "{:02}:{:02}|{}|{}|{}",
        now.hour(),
        now.minute(),
        now.weekday().num_days_from_sunday(),
        now.month(),
        now.day()
    )
}

pub fn clock_unchanged(prev: Option<&str>, next: &str) -> bool {
    prev == Some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_minute_skips_paint() {
        let clock = FakeClock::new(0);
        let a = wall_clock_key(clock.now());
        clock.advance(Duration::from_secs(30));
        let b = wall_clock_key(clock.now());
        assert_eq!(a, b);
        assert!(clock_unchanged(Some(&a), &b));
    }

    #[test]
    fn next_minute_paints() {
        let clock = FakeClock::new(0);
        let a = wall_clock_key(clock.now());
        clock.advance(Duration::from_secs(60));
        let b = wall_clock_key(clock.now());
        assert_ne!(a, b);
        assert!(!clock_unchanged(Some(&a), &b));
        assert!(!clock_unchanged(None, &b));
    }
}
