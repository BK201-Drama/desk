//! Blocking helper for domain workers. No Tauri.

pub async fn spawn_blocking<F, R>(f: F) -> Result<R, String>
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    std::thread::spawn(f)
        .join()
        .map_err(|_| "spawn_blocking join".into())
}
