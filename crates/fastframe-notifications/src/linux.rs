use crate::{App, Error, Event, Notification, Permission, Sound, mapping::Signal, worker};
use futures_lite::StreamExt as _;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::Instant,
};
use zbus::{Proxy, message::Sequence, zvariant::Value};

pub(crate) struct Native;
struct Session {
    proxy: Proxy<'static>,
    ids: RefCell<crate::mapping::History>,
    markup: bool,
    replies: bool,
    /// When a notification was last released, see [`crate::mapping::repeat_wait`].
    released: Cell<Option<Instant>>,
}
thread_local! { static SESSION: RefCell<Option<Rc<Session>>> = const { RefCell::new(None) }; }
impl Session {
    fn remembered(&self, app: &App, key: &str) -> Option<u32> {
        self.ids.borrow().get(&app.id, key)
    }
    fn remember(&self, app: &App, key: &str, id: u32) {
        self.ids.borrow_mut().remember(&app.id, key, id);
    }
    fn forget(&self, app: &App, key: &str, expected: u32) {
        self.ids.borrow_mut().forget(&app.id, key, expected);
    }
    /// Every signal of the server, from now on.
    async fn signals(&self) -> Result<zbus::proxy::SignalStream<'static>, Error> {
        let signals = self.proxy.receive_all_signals().await;
        signals.map_err(|_| unavailable(self))
    }
    /// The ID of what the server shows now and when it said so, or `None` if it
    /// refused `value`.
    async fn post(
        &self,
        app: &App,
        value: &Notification,
        replace: u32,
    ) -> Result<Option<(u32, Sequence)>, Error> {
        let desktop_entry = fastframe_desktop::desktop_entry(&app.desktop_entry);
        let body = if self.markup {
            crate::mapping::escape(&value.body)
        } else {
            value.body.clone()
        };
        let icon = app_icon(app);
        let image = value.image.as_ref().map(|path| path.to_string_lossy());
        let mut hints = HashMap::<&str, Value<'_>>::new();
        hints.insert("desktop-entry", Value::from(desktop_entry.as_str()));
        if let Some(category) = &value.category {
            hints.insert("category", Value::from(category.as_str()));
        }
        if let Some(image) = &image {
            hints.insert("image-path", Value::from(image.as_ref()));
        }
        if value.persistent || value.progress.is_some() {
            hints.insert("transient", Value::from(true));
        }
        if let Some(percent) = value.progress {
            hints.insert("value", Value::from(i32::from(percent)));
        }
        match &value.sound {
            Sound::Silent => {
                hints.insert("suppress-sound", Value::from(true));
            }
            Sound::Default => {
                hints.insert("sound-name", Value::from("message-new-instant"));
            }
            Sound::Named(name) => {
                hints.insert("sound-name", Value::from(name.as_str()));
            }
        }
        let actions = crate::mapping::linux_actions(value, self.replies);
        let timeout: i32 = if value.persistent { 0 } else { -1 };
        let posted = self
            .proxy
            .call_method(
                "Notify",
                &(
                    &app.name,
                    replace,
                    &icon,
                    &value.title,
                    body,
                    actions,
                    hints,
                    timeout,
                ),
            )
            .await
            .and_then(|reply| Ok((reply.body().deserialize()?, reply.recv_position())));
        match posted {
            Ok(posted) => Ok(Some(posted)),
            Err(error) if refused(&error) => Ok(None),
            Err(_) => Err(unavailable(self)),
        }
    }
    async fn close(&self, id: u32) -> Result<(), Error> {
        self.proxy
            .call::<_, _, ()>("CloseNotification", &(id,))
            .await
            .map_err(|_| unavailable(self))
    }
}
/// The theme icon while one is installed, otherwise the app's logo file.
fn app_icon(app: &App) -> String {
    crate::mapping::linux_app_icon(app, |name| {
        let folders = crate::mapping::linux_icon_folders(
            std::env::var_os("HOME").map(Into::into),
            std::env::var_os("XDG_DATA_HOME").map(Into::into),
            std::env::var_os("XDG_DATA_DIRS"),
        );
        crate::mapping::linux_icon_installed(
            name,
            &folders,
            |folder| {
                std::fs::read_dir(folder)
                    .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
                    .unwrap_or_default()
            },
            std::path::Path::is_file,
        )
    })
}
/// Whether the server answered and turned the notification down, as Plasma does
/// with one that repeats the last within a second. It still knows every ID
/// then. A server that is gone is reported by the bus, under its own names.
fn refused(error: &zbus::Error) -> bool {
    matches!(error, zbus::Error::MethodError(name, ..)
        if !name.starts_with("org.freedesktop.DBus.Error."))
}
fn unavailable(failed: &Session) -> Error {
    SESSION.with_borrow_mut(|current| {
        if current
            .as_ref()
            .is_some_and(|current| std::ptr::eq(current.as_ref(), failed))
        {
            *current = None;
        }
    });
    Error::Delivery
}

async fn session() -> Result<Rc<Session>, Error> {
    if let Some(session) = SESSION.with_borrow(Clone::clone) {
        return Ok(session);
    }
    let connection = zbus::Connection::session()
        .await
        .map_err(|_| Error::Delivery)?;
    let bus = zbus::fdo::DBusProxy::new(&connection)
        .await
        .map_err(|_| Error::Delivery)?;
    // Bind IDs and signal subscriptions to this unique server instance. A
    // restarted daemon may reuse integers; it must never receive an old close.
    // Match D-Bus auto-start behavior before resolving its unique owner.
    let _ = bus
        .start_service_by_name(
            "org.freedesktop.Notifications"
                .try_into()
                .map_err(|_| Error::Delivery)?,
            0,
        )
        .await;
    let owner = bus
        .get_name_owner(
            "org.freedesktop.Notifications"
                .try_into()
                .map_err(|_| Error::Delivery)?,
        )
        .await
        .map_err(|_| Error::Delivery)?;
    let proxy = Proxy::new_owned(
        connection,
        owner,
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
    )
    .await
    .map_err(|_| Error::Delivery)?;
    let capabilities: Vec<String> = proxy
        .call("GetCapabilities", &())
        .await
        .map_err(|_| Error::Delivery)?;
    let offers = |name: &str| capabilities.iter().any(|capability| capability == name);
    let session = Rc::new(Session {
        proxy,
        ids: RefCell::default(),
        markup: offers("body-markup"),
        replies: offers(crate::mapping::INLINE_REPLY),
        released: Cell::default(),
    });
    SESSION.with_borrow_mut(|current| *current = Some(Rc::clone(&session)));
    Ok(session)
}
impl worker::Backend for Native {
    type Delivery = Delivered;
    async fn show(&self, app: &App, key: &str, value: &Notification) -> Result<Delivered, Error> {
        let session = session().await?;
        // Subscribe before posting, so even an immediate action is observed.
        // One stream for every signal keeps the server's order, so the
        // activation token is read before the click it belongs to.
        let mut signals = session.signals().await?;
        let replace = || session.remembered(app, key).unwrap_or(0);
        let mut posted = session.post(app, value, replace()).await?;
        if posted.is_none()
            && let Some(wait) = crate::mapping::repeat_wait(session.released.get(), Instant::now())
        {
            // It may only repeat what was just released, not something shown.
            tokio::time::sleep(wait).await;
            posted = session.post(app, value, replace()).await?;
        }
        let (id, since) = posted.ok_or(Error::Delivery)?;
        let observed = Rc::clone(&session);
        let replies = session.replies;
        let identity = app.clone();
        let observed_key = key.to_owned();
        let response: worker::Response = Box::pin(async move {
            let mut clicks = crate::mapping::Clicks::new(id, replies);
            while let Some(message) = signals.next().await {
                // Until then, the ID was that of the one it replaced.
                if message.recv_position() < since {
                    continue;
                }
                if let Some(event) = signal(&message).and_then(|signal| clicks.event(signal)) {
                    observed.forget(&identity, &observed_key, id);
                    return event;
                }
            }
            Event::Failed(unavailable(&observed))
        });
        Ok(Delivered {
            app: app.clone(),
            key: key.into(),
            session,
            id,
            response: Some(response),
        })
    }
    async fn permission(&self, _app: &App, _request: bool) -> Result<Permission, Error> {
        let session = session().await?;
        let _: Vec<String> = session
            .proxy
            .call("GetCapabilities", &())
            .await
            .map_err(|_| unavailable(&session))?;
        Ok(Permission::Unknown)
    }
    async fn withdraw(&self, app: &App, key: &str) -> Result<(), Error> {
        let session = session().await?;
        if let Some(id) = session.remembered(app, key) {
            session.close(id).await?;
            session.forget(app, key, id);
        }
        Ok(())
    }
}
/// The notification signal a message carries, if it is one this follows.
fn signal(message: &zbus::Message) -> Option<Signal> {
    let header = message.header();
    let body = message.body();
    match header.member()?.as_str() {
        "ActivationToken" => body
            .deserialize::<(u32, String)>()
            .ok()
            .map(|(id, token)| Signal::ActivationToken(id, token)),
        "ActionInvoked" => body
            .deserialize::<(u32, String)>()
            .ok()
            .map(|(id, action)| Signal::ActionInvoked(id, action)),
        "NotificationReplied" => body
            .deserialize::<(u32, String)>()
            .ok()
            .map(|(id, text)| Signal::NotificationReplied(id, text)),
        "NotificationClosed" => body
            .deserialize::<(u32, u32)>()
            .ok()
            .map(|(id, _)| Signal::NotificationClosed(id)),
        _ => None,
    }
}
pub(crate) struct Delivered {
    app: App,
    key: String,
    session: Rc<Session>,
    id: u32,
    response: Option<worker::Response>,
}
impl Delivered {
    /// Replaces what is shown. Returns whether the server took it.
    async fn replace(&self, value: &Notification) -> Result<bool, Error> {
        let posted = self.session.post(&self.app, value, self.id).await?;
        if let Some((other, _)) = posted.filter(|(id, _)| *id != self.id) {
            // Dismissal won the race with progress. Do not resurrect its card.
            self.session.close(other).await?;
            return Err(Error::Stopped);
        }
        Ok(posted.is_some())
    }
}
impl worker::Delivery for Delivered {
    fn response(&mut self) -> worker::Response {
        // Only now, as the end of the one it replaced forgets the same ID.
        self.session.remember(&self.app, &self.key, self.id);
        self.response.take().expect("response requested once")
    }
    async fn update(&mut self, value: &Notification) -> Result<(), Error> {
        if self.replace(value).await? {
            Ok(())
        } else {
            Err(Error::Delivery)
        }
    }
    async fn release(&mut self, shown: &Notification) -> Result<bool, Error> {
        let Some(released) = crate::mapping::linux_released(shown, self.session.replies) else {
            return Ok(false);
        };
        // Refused if it was shown just now, as it says the same.
        for wait in [None, Some(crate::mapping::REPEAT)] {
            if let Some(wait) = wait {
                tokio::time::sleep(wait).await;
            }
            self.session.released.set(Some(Instant::now()));
            if self.replace(&released).await? {
                return Ok(true);
            }
        }
        Err(Error::Delivery)
    }
    async fn close(&mut self) -> Result<(), Error> {
        self.session.close(self.id).await?;
        self.session.forget(&self.app, &self.key, self.id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapping::Clicks;

    /// A signal as the notification server sends it, built without a bus.
    macro_rules! message {
        ($member:expr, $body:expr) => {
            zbus::Message::signal(
                "/org/freedesktop/Notifications",
                "org.freedesktop.Notifications",
                $member,
            )
            .and_then(|builder| builder.build(&$body))
            .expect("a signal message")
        };
    }

    #[test]
    fn notification_signals_are_read() {
        assert_eq!(
            signal(&message!("ActivationToken", (7u32, "gnome-shell/1"))),
            Some(Signal::ActivationToken(7, "gnome-shell/1".into()))
        );
        assert_eq!(
            signal(&message!("ActionInvoked", (7u32, "default"))),
            Some(Signal::ActionInvoked(7, "default".into()))
        );
        assert_eq!(
            signal(&message!("NotificationClosed", (7u32, 2u32))),
            Some(Signal::NotificationClosed(7))
        );
        assert_eq!(
            signal(&message!("NotificationReplied", (7u32, "hi"))),
            Some(Signal::NotificationReplied(7, "hi".into()))
        );
        assert_eq!(signal(&message!("NotificationReplied", ("hi", 7u32))), None);
        assert_eq!(signal(&message!("SomethingElse", (7u32, "hi"))), None);
        assert_eq!(
            signal(&message!("ActivationToken", (7u32,))),
            None,
            "a malformed body is ignored"
        );
    }

    #[test]
    fn a_refused_notification_is_not_a_lost_server() {
        let call = zbus::Message::method_call("/org/freedesktop/Notifications", "Notify")
            .and_then(|builder| builder.build(&()))
            .expect("a method call");
        let error = |name: &str| {
            zbus::Message::error(&call.header(), name)
                .and_then(|builder| builder.build(&"why"))
                .map(zbus::Error::from)
                .expect("an error reply")
        };
        assert!(refused(&error(
            "org.freedesktop.Notifications.Error.ExcessNotificationGeneration"
        )));
        for lost in ["ServiceUnknown", "NameHasNoOwner", "NoReply"] {
            assert!(!refused(&error(&format!(
                "org.freedesktop.DBus.Error.{lost}"
            ))));
        }
        assert!(!refused(&zbus::Error::InvalidReply));
    }

    /// GNOME sends the token just before the click (ZapFast #1072).
    #[test]
    fn a_click_carries_the_token_sent_before_it() {
        let messages = [
            message!("ActivationToken", (7u32, "gnome-shell/1")),
            message!("ActionInvoked", (7u32, "default")),
        ];
        let mut clicks = Clicks::new(7, true);
        let events: Vec<Event> = messages
            .iter()
            .filter_map(signal)
            .filter_map(|signal| clicks.event(signal))
            .collect();
        assert_eq!(
            events,
            [Event::Activated {
                activation_token: Some("gnome-shell/1".into())
            }]
        );
    }
}
