//! The macOS menu-bar item, the Dock reopen handler, and the headless AppKit
//! pump.
//!
//! AppKit allows status items on the main thread only, and only while its
//! event loop runs, so the item is made with the first window, and [`pump`]
//! runs the loop while no window exists.

// The Objective-C runtime is FFI, and `define_class!` expands to unsafe code.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::CString;
use std::time::Duration;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, MethodImplementation, NSObject, Sel};
use objc2::{Encode, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType};
use objc2_foundation::{NSObjectNSDelayedPerforming, NSPoint};

use crate::native::Item;
use crate::{Config, EntryUpdate, Event, Look, MenuIcon, Router};

thread_local! {
    /// The status item, which only the main thread may touch.
    static ITEM: RefCell<Option<Item>> = const { RefCell::new(None) };
    /// Where a Dock click asks for the window.
    static REOPEN: RefCell<Option<Router>> = const { RefCell::new(None) };
}

pub(crate) struct Host {
    /// What the item needs, until the first window lets it be made.
    pending: Option<(Config, Router)>,
    /// A tooltip set before the item was made.
    pending_tooltip: Option<String>,
    /// The icon to make the item with, kept up to date before it exists.
    look: Look,
}

impl Host {
    /// Keeps the settings until AppKit runs with the first window.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the same signature as the other platforms' hosts"
    )]
    pub(crate) fn start(config: Config, router: Router) -> Result<Self, String> {
        Ok(Self {
            look: Look::new(&config),
            pending: Some((config, router)),
            pending_tooltip: None,
        })
    }

    pub(crate) fn set_label(&mut self, id: &str, label: String) {
        if let Some((config, _)) = &mut self.pending {
            crate::set_label(&mut config.menu, id, label);
            return;
        }
        ITEM.with(|slot| {
            if let Some(item) = slot.borrow().as_ref() {
                item.set_label(id, &label);
            }
        });
    }

    pub(crate) fn set_visible(&mut self, id: &str, visible: bool) {
        if let Some((config, _)) = &mut self.pending {
            crate::set_visible(&mut config.menu, id, visible);
            return;
        }
        ITEM.with(|slot| {
            if let Some(item) = slot.borrow_mut().as_mut() {
                item.set_visible(id, visible);
            }
        });
    }

    pub(crate) fn set_enabled(&mut self, id: &str, enabled: bool) {
        if let Some((config, _)) = &mut self.pending {
            crate::set_enabled(&mut config.menu, id, enabled);
            return;
        }
        with_item(|item| item.set_enabled(id, enabled));
    }

    pub(crate) fn set_menu_icon(&mut self, id: &str, icon: Option<MenuIcon>) {
        if let Some((config, _)) = &mut self.pending {
            crate::set_menu_icon(&mut config.menu, id, icon);
            return;
        }
        ITEM.with(|slot| {
            if let Some(item) = slot.borrow_mut().as_mut() {
                item.set_menu_icon(id, icon);
            }
        });
    }

    /// One pass: the pending menu before the item exists, or the native
    /// entries after.
    pub(crate) fn update_entries(&mut self, updates: &[EntryUpdate]) {
        if let Some((config, _)) = &mut self.pending {
            crate::apply_entry_updates(&mut config.menu, updates);
            return;
        }
        ITEM.with(|slot| {
            if let Some(item) = slot.borrow_mut().as_mut() {
                item.update_entries(updates);
            }
        });
    }

    pub(crate) fn set_look(&mut self, look: Look) {
        self.look = look;
        if self.pending.is_none() {
            with_item(|item| item.set_look(look));
        }
    }

    pub(crate) fn set_tooltip(&mut self, text: String) {
        if self.pending.is_some() {
            self.pending_tooltip = Some(text);
            return;
        }
        with_item(|item| item.set_tooltip(&text));
    }

    /// Makes the item if it does not exist yet, without activating the app.
    pub(crate) fn create_item(&mut self) {
        if let Some((config, router)) = self.pending.take() {
            create(&config, self.look, router);
            if let Some(text) = self.pending_tooltip.take() {
                with_item(|item| item.set_tooltip(&text));
            }
        }
    }

    /// Makes the item if this is the first window, and brings the app
    /// forward.
    pub(crate) fn attach(&mut self) {
        self.create_item();
        if ITEM.with(|slot| slot.borrow().is_some()) {
            // A hidden start can make the item before winit installs its
            // delegate. Retry once the first window has made it available.
            if let Some(mtm) = MainThreadMarker::new() {
                install_reopen_handler(&NSApplication::sharedApplication(mtm));
            }
            activate();
        }
    }
}

/// Sends Dock clicks to `router`, for an app with no menu-bar item.
pub(crate) fn attach_dock(router: &Router) {
    let Some(mtm) = MainThreadMarker::new() else {
        log::warn!("the Dock reopen handler can only be installed on the main thread");
        return;
    };
    REOPEN.with(|slot| *slot.borrow_mut() = Some(router.clone()));
    install_reopen_handler(&NSApplication::sharedApplication(mtm));
}

/// Acts on the item, once it exists.
fn with_item(act: impl FnOnce(&Item)) {
    ITEM.with(|slot| {
        if let Some(item) = slot.borrow().as_ref() {
            act(item);
        }
    });
}

/// Makes the item, once, on the main thread.
fn create(config: &Config, look: Look, router: Router) {
    let Some(mtm) = MainThreadMarker::new() else {
        log::warn!("the status item can only be made on the main thread");
        return;
    };
    REOPEN.with(|slot| *slot.borrow_mut() = Some(router.clone()));
    install_reopen_handler(&NSApplication::sharedApplication(mtm));
    match crate::native::build(config, look, router) {
        Ok(item) => ITEM.with(|slot| *slot.borrow_mut() = Some(item)),
        Err(error) => log::info!("no status item: {error}"),
    }
}

fn activate() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    #[allow(deprecated, reason = "its replacement needs macOS 14")]
    app.activateIgnoringOtherApps(true);
}

/// A Dock click, asking for the app back.
///
/// `has_visible_windows` is not the question it sounds like: a window
/// sitting in the Dock counts as visible, which is exactly the case that
/// needs help, so the flag is not consulted (Spotifast ec75951). Asking for
/// a window that is already up costs a focus and nothing else. The wake
/// matters too: a minimized window draws no frames, so without one nobody
/// would read the event.
fn request_reopen(_has_visible_windows: bool) -> Bool {
    REOPEN.with(|slot| {
        if let Some(router) = slot.borrow().as_ref() {
            router.send(Event::Show);
        }
    });
    Bool::YES
}

extern "C-unwind" fn application_should_handle_reopen(
    _delegate: *mut AnyObject,
    _selector: Sel,
    _application: *mut NSApplication,
    has_visible_windows: Bool,
) -> Bool {
    request_reopen(has_visible_windows.as_bool())
}

/// Adds `applicationShouldHandleReopen:hasVisibleWindows:` to winit's
/// application delegate, unless it already answers it.
fn install_reopen_handler(app: &NSApplication) {
    let Some(delegate) = app.delegate() else {
        log::warn!("the macOS application delegate is unavailable");
        return;
    };
    let delegate: &AnyObject = AsRef::<AnyObject>::as_ref(&*delegate);
    let class = delegate.class();
    install_reopen_handler_on_class(class);
}

fn install_reopen_handler_on_class(class: &AnyClass) {
    let selector = sel!(applicationShouldHandleReopen:hasVisibleWindows:);
    if class.responds_to(selector) {
        return;
    }
    let implementation: extern "C-unwind" fn(
        *mut AnyObject,
        Sel,
        *mut NSApplication,
        Bool,
    ) -> Bool = application_should_handle_reopen;
    let Ok(types) = CString::new(format!("{}@:@{}", Bool::ENCODING, Bool::ENCODING)) else {
        return;
    };
    // SAFETY: the implementation's signature matches the type encoding, and
    // the selector is not yet on the class, so nothing is replaced.
    let installed = unsafe {
        objc2::ffi::class_addMethod(
            std::ptr::from_ref::<AnyClass>(class).cast_mut(),
            selector,
            implementation.__imp(),
            types.as_ptr(),
        )
    };
    if !installed.as_bool() {
        log::warn!("the macOS Dock reopen handler could not be installed");
    }
}

define_class!(
    /// Ends a headless `-[NSApplication run]` when its time slice is over.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "FastframeTrayHeadlessStop"]
    struct HeadlessStop;

    impl HeadlessStop {
        #[unsafe(method(stopRun:))]
        fn stop_run(&self, _sender: Option<&AnyObject>) {
            let app = NSApplication::sharedApplication(self.mtm());
            app.stop(None);
            // `stop:` takes effect after the next event, and a timer is not
            // one, so post a no-op event for `run` to return on.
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
    }
);

impl HeadlessStop {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: `NSObject`'s designated initializer, called once.
        unsafe { msg_send![super(this), init] }
    }
}

/// Runs AppKit's event loop for `duration` while no window exists.
///
/// `-[NSApplication run]` catches an Objective-C exception raised while an
/// event is handled and reports it, as it does while a window is open. A
/// hand-written `nextEventMatchingMask:`/`sendEvent:` loop let such an
/// exception unwind into Rust, which aborts the process (ZapFast #199,
/// 655509b).
pub(crate) fn pump(duration: Duration) {
    let Some(mtm) = MainThreadMarker::new() else {
        std::thread::sleep(duration);
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    let stop = HeadlessStop::new(mtm);
    // SAFETY: `stopRun:` is defined above and accepts a nil sender.
    unsafe {
        stop.performSelector_withObject_afterDelay(sel!(stopRun:), None, duration.as_secs_f64());
    }
    app.run();
    // Another `stop:` may end the run early; a leftover request must not stop
    // the next window's event loop.
    // SAFETY: `stop` is the target the request was scheduled on.
    unsafe { NSObject::cancelPreviousPerformRequestsWithTarget(&stop) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::ClassType;
    use objc2::runtime::ClassBuilder;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn a_delegate_created_later_gets_one_reopen_handler() {
        let class = ClassBuilder::new(c"FastframeLateDelegateTest", NSObject::class())
            .expect("unique test class")
            .register();
        let selector = sel!(applicationShouldHandleReopen:hasVisibleWindows:);
        assert!(!class.responds_to(selector));
        install_reopen_handler_on_class(class);
        let installed = class
            .instance_method(selector)
            .expect("reopen handler")
            .implementation();
        install_reopen_handler_on_class(class);
        assert_eq!(
            class
                .instance_method(selector)
                .expect("reopen handler")
                .implementation() as *const (),
            installed as *const (),
            "attaching a later window must keep the existing handler"
        );
    }

    #[test]
    fn an_apps_own_reopen_handler_is_preserved() {
        extern "C-unwind" fn own_handler(
            _delegate: &AnyObject,
            _selector: Sel,
            _application: *mut NSApplication,
            _visible: Bool,
        ) -> Bool {
            Bool::NO
        }
        let mut builder = ClassBuilder::new(c"FastframeOwnDelegateTest", NSObject::class())
            .expect("unique test class");
        let selector = sel!(applicationShouldHandleReopen:hasVisibleWindows:);
        // SAFETY: the implementation matches the native selector's signature.
        unsafe {
            builder.add_method(
                selector,
                own_handler as extern "C-unwind" fn(_, _, _, _) -> _,
            );
        }
        let class = builder.register();
        install_reopen_handler_on_class(class);
        assert_eq!(
            class
                .instance_method(selector)
                .expect("own handler")
                .implementation() as *const (),
            own_handler as *const (),
        );
    }

    /// A Dock click asks for the window whatever AppKit says about visible
    /// ones, and wakes the app so a minimized window reads it.
    #[test]
    fn a_dock_click_asks_for_the_window_and_for_a_frame() {
        let (sender, events) = std::sync::mpsc::channel();
        let woken = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&woken);
        let router = Router::new(
            sender,
            Arc::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            }),
            &[],
        );
        REOPEN.with(|slot| *slot.borrow_mut() = Some(router));

        assert!(request_reopen(true).as_bool());
        assert_eq!(
            events.try_recv(),
            Ok(Event::Show),
            "a window in the Dock reports as visible"
        );
        assert_eq!(woken.load(Ordering::SeqCst), 1);

        assert!(request_reopen(false).as_bool());
        assert_eq!(events.try_recv(), Ok(Event::Show));
        assert_eq!(woken.load(Ordering::SeqCst), 2);
        REOPEN.with(|slot| *slot.borrow_mut() = None);
    }

    /// An app with no menu-bar item hears Dock clicks through a `Dock`.
    #[test]
    fn a_dock_without_an_item_hears_dock_clicks() {
        let woken = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&woken);
        let dock = crate::Dock::spawn(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        });
        REOPEN.with(|slot| *slot.borrow_mut() = Some(dock.router.clone()));
        assert!(request_reopen(false).as_bool());
        assert_eq!(dock.events(), vec![Event::Show]);
        assert_eq!(woken.load(Ordering::SeqCst), 1);
        assert!(dock.events().is_empty());
        REOPEN.with(|slot| *slot.borrow_mut() = None);
    }

    #[test]
    fn labels_set_before_the_item_exists_are_kept_for_it() {
        let (sender, _events) = std::sync::mpsc::channel();
        let menu = vec![crate::MenuItem::action("play", "Play")];
        let router = Router::new(sender, Arc::new(|| {}), &menu);
        let config = Config {
            id: "spotifast",
            title: "Spotifast".into(),
            icon: |size| vec![0; size * size * 4],
            template_icon: None,
            themed_icon: true,
            menu,
        };
        let mut host = Host::start(config, router).unwrap();
        host.set_label("play", "Pause".into());
        host.set_visible("play", false);
        host.set_enabled("play", false);
        host.set_tooltip("Spotifast\nPaused".into());
        let mut look = host.look;
        look.colour = crate::IconColour::Black;
        host.set_look(look);
        assert_eq!(host.look.colour, crate::IconColour::Black);
        {
            let (config, _) = host.pending.as_ref().unwrap();
            assert_eq!(
                config.menu[0],
                crate::MenuItem::action("play", "Pause")
                    .visible(false)
                    .enabled(false)
            );
        }
        let icon = crate::MenuIcon::from_rgba(vec![1, 2, 3, 4], 1, 1).expect("1 by 1");
        host.update_entries(&[
            crate::EntryUpdate::Label("play", "Resume".into()),
            crate::EntryUpdate::Visible("play", true),
            crate::EntryUpdate::Icon("play", Some(icon.clone())),
            crate::EntryUpdate::Label("missing", "Nope".into()),
        ]);
        let (config, _) = host.pending.as_ref().unwrap();
        assert_eq!(
            config.menu[0],
            crate::MenuItem::action("play", "Resume")
                .enabled(false)
                .icon(icon)
        );
        assert_eq!(host.pending_tooltip.as_deref(), Some("Spotifast\nPaused"));
    }
}
