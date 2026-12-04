//! Keep an egui app running without a window, recreate the window on demand,
//! open it where it was, and bring back windows restored off-screen.
//!
//! A messaging client or a music player keeps working with its window closed:
//! the connection, the playback, the tray item and the notifications live on.
//! eframe ties the event loop to the window, so ZapFast and Spotifast run
//! `eframe::run_native` in a loop. Closing the window with "keep running" on
//! destroys it; the app's state survives in a slot, and a headless loop keeps
//! calling the app until the tray, a notification, or another launch asks for
//! the window again, when a new one is made. [`Shell`] is that loop.
//!
//! ```no_run
//! use fastframe_shell::{Closed, Headless, Resident, Shell, Waker};
//!
//! struct App { quit: bool, hide: bool, show: bool }
//!
//! impl Resident for App {
//!     fn closed(&self) -> Closed {
//!         if !self.quit && self.hide { Closed::Hide } else { Closed::Quit }
//!     }
//!     fn window_gone(&mut self) { self.hide = false; self.show = false; }
//!     fn headless_frame(&mut self, _ctx: &egui::Context) -> Headless {
//!         // Drain the tray, the network, the timers...
//!         if self.quit { Headless::Quit } else if self.show { Headless::Show } else { Headless::Wait }
//!     }
//!     fn shutdown(&mut self) {}
//! }
//!
//! struct Window { app: fastframe_shell::Held<App> }
//! impl eframe::App for Window {
//!     fn ui(&mut self, _ui: &mut egui::Ui, _frame: &mut eframe::Frame) {}
//! }
//!
//! # fn run_native(_: &str, _: eframe::NativeOptions, _: eframe::AppCreator<'_>) -> eframe::Result<()> { Ok(()) }
//! let waker = Waker::default();
//! let app = App { quit: false, hide: false, show: false };
//! Shell::new(app, &waker).run(|lease| {
//!     run_native(
//!         "App",
//!         eframe::NativeOptions::default(),
//!         Box::new(move |cc| Ok(Box::new(Window { app: lease.take(&cc.egui_ctx) }))),
//!     )
//! })?;
//! # Ok::<(), eframe::Error>(())
//! ```
//!
//! The pieces:
//!
//! - [`Shell`] runs the loop around the app's own `run_native` call, starts
//!   hidden when asked, and between headless ticks sleeps until the soonest
//!   repaint the last tick asked egui for, or until the [`Waker`] wakes it.
//!   Meanwhile it answers the main thread's AppKit events on macOS (the
//!   menu-bar item, the Dock, the app menus) and window messages on Windows.
//! - [`Waker`] lets threads repaint whichever window exists, and does nothing
//!   while none does.
//! - [`window::Geometry`] remembers the window's size, position and
//!   maximized state, and opens the next window with them.
//! - [`window::recover_offscreen`] moves a window that opened on no connected
//!   monitor onto the primary one.
//! - [`window::raise_on_compositor`] asks niri or Hyprland to focus the
//!   existing window, which Wayland does not let the app do itself.
//! - [`StallWatch`] logs a warning when an update freezes the window.
//!
//! [`Shell::run`] marks its thread as the UI thread for `fastframe-file`,
//! whose durable writes there then panic in a debug build: hand saves to a
//! `fastframe_file::Writer` instead.
//!
//! # Decide to hide in `logic`, not `ui`
//!
//! eframe runs only `eframe::App::logic` for a minimized or occluded window:
//! it skips `ui`. A close request is only seen where it is read, so an app
//! that decides "hide to the tray" in `ui` never decides it when a minimized
//! window is closed (from the taskbar, say), and [`Resident::closed`] then
//! quits the app instead of hiding it (Spotifast #725). Read the request in
//! `logic`, and set there what `closed` reads:
//!
//! ```no_run
//! # struct App { quit: bool, hide: bool, tray: bool }
//! # struct Window { app: App }
//! impl eframe::App for Window {
//!     fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
//!         let app = &mut self.app;
//!         if ctx.input(|input| input.viewport().close_requested()) && !app.quit && app.tray {
//!             app.hide = true;
//!         }
//!     }
//!     fn ui(&mut self, _ui: &mut egui::Ui, _frame: &mut eframe::Frame) {}
//! }
//! ```
//!
//! The same holds for anything else that must happen whatever state the
//! window is in, such as [`window::Geometry::remember`].
//!
//! Single-instance handling is not here: the apps use three different designs
//! (see the README).

#![warn(missing_debug_implementations)]

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
mod macos;
mod stall;
pub mod window;
#[cfg(windows)]
mod windows;

pub use stall::StallWatch;

/// The shortest wait between two headless ticks: a tick that asks egui for a
/// repaint at once (or sooner than this) gets the next tick this much later,
/// as every tick did before the shell slept until something was due.
pub const HEADLESS_TICK: Duration = Duration::from_millis(150);

/// The longest [`Headless::Wait`] sleeps when its tick asked for no repaint
/// sooner and nothing wakes the app.
///
/// Everything that happens to a hidden app from outside (its backend, the
/// tray, the Dock, a notification, another launch) wakes it through the
/// [`Waker`], and its own deadlines ask egui for a repaint, so this bounds
/// only work an app still notices by reading the clock in a tick without
/// asking for one: a debounced save, a daily update check, a setting polled
/// from the OS (ZapFast's Windows taskbar colour). That work runs this late
/// at worst, and a process with nothing to do wakes twice a minute. An app
/// whose ticks ask for every repaint they need can answer
/// [`Headless::WaitFor`] with a longer wait, `Duration::MAX` for none.
pub const HEADLESS_SLEEP: Duration = Duration::from_secs(30);

/// What an app that outlives its window tells the [`Shell`].
pub trait Resident {
    /// What to do once the window has closed.
    ///
    /// Whatever this reads (a wish to hide to the tray) must be set from
    /// `eframe::App::logic`, not `ui`: eframe skips `ui` for a minimized
    /// window, so a decision made there is missing when such a window is
    /// closed, and the app quits instead of hiding. See the crate docs.
    fn closed(&self) -> Closed;

    /// The window is gone and the app is about to run headless. Reset what
    /// asked for the window to close or reopen, and drop per-window state.
    fn window_gone(&mut self);

    /// One headless tick: do the work a window's frame would have done
    /// (drain the tray and backend events, run timers), then say whether to
    /// keep waiting, open a window, or quit.
    ///
    /// `ctx` is a context with no window behind it, reused for the whole
    /// headless stretch. Each tick is one egui pass on it, so what a tick
    /// asks of it (a repaint, a viewport command, a texture) is let go when
    /// the tick ends rather than kept for as long as the app runs without a
    /// window.
    ///
    /// The repaints a tick asks for decide when the next one comes, as they
    /// decide a window's next frame: something due in a minute calls
    /// `ctx.request_repaint_after(minute)`, and work that is only noticed by
    /// reading the clock each tick is not noticed until something else
    /// wakes the app. Anything that asks for a repaint at once, a viewport
    /// command or a texture among them, brings the next tick after
    /// [`HEADLESS_TICK`]. What other threads deliver wakes the [`Waker`].
    fn headless_frame(&mut self, ctx: &egui::Context) -> Headless;

    /// Starts without a window, when the launch asked for that.
    ///
    /// Return `false` when there would be no way back to the window (no tray
    /// item, or "keep running" off): a window then opens as usual.
    ///
    /// Anything that waits for a window's first frame must be released here.
    /// ZapFast's backend waited for one before it opened its archive and
    /// connected, so a hidden start at login did nothing until the window
    /// was shown (ZapFast 5da9d38).
    fn start_hidden(&mut self) -> bool {
        false
    }

    /// The app is about to end: stop threads and save what must survive.
    fn shutdown(&mut self);
}

/// What happens after a window closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    /// End the app.
    Quit,
    /// Keep running without a window until [`Headless::Show`].
    Hide,
    /// Open a new window at once (a different kind of window, say).
    Reopen,
}

/// What a headless tick asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Headless {
    /// Keep running in the background. The next tick comes when the soonest
    /// repaint this tick asked egui for is due (never sooner than
    /// [`HEADLESS_TICK`]), when the [`Waker`] wakes, or when a
    /// [`Waker::wake_after`] runs out, and after [`HEADLESS_SLEEP`] at most.
    Wait,
    /// As [`Wait`](Self::Wait), but for this long at most instead of
    /// [`HEADLESS_SLEEP`]: shorter for a deadline the app keeps outside
    /// egui's repaint requests, longer (up to `Duration::MAX`) for an app
    /// whose ticks ask for every repaint they need.
    WaitFor(Duration),
    /// Open a window.
    Show,
    /// End the app.
    Quit,
}

/// The app's state between windows, and the loop that recreates them.
#[must_use = "the app does not run until `run` is called"]
pub struct Shell<A> {
    app: A,
    waker: Waker,
    start_hidden: bool,
    /// Sleeps between headless ticks: [`Waker::sleep`], or a recorder in
    /// the tests, which check how long the shell would sleep without doing it.
    sleep: fn(&Waker, Duration),
}

impl<A> std::fmt::Debug for Shell<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shell")
            .field("start_hidden", &self.start_hidden)
            .finish_non_exhaustive()
    }
}

impl<A: Resident> Shell<A> {
    /// A shell for `app`. `waker` is attached to each window as it is made
    /// and detached when it closes. Between headless ticks the shell sleeps
    /// until the next is due or `waker` wakes it, whichever comes first.
    pub fn new(app: A, waker: &Waker) -> Self {
        Self {
            app,
            waker: waker.clone(),
            start_hidden: false,
            sleep: Waker::sleep,
        }
    }

    /// Starts without a window if [`Resident::start_hidden`] agrees.
    pub fn start_hidden(mut self, hidden: bool) -> Self {
        self.start_hidden = hidden;
        self
    }

    /// Does nothing, and is kept so apps that pass `fastframe_tray::idle`
    /// still build.
    ///
    /// The shell's own sleep between headless ticks now does what `idle` was
    /// passed for: on macOS it runs AppKit's event loop, so the menu-bar
    /// item, the Dock and the app menus answer, and on Windows it answers
    /// the thread's window messages, so the app never looks hung. Unlike
    /// `idle`, a wake ends it at once rather than at the next 150 ms slice.
    #[deprecated(note = "the shell serves AppKit and Windows messages itself: remove the call")]
    pub fn idle(self, idle: fn(Duration)) -> Self {
        let _ = idle;
        self
    }

    /// Runs the app until it quits, then calls [`Resident::shutdown`].
    ///
    /// The calling thread runs every window and headless tick, so it is
    /// marked as the UI thread first (`fastframe_file::mark_ui_thread`): a
    /// durable write on it panics in a debug build and logs an error in a
    /// release one.
    ///
    /// `open_window` makes one window and returns when it closes: it calls
    /// `eframe::run_native`, and its app creator calls [`Lease::take`] with
    /// the new context, keeping the [`Held`] app in its `eframe::App`. When
    /// that is dropped with the window, the app returns here.
    ///
    /// # Errors
    ///
    /// Whatever `open_window` returns. The app is then dropped without
    /// [`Resident::shutdown`], as `?` on `run_native` did before.
    pub fn run<E>(self, mut open_window: impl FnMut(Lease<A>) -> Result<(), E>) -> Result<(), E> {
        let Self {
            app,
            waker,
            start_hidden,
            sleep,
        } = self;
        fastframe_file::mark_ui_thread();
        #[cfg(target_os = "macos")]
        macos::watch(&waker);
        let slot = Rc::new(RefCell::new(Some(app)));
        let mut hidden_start = start_hidden;
        'windows: loop {
            let closed = if std::mem::take(&mut hidden_start)
                && with_app(&slot, Resident::start_hidden) == Some(true)
            {
                Closed::Hide
            } else {
                open_window(Lease {
                    slot: Rc::clone(&slot),
                    waker: waker.clone(),
                })?;
                waker.detach();
                match with_app(&slot, |app| app.closed()) {
                    Some(closed) => closed,
                    None => {
                        // The window never handed the app back (a leaked
                        // eframe app). There is nothing left to run.
                        log::error!("the window closed without returning the app state");
                        return Ok(());
                    }
                }
            };
            match closed {
                Closed::Quit => break,
                Closed::Reopen => {
                    answer_quit(false);
                    continue;
                }
                Closed::Hide => answer_quit(false),
            }

            let headless = egui::Context::default();
            with_app(&slot, Resident::window_gone);
            loop {
                let (answer, repaint) = headless_pass(&headless, |ctx| {
                    with_app(&slot, |app| app.headless_frame(ctx))
                });
                match answer {
                    Some(Headless::Wait) => {
                        answer_quit(false);
                        sleep(&waker, headless_wait(None, repaint));
                    }
                    Some(Headless::WaitFor(most)) => {
                        answer_quit(false);
                        sleep(&waker, headless_wait(Some(most), repaint));
                    }
                    Some(Headless::Show) => {
                        answer_quit(false);
                        continue 'windows;
                    }
                    Some(Headless::Quit) | None => break 'windows,
                }
            }
        }
        if let Some(mut app) = slot.borrow_mut().take() {
            app.shutdown();
        }
        answer_quit(true);
        Ok(())
    }
}

/// Answers a request to quit the app took, if one came with a sender waiting
/// for the answer: `true` once the app has quit, `false` when it went on
/// running (closed its window to the tray, opened another, or stayed
/// headless).
///
/// On macOS, a quit Apple Event (the Dock's Quit, `tell application "X" to
/// quit`, a logout) waits for this with the winit fork, which answers
/// requests the app takes with `winit::platform::macos::take_quit_request`
/// through `reply_to_quit_request`. Only the fork has it, so the app says it
/// builds against the fork with `FASTFRAME_WINIT_QUIT_REPLY=1` (see
/// `build.rs`). Without it, exiting still answers success, and only a quit
/// the app declines leaves the sender waiting for its own time limit.
/// Requests the app did not take are left for it, so answering after every
/// tick costs nothing.
fn answer_quit(quit: bool) {
    #[cfg(test)]
    tests::ANSWERS.with_borrow_mut(|answers| answers.push(quit));
    #[cfg(all(target_os = "macos", winit_quit_reply))]
    if macos::on_main_thread() {
        winit::platform::macos::reply_to_quit_request(quit);
    }
    #[cfg(not(any(test, all(target_os = "macos", winit_quit_reply))))]
    let _ = quit;
}

/// Runs one headless tick as an egui pass on `ctx`.
///
/// egui lets go of what a pass collected (the repaint requests and their
/// causes, viewport commands, texture uploads and frees) only when the pass
/// ends. A context that never runs one keeps every repaint request an app
/// makes for as long as it sits in the tray, which grew without bound
/// (Spotifast #954). Nothing paints the pass, so its textures are dropped.
///
/// Returns the tick's answer and the soonest repaint it asked for, which is
/// `Duration::MAX` when it asked for none.
fn headless_pass<T>(ctx: &egui::Context, tick: impl FnOnce(&egui::Context) -> T) -> (T, Duration) {
    ctx.begin_pass(egui::RawInput::default());
    let answer = tick(ctx);
    let mut output = ctx.end_pass();
    output.textures_delta.clear();
    let repaint = output
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map_or(Duration::MAX, |viewport| viewport.repaint_delay);
    (answer, repaint)
}

/// How long to sleep after a tick that asked for a repaint after `repaint`
/// (`Duration::MAX` for none) and answered `Wait` (`most` is `None`) or
/// `WaitFor(most)`.
///
/// The repaint is the next tick, but never sooner than [`HEADLESS_TICK`], so
/// a tick that asks for one at once every time ticks as often as before
/// rather than spinning. `Wait` sleeps [`HEADLESS_SLEEP`] at most, and
/// `WaitFor` as long as the app said, however short or long.
fn headless_wait(most: Option<Duration>, repaint: Duration) -> Duration {
    most.unwrap_or(HEADLESS_SLEEP)
        .min(repaint.max(HEADLESS_TICK))
}

fn with_app<A, T>(slot: &RefCell<Option<A>>, f: impl FnOnce(&mut A) -> T) -> Option<T> {
    slot.borrow_mut().as_mut().map(f)
}

/// The right to take the app into one window. See [`Shell::run`].
///
/// A clone is the same right, for an app creator that may be made more than
/// once because a window failed before it ran, as
/// `fastframe_graphics::Graphics::run_native` does when it tries another
/// renderer. Only one of them can [`take`](Lease::take) the app.
pub struct Lease<A> {
    slot: Rc<RefCell<Option<A>>>,
    waker: Waker,
}

impl<A> std::fmt::Debug for Lease<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let taken = self.slot.try_borrow().map(|slot| slot.is_none()).ok();
        f.debug_struct("Lease")
            .field("taken", &taken)
            .finish_non_exhaustive()
    }
}

impl<A> Clone for Lease<A> {
    fn clone(&self) -> Self {
        Self {
            slot: Rc::clone(&self.slot),
            waker: self.waker.clone(),
        }
    }
}

impl<A> Lease<A> {
    /// Reads the app before its window exists, to choose that window's
    /// options: Spotifast opens its mini player instead of the main window
    /// when the app says so, and sizes it from the settings.
    ///
    /// # Panics
    ///
    /// If the app is already held elsewhere, which [`Shell`] never allows.
    pub fn peek<T>(&self, read: impl FnOnce(&A) -> T) -> T {
        read(
            self.slot
                .borrow()
                .as_ref()
                .expect("the app waits in the shell until the window takes it"),
        )
    }

    /// Takes the app for the window whose context is `ctx`, attaching the
    /// [`Waker`] to it. Call it from eframe's app creator.
    ///
    /// # Panics
    ///
    /// If the app is already held elsewhere: [`Shell`] never allows it, but
    /// a second clone of the lease taking it while the first holds it does.
    pub fn take(self, ctx: &egui::Context) -> Held<A> {
        self.waker.attach(ctx);
        let app = self
            .slot
            .borrow_mut()
            .take()
            .expect("the shell hands out one lease per window");
        Held {
            app: Some(app),
            slot: self.slot,
        }
    }
}

/// The app, held by one window. Dropping it (with the window's
/// `eframe::App`) hands the app back to the [`Shell`].
pub struct Held<A> {
    app: Option<A>,
    slot: Rc<RefCell<Option<A>>>,
}

impl<A> std::fmt::Debug for Held<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Held").finish_non_exhaustive()
    }
}

impl<A> std::ops::Deref for Held<A> {
    type Target = A;

    fn deref(&self) -> &A {
        self.app.as_ref().expect("held until dropped")
    }
}

impl<A> std::ops::DerefMut for Held<A> {
    fn deref_mut(&mut self) -> &mut A {
        self.app.as_mut().expect("held until dropped")
    }
}

impl<A> Drop for Held<A> {
    fn drop(&mut self) {
        if let Some(app) = self.app.take() {
            *self.slot.borrow_mut() = Some(app);
        }
    }
}

/// Repaints the current window from any thread, and does nothing while there
/// is no window.
///
/// Background threads and the tray hold this instead of an `egui::Context`,
/// because the context changes with every window and there is none while the
/// app runs headless.
///
/// It also ends the shell's sleep between headless ticks, so a tray click, a
/// media key or a backend event is handled at once without the app ticking
/// while nothing happens.
#[derive(Clone, Default)]
pub struct Waker {
    window: Arc<Mutex<Option<egui::Context>>>,
    headless: Arc<Alarm>,
}

/// What ends the headless sleep, and the sleep itself.
#[derive(Default)]
struct Alarm {
    rest: Mutex<Rest>,
    ring: Condvar,
    /// What the Windows sleep waits on alongside the thread's messages.
    #[cfg(windows)]
    event: windows::Event,
}

/// What ends the next headless sleep early.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Rest {
    /// [`Waker::wake`] was called.
    woken: bool,
    /// The soonest [`Waker::wake_after`] asked for while there was no window.
    due: Option<Instant>,
}

impl Rest {
    /// How much longer to sleep at `now`, with `left` of the sleep's own
    /// timeout to go, or `None` when the sleep is over.
    fn left(&self, left: Duration, now: Instant) -> Option<Duration> {
        let left = match self.due {
            Some(due) => left.min(due.saturating_duration_since(now)),
            None => left,
        };
        (!self.woken && !left.is_zero()).then_some(left)
    }
}

impl std::fmt::Debug for Waker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Waker")
            .field("attached", &self.context().is_some())
            .finish()
    }
}

impl Waker {
    /// Repaints `ctx` from now on. [`Lease::take`] does this for each window.
    pub fn attach(&self, ctx: &egui::Context) {
        *self.lock() = Some(ctx.clone());
    }

    /// Stops repainting: the window is gone. [`Shell`] does this when a
    /// window closes.
    pub fn detach(&self) {
        *self.lock() = None;
    }

    /// Asks the window, if there is one, for a new frame, and ends the
    /// shell's sleep when there is none.
    pub fn wake(&self) {
        let window = self.context();
        if let Some(ctx) = &window {
            ctx.request_repaint();
        }
        lock(&self.headless.rest).woken = true;
        self.ring(window.is_none());
    }

    /// Asks the window, if there is one, for a frame after `delay`. With
    /// none, the shell's next headless tick comes after `delay` at the
    /// latest.
    pub fn wake_after(&self, delay: Duration) {
        if let Some(ctx) = self.context() {
            ctx.request_repaint_after(delay);
            return;
        }
        // A delay too long for an `Instant` never comes due.
        let Some(at) = Instant::now().checked_add(delay) else {
            return;
        };
        {
            let mut rest = lock(&self.headless.rest);
            rest.due = Some(rest.due.map_or(at, |due| due.min(at)));
        }
        self.ring(true);
    }

    /// Tells the sleeping shell to look at its [`Rest`] again. `headless`
    /// says whether there is no window: on macOS only then is AppKit's loop
    /// the shell's sleep, and only then is it worth stopping.
    fn ring(&self, headless: bool) {
        self.headless.ring.notify_all();
        #[cfg(windows)]
        self.headless.event.set();
        #[cfg(target_os = "macos")]
        if headless {
            macos::interrupt();
        }
        #[cfg(not(target_os = "macos"))]
        let _ = headless;
    }

    /// Sleeps until [`wake`](Self::wake) is called, a
    /// [`wake_after`](Self::wake_after) comes due, or `timeout` passes, then
    /// forgets both: the tick that follows is the one they asked for.
    ///
    /// On macOS it runs AppKit's event loop meanwhile, so the menu-bar item,
    /// the Dock and the app menus answer, and a menu item chosen there or a
    /// request to quit (Command-Q, the Dock's or Activity Monitor's Quit, a
    /// logout, restart or shut down) ends it as a wake does. On Windows it answers the thread's messages: winit
    /// keeps a visible event-target window on this thread between windows,
    /// and a thread that leaves its windows' messages for five seconds is
    /// hung to Windows (`IsHungAppWindow`, `Process.Responding`, the "not
    /// responding" ghost). winit buffers what reaches that window until the
    /// next window's loop runs.
    fn sleep(&self, timeout: Duration) {
        // Counts down from the start: `timeout` may be `Duration::MAX`, and no
        // `Instant` lies that far ahead.
        let started = Instant::now();
        let mut rest = lock(&self.headless.rest);
        while let Some(left) = rest.left(timeout.saturating_sub(started.elapsed()), Instant::now())
        {
            rest = self.rest(rest, left);
        }
        *rest = Rest::default();
    }

    /// Sleeps up to `left`, or until rung.
    #[cfg(windows)]
    fn rest<'a>(&'a self, rest: MutexGuard<'a, Rest>, left: Duration) -> MutexGuard<'a, Rest> {
        drop(rest);
        // The event is auto-reset and stays set until a wait sees it, so a
        // ring between the unlock and the wait still ends the wait.
        self.headless.event.wait_pumping(left);
        lock(&self.headless.rest)
    }

    /// Sleeps up to `left`, or until rung.
    #[cfg(target_os = "macos")]
    fn rest<'a>(&'a self, rest: MutexGuard<'a, Rest>, left: Duration) -> MutexGuard<'a, Rest> {
        if !macos::on_main_thread() {
            return self.wait(rest, left);
        }
        drop(rest);
        // A ring between the unlock and the run reaches the main thread as a
        // queued stop, which ends the run as soon as it starts.
        let chosen = macos::pump(left);
        let mut rest = lock(&self.headless.rest);
        rest.woken |= chosen;
        rest
    }

    /// Sleeps up to `left`, or until rung.
    #[cfg(not(any(windows, target_os = "macos")))]
    fn rest<'a>(&'a self, rest: MutexGuard<'a, Rest>, left: Duration) -> MutexGuard<'a, Rest> {
        self.wait(rest, left)
    }

    /// Waits on the condition variable up to `left`, or until rung.
    #[cfg(not(windows))]
    fn wait<'a>(&'a self, rest: MutexGuard<'a, Rest>, left: Duration) -> MutexGuard<'a, Rest> {
        self.headless
            .ring
            .wait_timeout(rest, left)
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0
    }

    fn context(&self) -> Option<egui::Context> {
        self.lock().clone()
    }

    fn lock(&self) -> MutexGuard<'_, Option<egui::Context>> {
        lock(&self.window)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        /// How long the shell slept between headless ticks, in order.
        static SLEPT: RefCell<Vec<Duration>> = const { RefCell::new(Vec::new()) };
        /// What the last dropped `Script` was asked, in order.
        static CALLS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
        /// How the shell answered quit requests the app took, in order.
        pub(super) static ANSWERS: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
    }

    /// A scripted app that records what the shell asked of it.
    struct Script {
        calls: Vec<&'static str>,
        closes: Vec<Closed>,
        /// What the current window closed with.
        now: Closed,
        ticks: Vec<Headless>,
        can_hide: bool,
        released: bool,
    }

    impl Resident for Script {
        fn closed(&self) -> Closed {
            self.now
        }
        fn window_gone(&mut self) {
            self.calls.push("window_gone");
        }
        fn headless_frame(&mut self, _ctx: &egui::Context) -> Headless {
            self.calls.push("tick");
            if self.ticks.is_empty() {
                Headless::Quit
            } else {
                self.ticks.remove(0)
            }
        }
        fn start_hidden(&mut self) -> bool {
            self.calls.push("start_hidden");
            self.released = self.can_hide;
            self.can_hide
        }
        fn shutdown(&mut self) {
            self.calls.push("shutdown");
        }
    }

    fn script(closes: &[Closed], ticks: &[Headless], can_hide: bool) -> Script {
        Script {
            closes: closes.to_vec(),
            ticks: ticks.to_vec(),
            can_hide,
            now: Closed::Quit,
            calls: Vec::new(),
            released: false,
        }
    }

    impl Drop for Script {
        fn drop(&mut self) {
            CALLS.with(|calls| *calls.borrow_mut() = std::mem::take(&mut self.calls));
        }
    }

    /// Records how long the shell would sleep, without sleeping.
    fn record_sleep(_waker: &Waker, duration: Duration) {
        SLEPT.with(|slept| slept.borrow_mut().push(duration));
    }

    fn slept() -> Vec<Duration> {
        SLEPT.with(|slept| slept.borrow().clone())
    }

    /// The shell, sleeping in the record rather than for real.
    fn recording<A: Resident>(mut shell: Shell<A>) -> Shell<A> {
        SLEPT.with(|slept| slept.borrow_mut().clear());
        shell.sleep = record_sleep;
        shell
    }

    fn calls() -> Vec<&'static str> {
        CALLS.with(|calls| calls.borrow().clone())
    }

    /// Opens "windows" that take the app, let `during` act on it, and hand it
    /// back. Returns how many windows opened.
    fn run(shell: Shell<Script>, mut during: impl FnMut(&mut Script)) -> u32 {
        let mut windows = 0;
        recording(shell)
            .run(|lease| {
                windows += 1;
                let mut held = lease.take(&egui::Context::default());
                held.calls.push("window");
                during(&mut held);
                held.now = if held.closes.is_empty() {
                    Closed::Quit
                } else {
                    held.closes.remove(0)
                };
                Ok::<(), ()>(())
            })
            .unwrap();
        windows
    }

    #[test]
    fn a_closed_window_without_keep_running_quits() {
        let waker = Waker::default();
        assert_eq!(run(Shell::new(script(&[], &[], false), &waker), |_| {}), 1);
        assert_eq!(calls(), ["window", "shutdown"]);
    }

    /// What a tray-resident app asks of the headless context, tick after
    /// tick, without a window to paint it, and what it found there.
    #[derive(Default)]
    struct Repainting {
        ticks: u32,
        /// Per tick: the context's pass number and the repaint causes of
        /// the pass before.
        seen: Rc<RefCell<Vec<(u64, usize)>>>,
    }

    impl Resident for Repainting {
        fn closed(&self) -> Closed {
            Closed::Hide
        }
        fn window_gone(&mut self) {}
        fn headless_frame(&mut self, ctx: &egui::Context) -> Headless {
            self.seen
                .borrow_mut()
                .push((ctx.cumulative_pass_nr(), ctx.repaint_causes().len()));
            ctx.request_repaint();
            ctx.request_repaint_after(Duration::from_millis(250));
            ctx.send_viewport_cmd(egui::ViewportCommand::Title("Playing".into()));
            drop(ctx.load_texture("cover", egui::ColorImage::example(), Default::default()));
            self.ticks += 1;
            if self.ticks == 100 {
                Headless::Quit
            } else {
                Headless::Wait
            }
        }
        fn shutdown(&mut self) {}
    }

    /// Spotifast #954: each tick is a pass of its own, so the repaints a
    /// tick asks for are let go by the next one instead of piling up for as
    /// long as the app sits in the tray.
    #[test]
    fn a_headless_tick_lets_go_of_what_it_asked_of_the_context() {
        let app = Repainting::default();
        let seen = Rc::clone(&app.seen);
        recording(Shell::new(app, &Waker::default()))
            .run(|lease| {
                drop(lease.take(&egui::Context::default()));
                Ok::<(), ()>(())
            })
            .unwrap();
        let seen = seen.borrow();
        assert_eq!(seen.len(), 100);
        assert_eq!(
            slept(),
            [HEADLESS_TICK; 99],
            "a tick that asks for a repaint at once ticks as often as before"
        );
        for (tick, (pass, causes)) in seen.iter().enumerate() {
            assert_eq!(*pass, tick as u64, "one pass per tick");
            // A tick sees at most what the tick before asked for: its two
            // repaints, and the ones its command and texture made.
            assert!(*causes <= 4, "tick {tick} still holds {causes} repaints");
        }
        assert!(seen[1].1 > 0, "a tick sees the repaints of the one before");
    }

    #[test]
    fn hiding_runs_headless_until_asked_for_a_window_then_quits_with_it() {
        let waker = Waker::default();
        let script = script(
            &[Closed::Hide, Closed::Quit],
            &[Headless::Wait, Headless::Wait, Headless::Show],
            false,
        );
        assert_eq!(run(Shell::new(script, &waker), |_| {}), 2);
        assert_eq!(
            calls(),
            [
                "window",
                "window_gone",
                "tick",
                "tick",
                "tick",
                "window",
                "shutdown"
            ]
        );
        assert_eq!(slept().len(), 2, "sleeps between waiting ticks only");
    }

    #[test]
    fn quitting_from_the_background_shuts_down_without_a_window() {
        let waker = Waker::default();
        let script = script(&[Closed::Hide], &[Headless::Wait, Headless::Quit], false);
        assert_eq!(run(Shell::new(script, &waker), |_| {}), 1);
        assert_eq!(
            calls(),
            ["window", "window_gone", "tick", "tick", "shutdown"]
        );
    }

    /// Spotifast's mini player: the app decides before each window which
    /// kind it is, and the next window after a Reopen is the other kind.
    #[test]
    fn each_window_can_read_the_app_before_it_takes_it() {
        let waker = Waker::default();
        let mut kinds = Vec::new();
        Shell::new(script(&[], &[], false), &waker)
            .run(|lease| {
                kinds.push(lease.peek(|app| app.now));
                let mut held = lease.take(&egui::Context::default());
                held.now = if kinds.len() == 1 {
                    Closed::Reopen
                } else {
                    Closed::Quit
                };
                Ok::<(), ()>(())
            })
            .unwrap();
        assert_eq!(kinds, [Closed::Quit, Closed::Reopen]);
        assert_eq!(calls(), ["shutdown"]);
    }

    /// macOS: a quit Apple Event's sender (the Dock's Quit, a logout) waits
    /// for the app's answer. Whatever request the app took is declined each
    /// time the app goes on running (its window hid or another opened, a
    /// headless tick waited or showed a window) and accepted only once the
    /// app has shut down.
    #[test]
    fn a_taken_quit_is_declined_while_the_app_runs_on_and_accepted_after_shutdown() {
        ANSWERS.take();
        let waker = Waker::default();
        let runs_on = script(
            &[Closed::Hide, Closed::Reopen, Closed::Quit],
            &[
                Headless::Wait,
                Headless::WaitFor(Duration::from_secs(1)),
                Headless::Show,
            ],
            false,
        );
        assert_eq!(run(Shell::new(runs_on, &waker), |_| {}), 3);
        assert_eq!(
            ANSWERS.take(),
            [false, false, false, false, false, true],
            "hide, wait, wait, show, reopen, then quit"
        );

        let quits_headless = script(&[Closed::Hide], &[Headless::Quit], false);
        run(Shell::new(quits_headless, &waker), |_| {});
        assert_eq!(
            ANSWERS.take(),
            [false, true],
            "hide, then quit while headless"
        );
    }

    #[test]
    fn reopen_makes_the_next_window_at_once() {
        let waker = Waker::default();
        let script = script(&[Closed::Reopen, Closed::Quit], &[], false);
        assert_eq!(run(Shell::new(script, &waker), |_| {}), 2);
        assert_eq!(calls(), ["window", "window", "shutdown"]);
    }

    /// The ZapFast 5da9d38 case: a hidden start goes straight to the
    /// background, and the app's `start_hidden` is where it releases what
    /// would otherwise wait for a first frame.
    #[test]
    fn a_hidden_start_opens_no_window_and_lets_the_app_start_its_work() {
        let waker = Waker::default();
        let script = script(&[], &[Headless::Wait, Headless::Show], true);
        let mut released_before_window = None;
        let windows = run(Shell::new(script, &waker).start_hidden(true), |app| {
            released_before_window = Some(app.released);
        });
        assert_eq!(windows, 1, "the window opens only when asked for");
        assert_eq!(released_before_window, Some(true));
        assert_eq!(
            calls(),
            [
                "start_hidden",
                "window_gone",
                "tick",
                "tick",
                "window",
                "shutdown"
            ]
        );
    }

    #[test]
    fn a_hidden_start_without_a_way_back_opens_the_window() {
        let waker = Waker::default();
        let shell = Shell::new(script(&[], &[], false), &waker).start_hidden(true);
        assert_eq!(run(shell, |_| {}), 1);
        assert_eq!(calls(), ["start_hidden", "window", "shutdown"]);
    }

    #[test]
    fn a_window_error_ends_the_run_without_shutdown() {
        let waker = Waker::default();
        let result = Shell::new(script(&[], &[], false), &waker).run(|_lease| Err("no display"));
        assert_eq!(result, Err("no display"));
        assert!(!calls().contains(&"shutdown"));
    }

    /// A window's save that would wait for the disk fails a debug build.
    /// The check panics before it touches the disk.
    #[cfg(debug_assertions)]
    #[test]
    fn the_shell_thread_refuses_saves_that_wait_for_the_disk() {
        let waker = Waker::default();
        let result = Shell::new(script(&[], &[], false), &waker).run(|_lease| {
            let save = std::panic::catch_unwind(|| {
                fastframe_file::write(std::path::Path::new("unwritten"), "{}")
            });
            save.map(drop).map_err(|_| "refused")
        });
        assert_eq!(result, Err("refused"));
    }

    #[test]
    fn a_leaked_window_ends_the_run() {
        let waker = Waker::default();
        let result = Shell::new(script(&[], &[], false), &waker).run(|lease| {
            std::mem::forget(lease.take(&egui::Context::default()));
            Ok::<(), ()>(())
        });
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn the_waker_follows_the_window_and_is_quiet_without_one() {
        let requests = Arc::new(Mutex::new(Vec::new()));
        let ctx = egui::Context::default();
        let seen = Arc::clone(&requests);
        ctx.set_request_repaint_callback(move |info| seen.lock().unwrap().push(info.delay));

        let waker = Waker::default();
        waker.wake();
        waker.wake_after(Duration::from_secs(1));
        assert!(requests.lock().unwrap().is_empty(), "no window, no repaint");

        let mut attached = None;
        Shell::new(script(&[], &[], false), &waker)
            .run(|lease| {
                let _held = lease.take(&ctx);
                attached = Some(format!("{waker:?}"));
                waker.wake_after(Duration::from_secs(1));
                waker.wake();
                Ok::<(), ()>(())
            })
            .unwrap();
        assert_eq!(attached.as_deref(), Some("Waker { attached: true }"));
        assert_eq!(format!("{waker:?}"), "Waker { attached: false }");
        {
            let requests = requests.lock().unwrap();
            assert_eq!(requests.len(), 2);
            // egui subtracts an estimated frame time from the delay.
            assert!(requests[0] > Duration::from_millis(900));
            assert_eq!(requests[1], Duration::ZERO);
        }

        waker.wake();
        assert_eq!(
            requests.lock().unwrap().len(),
            2,
            "detached when the window closed"
        );
    }

    /// A wake from another thread ends the headless sleep at once, however
    /// long the app asked to wait.
    #[test]
    fn a_wake_ends_the_headless_sleep() {
        let waker = Waker::default();
        let other = waker.clone();
        let started = Instant::now();
        let ringer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            other.wake();
        });
        waker.sleep(Duration::from_secs(30));
        assert!(started.elapsed() < Duration::from_secs(10));
        ringer.join().unwrap();
    }

    /// A wake that came before the sleep counts once: that sleep ends at once
    /// and clears it, and the next one lasts its whole timeout.
    #[test]
    fn a_wake_counts_once() {
        let waker = Waker::default();
        waker.wake();
        let started = Instant::now();
        waker.sleep(Duration::from_secs(30));
        assert!(started.elapsed() < Duration::from_secs(10), "already woken");
        let started = Instant::now();
        waker.sleep(Duration::from_millis(50));
        assert!(started.elapsed() >= Duration::from_millis(40), "cleared");
        assert_eq!(*lock(&waker.headless.rest), Rest::default());
    }

    /// A wait asked for by the app sleeps on the waker for real, and the
    /// shell carries on with the next tick after it.
    #[test]
    fn a_long_wait_sleeps_until_the_next_tick() {
        let waker = Waker::default();
        let script = script(
            &[Closed::Hide],
            &[Headless::WaitFor(Duration::from_millis(20)), Headless::Quit],
            false,
        );
        let started = Instant::now();
        Shell::new(script, &waker)
            .run(|lease| {
                let mut held = lease.take(&egui::Context::default());
                held.now = held.closes.remove(0);
                Ok::<(), ()>(())
            })
            .unwrap();
        assert!(started.elapsed() >= Duration::from_millis(15));
        assert_eq!(calls(), ["window_gone", "tick", "tick", "shutdown"]);
    }

    /// A tick's wait follows the soonest repaint it asked for, never
    /// sooner than a tick and never longer than the app allows.
    #[test]
    fn the_wait_is_the_soonest_repaint_within_the_apps_bounds() {
        let second = Duration::from_secs(1);
        // Nothing asked for: `Wait` sleeps its longest.
        assert_eq!(headless_wait(None, Duration::MAX), HEADLESS_SLEEP);
        // A repaint in five seconds is the next tick.
        assert_eq!(headless_wait(None, 5 * second), 5 * second);
        // One asked for at once, or sooner than a tick, waits a tick.
        assert_eq!(headless_wait(None, Duration::ZERO), HEADLESS_TICK);
        assert_eq!(headless_wait(None, HEADLESS_TICK / 2), HEADLESS_TICK);
        // One later than the longest sleep waits the longest sleep.
        assert_eq!(headless_wait(None, 60 * second), HEADLESS_SLEEP);
        // `WaitFor` bounds the wait instead, however short or long.
        assert_eq!(
            headless_wait(Some(Duration::from_millis(20)), 5 * second),
            Duration::from_millis(20)
        );
        assert_eq!(headless_wait(Some(10 * second), 2 * second), 2 * second);
        assert_eq!(headless_wait(Some(120 * second), 60 * second), 60 * second);
        assert_eq!(
            headless_wait(Some(Duration::MAX), Duration::MAX),
            Duration::MAX
        );
    }

    /// What a scripted tick asks of the headless context.
    #[derive(Clone, Copy, Debug)]
    enum Ask {
        Nothing,
        RepaintAfter(Duration),
        RepaintNow,
        Title,
    }

    struct Asking(Vec<Ask>);

    impl Resident for Asking {
        fn closed(&self) -> Closed {
            Closed::Hide
        }
        fn window_gone(&mut self) {}
        fn headless_frame(&mut self, ctx: &egui::Context) -> Headless {
            if self.0.is_empty() {
                return Headless::Quit;
            }
            match self.0.remove(0) {
                Ask::Nothing => {}
                Ask::RepaintAfter(delay) => ctx.request_repaint_after(delay),
                Ask::RepaintNow => ctx.request_repaint(),
                Ask::Title => ctx.send_viewport_cmd(egui::ViewportCommand::Title("Paused".into())),
            }
            Headless::Wait
        }
        fn shutdown(&mut self) {}
    }

    /// How long the shell sleeps after each of `asks`, from its first
    /// headless tick.
    fn sleeps_after(asks: &[Ask]) -> Vec<Duration> {
        let shell = Shell::new(Asking(asks.to_vec()), &Waker::default());
        recording(shell)
            .run(|lease| {
                drop(lease.take(&egui::Context::default()));
                Ok::<(), ()>(())
            })
            .unwrap();
        slept()
    }

    /// The shell reads the wait from the repaints each tick asked egui for,
    /// so an app that returns `Wait` sleeps until its next deadline without
    /// computing one (ZapFast 0c797efb did it by hand).
    #[test]
    fn a_hidden_app_sleeps_until_the_repaint_its_tick_asked_for() {
        let second = Duration::from_secs(1);
        assert_eq!(
            sleeps_after(&[
                // egui repaints a new context's first two passes.
                Ask::Nothing,
                Ask::Nothing,
                Ask::Nothing,
                Ask::RepaintAfter(5 * second),
                Ask::RepaintAfter(5 * 60 * second),
                // egui repaints twice for a repaint asked for at once.
                Ask::RepaintNow,
                Ask::Nothing,
                Ask::Nothing,
                // A viewport command asks for a repaint at once.
                Ask::Title,
            ]),
            [
                HEADLESS_TICK,
                HEADLESS_TICK,
                HEADLESS_SLEEP,
                5 * second,
                HEADLESS_SLEEP,
                HEADLESS_TICK,
                HEADLESS_TICK,
                HEADLESS_SLEEP,
                HEADLESS_TICK,
            ]
        );
    }

    /// The deprecated `idle` is never called: the shell's own sleep serves
    /// AppKit and Windows' messages.
    #[test]
    #[allow(deprecated, reason = "the call apps still make must keep building")]
    fn an_idle_passed_by_an_older_app_is_not_used() {
        let waker = Waker::default();
        let script = script(&[Closed::Hide], &[Headless::Wait, Headless::Quit], false);
        let shell = Shell::new(script, &waker).idle(|_| panic!("idle is not used"));
        assert_eq!(run(shell, |_| {}), 1);
        assert_eq!(slept(), [HEADLESS_TICK]);
    }

    /// When the sleep ends: a wake, a `wake_after` come due, or its own end,
    /// whichever is first.
    #[test]
    fn a_rest_ends_at_a_wake_or_the_soonest_deadline() {
        let now = Instant::now();
        let second = Duration::from_secs(1);
        let quiet = Rest::default();
        assert_eq!(quiet.left(30 * second, now), Some(30 * second));
        assert_eq!(quiet.left(Duration::ZERO, now), None, "the timeout ran out");
        let woken = Rest {
            woken: true,
            due: None,
        };
        assert_eq!(woken.left(30 * second, now), None);
        let due = Rest {
            woken: false,
            due: Some(now + 2 * second),
        };
        assert_eq!(due.left(30 * second, now), Some(2 * second));
        assert_eq!(due.left(second, now), Some(second), "the timeout is sooner");
        assert_eq!(due.left(30 * second, now + 3 * second), None, "already due");
    }

    /// A `wake_after` while there is no window ends the headless sleep once
    /// it is due, then is forgotten. ZapFast's media hold asks for one from
    /// a tick, which did nothing while the app sat in the tray.
    #[test]
    fn a_wake_after_without_a_window_ends_the_sleep_when_due() {
        let waker = Waker::default();
        waker.wake_after(Duration::from_secs(60));
        waker.wake_after(Duration::from_millis(30));
        let started = Instant::now();
        waker.sleep(Duration::from_secs(30));
        let slept = started.elapsed();
        assert!(slept >= Duration::from_millis(25), "{slept:?}");
        assert!(slept < Duration::from_secs(10), "{slept:?}");
        assert_eq!(*lock(&waker.headless.rest), Rest::default(), "forgotten");

        // From another thread, during a sleep.
        let other = waker.clone();
        let started = Instant::now();
        let ringer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            other.wake_after(Duration::from_millis(20));
        });
        waker.sleep(Duration::from_secs(30));
        assert!(started.elapsed() < Duration::from_secs(10));
        ringer.join().unwrap();
    }
}
