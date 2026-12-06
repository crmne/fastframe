//! macOS: the headless sleep runs AppKit's event loop, so the menu-bar item,
//! the Dock and the app menus answer while no window exists, and a wake from
//! any thread ends it at once.
//!
//! AppKit only serves a status item, a Dock click or a menu while its event
//! loop runs on the main thread. The loop used to run in 150 ms slices, with
//! the waker read between them, because nothing could cut a slice short: a
//! hidden app woke 400 times a minute to find nothing to do. Here a wake asks
//! the main thread to stop the loop instead, and a menu item chosen while the
//! app is hidden (the app menu, the Dock menu, a status item's menu) counts as
//! a wake: apps queue those clicks for their next frame, often without waking
//! anything.
//!
//! A window does not see them at once either: its loop sleeps until something
//! asks it for a frame, and a menu item's action asks nothing, so a queued
//! click waited for the next repaint (2 s in a check on macOS 27). With a
//! window open, a chosen menu item repaints it instead, so the next frame
//! reads the click.
//!
//! So does a request to quit, however it comes: Command-Q and the app menu's
//! Quit, the Dock's Quit, Activity Monitor's Quit, and a logout, restart or
//! shut down (the last four arrive as the quit Apple Event). AppKit asks the
//! application delegate about each with `applicationShouldTerminate:`.
//! winit's delegate (with its `macos-quit-as-close` feature, as the apps
//! build it) keeps the request for the app to take with `take_quit_request`
//! in its next tick and cancels, and nothing woke that tick, so a hidden app
//! quit up to `HEADLESS_SLEEP` later and looked frozen meanwhile. The shell
//! wraps the delegate's answer and ends the sleep when it cancels, so the
//! tick that follows takes the request (65 ms after the Dock's Quit in a
//! macOS VM, against 30.7 s before). Wrapping `-[NSApplication terminate:]`
//! instead does not work: the quit Apple Event reaches the delegate without
//! going through it. A delegate that does not cancel (winit without that
//! feature, or none yet) lets AppKit end the process at once, as before. A
//! logout also posts `NSWorkspaceWillPowerOffNotification` first, which ends
//! the sleep too.
//!
//! A quit sent as an Apple Event (the Dock's, Activity Monitor's, `tell
//! application "X" to quit`, a logout) has a sender waiting for the answer.
//! The winit fork keeps that sender waiting rather than answering "User
//! canceled" with the delegate's cancel; exiting answers success, and the
//! shell declines what the app took but did not quit for (see the crate
//! README).

// The Objective-C runtime is FFI, and `define_class!` expands to unsafe code.
#![allow(unsafe_code)]

use std::cell::{Cell, RefCell};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, MethodImplementation, NSObject, Sel};
use objc2::{AnyThread, MainThreadMarker, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSMenuDidSendActionNotification,
    NSWorkspace, NSWorkspaceWillPowerOffNotification,
};
use objc2_foundation::{
    NSArray, NSDefaultRunLoopMode, NSNotificationCenter, NSObjectNSDelayedPerforming,
    NSObjectNSThreadPerformAdditions, NSPoint,
};

/// The longest one run of AppKit's loop lasts. The sleep runs it again for
/// whatever is left, so this only keeps the timer's delay a sane number when
/// the shell sleeps with no end.
const LONGEST_RUN: Duration = Duration::from_secs(3600);

thread_local! {
    /// Whether the headless sleep is running AppKit's loop: a stop that
    /// arrives at any other time, such as during a window's own loop, does
    /// nothing.
    static PUMPING: Cell<bool> = const { Cell::new(false) };

    /// The running shell's waker, which repaints its window when a menu item
    /// is chosen while one is open.
    static WATCHED: RefCell<Option<crate::Waker>> = const { RefCell::new(None) };
}

/// A stop is on its way to the main thread, so a burst of wakes sends one.
static STOP_SENT: AtomicBool = AtomicBool::new(false);

/// The app was asked to act while the loop ran: a menu item was chosen, or
/// it was asked to quit.
static ASKED: AtomicBool = AtomicBool::new(false);

define_class!(
    /// Ends a headless `-[NSApplication run]`: at the end of its time, for a
    /// wake sent from another thread, or when the app is asked to act (a
    /// chosen menu item, a logout).
    #[unsafe(super(NSObject))]
    #[name = "FastframeShellHeadlessStop"]
    struct Stop;

    impl Stop {
        #[unsafe(method(timeUp:))]
        fn time_up(&self, _sender: Option<&AnyObject>) {
            stop_pumping();
        }

        #[unsafe(method(woken:))]
        fn woken(&self, _sender: Option<&AnyObject>) {
            STOP_SENT.store(false, Ordering::SeqCst);
            stop_pumping();
        }

        #[unsafe(method(asked:))]
        fn asked(&self, _notification: Option<&AnyObject>) {
            stop_asked();
        }

        #[unsafe(method(chosen:))]
        fn chosen(&self, _notification: Option<&AnyObject>) {
            WATCHED.with_borrow(|waker| menu_chosen(waker.as_ref()));
        }
    }
);

// SAFETY: `Stop` has no state. Its methods run where AppKit sends them, on
// the main thread, and touch AppKit only after checking that they are there;
// other threads only ask the main thread to call them.
unsafe impl Send for Stop {}
// SAFETY: as above.
unsafe impl Sync for Stop {}

/// The one `Stop`, made on first use and kept for the process: the menu
/// notification observes with it, and wakes from any thread send to it.
fn stop() -> &'static Stop {
    static STOP: OnceLock<Retained<Stop>> = OnceLock::new();
    STOP.get_or_init(|| {
        let this = Stop::alloc().set_ivars(());
        // SAFETY: `NSObject`'s designated initializer, called once.
        unsafe { msg_send![super(this), init] }
    })
}

/// A menu item was chosen anywhere in the app. The app may have queued it
/// for its next frame: a headless app wakes, and an open window repaints.
fn menu_chosen(waker: Option<&crate::Waker>) {
    if PUMPING.get() {
        stop_asked();
    } else if let Some(ctx) = waker.and_then(crate::Waker::context) {
        ctx.request_repaint();
    }
}

/// Starts hearing chosen menu items and a coming logout for the shell whose
/// waker this is, so a menu item chosen while its window is open repaints
/// it. Does nothing off the main thread, where no menu runs.
pub(crate) fn watch(waker: &crate::Waker) {
    if MainThreadMarker::new().is_none() {
        return;
    }
    WATCHED.set(Some(waker.clone()));
    observe(stop());
}

/// Stops the headless loop, if it is the one running, as a wake: the app was
/// asked to act.
fn stop_asked() {
    if PUMPING.get() {
        ASKED.store(true, Ordering::SeqCst);
        stop_pumping();
    }
}

/// Stops the headless loop if it is the one running.
fn stop_pumping() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    if !PUMPING.get() {
        return;
    }
    let app = NSApplication::sharedApplication(mtm);
    app.stop(None);
    // `stop:` takes effect after the next event, and a timer or a performed
    // selector is not one, so post a no-op event for `run` to return on.
    if let Some(event) =
        NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::ApplicationDefined,
            NSPoint::new(0.0, 0.0),
            NSEventModifierFlags::empty(),
            0.0,
            0,
            None,
            0,
            0,
            0,
        )
    {
        app.postEvent_atStart(&event, true);
    }
}

/// Whether this is the main thread, the only one that runs AppKit's loop.
/// The shell's tests run elsewhere and sleep on the condition variable.
pub(crate) fn on_main_thread() -> bool {
    MainThreadMarker::new().is_some()
}

/// Runs AppKit's event loop on the main thread for up to `timeout`, until
/// [`interrupt`], a chosen menu item or a request to quit ends it. Returns
/// whether the app was asked to act (a menu item, a quit, a logout), which
/// the shell takes as a wake. Does nothing off the main thread.
///
/// `-[NSApplication run]` catches an Objective-C exception raised while an
/// event is handled and reports it, as it does while a window is open. A
/// hand-written `nextEventMatchingMask:`/`sendEvent:` loop let such an
/// exception unwind into Rust, which aborts the process (ZapFast #199,
/// 655509b).
pub(crate) fn pump(timeout: Duration) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let app = NSApplication::sharedApplication(mtm);
    let stop = stop();
    observe(stop);
    wrap_should_terminate(mtm);
    // SAFETY: `timeUp:` is defined on `Stop` and accepts a nil sender.
    unsafe {
        stop.performSelector_withObject_afterDelay(
            sel!(timeUp:),
            None,
            timeout.min(LONGEST_RUN).as_secs_f64(),
        );
    }
    PUMPING.set(true);
    app.run();
    PUMPING.set(false);
    // A wake may end the run before its time: the timer must not stop the
    // next window's loop (it would do nothing, as `PUMPING` is false, but
    // there is no reason to leave it).
    // SAFETY: `stop` is the target the request was scheduled on.
    unsafe { NSObject::cancelPreviousPerformRequestsWithTarget(stop) };
    ASKED.swap(false, Ordering::SeqCst)
}

/// Asks the headless loop to end, from any thread. On the main thread it
/// stops a running loop at once, and otherwise does nothing: that thread is
/// not asleep, and reads the waker before it next runs the loop.
pub(crate) fn interrupt() {
    if MainThreadMarker::new().is_some() {
        stop_pumping();
        return;
    }
    if STOP_SENT.swap(true, Ordering::SeqCst) {
        return;
    }
    // Only in the default mode, the one the headless loop runs in: a stop
    // sent while a menu is open waits until it closes, rather than ending
    // the menu's tracking.
    // SAFETY: an extern static AppKit defines, read once.
    let modes = NSArray::from_slice(&[unsafe { NSDefaultRunLoopMode }]);
    // SAFETY: `woken:` is defined on `Stop` and accepts a nil argument; the
    // perform is queued on the main thread and never waited for.
    unsafe {
        stop().performSelectorOnMainThread_withObject_waitUntilDone_modes(
            sel!(woken:),
            None,
            false,
            Some(&modes),
        );
    }
}

/// Hears every menu item chosen anywhere in the app, and a coming logout,
/// restart or shut down, once.
fn observe(stop: &Stop) {
    thread_local! {
        static OBSERVING: Cell<bool> = const { Cell::new(false) };
    }
    if OBSERVING.replace(true) {
        return;
    }
    // SAFETY: `chosen:` and `asked:` are defined on `Stop` and take the
    // notification; `stop` lives for the process, so neither center ever
    // holds a dangling observer; the names are extern statics AppKit defines.
    // The power-off notification is posted on the workspace's own center
    // only.
    unsafe {
        NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
            stop,
            sel!(chosen:),
            Some(NSMenuDidSendActionNotification),
            None,
        );
        NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .addObserver_selector_name_object(
                stop,
                sel!(asked:),
                Some(NSWorkspaceWillPowerOffNotification),
                None,
            );
    }
}

/// The delegate's own `applicationShouldTerminate:`, which the shell's
/// wrapper calls first.
static SHOULD_TERMINATE: OnceLock<Imp> = OnceLock::new();

/// The delegate's `applicationShouldTerminate:` while the shell's wrapper is
/// in place: the delegate's own answer, then a wake when it cancelled.
extern "C-unwind" fn should_terminate(
    delegate: *mut AnyObject,
    selector: Sel,
    app: *mut AnyObject,
) -> usize {
    let Some(original) = SHOULD_TERMINATE.get() else {
        return NS_TERMINATE_NOW;
    };
    // SAFETY: `original` is the delegate's implementation, whose signature
    // this one matches, called with the arguments it was sent.
    let reply = unsafe {
        let original: extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize =
            std::mem::transmute(*original);
        original(delegate, selector, app)
    };
    // `NSTerminateCancel`: the app keeps running, and winit keeps the request
    // for `take_quit_request`, which the tick that follows takes. Only while
    // the headless loop runs: a window's own loop hears it through winit.
    if reply == NS_TERMINATE_CANCEL {
        stop_asked();
    }
    reply
}

/// `NSApplicationTerminateReply`'s values the wrapper reads.
const NS_TERMINATE_CANCEL: usize = 0;
const NS_TERMINATE_NOW: usize = 1;

/// Wraps the application delegate's `applicationShouldTerminate:`, once it
/// has one. winit installs its delegate with the first window, so a hidden
/// start wraps it at the first headless sleep after that window.
fn wrap_should_terminate(mtm: MainThreadMarker) {
    if SHOULD_TERMINATE.get().is_some() {
        return;
    }
    let Some(delegate) = NSApplication::sharedApplication(mtm).delegate() else {
        return;
    };
    let delegate: &AnyObject = AsRef::<AnyObject>::as_ref(&*delegate);
    wrap_should_terminate_on(delegate.class());
}

/// Wraps `class`'s `applicationShouldTerminate:`, unless a class already has
/// the wrapper: the delegate's in [`wrap_should_terminate`], a stand-in in
/// the tests. A class without one answers nothing, and AppKit terminates.
fn wrap_should_terminate_on(class: &AnyClass) {
    if SHOULD_TERMINATE.get().is_some() {
        return;
    }
    let Some(method) = class.instance_method(sel!(applicationShouldTerminate:)) else {
        return;
    };
    let wrapper: extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize =
        should_terminate;
    // Kept before the wrapper is in place, so it never runs without it.
    let _ = SHOULD_TERMINATE.set(method.implementation());
    // SAFETY: the wrapper's signature matches `applicationShouldTerminate:`
    // (`Q@:@`), and it calls the implementation it replaces.
    unsafe { method.set_implementation(wrapper.__imp()) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::ClassType;
    use objc2::runtime::ClassBuilder;
    use std::sync::atomic::AtomicUsize;

    static ASKED_DELEGATE: AtomicUsize = AtomicUsize::new(0);
    static REPLY: AtomicUsize = AtomicUsize::new(NS_TERMINATE_CANCEL);

    /// A delegate like winit's with `macos-quit-as-close`: it keeps the
    /// request and cancels (or answers what `REPLY` holds).
    extern "C-unwind" fn delegate_should_terminate(
        _: *mut AnyObject,
        _: Sel,
        _: *mut AnyObject,
    ) -> usize {
        ASKED_DELEGATE.fetch_add(1, Ordering::SeqCst);
        REPLY.load(Ordering::SeqCst)
    }

    /// Every quit (Command-Q, the Dock, Activity Monitor, a logout) asks the
    /// delegate. Wrapped, the delegate still answers, and when it cancels
    /// while the headless loop runs, the sleep ends, so the next tick takes
    /// the request at once rather than up to 30 s later.
    #[test]
    fn a_cancelled_quit_while_hidden_ends_the_sleep() {
        let mut builder = ClassBuilder::new(c"FastframeShellDelegateTest", NSObject::class())
            .expect("unique test class");
        // SAFETY: the implementation matches the selector's signature.
        unsafe {
            builder.add_method(
                sel!(applicationShouldTerminate:),
                delegate_should_terminate as extern "C-unwind" fn(_, _, _) -> _,
            );
        }
        let class = builder.register();
        wrap_should_terminate_on(class);
        // SAFETY: `new` on a plain `NSObject` subclass.
        let delegate: Retained<NSObject> = unsafe { msg_send![class, new] };
        let ask = |delegate: &NSObject| -> usize {
            // SAFETY: the selector takes an object (nil here) and returns
            // an `NSUInteger`.
            unsafe {
                msg_send![delegate, applicationShouldTerminate: std::ptr::null::<AnyObject>()]
            }
        };

        // A window's own loop: the delegate answers, nothing else happens.
        assert_eq!(ask(&delegate), NS_TERMINATE_CANCEL);
        assert_eq!(ASKED_DELEGATE.load(Ordering::SeqCst), 1);
        assert!(!ASKED.swap(false, Ordering::SeqCst));

        // The headless sleep: the same answer, and the sleep is told to end.
        PUMPING.set(true);
        assert_eq!(ask(&delegate), NS_TERMINATE_CANCEL);
        assert_eq!(ASKED_DELEGATE.load(Ordering::SeqCst), 2);
        assert!(
            ASKED.swap(false, Ordering::SeqCst),
            "the quit wakes the app"
        );

        // A delegate that lets the app terminate: AppKit ends the process.
        REPLY.store(NS_TERMINATE_NOW, Ordering::SeqCst);
        assert_eq!(ask(&delegate), NS_TERMINATE_NOW);
        assert!(!ASKED.swap(false, Ordering::SeqCst));
        PUMPING.set(false);

        // Wrapped once: a second wrap would call the wrapper from itself.
        wrap_should_terminate_on(class);
        REPLY.store(NS_TERMINATE_CANCEL, Ordering::SeqCst);
        assert_eq!(ask(&delegate), NS_TERMINATE_CANCEL);
        assert_eq!(ASKED_DELEGATE.load(Ordering::SeqCst), 4);
    }

    /// An app menu or Dock menu item's action only queues the click for the
    /// app's next frame. With a window open, the notification AppKit posts
    /// after the action repaints that window, so the click is read within a
    /// frame rather than at the next repaint. The notification is sent to
    /// the observer as AppKit sends it, without a menu.
    #[test]
    fn a_menu_item_chosen_with_a_window_open_repaints_it() {
        use std::sync::{Arc, Mutex};

        let requests = Arc::new(Mutex::new(Vec::new()));
        let ctx = egui::Context::default();
        let seen = Arc::clone(&requests);
        ctx.set_request_repaint_callback(move |info| seen.lock().unwrap().push(info.delay));
        let choose = || {
            // SAFETY: `chosen:` is defined on `Stop` and accepts a nil
            // notification.
            let _: () = unsafe { msg_send![stop(), chosen: std::ptr::null::<AnyObject>()] };
        };

        // No shell watches: nothing to repaint.
        choose();
        let waker = crate::Waker::default();
        WATCHED.set(Some(waker.clone()));
        // A shell with no window: nothing to repaint (the headless loop is
        // not running on this thread either).
        choose();
        assert!(requests.lock().unwrap().is_empty());

        waker.attach(&ctx);
        choose();
        assert_eq!(*requests.lock().unwrap(), [Duration::ZERO]);

        waker.detach();
        choose();
        assert_eq!(requests.lock().unwrap().len(), 1, "the window is gone");
        WATCHED.set(None);
    }
}
