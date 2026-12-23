//! Where there's no web view: a link opens in the browser.

use std::sync::Arc;

use super::{Do, Shared, Size};

pub const TELL: &str = "()=>{}";

pub fn can() -> bool {
    false
}

pub struct Own;

impl Own {
    pub fn open(_page: String, _size: Size, shared: Arc<Shared>) -> Self {
        shared.cursor(eframe::egui::CursorIcon::Default);
        shared.say(super::Said::Over("there's no web view on this system".into()));
        Self
    }

    pub fn does(&self, _what: Do) {}
}
