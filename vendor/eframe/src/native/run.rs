use std::time::Instant;

use winit::{
    application::ApplicationHandler,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::WindowId,
};

use super::{
    redraws::{Draw, Redraws, Sight},
    winit_integration::{UserEvent, WinitApp},
};
use crate::{
    Result, epi,
    native::{event_loop_context, winit_integration::EventResult},
};

// ----------------------------------------------------------------------------
fn create_event_loop(native_options: &mut epi::NativeOptions) -> Result<EventLoop<UserEvent>> {
    #[cfg(target_os = "android")]
    use winit::platform::android::EventLoopBuilderExtAndroid as _;

    profiling::function_scope!();
    let mut builder = winit::event_loop::EventLoop::with_user_event();

    #[cfg(target_os = "android")]
    let mut builder =
        builder.with_android_app(native_options.android_app.take().ok_or_else(|| {
            crate::Error::AppCreation(Box::from(
                "`NativeOptions` is missing required `android_app`",
            ))
        })?);

    if let Some(hook) = std::mem::take(&mut native_options.event_loop_builder) {
        hook(&mut builder);
    }

    profiling::scope!("EventLoopBuilder::build");
    let event_loop = builder.build()?;
    // (Pyr, 0.16.24) Every motion of the mouse itself, up to thousands a second, came to the window
    // while it had the focus, wherever the pointer was, and had it laid out again. Nothing in Pyr goes
    // by them: the pointer over the window is heard of as ever.
    event_loop.listen_device_events(winit::event_loop::DeviceEvents::Never);
    Ok(event_loop)
}

/// Access a thread-local event loop.
///
/// We reuse the event-loop so we can support closing and opening an eframe window
/// multiple times. This is just a limitation of winit.
#[cfg(not(target_os = "ios"))]
fn with_event_loop<R>(
    mut native_options: epi::NativeOptions,
    f: impl FnOnce(&mut EventLoop<UserEvent>, epi::NativeOptions) -> R,
) -> Result<R> {
    thread_local!(static EVENT_LOOP: std::cell::RefCell<Option<EventLoop<UserEvent>>> = const { std::cell::RefCell::new(None) });

    EVENT_LOOP.with(|event_loop| {
        // Since we want to reference NativeOptions when creating the EventLoop we can't
        // do that as part of the lazy thread local storage initialization and so we instead
        // create the event loop lazily here
        let mut event_loop_lock = event_loop.borrow_mut();
        let event_loop = if let Some(event_loop) = &mut *event_loop_lock {
            event_loop
        } else {
            event_loop_lock.insert(create_event_loop(&mut native_options)?)
        };
        Ok(f(event_loop, native_options))
    })
}

/// Wraps a [`WinitApp`] to implement [`ApplicationHandler`]. This handles redrawing, exit states, and
/// some events, but otherwise forwards events to the [`WinitApp`].
struct WinitAppWrapper<T: WinitApp> {
    /// (Pyr, 0.16.24) When each window's to be drawn, and how.
    redraws: Redraws<WindowId>,

    /// (Pyr, 0.16.21) Whether the windows are Wayland's (known at the first redraw asked for).
    wayland: Option<bool>,

    /// (Pyr, 0.17.2) The mouse's buttons that are down on a window of ours.
    held: Vec<winit::event::MouseButton>,

    winit_app: T,
    return_result: Result<(), crate::Error>,
    run_and_return: bool,
}

/// (Pyr, 0.16.24) Whether anyone can see a window, as far as can be told. (Wayland says nothing of it;
/// and an X11 one that was never told it's visible would be taken for hidden, so only Windows is asked.)
fn sight(window: Option<&winit::window::Window>) -> Sight {
    match window {
        None => Sight::Gone,
        Some(w) if w.is_minimized() == Some(true) => Sight::Unseen,
        Some(w) if cfg!(target_os = "windows") && w.is_visible() == Some(false) => Sight::Unseen,
        Some(_) => Sight::Seen,
    }
}

impl<T: WinitApp> WinitAppWrapper<T> {
    fn new(winit_app: T, run_and_return: bool) -> Self {
        Self {
            redraws: Redraws::default(),
            wayland: None,
            held: Vec::new(),
            winit_app,
            return_result: Ok(()),
            run_and_return,
        }
    }

    fn handle_event_result(
        &mut self,
        event_loop: &ActiveEventLoop,
        event_result: Result<EventResult>,
    ) {
        let mut exit = false;
        let mut save = false;

        log::trace!("event_result: {event_result:?}");

        let mut event_result = event_result;

        if cfg!(target_os = "windows")
            && let Ok(EventResult::RepaintNow(window_id)) = event_result
        {
            log::trace!("RepaintNow of {window_id:?}");
            self.redraws.run_at(window_id, Instant::now(), false);

            // Fix flickering on Windows, see https://github.com/emilk/egui/pull/2280
            self.redraws.painted(window_id);
            event_result = self.winit_app.run_ui_and_paint(event_loop, window_id, true);
        }

        let combined_result = event_result.map(|event_result| match event_result {
            EventResult::Wait => {
                event_loop.set_control_flow(ControlFlow::Wait);
                event_result
            }
            EventResult::RepaintNow(window_id) => {
                log::trace!("RepaintNow of {window_id:?}",);
                self.redraws.run_at(window_id, Instant::now(), false);
                event_result
            }
            EventResult::RepaintNext(window_id) => {
                log::trace!("RepaintNext of {window_id:?}",);
                self.redraws.run_at(window_id, Instant::now(), false);
                event_result
            }
            EventResult::RepaintAt(window_id, repaint_time, soon) => {
                self.redraws.run_at(window_id, repaint_time, soon);
                event_result
            }
            EventResult::Save => {
                save = true;
                event_result
            }
            EventResult::Exit => {
                exit = true;
                event_result
            }
            EventResult::CloseRequested => {
                // The windows need to be dropped whilst the event loop is running to allow for proper cleanup.
                self.winit_app.save_and_destroy();
                event_result
            }
        });

        if let Err(err) = combined_result {
            log::error!("Exiting because of error: {err}");
            exit = true;
            self.return_result = Err(err);
        }

        if save {
            log::debug!("Received an EventResult::Save - saving app state");
            self.winit_app.save();
        }

        if exit {
            if self.run_and_return {
                log::debug!("Asking to exit event loop…");
                event_loop.exit();
            } else {
                log::debug!("Quitting - saving app state…");
                self.winit_app.save_and_destroy();

                log::debug!("Exiting with return code 0");

                std::process::exit(0);
            }
        }

        self.check_redraw_requests(event_loop);
    }

    /// Asks winit for the redraws that are due, runs the app for windows nobody can see, and sleeps
    /// till the next (see `redraws.rs`).
    fn check_redraw_requests(&mut self, event_loop: &ActiveEventLoop) {
        // (Pyr, 0.16.21) On Wayland, winit holds a window's `RedrawRequested` back until the
        // compositor's frame callback (see `pre_present_notify`), and a compositor sends none to
        // a window it doesn't show: Hyprland, to one on another workspace. A window whose redraw is
        // overdue there has the app run without painting, so it carries on unseen. As eframe 0.37
        // does (egui#5136, #8326).
        let wayland = *self
            .wayland
            .get_or_insert_with(|| super::winit_integration::is_wayland(event_loop));

        let winit_app = &self.winit_app;
        let due = self.redraws.due(Instant::now(), |window_id| {
            sight(winit_app.window(window_id).as_deref())
        });
        for window_id in &due.redraw {
            if let Some(window) = self.winit_app.window(*window_id) {
                log::trace!("request_redraw for {window_id:?}");
                window.request_redraw();
            }
        }
        let mut ran = false;
        for (window_id, overdue) in due.run {
            log::trace!("the app runs for {window_id:?} ({})", if overdue { "its redraw is overdue" } else { "nobody can see it" });
            // (One that's on the screen, its redraw held up by other events: painted.)
            let present = overdue && !wayland;
            if present {
                self.redraws.painted(window_id);
            }
            let event_result = self.winit_app.run_ui_and_paint(event_loop, window_id, present);
            // (Comes back here, and says how long to sleep.)
            self.handle_event_result(event_loop, event_result);
            ran = true;
        }
        if !ran {
            event_loop.set_control_flow(match due.wake {
                Some(next) => ControlFlow::WaitUntil(next),
                None => ControlFlow::Wait,
            });
        }
    }

    /// (Pyr, 0.16.24) A window's redraw, for what it was asked for.
    fn redraw(&mut self, event_loop: &ActiveEventLoop, window_id: WindowId) -> Result<EventResult> {
        let sight = sight(self.winit_app.window(window_id).as_deref());
        match self.redraws.came(window_id, sight, Instant::now()) {
            Draw::Nothing => return Ok(EventResult::Wait),
            Draw::RunUnseen => return self.winit_app.run_ui_and_paint(event_loop, window_id, false),
            Draw::Again if self.winit_app.paint_again(window_id)? => return Ok(EventResult::Wait),
            Draw::Again | Draw::Run => {}
        }
        self.redraws.painted(window_id);
        self.winit_app.run_ui_and_paint(event_loop, window_id, true)
    }
}

impl<T: WinitApp> ApplicationHandler<UserEvent> for WinitAppWrapper<T> {
    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        profiling::scope!("Event::Suspended");

        event_loop_context::with_event_loop_context(event_loop, move || {
            let event_result = self.winit_app.suspended(event_loop);
            self.handle_event_result(event_loop, event_result);
        });
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        profiling::scope!("Event::Resumed");

        // Nb: Make sure this guard is dropped after this function returns.
        event_loop_context::with_event_loop_context(event_loop, move || {
            let event_result = self.winit_app.resumed(event_loop);
            self.handle_event_result(event_loop, event_result);
        });
    }

    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        // On Mac, Cmd-Q we get here and then `run_app_on_demand` doesn't return (despite its name),
        // so we need to save state now:
        log::debug!("Received Event::LoopExiting - saving app state…");
        event_loop_context::with_event_loop_context(event_loop, move || {
            self.winit_app.save_and_destroy();
        });
    }

    fn device_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        device_id: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        profiling::function_scope!(egui_winit::short_device_event_description(&event));

        // Nb: Make sure this guard is dropped after this function returns.
        event_loop_context::with_event_loop_context(event_loop, move || {
            let event_result = self.winit_app.device_event(event_loop, device_id, event);
            self.handle_event_result(event_loop, event_result);
        });
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        profiling::function_scope!(match &event {
            UserEvent::RequestRepaint { .. } => "UserEvent::RequestRepaint",
            UserEvent::PaintAgain => "UserEvent::PaintAgain",
            #[cfg(feature = "accesskit")]
            UserEvent::AccessKitActionRequest(_) => "UserEvent::AccessKitActionRequest",
        });

        event_loop_context::with_event_loop_context(event_loop, move || {
            let event_result = match event {
                UserEvent::RequestRepaint {
                    when,
                    cumulative_pass_nr,
                    viewport_id,
                    soon,
                } => {
                    let current_pass_nr = self
                        .winit_app
                        .egui_ctx()
                        .map_or(0, |ctx| ctx.cumulative_pass_nr_for(viewport_id));
                    if current_pass_nr == cumulative_pass_nr
                        || current_pass_nr == cumulative_pass_nr + 1
                    {
                        log::trace!("UserEvent::RequestRepaint scheduling repaint at {when:?}");
                        if let Some(window_id) =
                            self.winit_app.window_id_from_viewport_id(viewport_id)
                        {
                            Ok(EventResult::RepaintAt(window_id, when, soon))
                        } else {
                            Ok(EventResult::Wait)
                        }
                    } else {
                        log::trace!("Got outdated UserEvent::RequestRepaint");
                        Ok(EventResult::Wait) // old request - we've already repainted
                    }
                }
                UserEvent::PaintAgain => {
                    // (Pyr, 0.16.24, see `crate::again`. 0.17.3: each window's asked, and the app says which of
                    // them has something new.)
                    if let Some(when) = crate::again::take() {
                        for window_id in self.winit_app.windows() {
                            self.redraws.again_at(window_id, when);
                        }
                    }
                    Ok(EventResult::Wait)
                }
                #[cfg(feature = "accesskit")]
                UserEvent::AccessKitActionRequest(request) => {
                    self.winit_app.on_accesskit_event(request)
                }
            };
            self.handle_event_result(event_loop, event_result);
        });
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: winit::event::StartCause) {
        if let winit::event::StartCause::ResumeTimeReached { .. } = cause {
            log::trace!("Woke up to check next_repaint_time");
        }

        // (Pyr, 0.16.27: with the event loop at hand, as everywhere else the app's run from: its
        // pointers are made by it, see `crate::cursors`.)
        event_loop_context::with_event_loop_context(event_loop, move || {
            self.check_redraw_requests(event_loop);
        });
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: winit::event::WindowEvent,
    ) {
        profiling::function_scope!(egui_winit::short_window_event_description(&event));

        // Nb: Make sure this guard is dropped after this function returns.
        event_loop_context::with_event_loop_context(event_loop, move || {
            let event_result = match event {
                winit::event::WindowEvent::RedrawRequested => self.redraw(event_loop, window_id),
                // (Pyr, 0.17.1) Only moved, it looks the same: not laid out till it rests (see
                // `Redraws::moved`).
                winit::event::WindowEvent::Moved(_) => {
                    let event_result = self.winit_app.window_event(event_loop, window_id, event);
                    self.redraws.moved(window_id, Instant::now());
                    event_result.map(|r| match r {
                        EventResult::RepaintNext(_) => EventResult::Wait,
                        r => r,
                    })
                }
                // (Pyr, 0.17.2) The pointer going about with no button down: at a pace of its own (see
                // `Redraws::pointed`). Dragging something is as smooth as ever.
                winit::event::WindowEvent::CursorMoved { .. } if self.held.is_empty() => {
                    let event_result = self.winit_app.window_event(event_loop, window_id, event);
                    event_result.map(|r| match r {
                        EventResult::RepaintNext(id) => {
                            self.redraws.pointed(id, Instant::now());
                            EventResult::Wait
                        }
                        r => r,
                    })
                }
                _ => {
                    match event {
                        winit::event::WindowEvent::MouseInput { state, button, .. } => {
                            self.held.retain(|b| *b != button);
                            if state.is_pressed() {
                                self.held.push(button);
                            }
                        }
                        // (Let go of where nobody told us: not held for good.)
                        winit::event::WindowEvent::Focused(false) => self.held.clear(),
                        _ => {}
                    }
                    self.winit_app.window_event(event_loop, window_id, event)
                }
            };

            self.handle_event_result(event_loop, event_result);
        });
    }
}

#[cfg(not(target_os = "ios"))]
fn run_and_return(event_loop: &mut EventLoop<UserEvent>, winit_app: impl WinitApp) -> Result {
    use winit::platform::run_on_demand::EventLoopExtRunOnDemand as _;

    log::trace!("Entering the winit event loop (run_app_on_demand)…");

    let mut app = WinitAppWrapper::new(winit_app, true);
    event_loop.run_app_on_demand(&mut app)?;
    log::debug!("eframe window closed");
    app.return_result
}

fn run_and_exit(event_loop: EventLoop<UserEvent>, winit_app: impl WinitApp) -> Result {
    log::trace!("Entering the winit event loop (run_app)…");

    // When to repaint what window
    let mut app = WinitAppWrapper::new(winit_app, false);
    event_loop.run_app(&mut app)?;

    log::debug!("winit event loop unexpectedly returned");
    Ok(())
}

// ----------------------------------------------------------------------------

#[cfg(feature = "glow")]
pub fn run_glow(
    app_name: &str,
    mut native_options: epi::NativeOptions,
    app_creator: epi::AppCreator<'_>,
) -> Result {
    #![allow(clippy::needless_return_with_question_mark)] // False positive

    use super::glow_integration::GlowWinitApp;

    #[cfg(not(target_os = "ios"))]
    if native_options.run_and_return {
        return with_event_loop(native_options, |event_loop, native_options| {
            let glow_eframe = GlowWinitApp::new(event_loop, app_name, native_options, app_creator);
            run_and_return(event_loop, glow_eframe)
        })?;
    }

    let event_loop = create_event_loop(&mut native_options)?;
    let glow_eframe = GlowWinitApp::new(&event_loop, app_name, native_options, app_creator);
    run_and_exit(event_loop, glow_eframe)
}

#[cfg(feature = "glow")]
pub fn create_glow<'a>(
    app_name: &str,
    native_options: epi::NativeOptions,
    app_creator: epi::AppCreator<'a>,
    event_loop: &EventLoop<UserEvent>,
) -> impl ApplicationHandler<UserEvent> + 'a {
    use super::glow_integration::GlowWinitApp;

    let glow_eframe = GlowWinitApp::new(event_loop, app_name, native_options, app_creator);
    WinitAppWrapper::new(glow_eframe, true)
}

// ----------------------------------------------------------------------------

#[cfg(feature = "wgpu")]
pub fn run_wgpu(
    app_name: &str,
    mut native_options: epi::NativeOptions,
    app_creator: epi::AppCreator<'_>,
) -> Result {
    #![allow(clippy::needless_return_with_question_mark)] // False positive

    use super::wgpu_integration::WgpuWinitApp;

    #[cfg(not(target_os = "ios"))]
    if native_options.run_and_return {
        return with_event_loop(native_options, |event_loop, native_options| {
            let wgpu_eframe = WgpuWinitApp::new(event_loop, app_name, native_options, app_creator);
            run_and_return(event_loop, wgpu_eframe)
        })?;
    }

    let event_loop = create_event_loop(&mut native_options)?;
    let wgpu_eframe = WgpuWinitApp::new(&event_loop, app_name, native_options, app_creator);
    run_and_exit(event_loop, wgpu_eframe)
}

#[cfg(feature = "wgpu")]
pub fn create_wgpu<'a>(
    app_name: &str,
    native_options: epi::NativeOptions,
    app_creator: epi::AppCreator<'a>,
    event_loop: &EventLoop<UserEvent>,
) -> impl ApplicationHandler<UserEvent> + 'a {
    use super::wgpu_integration::WgpuWinitApp;

    let wgpu_eframe = WgpuWinitApp::new(event_loop, app_name, native_options, app_creator);
    WinitAppWrapper::new(wgpu_eframe, true)
}

// ----------------------------------------------------------------------------

/// A proxy to the eframe application that implements [`ApplicationHandler`].
///
/// This can be run directly on your own [`EventLoop`] by itself or with other
/// windows you manage outside of eframe.
pub struct EframeWinitApplication<'a> {
    wrapper: Box<dyn ApplicationHandler<UserEvent> + 'a>,
    control_flow: ControlFlow,
}

impl ApplicationHandler<UserEvent> for EframeWinitApplication<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.wrapper.resumed(event_loop);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        self.wrapper.window_event(event_loop, window_id, event);
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: winit::event::StartCause) {
        self.wrapper.new_events(event_loop, cause);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        self.wrapper.user_event(event_loop, event);
    }

    fn device_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        device_id: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        self.wrapper.device_event(event_loop, device_id, event);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.wrapper.about_to_wait(event_loop);
        self.control_flow = event_loop.control_flow();
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.wrapper.suspended(event_loop);
    }

    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        self.wrapper.exiting(event_loop);
    }

    fn memory_warning(&mut self, event_loop: &ActiveEventLoop) {
        self.wrapper.memory_warning(event_loop);
    }
}

impl<'a> EframeWinitApplication<'a> {
    pub(crate) fn new<T: ApplicationHandler<UserEvent> + 'a>(app: T) -> Self {
        Self {
            wrapper: Box::new(app),
            control_flow: ControlFlow::default(),
        }
    }

    /// Pump the `EventLoop` to check for and dispatch pending events to this application.
    ///
    /// Returns either the exit code for the application or the final state of the [`ControlFlow`]
    /// after all events have been dispatched in this iteration.
    ///
    /// This is useful when your [`EventLoop`] is not the main event loop for your application.
    /// See the `external_eventloop_async` example.
    #[cfg(not(target_os = "ios"))]
    pub fn pump_eframe_app(
        &mut self,
        event_loop: &mut EventLoop<UserEvent>,
        timeout: Option<std::time::Duration>,
    ) -> EframePumpStatus {
        use winit::platform::pump_events::{EventLoopExtPumpEvents as _, PumpStatus};

        match event_loop.pump_app_events(timeout, self) {
            PumpStatus::Continue => EframePumpStatus::Continue(self.control_flow),
            PumpStatus::Exit(code) => EframePumpStatus::Exit(code),
        }
    }
}

/// Either an exit code or a [`ControlFlow`] from the [`ActiveEventLoop`].
///
/// The result of [`EframeWinitApplication::pump_eframe_app`].
#[cfg(not(target_os = "ios"))]
pub enum EframePumpStatus {
    /// The final state of the [`ControlFlow`] after all events have been dispatched
    ///
    /// Callers should perform the action that is appropriate for the [`ControlFlow`] value.
    Continue(ControlFlow),

    /// The exit code for the application
    Exit(i32),
}
