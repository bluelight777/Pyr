//! The mouse going over the window doesn't keep it drawing (vendor/egui/PYR.md): egui's own tests don't run
//! here, so its half is tried from the app.

use eframe::egui::{Context, Event, MouseWheelUnit, PointerButton, Pos2, RawInput, ViewportId, pos2, vec2};
use std::time::Duration;

/// How soon egui wants another pass after one with these events.
fn wants(ctx: &Context, events: Vec<Event>) -> Duration {
    let out = ctx.run(RawInput { events, ..Default::default() }, |_| {});
    out.viewport_output[&ViewportId::ROOT].repaint_delay
}

/// One that has nothing left to do.
fn at_rest() -> Context {
    let ctx = Context::default();
    for _ in 0..50 {
        if wants(&ctx, vec![]) == Duration::MAX {
            return ctx;
        }
    }
    panic!("it never rests");
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }
}

#[test]
fn the_mouse_going_over_things_has_one_more_pass_in_a_moment() {
    let ctx = at_rest();
    for i in 0..20 {
        let soon = wants(&ctx, vec![Event::PointerMoved(pos2(i as f32, 5.0)), Event::PointerMoved(pos2(i as f32 + 0.5, 5.0))]);
        assert!(soon >= Duration::from_millis(10) && soon <= Duration::from_millis(40), "{soon:?}");
    }
    assert_eq!(wants(&ctx, vec![]), Duration::MAX, "the one, and it rests");
}

#[test]
fn a_click_a_drag_and_the_wheel_are_seen_to_at_once() {
    let ctx = at_rest();
    let at = pos2(9.0, 9.0);
    assert_eq!(wants(&ctx, vec![Event::PointerMoved(at), button(at, true)]), Duration::ZERO, "pressed");
    assert_eq!(wants(&ctx, vec![Event::PointerMoved(pos2(30.0, 9.0))]), Duration::ZERO, "dragged");
    assert_eq!(wants(&ctx, vec![button(at, false)]), Duration::ZERO, "let go of");
    let ctx = at_rest();
    let wheel = Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, -3.0), modifiers: Default::default() };
    assert_eq!(wants(&ctx, vec![Event::PointerMoved(at), wheel]), Duration::ZERO, "the wheel");
    assert_eq!(wants(&ctx, vec![Event::PointerMoved(pos2(10.0, 9.0))]), Duration::ZERO, "still scrolling");
}
