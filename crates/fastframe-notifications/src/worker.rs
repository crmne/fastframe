use crate::{App, Error, Event, Notification, Permission};
use std::{collections::HashMap, future::Future, pin::Pin, rc::Rc, sync::Arc};
use tokio::{
    sync::{OwnedSemaphorePermit, mpsc, oneshot, watch},
    task::JoinSet,
};

pub(crate) type Response = Pin<Box<dyn Future<Output = Event>>>;
pub(crate) trait Delivery {
    /// What the user does with it. Asked for once, after what was in its place
    /// has been heard.
    fn response(&mut self) -> Response;
    async fn update(&mut self, notification: &Notification) -> Result<(), Error>;
    /// Takes away what does nothing once nobody listens, given what is
    /// `shown`. Returns whether that changed the notification.
    async fn release(&mut self, _shown: &Notification) -> Result<bool, Error> {
        Ok(false)
    }
    async fn close(&mut self) -> Result<(), Error>;
}
pub(crate) trait Backend: 'static {
    type Delivery: Delivery;
    async fn show(
        &self,
        app: &App,
        key: &str,
        notification: &Notification,
    ) -> Result<Self::Delivery, Error>;
    async fn permission(&self, app: &App, request: bool) -> Result<Permission, Error>;
    async fn withdraw(&self, app: &App, key: &str) -> Result<(), Error>;
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    Close,
    Release,
    /// Another notification with the same key is about to take its place.
    Replace,
}
#[derive(Clone)]
pub(crate) struct State {
    pub notification: Notification,
    pub revision: u64,
    pub stop: Option<Stop>,
}
pub(crate) struct Control(pub watch::Sender<State>);
impl Control {
    pub(crate) fn stop(&self, stop: Stop) {
        self.0.send_modify(|state| {
            if state.stop.is_none() {
                state.stop = Some(stop);
            }
        });
    }
}
impl Drop for Control {
    fn drop(&mut self) {
        self.stop(Stop::Release);
    }
}
#[derive(Clone)]
pub(crate) struct Events(pub Arc<dyn Fn(Event) + Send + Sync>);
impl Events {
    fn send(&self, event: Event) {
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (self.0)(event))).is_err() {
            log::warn!("notification event callback panicked");
        }
    }
}
struct Active<D> {
    control: watch::Sender<State>,
    /// What it leaves to the one that takes its place.
    done: oneshot::Receiver<Option<Showing<D>>>,
}
pub(crate) enum Command {
    Show {
        control: watch::Sender<State>,
        state: watch::Receiver<State>,
        events: Events,
        permit: OwnedSemaphorePermit,
    },
    Permission {
        request: bool,
        reply: oneshot::Sender<Result<Permission, Error>>,
        permit: OwnedSemaphorePermit,
    },
    Withdraw(String),
}
pub(crate) fn send_error<T>(error: mpsc::error::TrySendError<T>) -> Error {
    match error {
        mpsc::error::TrySendError::Full(_) => Error::Busy,
        mpsc::error::TrySendError::Closed(_) => Error::Stopped,
    }
}
pub(crate) fn run(app: App, receiver: mpsc::Receiver<Command>) {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    tokio::task::LocalSet::new().block_on(
        &runtime,
        service(Rc::new(crate::platform::Native), app, receiver),
    );
}
async fn service<B: Backend>(backend: Rc<B>, app: App, mut receiver: mpsc::Receiver<Command>) {
    let app = Arc::new(app);
    let mut tasks = JoinSet::new();
    let mut active: HashMap<String, Active<B::Delivery>> = HashMap::new();
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut sequence = 0_u64;
    loop {
        tokio::select! {
            command = receiver.recv() => {
                let Some(command) = command else { break; };
                active.retain(|_, entry| matches!(entry.done.try_recv(), Err(oneshot::error::TryRecvError::Empty)));
                match command {
                    Command::Show { control, state, events, permit } => {
                        sequence = sequence.wrapping_add(1);
                        let key = state.borrow().notification.key.clone().unwrap_or_else(|| format!("{nonce:x}-{sequence:x}"));
                        // Serialize equal keys even while the old send is in flight.
                        // Otherwise a slow old request could overwrite a newer one.
                        let (done, finished) = oneshot::channel();
                        let previous = active.insert(key.clone(), Active { control, done: finished });
                        if let Some(old) = previous.as_ref() { old.control.send_modify(|state| { if state.stop != Some(Stop::Close) { state.stop = Some(Stop::Replace); } }); }
                        let backend = Rc::clone(&backend);
                        let app = Arc::clone(&app);
                        tasks.spawn_local(async move {
                            let _permit = permit;
                            let old = match previous { Some(previous) => previous.done.await.ok().flatten(), None => None };
                            let _ = done.send(deliver(backend.as_ref(), &app, &key, state, events, old).await);
                        });
                    }
                    Command::Permission { request, reply, permit } => {
                        let backend = Rc::clone(&backend);
                        let app = Arc::clone(&app);
                        tasks.spawn_local(async move {
                            let _permit = permit;
                            let _ = reply.send(backend.permission(&app, request).await);
                        });
                    }
                    Command::Withdraw(key) => {
                        if let Some(control) = active.get(&key) { control.control.send_modify(|state| state.stop = Some(Stop::Close)); }
                        else if backend.withdraw(&app, &key).await.is_err() { log::debug!("notification withdrawal failed"); }
                    }
                }
            }
            _ = tasks.join_next(), if !tasks.is_empty() => {}
        }
    }
    // Dropping the client releases observations; OS history stays intact.
    while tasks.join_next().await.is_some() {}
}
/// A notification on the desktop, and who hears what becomes of it.
struct Showing<D> {
    notification: Notification,
    delivery: D,
    response: Response,
    events: Events,
}
impl<D: Delivery> Showing<D> {
    /// Stops listening and leaves the notification on the desktop, without the
    /// reply field nobody would hear. An update has already taken that away.
    async fn release(&mut self, updated: bool) {
        let mut changed = updated;
        let mut ended = arrived(&mut self.response).await;
        if ended.is_none() && !updated {
            // The server may make it wait, and the user may answer meanwhile.
            changed = tokio::select! {
                biased;
                event = heard(&mut self.response) => {
                    ended = Some(event);
                    true
                }
                released = self.delivery.release(&self.notification) => {
                    released.unwrap_or_else(|error| {
                        log::debug!("notification not released: {error}");
                        false
                    })
                }
            };
            if ended.is_none() {
                ended = arrived(&mut self.response).await;
            }
        }
        if let Some(event) = ended {
            if matches!(event, Event::Replied { .. }) {
                self.events.send(event);
            }
            // It ended while that change was on its way, which may have
            // brought it back.
            if changed && self.delivery.close().await.is_err() {
                log::debug!("notification withdrawal failed");
            }
        }
    }
    /// Releases what is still up after something else failed or was withdrawn
    /// instead. Closes it if the app withdraws it by key while that takes.
    async fn leave(&mut self, state: &watch::Receiver<State>) {
        self.release(false).await;
        if state.has_changed().unwrap_or_default()
            && state.borrow().stop == Some(Stop::Close)
            && self.delivery.close().await.is_err()
        {
            log::debug!("notification withdrawal failed");
        }
    }
}
/// Shows a notification until it ends, in the place of `old` if there is one.
/// Returns it, still listening, if another is about to take its place.
async fn deliver<B: Backend>(
    backend: &B,
    app: &App,
    key: &str,
    mut state: watch::Receiver<State>,
    events: Events,
    old: Option<Showing<B::Delivery>>,
) -> Option<Showing<B::Delivery>> {
    let initial = latest(&mut state);
    let shown = if initial.stop == Some(Stop::Close) {
        Err(Event::Closed)
    } else {
        let shown = backend.show(app, key, &initial.notification).await;
        shown.map_err(Event::Failed)
    };
    let mut delivery = match shown {
        Ok(delivery) => delivery,
        Err(event) => {
            events.send(event);
            // The old one stays after all.
            if let Some(mut old) = old {
                old.leave(&state).await;
            }
            return None;
        }
    };
    // What the user did with the old one until then is not about this one.
    if let Some(mut old) = old
        && let Some(event) = arrived(&mut old.response).await
        && matches!(
            event,
            Event::Replied { .. } | Event::Activated { .. } | Event::Action { .. }
        )
    {
        old.events.send(event);
    }
    events.send(Event::Shown);
    let mut showing = Showing {
        notification: initial.notification,
        response: delivery.response(),
        delivery,
        events,
    };
    let mut revision = initial.revision;
    loop {
        let latest = latest(&mut state);
        if latest.stop == Some(Stop::Close) {
            let closed = showing.delivery.close().await;
            // The server answered the close after everything it had sent
            // before it, so a reply typed until then has arrived.
            if let Some(reply @ Event::Replied { .. }) = arrived(&mut showing.response).await {
                showing.events.send(reply);
            }
            showing.events.send(match closed {
                Ok(()) => Event::Closed,
                Err(error) => Event::Failed(error),
            });
            return None;
        }
        let updated = latest.revision != revision;
        if updated {
            if let Err(error) = showing.delivery.update(&latest.notification).await {
                match arrived(&mut showing.response).await {
                    Some(reply @ Event::Replied { .. }) => showing.events.send(reply),
                    ended => {
                        // Refused, the one before it is still up.
                        let up = ended.is_none() && error == Error::Delivery;
                        showing.events.send(Event::Failed(error));
                        if up {
                            showing.leave(&state).await;
                        }
                    }
                }
                return None;
            }
            revision = latest.revision;
            showing.notification = latest.notification;
        }
        match latest.stop {
            Some(Stop::Replace) if !updated => {
                // Taking the reply field away first could get the new one
                // refused as a repetition.
                return match arrived(&mut showing.response).await {
                    None => Some(showing),
                    Some(event) => {
                        if matches!(event, Event::Replied { .. }) {
                            showing.events.send(event);
                        }
                        None
                    }
                };
            }
            // A completion update followed immediately by dropping the handle
            // must reach the OS before observation is released.
            Some(_) => {
                showing.release(updated).await;
                // Withdrawn while that was on its way: close it after all.
                if state.borrow().stop == Some(Stop::Close) {
                    continue;
                }
                return None;
            }
            None => {}
        }
        // What the user already did comes first: a reply is not lost to a
        // close, and an update does not bring back what they dismissed.
        tokio::select! {
            biased;
            event = heard(&mut showing.response) => { showing.events.send(event); return None; }
            changed = state.changed() => { if changed.is_err() { return None; } }
        }
    }
}
/// What the app asks for now. A released or replaced notification asks for no
/// reply, since nobody would hear it.
fn latest(state: &mut watch::Receiver<State>) -> State {
    let mut latest = state.borrow_and_update().clone();
    if matches!(latest.stop, Some(Stop::Release | Stop::Replace)) {
        latest.notification.reply = None;
    }
    latest
}
/// The user's response. It comes once.
async fn heard(response: &mut Response) -> Event {
    let event = response.as_mut().await;
    *response = Box::pin(std::future::pending());
    event
}
/// The user's response, if the server has already sent it.
async fn arrived(response: &mut Response) -> Option<Event> {
    tokio::select! {
        biased;
        event = heard(response) => Some(event),
        () = std::future::ready(()) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc, sync::Mutex};
    #[derive(Default)]
    struct Fake {
        calls: Rc<RefCell<Vec<String>>>,
        gate: Option<Rc<tokio::sync::Notify>>,
        fail: bool,
        /// Whether the server turns updates down, keeping what it shows.
        refuse: bool,
        /// What the user does while the server handles the next close or update.
        meanwhile: Option<Event>,
        /// Holds a release back until notified.
        releasing: Option<Rc<tokio::sync::Notify>>,
    }
    fn call(name: &str, notification: &Notification) -> String {
        let reply = if notification.reply.is_some() {
            ", asking for a reply"
        } else {
            ""
        };
        format!("{name} {}{reply}", notification.title)
    }
    struct FakeDelivery {
        calls: Rc<RefCell<Vec<String>>>,
        refuse: bool,
        meanwhile: Option<Event>,
        releasing: Option<Rc<tokio::sync::Notify>>,
        response: Option<oneshot::Sender<Event>>,
    }
    impl FakeDelivery {
        fn call(&mut self, call: String) {
            self.calls.borrow_mut().push(call);
            if let Some(event) = self.meanwhile.take() {
                let _ = self.response.take().expect("listening").send(event);
            }
        }
    }
    impl Backend for Fake {
        type Delivery = FakeDelivery;
        async fn show(
            &self,
            _app: &App,
            _key: &str,
            notification: &Notification,
        ) -> Result<FakeDelivery, Error> {
            self.calls.borrow_mut().push(call("show", notification));
            if let Some(gate) = &self.gate {
                gate.notified().await;
            }
            if self.fail {
                return Err(Error::Delivery);
            }
            Ok(FakeDelivery {
                calls: Rc::clone(&self.calls),
                refuse: self.refuse,
                meanwhile: self.meanwhile.clone(),
                releasing: self.releasing.clone(),
                response: None,
            })
        }
        async fn permission(&self, _app: &App, _request: bool) -> Result<Permission, Error> {
            Ok(Permission::Unknown)
        }
        async fn withdraw(&self, _app: &App, _key: &str) -> Result<(), Error> {
            Ok(())
        }
    }
    impl Delivery for FakeDelivery {
        fn response(&mut self) -> Response {
            let (sender, receiver) = oneshot::channel();
            self.response = Some(sender);
            Box::pin(async move {
                match receiver.await {
                    Ok(event) => event,
                    Err(_) => std::future::pending().await,
                }
            })
        }
        async fn update(&mut self, notification: &Notification) -> Result<(), Error> {
            self.call(call("update", notification));
            if self.refuse {
                return Err(Error::Delivery);
            }
            Ok(())
        }
        async fn release(&mut self, shown: &Notification) -> Result<bool, Error> {
            if shown.reply.is_some() {
                self.call(call("release", shown));
            }
            if let Some(gate) = &self.releasing {
                gate.notified().await;
            }
            Ok(shown.reply.is_some())
        }
        async fn close(&mut self) -> Result<(), Error> {
            self.call("close".into());
            Ok(())
        }
    }
    fn state() -> (Arc<Control>, watch::Receiver<State>) {
        let (tx, rx) = watch::channel(State {
            notification: Notification::new("start"),
            revision: 0,
            stop: None,
        });
        (Arc::new(Control(tx)), rx)
    }
    fn asking() -> (Arc<Control>, watch::Receiver<State>) {
        let (control, mut receiver) = state();
        control
            .0
            .send_modify(|state| state.notification = Notification::new("start").reply("Reply"));
        receiver.mark_unchanged();
        (control, receiver)
    }
    fn events() -> (Events, Arc<Mutex<Vec<Event>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let copy = Arc::clone(&seen);
        (
            Events(Arc::new(move |event| {
                copy.lock().expect("events").push(event)
            })),
            seen,
        )
    }
    #[tokio::test]
    async fn closing_before_delivery_suppresses_the_notification() {
        let fake = Fake::default();
        let (control, state) = state();
        control.stop(Stop::Close);
        let (events, seen) = events();
        deliver(&fake, &App::new("test", "Test"), "key", state, events, None).await;
        assert!(fake.calls.borrow().is_empty());
        assert_eq!(*seen.lock().expect("events"), [Event::Closed]);
    }
    #[tokio::test]
    async fn releasing_before_delivery_still_posts_to_desktop_history() {
        let fake = Fake::default();
        let (control, state) = state();
        drop(control);
        let (events, seen) = events();
        deliver(&fake, &App::new("test", "Test"), "key", state, events, None).await;
        assert_eq!(*fake.calls.borrow(), ["show start"]);
        assert_eq!(*seen.lock().expect("events"), [Event::Shown]);
    }
    #[tokio::test]
    async fn closing_during_delivery_withdraws_after_acceptance() {
        let gate = Rc::new(tokio::sync::Notify::new());
        let fake = Fake {
            gate: Some(Rc::clone(&gate)),
            ..Fake::default()
        };
        let (control, state) = state();
        let (events, seen) = events();
        let app = App::new("test", "Test");
        tokio::join!(deliver(&fake, &app, "key", state, events, None), async {
            control.stop(Stop::Close);
            gate.notify_one();
        });
        assert_eq!(*fake.calls.borrow(), ["show start", "close"]);
        assert_eq!(*seen.lock().expect("events"), [Event::Shown, Event::Closed]);
    }
    #[tokio::test]
    async fn updates_coalesce_and_completion_is_flushed_before_release() {
        let gate = Rc::new(tokio::sync::Notify::new());
        let fake = Fake {
            gate: Some(Rc::clone(&gate)),
            ..Fake::default()
        };
        let (control, state) = state();
        let (events, _) = events();
        let app = App::new("test", "Test");
        tokio::join!(deliver(&fake, &app, "key", state, events, None), async {
            for title in ["halfway", "done"] {
                control.0.send_modify(|state| {
                    state.notification = Notification::new(title);
                    state.revision += 1;
                });
            }
            drop(control);
            gate.notify_one();
        });
        assert_eq!(*fake.calls.borrow(), ["show start", "update done"]);
    }
    fn replied() -> Event {
        Event::Replied {
            text: "On my way".into(),
        }
    }
    #[tokio::test]
    async fn a_reply_sent_just_before_a_close_is_kept() {
        let gate = Rc::new(tokio::sync::Notify::new());
        let fake = Fake {
            gate: Some(Rc::clone(&gate)),
            meanwhile: Some(replied()),
            ..Fake::default()
        };
        let (control, state) = state();
        let (events, seen) = events();
        let app = App::new("test", "Test");
        tokio::join!(deliver(&fake, &app, "key", state, events, None), async {
            control.stop(Stop::Close);
            gate.notify_one();
        });
        assert_eq!(*fake.calls.borrow(), ["show start", "close"]);
        assert_eq!(
            *seen.lock().expect("events"),
            [Event::Shown, replied(), Event::Closed]
        );
    }
    /// The server may close it while the release that takes its reply field
    /// away is on its way.
    #[tokio::test]
    async fn a_reply_sent_just_before_a_release_is_kept_and_not_brought_back() {
        for (event, kept) in [(replied(), true), (Event::Dismissed, false)] {
            let fake = Fake {
                meanwhile: Some(event),
                ..Fake::default()
            };
            let (control, state) = asking();
            let (events, seen) = events();
            let app = App::new("test", "Test");
            tokio::join!(deliver(&fake, &app, "key", state, events, None), async {
                tokio::task::yield_now().await;
                drop(control);
            });
            assert_eq!(
                *fake.calls.borrow(),
                [
                    "show start, asking for a reply",
                    "release start, asking for a reply",
                    "close"
                ]
            );
            let mut expected = vec![Event::Shown];
            expected.extend(kept.then(replied));
            assert_eq!(*seen.lock().expect("events"), expected);
        }
    }
    /// `Client::withdraw` still reaches a notification whose release is on its
    /// way to the server.
    #[tokio::test]
    async fn a_withdrawal_during_a_release_closes_the_notification() {
        let gate = Rc::new(tokio::sync::Notify::new());
        let fake = Fake {
            releasing: Some(Rc::clone(&gate)),
            ..Fake::default()
        };
        let (control, state) = asking();
        let service = control.0.clone();
        let (events, seen) = events();
        let app = App::new("test", "Test");
        tokio::join!(deliver(&fake, &app, "key", state, events, None), async {
            tokio::task::yield_now().await;
            drop(control);
            while fake.calls.borrow().len() < 2 {
                tokio::task::yield_now().await;
            }
            service.send_modify(|state| state.stop = Some(Stop::Close));
            gate.notify_one();
        });
        assert_eq!(
            *fake.calls.borrow(),
            [
                "show start, asking for a reply",
                "release start, asking for a reply",
                "close"
            ]
        );
        assert_eq!(*seen.lock().expect("events"), [Event::Shown, Event::Closed]);
    }
    #[tokio::test]
    async fn a_released_notification_stays_without_its_reply_field() {
        let fake = Fake::default();
        let (control, state) = asking();
        let app = App::new("test", "Test");
        tokio::join!(
            deliver(&fake, &app, "key", state, events().0, None),
            async {
                tokio::task::yield_now().await;
                drop(control);
            }
        );
        assert_eq!(
            *fake.calls.borrow(),
            [
                "show start, asking for a reply",
                "release start, asking for a reply"
            ]
        );

        // A last update takes the field away itself.
        let fake = Fake::default();
        let (control, state) = asking();
        tokio::join!(
            deliver(&fake, &app, "key", state, events().0, None),
            async {
                tokio::task::yield_now().await;
                control.0.send_modify(|state| {
                    state.notification = Notification::new("done").reply("Reply");
                    state.revision += 1;
                });
                drop(control);
            }
        );
        assert_eq!(
            *fake.calls.borrow(),
            ["show start, asking for a reply", "update done"]
        );
    }
    #[tokio::test]
    async fn a_notification_released_before_delivery_never_asks_for_a_reply() {
        let fake = Fake::default();
        let (control, state) = asking();
        drop(control);
        deliver(
            &fake,
            &App::new("test", "Test"),
            "key",
            state,
            events().0,
            None,
        )
        .await;
        assert_eq!(*fake.calls.borrow(), ["show start"]);
    }
    /// Shows a notification that asks for a reply until another one is about to
    /// take its place.
    async fn replaced(fake: &Fake, events: Events) -> Option<Showing<FakeDelivery>> {
        let (control, state) = asking();
        let app = App::new("test", "Test");
        let (old, ()) = tokio::join!(deliver(fake, &app, "key", state, events, None), async {
            tokio::task::yield_now().await;
            control
                .0
                .send_modify(|state| state.stop = Some(Stop::Replace));
        });
        old
    }
    const ASKED: &str = "show start, asking for a reply";
    const RELEASED: &str = "release start, asking for a reply";
    #[tokio::test]
    async fn a_replacement_takes_the_old_ones_place_directly() {
        let fake = Fake::default();
        let old = replaced(&fake, events().0).await;
        assert!(old.is_some(), "it listens until it is replaced");
        assert_eq!(*fake.calls.borrow(), [ASKED]);
        let (control, state) = state();
        drop(control);
        deliver(
            &fake,
            &App::new("test", "Test"),
            "key",
            state,
            events().0,
            old,
        )
        .await;
        assert_eq!(*fake.calls.borrow(), [ASKED, "show start"]);
    }
    /// Being replaced is no failure either, which is how macOS ends the old
    /// one. The new one goes on listening for its own reply.
    #[tokio::test]
    async fn only_what_the_user_did_with_the_old_one_goes_to_it() {
        let clicked = Event::Activated {
            activation_token: None,
        };
        for (event, kept) in [
            (replied(), true),
            (clicked, true),
            (Event::Dismissed, false),
            (Event::Failed(Error::Stopped), false),
        ] {
            let fake = Fake::default();
            let (old_events, old_seen) = events();
            let mut old = replaced(&fake, old_events).await.expect("listening");
            let ended = old.delivery.response.take().expect("listening");
            ended.send(event.clone()).expect("heard");
            let to_the_new_one = Event::Replied {
                text: "to the new one".into(),
            };
            let fake = Fake {
                meanwhile: Some(to_the_new_one.clone()),
                ..Fake::default()
            };
            let (control, state) = asking();
            let (events, seen) = events();
            let app = App::new("test", "Test");
            tokio::join!(
                deliver(&fake, &app, "key", state, events, Some(old)),
                async {
                    tokio::task::yield_now().await;
                    control.stop(Stop::Close);
                }
            );
            let mut heard = vec![Event::Shown];
            heard.extend(kept.then_some(event));
            assert_eq!(*old_seen.lock().expect("events"), heard);
            assert_eq!(
                *seen.lock().expect("events"),
                [Event::Shown, to_the_new_one, Event::Closed]
            );
        }
    }
    /// A replacement that is withdrawn first, or that fails, leaves the old one
    /// up: its reply field goes, and what was typed until then is heard.
    #[tokio::test]
    async fn an_old_notification_stays_without_its_field_if_nothing_replaces_it() {
        for (withdrawn, meanwhile) in [
            (true, None),
            (false, None),
            (true, Some(replied())),
            (false, Some(replied())),
        ] {
            let fake = Fake {
                meanwhile: meanwhile.clone(),
                ..Fake::default()
            };
            let (old_events, old_seen) = events();
            let old = replaced(&fake, old_events).await;
            let new = Fake {
                fail: true,
                calls: Rc::clone(&fake.calls),
                ..Fake::default()
            };
            let (control, state) = state();
            if withdrawn {
                control.stop(Stop::Close);
            }
            let (events, seen) = events();
            let app = App::new("test", "Test");
            assert!(
                deliver(&new, &app, "key", state, events, old)
                    .await
                    .is_none()
            );
            let mut calls = vec![ASKED];
            calls.extend((!withdrawn).then_some("show start"));
            calls.push(RELEASED);
            calls.extend(meanwhile.is_some().then_some("close"));
            assert_eq!(*fake.calls.borrow(), calls);
            let mut heard = vec![Event::Shown];
            heard.extend(meanwhile);
            assert_eq!(*old_seen.lock().expect("events"), heard);
            let failed = if withdrawn {
                Event::Closed
            } else {
                Event::Failed(Error::Delivery)
            };
            assert_eq!(*seen.lock().expect("events"), [failed]);
        }
    }
    /// The one before a refused update is still up, and nobody listens to it
    /// any more.
    #[tokio::test]
    async fn a_refused_update_leaves_no_reply_field() {
        let fake = Fake {
            refuse: true,
            ..Fake::default()
        };
        let (control, state) = asking();
        let (events, seen) = events();
        let app = App::new("test", "Test");
        tokio::join!(deliver(&fake, &app, "key", state, events, None), async {
            tokio::task::yield_now().await;
            control.0.send_modify(|state| state.revision += 1);
        });
        assert_eq!(
            *fake.calls.borrow(),
            [ASKED, "update start, asking for a reply", RELEASED]
        );
        assert_eq!(
            *seen.lock().expect("events"),
            [Event::Shown, Event::Failed(Error::Delivery)]
        );
    }
    #[tokio::test]
    async fn a_withdrawal_after_a_refused_update_is_not_lost() {
        let gate = Rc::new(tokio::sync::Notify::new());
        let fake = Fake {
            refuse: true,
            releasing: Some(Rc::clone(&gate)),
            ..Fake::default()
        };
        let (control, state) = asking();
        let app = App::new("test", "Test");
        tokio::join!(
            deliver(&fake, &app, "key", state, events().0, None),
            async {
                tokio::task::yield_now().await;
                control.0.send_modify(|state| state.revision += 1);
                while fake.calls.borrow().len() < 3 {
                    tokio::task::yield_now().await;
                }
                control.stop(Stop::Close);
                gate.notify_one();
            }
        );
        assert_eq!(fake.calls.borrow()[2..], [RELEASED, "close"]);
    }
    #[tokio::test]
    async fn delivery_failure_does_not_claim_success() {
        let fake = Fake {
            fail: true,
            ..Fake::default()
        };
        let (_control, state) = state();
        let (events, seen) = events();
        deliver(&fake, &App::new("test", "Test"), "key", state, events, None).await;
        assert_eq!(
            *seen.lock().expect("events"),
            [Event::Failed(Error::Delivery)]
        );
    }
    #[test]
    fn close_is_not_overwritten_by_drop() {
        let (control, state) = state();
        control.stop(Stop::Close);
        drop(control);
        assert!(state.borrow().stop == Some(Stop::Close));
    }
    #[test]
    fn a_callback_panic_cannot_end_the_worker() {
        Events(Arc::new(|_| panic!("app callback"))).send(Event::Shown);
    }
}

#[cfg(test)]
mod service_tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};
    struct SerialBackend {
        started: Rc<RefCell<Vec<String>>>,
        gate: Rc<tokio::sync::Notify>,
    }
    struct Sent(Rc<RefCell<Vec<String>>>);
    impl Backend for SerialBackend {
        type Delivery = Sent;
        async fn show(&self, _: &App, _: &str, notification: &Notification) -> Result<Sent, Error> {
            self.started.borrow_mut().push(notification.title.clone());
            self.gate.notified().await;
            Ok(Sent(Rc::clone(&self.started)))
        }
        async fn permission(&self, _: &App, _: bool) -> Result<Permission, Error> {
            Ok(Permission::Unknown)
        }
        async fn withdraw(&self, _: &App, _: &str) -> Result<(), Error> {
            Ok(())
        }
    }
    impl Delivery for Sent {
        fn response(&mut self) -> Response {
            Box::pin(std::future::pending())
        }
        async fn update(&mut self, _: &Notification) -> Result<(), Error> {
            Ok(())
        }
        async fn release(&mut self, shown: &Notification) -> Result<bool, Error> {
            self.0.borrow_mut().push(format!("release {}", shown.title));
            Ok(true)
        }
        async fn close(&mut self) -> Result<(), Error> {
            Ok(())
        }
    }
    fn command(title: &str) -> Command {
        let (control, state) = watch::channel(State {
            notification: Notification::new(title).key("same"),
            revision: 0,
            stop: Some(Stop::Release),
        });
        Command::Show {
            control,
            state,
            events: Events(Arc::new(|_| {})),
            permit: Arc::new(tokio::sync::Semaphore::new(1))
                .try_acquire_owned()
                .expect("permit"),
        }
    }
    #[tokio::test]
    async fn a_slow_old_delivery_cannot_overwrite_its_replacement() {
        tokio::task::LocalSet::new()
            .run_until(async {
                let started = Rc::new(RefCell::new(Vec::new()));
                let gate = Rc::new(tokio::sync::Notify::new());
                let backend = Rc::new(SerialBackend {
                    started: Rc::clone(&started),
                    gate: Rc::clone(&gate),
                });
                let (sender, receiver) = mpsc::channel(8);
                sender.send(command("old")).await.expect("queue");
                sender.send(command("new")).await.expect("queue");
                drop(sender);
                let backend = Rc::new(RcBackend(backend));
                let task =
                    tokio::task::spawn_local(service(backend, App::new("test", "Test"), receiver));
                tokio::time::timeout(std::time::Duration::from_secs(1), async {
                    while started.borrow().is_empty() {
                        tokio::task::yield_now().await;
                    }
                })
                .await
                .expect("old send starts");
                assert_eq!(*started.borrow(), ["old"]);
                gate.notify_one();
                tokio::time::timeout(std::time::Duration::from_secs(1), async {
                    while started.borrow().len() != 2 {
                        tokio::task::yield_now().await;
                    }
                })
                .await
                .expect("new send starts after old finishes");
                assert_eq!(
                    *started.borrow(),
                    ["old", "new"],
                    "the old one is not released first: the new one takes its place"
                );
                gate.notify_one();
                task.await.expect("worker");
                assert_eq!(*started.borrow(), ["old", "new", "release new"]);
            })
            .await;
    }
    // A local backend intentionally uses Rc; the worker never sends it to a thread.
    struct RcBackend(Rc<SerialBackend>);
    impl Backend for RcBackend {
        type Delivery = Sent;
        async fn show(
            &self,
            app: &App,
            key: &str,
            notification: &Notification,
        ) -> Result<Sent, Error> {
            self.0.show(app, key, notification).await
        }
        async fn permission(&self, app: &App, request: bool) -> Result<Permission, Error> {
            self.0.permission(app, request).await
        }
        async fn withdraw(&self, app: &App, key: &str) -> Result<(), Error> {
            self.0.withdraw(app, key).await
        }
    }
}
