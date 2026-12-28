//! What lies where on a page, written down as it's drawn, for the tests to look at: what's to be read has to be all there. (In Pyr itself nothing's written down.)

/// Something's put there: what it is, where, and what it says.
#[cfg(not(test))]
#[inline(always)]
pub fn note(_what: &'static str, _at: egui::Rect, _says: &str) {}

/// One of them.
#[cfg(test)]
#[derive(Clone, Debug)]
pub struct Put {
    pub what: &'static str,
    pub at: egui::Rect,
    pub says: String,
}

#[cfg(test)]
thread_local!(static ALL: std::cell::RefCell<Vec<Put>> = const { std::cell::RefCell::new(Vec::new()) });

#[cfg(test)]
pub fn note(what: &'static str, at: egui::Rect, says: &str) {
    ALL.with_borrow_mut(|all| all.push(Put { what, at, says: says.into() }));
}

/// All that's been put since this was last asked.
#[cfg(test)]
pub fn all() -> Vec<Put> {
    ALL.take()
}
