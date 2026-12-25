use super::*;

fn np(title: &str) -> QqmusicNowPlaying {
    QqmusicNowPlaying {
        active: true,
        app_id: "x".into(),
        title: title.into(),
        artist: "a".into(),
        album: "b".into(),
        status: "playing".into(),
        artwork_path: None,
        can_play_pause: true,
        can_next: true,
        can_prev: true,
        installed: true,
        install_path: None,
        hint: String::new(),
    }
}

#[test]
fn snapshot_sink_fires_only_on_change() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_cb = seen.clone();
    set_snapshot_sink(move |n| {
        seen_cb.lock().unwrap().push(n.title);
    });
    assert!(emit_snapshot(np("a")));
    assert!(!emit_snapshot(np("a")), "identical snapshot must not repaint");
    assert!(emit_snapshot(np("b")));
    assert_eq!(*seen.lock().unwrap(), vec!["a", "b"]);
    assert_eq!(latest_snapshot().map(|n| n.title), Some("b".into()));
}
