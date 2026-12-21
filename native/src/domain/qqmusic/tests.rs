use super::on_worker;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[test]
fn on_worker_does_not_stack_threads_when_previous_is_slow() {
    let started = Arc::new(AtomicUsize::new(0));
    let s1 = started.clone();
    // First call: worker sleeps past timeout, stays busy.
    assert!(on_worker(
        move || {
            s1.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(400));
            1
        },
        Duration::from_millis(50),
    )
    .is_none());

    let s2 = started.clone();
    // Second call must refuse to spawn while the first worker is alive.
    assert!(on_worker(
        move || {
            s2.fetch_add(1, Ordering::SeqCst);
            2
        },
        Duration::from_millis(50),
    )
    .is_none());

    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(
        started.load(Ordering::SeqCst),
        1,
        "only the first worker body may run"
    );

    // After the slow worker finishes, a new one may run.
    let got = on_worker(|| 3, Duration::from_millis(200));
    assert_eq!(got, Some(3));
}
