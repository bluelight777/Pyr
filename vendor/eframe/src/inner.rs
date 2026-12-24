//! (Pyr, 0.16.29) A page of the app at a size of its own, inside the app's window.
//!
//! egui draws a whole window at one size (its pixels per point). A page that's to be bigger than the rest of the window (a
//! casino with large type beside a channel list as it was) is a window to egui, one inside a pass of the app's own: it has its
//! pixels per point, its input, its widgets and pop-ups, and lays its letters out for the very pixels they're going on. It has no
//! window of the system's, though: what's drawn on it is handed back to the app, which puts it where it goes ([`run`]).
//!
//! The two renderers ask [`render`] first when egui wants a window shown inside a pass, and what's left over (textures that
//! changed while it was drawn, commands for the window) goes with the app's own output ([`settle`]).

use std::cell::RefCell;

use egui::{Context, FullOutput, Id, RawInput, TexturesDelta, ViewportBuilder, ViewportId};

/// What the page is, to egui.
pub fn viewport() -> ViewportId {
    ViewportId(Id::new("pyr-inner-page"))
}

#[derive(Default)]
struct Inner {
    /// For the pass that's about to be run.
    input: Option<RawInput>,
    /// What came of it.
    output: Option<FullOutput>,
    /// The textures that changed in it, till the window's painted.
    late: TexturesDelta,
}

thread_local! {
    static INNER: RefCell<Inner> = RefCell::default();
}

/// Whether a page can be drawn like that here (not in a test with no window, or in a browser).
pub fn can(ctx: &Context) -> bool {
    !ctx.embed_viewports() && ctx.viewport_id() == ViewportId::ROOT
}

/// Runs `page` in a pass of its own inside the app's, with `input` (its `viewport_id` [`viewport`]'s). What came of it, its
/// shapes in the page's points; its textures are seen to. None where that can't be done (`page` may have been run then, drawn
/// straight on the window): ask [`can`] first.
pub fn run(ctx: &Context, input: RawInput, mut page: impl FnMut(&Context)) -> Option<FullOutput> {
    INNER.with(|i| {
        let mut i = i.borrow_mut();
        i.input = Some(input);
        i.output = None;
    });
    ctx.show_viewport_immediate(viewport(), ViewportBuilder::default(), |ctx, _| page(ctx));
    INNER.with(|i| i.borrow_mut().output.take())
}

/// For whoever shows the windows egui asks for inside a pass: whether `id` is this page. It's been run then.
pub fn render(ctx: &Context, id: ViewportId, page: &mut dyn FnMut(&Context)) -> bool {
    if id != viewport() {
        return false;
    }
    let Some(input) = INNER.with(|i| i.borrow_mut().input.take()) else {
        page(ctx);
        return true;
    };
    let mut output = ctx.run(input, |ctx| page(ctx));
    let textures = std::mem::take(&mut output.textures_delta);
    INNER.with(|i| {
        let mut i = i.borrow_mut();
        i.late.append(textures);
        i.output = Some(output);
    });
    true
}

/// The app's own output, about to be shown: the page's textures go first (they changed first), its commands with the window's,
/// and nobody makes a window of it.
pub fn settle(output: &mut FullOutput) {
    let late = INNER.with(|i| std::mem::take(&mut i.borrow_mut().late));
    if !late.is_empty() {
        let own = std::mem::replace(&mut output.textures_delta, late);
        output.textures_delta.append(own);
    }
    if let Some(page) = output.viewport_output.remove(&viewport())
        && let Some(root) = output.viewport_output.get_mut(&ViewportId::ROOT)
    {
        root.commands.extend(page.commands);
    }
}
