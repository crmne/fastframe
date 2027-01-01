//! macOS: Low Power Mode, the network's reach, sleep and wake, and App Nap
//! activities.
//!
//! - `NSProcessInfo.isLowPowerModeEnabled` is read when the app asks for
//!   the conditions rather than followed through its notification: one
//!   message send, and no observer object to keep.
//! - SCNetworkReachability follows whether the internet can be reached, on
//!   the main dispatch queue, which the app's event loop runs.
//! - An activity from `beginActivityWithOptions:reason:` keeps work the
//!   user is waiting for out of App Nap, and another with idle system sleep
//!   disabled keeps the Mac awake.
//! - `IORegisterForSystemPower` reports sleep and wake on a dispatch queue of
//!   our own, so the sleep can wait there for the app's answer. NSWorkspace's
//!   notifications come on the main thread, which the app's logic pass needs.
//!
//! <https://developer.apple.com/documentation/foundation/processinfo/islowpowermodeenabled>
//! <https://developer.apple.com/documentation/systemconfiguration/scnetworkreachability-g7d>
//! <https://developer.apple.com/library/archive/qa/qa1340/_index.html>

// IOKit, SystemConfiguration and the activity's end are FFI.
#![allow(unsafe_code)]

use std::ffi::{c_char, c_void};
use std::sync::Arc;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::sel;
use objc2_foundation::{NSActivityOptions, NSObjectProtocol, NSProcessInfo, NSString};

use crate::map::reachable;
use crate::{Event, SUSPEND_ACK, Shared};

/// The reachability watch, for as long as the `Power` lives. Low Power Mode
/// needs nothing registered: [`read_low_power`] reads it.
pub(crate) struct Reader {
    _reachability: Option<Reachability>,
    _sleep: Option<SleepWatch>,
}

impl Reader {
    pub(crate) fn start(shared: Arc<Shared>) -> Result<Self, String> {
        read_low_power(&shared);
        let reachability = Reachability::watch(Arc::clone(&shared));
        if reachability.is_none() {
            log::warn!("the network's reach is not followed");
        }
        let sleep = SleepWatch::watch(shared);
        if sleep.is_none() {
            log::warn!("sleep and wake are not followed");
        }
        Ok(Self {
            _reachability: reachability,
            _sleep: sleep,
        })
    }
}

/// Reads Low Power Mode. It arrived in macOS 12, where asking an older
/// system would raise an exception, so the selector is checked first.
pub(crate) fn read_low_power(shared: &Shared) {
    let info = NSProcessInfo::processInfo();
    if !info.respondsToSelector(sel!(isLowPowerModeEnabled)) {
        return;
    }
    let saver = info.isLowPowerModeEnabled();
    shared.update(|conditions| conditions.saver = saver);
}

// `IOKit/IOMessage.h`.
pub(crate) const CAN_SYSTEM_SLEEP: u32 = 0xe000_0270;
pub(crate) const SYSTEM_WILL_SLEEP: u32 = 0xe000_0280;
pub(crate) const SYSTEM_HAS_POWERED_ON: u32 = 0xe000_0300;

/// What one message from the power management root asks of us. `allow`
/// answers IOKit, which holds the sleep until then.
pub(crate) fn on_power_message(shared: &Shared, message: u32, allow: impl FnOnce()) {
    match message {
        // Idle sleep asks first. Never veto it.
        CAN_SYSTEM_SLEEP => allow(),
        SYSTEM_WILL_SLEEP => {
            shared.push_and_wait(Event::Suspending, SUSPEND_ACK);
            allow();
        }
        SYSTEM_HAS_POWERED_ON => shared.push(Event::Resumed),
        _ => {}
    }
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IORegisterForSystemPower(
        refcon: *mut c_void,
        port: *mut *mut c_void,
        callback: extern "C" fn(*mut c_void, u32, u32, *mut c_void),
        notifier: *mut u32,
    ) -> u32;
    fn IODeregisterForSystemPower(notifier: *mut u32) -> i32;
    fn IOAllowPowerChange(root_port: u32, notification_id: isize) -> i32;
    fn IOServiceClose(connect: u32) -> i32;
    fn IONotificationPortSetDispatchQueue(port: *mut c_void, queue: *mut c_void);
    fn IONotificationPortDestroy(port: *mut c_void);
}

// libdispatch, in libSystem.
unsafe extern "C" {
    fn dispatch_queue_create(label: *const c_char, attributes: *const c_void) -> *mut c_void;
    fn dispatch_async_f(queue: *mut c_void, context: *mut c_void, work: extern "C" fn(*mut c_void));
    fn dispatch_release(object: *mut c_void);
}

/// What the power callback reads, and what ends the registration.
struct SleepContext {
    shared: Arc<Shared>,
    /// The connection to the power management root, which takes the answers.
    root_port: u32,
    port: *mut c_void,
    notifier: u32,
}

extern "C" fn on_system_power(
    context: *mut c_void,
    _service: u32,
    message: u32,
    argument: *mut c_void,
) {
    // SAFETY: `context` is the box `watch` made. `unregister` frees it on the
    // queue this runs on, so never during this call.
    let context = unsafe { &*context.cast::<SleepContext>() };
    on_power_message(&context.shared, message, || {
        // SAFETY: `argument` is this message's notification id.
        unsafe { IOAllowPowerChange(context.root_port, argument as isize) };
    });
}

/// Ends the registration, on the watch's queue. The queue is serial, so a
/// callback in progress has given its answer by now, and none follows.
extern "C" fn unregister(context: *mut c_void) {
    // SAFETY: `drop` hands over the box `watch` made, once, and nothing reads
    // it or its handles afterwards.
    unsafe {
        let mut context = Box::from_raw(context.cast::<SleepContext>());
        IODeregisterForSystemPower(&mut context.notifier);
        IONotificationPortDestroy(context.port);
        IOServiceClose(context.root_port);
    }
}

/// Follows sleep and wake, and undoes it when dropped.
pub(crate) struct SleepWatch {
    queue: *mut c_void,
    context: *mut SleepContext,
}

// SAFETY: the handles are only touched again in `drop`, and IOKit and
// libdispatch let any thread release them.
unsafe impl Send for SleepWatch {}
// SAFETY: as above; a shared reference gives no access to the handles.
unsafe impl Sync for SleepWatch {}

impl SleepWatch {
    pub(crate) fn watch(shared: Arc<Shared>) -> Option<Self> {
        let context = Box::into_raw(Box::new(SleepContext {
            shared,
            root_port: 0,
            port: std::ptr::null_mut(),
            notifier: 0,
        }));
        // SAFETY: the out pointers live through the call. No callback runs
        // before the port has a queue, so the context is complete first.
        unsafe {
            let root_port = IORegisterForSystemPower(
                context.cast(),
                &raw mut (*context).port,
                on_system_power,
                &raw mut (*context).notifier,
            );
            if root_port == 0 {
                drop(Box::from_raw(context));
                return None;
            }
            (*context).root_port = root_port;
            let queue = dispatch_queue_create(c"fastframe-power".as_ptr(), std::ptr::null());
            IONotificationPortSetDispatchQueue((*context).port, queue);
            Some(Self { queue, context })
        }
    }
}

#[cfg(test)]
impl SleepWatch {
    /// Runs `work` where the power callback runs.
    pub(crate) fn on_queue(&self, work: impl FnOnce() + Send + 'static) {
        extern "C" fn run(work: *mut c_void) {
            // SAFETY: `work` is the box made below, run once.
            let work = unsafe { Box::from_raw(work.cast::<Box<dyn FnOnce() + Send>>()) };
            work();
        }
        let work: Box<Box<dyn FnOnce() + Send>> = Box::new(Box::new(work));
        // SAFETY: the queue lives as long as `self`, and libdispatch keeps it
        // until the work has run.
        unsafe { dispatch_async_f(self.queue, Box::into_raw(work).cast(), run) };
    }
}

impl Drop for SleepWatch {
    fn drop(&mut self) {
        // The last `Power` may go inside a sleep hook or the wake closure,
        // on this very queue, so this cannot wait for the queue to run out.
        // SAFETY: the handles came from `watch` and are handed over once.
        // libdispatch keeps the queue until `unregister` has run.
        unsafe {
            dispatch_async_f(self.queue, self.context.cast(), unregister);
            dispatch_release(self.queue);
        }
    }
}

/// An `NSProcessInfo` activity, ended when dropped.
pub(crate) struct Activity(Retained<ProtocolObject<dyn NSObjectProtocol>>);

// SAFETY: the token is an opaque object that is only ever handed back to
// `endActivity:`, once, in `drop`. NSProcessInfo is thread-safe (objc2 marks
// it Send and Sync), and retaining and releasing an object is atomic, so
// the token may be ended and released on any thread.
unsafe impl Send for Activity {}
// SAFETY: as above; a shared reference gives no access to the token.
unsafe impl Sync for Activity {}

impl Activity {
    pub(crate) fn begin(reason: &str) -> Self {
        Self(
            NSProcessInfo::processInfo().beginActivityWithOptions_reason(
                NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
                &NSString::from_str(reason),
            ),
        )
    }

    /// An activity that only keeps the Mac from sleeping when idle: the
    /// display may still sleep, and App Nap is left to [`Activity::begin`].
    pub(crate) fn keep_awake(reason: &str) -> Self {
        Self(
            NSProcessInfo::processInfo().beginActivityWithOptions_reason(
                NSActivityOptions::IdleSystemSleepDisabled,
                &NSString::from_str(reason),
            ),
        )
    }
}

impl Drop for Activity {
    fn drop(&mut self) {
        // SAFETY: the token came from `beginActivityWithOptions:reason:` and
        // is ended exactly once, here, before its reference is released.
        unsafe { NSProcessInfo::processInfo().endActivity(&self.0) };
    }
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(cf: *mut c_void);
}

#[link(name = "SystemConfiguration", kind = "framework")]
unsafe extern "C" {
    fn SCNetworkReachabilityCreateWithAddress(
        allocator: *const c_void,
        address: *const SockaddrIn,
    ) -> *mut c_void;
    fn SCNetworkReachabilitySetCallback(
        target: *mut c_void,
        callout: Option<extern "C" fn(*mut c_void, u32, *mut c_void)>,
        context: *mut ReachabilityContext,
    ) -> bool;
    fn SCNetworkReachabilitySetDispatchQueue(target: *mut c_void, queue: *const c_void) -> bool;
    fn SCNetworkReachabilityGetFlags(target: *mut c_void, flags: *mut u32) -> bool;
    /// The main dispatch queue (libdispatch, in libSystem).
    static _dispatch_main_q: [u8; 0];
}

/// `SCNetworkReachabilityContext`.
#[repr(C)]
struct ReachabilityContext {
    version: isize,
    info: *mut c_void,
    retain: Option<unsafe extern "C" fn(*const c_void) -> *const c_void>,
    release: Option<unsafe extern "C" fn(*const c_void)>,
    copy_description: Option<unsafe extern "C" fn(*const c_void) -> *const c_void>,
}

/// BSD's `struct sockaddr_in`, which starts with its own length.
#[repr(C)]
struct SockaddrIn {
    sin_len: u8,
    sin_family: u8,
    sin_port: u16,
    sin_addr: u32,
    sin_zero: [u8; 8],
}

/// `AF_INET` (sys/socket.h).
const AF_INET: u8 = 2;

/// Writes what the flags say to `online`.
extern "C" fn on_reachability(_target: *mut c_void, flags: u32, info: *mut c_void) {
    if info.is_null() {
        return;
    }
    // SAFETY: `info` is the `Arc<Shared>` boxed in `watch`, which
    // SystemConfiguration releases (through `release_context`) only after
    // the callback is removed.
    let shared = unsafe { &*info.cast::<Arc<Shared>>() };
    shared.update(|conditions| conditions.online = reachable(flags));
}

unsafe extern "C" fn release_context(info: *const c_void) {
    if !info.is_null() {
        // SAFETY: `info` is the box `watch` leaked, released once.
        drop(unsafe { Box::from_raw(info.cast_mut().cast::<Arc<Shared>>()) });
    }
}

/// Follows whether the internet can be reached, and undoes it when dropped.
struct Reachability {
    target: *mut c_void,
}

// SAFETY: the target is a CoreFoundation object, whose reference counting
// is thread-safe, and it is only touched again in `drop`.
unsafe impl Send for Reachability {}
// SAFETY: as above; a shared reference gives no access to the target.
unsafe impl Sync for Reachability {}

impl Reachability {
    /// Watches the internet as a whole: the zero address stands for "any
    /// address out there", and needs no name looked up, so the flags say
    /// whether a route to the internet exists, whatever server the app
    /// talks to.
    fn watch(shared: Arc<Shared>) -> Option<Self> {
        let address = SockaddrIn {
            sin_len: std::mem::size_of::<SockaddrIn>() as u8,
            sin_family: AF_INET,
            sin_port: 0,
            sin_addr: 0,
            sin_zero: [0; 8],
        };
        // SAFETY: the address is a valid sockaddr_in for the call, which
        // copies it. Each failure below undoes what was done before it.
        unsafe {
            let target = SCNetworkReachabilityCreateWithAddress(std::ptr::null(), &address);
            if target.is_null() {
                return None;
            }
            let info = Box::into_raw(Box::new(Arc::clone(&shared)));
            let mut context = ReachabilityContext {
                version: 0,
                info: info.cast(),
                retain: None,
                release: Some(release_context),
                copy_description: None,
            };
            if !SCNetworkReachabilitySetCallback(target, Some(on_reachability), &mut context) {
                drop(Box::from_raw(info));
                CFRelease(target);
                return None;
            }
            if !SCNetworkReachabilitySetDispatchQueue(target, (&raw const _dispatch_main_q).cast())
            {
                // Removing the callback releases the context's box.
                SCNetworkReachabilitySetCallback(target, None, std::ptr::null_mut());
                CFRelease(target);
                return None;
            }
            let mut flags: u32 = 0;
            if SCNetworkReachabilityGetFlags(target, &mut flags) {
                shared.update(|conditions| conditions.online = reachable(flags));
            }
            Some(Self { target })
        }
    }
}

impl Drop for Reachability {
    fn drop(&mut self) {
        // SAFETY: the target came from `watch` and is released once, after
        // it leaves the queue and its callback (and with it the context's
        // box) is removed.
        unsafe {
            SCNetworkReachabilitySetDispatchQueue(self.target, std::ptr::null());
            SCNetworkReachabilitySetCallback(self.target, None, std::ptr::null_mut());
            CFRelease(self.target);
        }
    }
}
