use crate::plugin::Tray;

#[derive(Default)]
pub struct NullTray {
    on: bool,
}

impl Tray for NullTray {
    fn set_autostart(&self, _on: bool) -> Result<(), String> {
        Ok(())
    }
    fn autostart(&self) -> bool {
        self.on
    }
}
