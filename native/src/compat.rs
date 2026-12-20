//! Temporary stand-ins so copied domain compiles without Tauri.
//! T5/T8 replace emit + toast with Bus / Notify.

use serde::Serialize;

#[derive(Clone, Default)]
pub struct AppHandle;

pub trait Emitter {
    fn emit<S: Serialize>(&self, event: &str, payload: S) -> Result<(), String>;
}

impl Emitter for AppHandle {
    fn emit<S: Serialize>(&self, _event: &str, _payload: S) -> Result<(), String> {
        Ok(())
    }
}

pub trait NotificationExt {
    fn notification(&self) -> NotificationApi;
}

impl NotificationExt for AppHandle {
    fn notification(&self) -> NotificationApi {
        NotificationApi
    }
}

pub struct NotificationApi;

impl NotificationApi {
    pub fn builder(&self) -> NotificationBuilder {
        NotificationBuilder::default()
    }
}

#[derive(Default)]
pub struct NotificationBuilder {
    title: String,
    body: String,
}

impl NotificationBuilder {
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = body.into();
        self
    }

    pub fn show(self) -> Result<(), String> {
        let _ = (self.title, self.body);
        Ok(())
    }
}

pub async fn spawn_blocking<F, R>(f: F) -> Result<R, String>
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    std::thread::spawn(f)
        .join()
        .map_err(|_| "spawn_blocking join".into())
}
