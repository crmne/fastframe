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
//! anything, as a window would see them at once.

// The Objective-C runtime is FFI, and `define_class!` expands to unsafe code.
#![allow(unsafe_code)]

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AnyThread, MainThreadMarker, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSMenuDidSendActionNotification,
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
}

/// A stop is on its way to the main thread, so a burst of wakes sends one.
static STOP_SENT: AtomicBool = AtomicBool::new(false);

/// A menu item was chosen while the loop ran.
static MENU_CHOSEN: AtomicBool = AtomicBool::new(false);

define_class!(
    /// Ends a headless `-[NSApplication run]`: at the end of its time, for a
    /// wake sent from another thread, or for a chosen menu item.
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

        #[unsafe(method(menuChosen:))]
        fn menu_chosen(&self, _notification: Option<&AnyObject>) {
            if PUMPING.get() {
                MENU_CHOSEN.store(true, Ordering::SeqCst);
                stop_pumping();
            }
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
/// [`interrupt`] or a chosen menu item ends it. Returns whether a menu item
/// was chosen. Does nothing off the main thread.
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
    observe_menus(stop);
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
    MENU_CHOSEN.swap(false, Ordering::SeqCst)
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

/// Hears every menu item chosen anywhere in the app, once.
fn observe_menus(stop: &Stop) {
    thread_local! {
        static OBSERVING: Cell<bool> = const { Cell::new(false) };
    }
    if OBSERVING.replace(true) {
        return;
    }
    // SAFETY: `menuChosen:` is defined on `Stop` and takes the notification;
    // `stop` lives for the process, so the center never holds a dangling
    // observer; the name is an extern static AppKit defines.
    unsafe {
        NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
            stop,
            sel!(menuChosen:),
            Some(NSMenuDidSendActionNotification),
            None,
        );
    }
}
