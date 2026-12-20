use crate::plugin::Notify;

#[derive(Default)]
pub struct NullNotify;

impl Notify for NullNotify {
    fn toast(&self, _title: &str, _body: &str) {}
}
