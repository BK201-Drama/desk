use crate::plugin::Bus;
use serde_json::Value;
use std::cell::RefCell;

#[derive(Default)]
pub struct MemBus {
    pub events: RefCell<Vec<(String, String, Value)>>,
}

impl Bus for MemBus {
    fn emit(&self, ty: &str, source: &str, detail: Value) {
        self.events
            .borrow_mut()
            .push((ty.to_string(), source.to_string(), detail));
    }
}

impl MemBus {
    pub fn dispatch(plugins: &mut [Box<dyn crate::plugin::Plugin>], ty: &str, detail: &Value) {
        let _ = (plugins, ty, detail);
    }
}
