use super::*;
use super::*;

#[test]
fn sunday_top_row_matches_github() {
    assert_eq!(sunday_top_row("2026-08-17"), Some(1)); // Mon
    assert_eq!(sunday_top_row("2026-08-22"), Some(6)); // Sat
    assert_eq!(sunday_top_row("2026-08-23"), Some(0)); // Sun
}
