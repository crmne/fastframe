#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "windows",
    test
))]
use crate::{App, Notification};
#[cfg(any(target_os = "windows", test))]
use crate::{Error, Permission, Sound};
#[cfg(any(target_os = "windows", test))]
use sha2::{Digest as _, Sha256};
#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
use std::path::{Path, PathBuf};
#[cfg(any(target_os = "windows", test))]
pub(crate) fn windows_tags(key: &str) -> (String, String) {
    let hash: String = Sha256::digest(key.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    (hash[..16].into(), hash[16..32].into())
}
pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
#[cfg(any(target_os = "windows", test))]
pub(crate) fn windows_xml(value: &Notification) -> String {
    let image = value
        .image
        .as_ref()
        .and_then(|path| url::Url::from_file_path(path).ok())
        .map(|url| {
            format!(
                "<image placement=\"appLogoOverride\" hint-crop=\"circle\" src=\"{}\"/>",
                escape(url.as_str())
            )
        })
        .unwrap_or_default();
    let actions: String = value
        .actions
        .iter()
        .filter(|(id, _)| id != "default")
        .map(|(id, label)| {
            format!(
                "<action content=\"{}\" arguments=\"{}\" activationType=\"foreground\"/>",
                escape(label),
                escape(id)
            )
        })
        .collect();
    let sound = if value.sound == Sound::Silent {
        "<audio silent=\"true\"/>"
    } else {
        "<audio src=\"ms-winsoundevent:Notification.Default\"/>"
    };
    format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text>{image}</binding></visual><actions>{actions}</actions>{sound}</toast>",
        escape(&value.title),
        escape(&value.body)
    )
}

/// Values of the app's `AppUserModelId` registry key. `IconUri` names the
/// logo tile Windows shows on the app's toasts; without it they show a blank
/// icon. The tile is opaque, so `IconBackgroundColor` stays unset (setting it
/// did not stop the dark theme from inverting a monochrome icon).
#[cfg(any(target_os = "windows", test))]
pub(crate) fn windows_identity(app: &App) -> Vec<(&'static str, String)> {
    let mut values = vec![("DisplayName", app.name.clone())];
    if let Some(path) = &app.icon_file {
        values.push(("IconUri", path.to_string_lossy().into_owned()));
    }
    values
}

/// Permission from `ToastNotifier.Setting`: whether it is enabled, or the
/// HRESULT it failed with. An AppUserModelID without a Start menu shortcut or
/// a package has no notification settings, and Windows reports
/// `ERROR_NOT_FOUND`. The user has turned nothing off, so a toast may be
/// shown; treating it as a failure kept every such app's toasts from showing.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn windows_permission(setting: Result<bool, i32>) -> Result<Permission, Error> {
    /// `HRESULT_FROM_WIN32(ERROR_NOT_FOUND)`.
    const ELEMENT_NOT_FOUND: i32 = 0x8007_0490_u32 as i32;
    match setting {
        Ok(true) => Ok(Permission::Granted),
        Ok(false) => Ok(Permission::Denied),
        Err(ELEMENT_NOT_FOUND) => Ok(Permission::NotDetermined),
        Err(_) => Err(Error::Delivery),
    }
}

/// The Freedesktop `app_icon`: the theme name while an installed icon carries
/// it, so packaged apps follow the theme, and the app's logo file otherwise.
#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
pub(crate) fn linux_app_icon(app: &App, installed: impl FnOnce(&str) -> bool) -> String {
    match &app.icon_file {
        Some(file)
            if !app.icon.starts_with('/')
                && !app.icon.starts_with("file://")
                && !installed(&app.icon) =>
        {
            file.to_string_lossy().into_owned()
        }
        _ => app.icon.clone(),
    }
}

/// Where an installed app puts its icon, in the icon theme specification's
/// order: `~/.icons`, then `icons` in each XDG data folder, then `pixmaps`.
#[cfg(any(target_os = "linux", target_os = "freebsd", all(unix, test)))]
pub(crate) fn linux_icon_folders(
    home: Option<PathBuf>,
    data_home: Option<PathBuf>,
    data_dirs: Option<std::ffi::OsString>,
) -> Vec<PathBuf> {
    let data_home = data_home
        .filter(|path| path.is_absolute())
        .or_else(|| home.as_ref().map(|home| home.join(".local/share")));
    let data_dirs: Vec<PathBuf> = data_dirs
        .filter(|dirs| !dirs.is_empty())
        .map(|dirs| std::env::split_paths(&dirs).collect())
        .unwrap_or_else(|| vec!["/usr/local/share".into(), "/usr/share".into()]);
    home.map(|home| home.join(".icons"))
        .into_iter()
        .chain(
            data_home
                .into_iter()
                .chain(data_dirs.into_iter().filter(|dir| dir.is_absolute()))
                .map(|dir| dir.join("icons")),
        )
        .chain([
            #[cfg(target_os = "freebsd")]
            PathBuf::from("/usr/local/share/pixmaps"),
            PathBuf::from("/usr/share/pixmaps"),
        ])
        .collect()
}

/// Whether `name` is installed in the `hicolor` theme, which every icon theme
/// falls back to and where applications install their icons, or as a pixmap.
/// `subfolders` lists a folder's subfolders; `is_file` checks one path.
#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
pub(crate) fn linux_icon_installed(
    name: &str,
    folders: &[PathBuf],
    subfolders: impl Fn(&Path) -> Vec<PathBuf>,
    is_file: impl Fn(&Path) -> bool,
) -> bool {
    const EXTENSIONS: [&str; 3] = ["png", "svg", "xpm"];
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\', '\0']) {
        return false;
    }
    let found = |folder: &Path| {
        EXTENSIONS
            .iter()
            .any(|extension| is_file(&folder.join(format!("{name}.{extension}"))))
    };
    folders.iter().any(|folder| {
        found(folder)
            || subfolders(&folder.join("hicolor"))
                .iter()
                .any(|size| found(&size.join("apps")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_app_without_windows_notification_settings_may_still_show_toasts() {
        assert_eq!(windows_permission(Ok(true)), Ok(Permission::Granted));
        assert_eq!(windows_permission(Ok(false)), Ok(Permission::Denied));
        assert_eq!(
            windows_permission(Err(0x8007_0490_u32 as i32)),
            Ok(Permission::NotDetermined)
        );
        assert_eq!(
            windows_permission(Err(0x8000_4005_u32 as i32)),
            Err(Error::Delivery)
        );
    }
    #[test]
    fn windows_identity_names_the_logo_only_when_given() {
        let app = App::new("com.example.app", "Example");
        assert_eq!(
            windows_identity(&app),
            vec![("DisplayName", "Example".to_owned())]
        );
        let logo = std::env::temp_dir().join("example.ico");
        assert_eq!(
            windows_identity(&App {
                icon_file: Some(logo.clone()),
                ..app
            }),
            vec![
                ("DisplayName", "Example".to_owned()),
                ("IconUri", logo.to_string_lossy().into_owned()),
            ]
        );
    }
    #[test]
    fn linux_icon_follows_the_theme_and_falls_back_to_the_logo() {
        let named = App::new("com.example.app", "Example").icon("example");
        assert_eq!(linux_app_icon(&named, |_| false), "example");
        let logo = std::env::temp_dir().join("example.png");
        let app = App {
            icon_file: Some(logo.clone()),
            ..named.clone()
        };
        assert_eq!(linux_app_icon(&app, |name| name == "example"), "example");
        assert_eq!(
            linux_app_icon(&app, |_| false),
            logo.to_string_lossy().into_owned()
        );
        let path = app.icon("/opt/example/icon.png");
        assert_eq!(linux_app_icon(&path, |_| false), "/opt/example/icon.png");
    }
    // Unix paths only: on Windows `/usr/share` is not absolute.
    #[cfg(unix)]
    #[test]
    fn linux_icon_folders_follow_the_icon_theme_specification() {
        assert_eq!(
            linux_icon_folders(Some("/home/a".into()), None, None),
            [
                "/home/a/.icons",
                "/home/a/.local/share/icons",
                "/usr/local/share/icons",
                "/usr/share/icons",
                #[cfg(target_os = "freebsd")]
                "/usr/local/share/pixmaps",
                "/usr/share/pixmaps",
            ]
            .map(PathBuf::from)
        );
        assert_eq!(
            linux_icon_folders(
                None,
                Some("/data".into()),
                Some("/flatpak/share:relative:/usr/share".into())
            ),
            [
                "/data/icons",
                "/flatpak/share/icons",
                "/usr/share/icons",
                #[cfg(target_os = "freebsd")]
                "/usr/local/share/pixmaps",
                "/usr/share/pixmaps"
            ]
            .map(PathBuf::from)
        );
    }
    #[test]
    fn linux_icon_is_found_in_hicolor_or_pixmaps_only() {
        let folders = [PathBuf::from("/share/icons"), PathBuf::from("/pixmaps")];
        let installed = |files: &[&str], name: &str| {
            linux_icon_installed(
                name,
                &folders,
                |folder| {
                    if folder == Path::new("/share/icons/hicolor") {
                        vec![folder.join("48x48"), folder.join("scalable")]
                    } else {
                        Vec::new()
                    }
                },
                |path| files.iter().any(|file| path == Path::new(file)),
            )
        };
        assert!(installed(
            &["/share/icons/hicolor/scalable/apps/example.svg"],
            "example"
        ));
        assert!(installed(&["/pixmaps/example.png"], "example"));
        assert!(!installed(
            &["/share/icons/Adwaita/48x48/apps/example.png"],
            "example"
        ));
        assert!(!installed(
            &["/share/icons/hicolor/48x48/apps/other.png"],
            "example"
        ));
        assert!(!installed(&["/share/icons/hicolor/48x48/apps/..png"], "."));
        assert!(!installed(
            &["/share/icons/hicolor/48x48/apps/a/b.png"],
            "a/b"
        ));
    }
    #[test]
    fn windows_payload_cannot_inject_xml_or_actions() {
        let payload = windows_xml(
            &Notification::new("A < B")
                .body("a & b")
                .action("open\"x", "<open>")
                .sound(Sound::Silent),
        );
        assert!(payload.contains("A &lt; B"));
        assert!(payload.contains("a &amp; b"));
        assert!(payload.contains("arguments=\"open&quot;x\""));
        assert!(payload.contains("content=\"&lt;open&gt;\""));
        assert!(payload.contains("<audio silent=\"true\"/>"));
    }
    #[test]
    fn stable_windows_ids_fit_both_native_limits() {
        let (tag, group) = windows_tags("account-1/chat-42/reply-3");
        assert_eq!(tag.len(), 16);
        assert_eq!(group.len(), 16);
        assert_eq!(
            (tag.clone(), group.clone()),
            windows_tags("account-1/chat-42/reply-3")
        );
        assert_ne!((tag, group), windows_tags("account-2/chat-42/reply-3"));
    }
}

/// Bounded native ID history. The Linux session owns one instance, so a new
/// notification server starts with an empty history even if it reuses IDs.
#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
#[derive(Default)]
pub(crate) struct History(std::collections::VecDeque<(String, String, u32)>);
#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
impl History {
    pub(crate) fn get(&self, app: &str, key: &str) -> Option<u32> {
        self.0
            .iter()
            .find(|(a, k, _)| a == app && k == key)
            .map(|(_, _, id)| *id)
    }
    pub(crate) fn remember(&mut self, app: &str, key: &str, id: u32) {
        self.0.retain(|(a, k, _)| a != app || k != key);
        self.0.push_back((app.into(), key.into(), id));
        while self.0.len() > 256 {
            self.0.pop_front();
        }
    }
    pub(crate) fn forget(&mut self, app: &str, key: &str, expected: u32) {
        self.0
            .retain(|(a, k, id)| a != app || k != key || *id != expected);
    }
}
#[cfg(test)]
mod history_tests {
    use super::*;
    #[test]
    fn retained_ids_are_bounded_and_scoped_to_app_and_generation() {
        let mut history = History::default();
        history.remember("one", "chat", 10);
        history.remember("two", "chat", 20);
        history.forget("one", "chat", 11);
        assert_eq!(history.get("one", "chat"), Some(10));
        history.forget("one", "chat", 10);
        assert_eq!(history.get("two", "chat"), Some(20));
        for id in 0..300 {
            history.remember("one", &id.to_string(), id);
        }
        assert_eq!(history.0.len(), 256);
        assert_eq!(history.get("two", "chat"), None);
        assert_eq!(history.get("one", "299"), Some(299));
    }
    #[test]
    fn plain_text_is_preserved_without_interpreting_markup() {
        assert_eq!(escape("<b>A & B</b>"), "&lt;b&gt;A &amp; B&lt;/b&gt;");
    }
}

/// The action, and the server capability, of KDE's inline reply extension.
#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
pub(crate) const INLINE_REPLY: &str = "inline-reply";

/// The Freedesktop `actions`: each ID followed by its label. The reply field
/// is asked for only where the server offers one; elsewhere it would be a
/// button that does nothing.
#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
pub(crate) fn linux_actions(value: &Notification, replies: bool) -> Vec<&str> {
    let mut actions: Vec<&str> = value
        .actions
        .iter()
        // Such a server would make a second reply field of it.
        .filter(|(id, _)| !replies || id != INLINE_REPLY)
        .flat_map(|(id, label)| [id.as_str(), label.as_str()])
        .collect();
    if let Some(label) = value.reply.as_ref().filter(|_| replies) {
        actions.extend([INLINE_REPLY, label.as_str()]);
    }
    if !value.actions.iter().any(|(id, _)| id == "default") {
        actions.extend(["default", "Open"]);
    }
    actions
}

/// How long a server may refuse a notification that says what the last one said.
/// Plasma does for a second.
#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
pub(crate) const REPEAT: std::time::Duration = std::time::Duration::from_millis(1100);

/// How long to wait before showing again what was refused at `now`, if that may
/// be because a release, which posts the same without its reply field, came
/// just before it. Anything else that is refused stays refused.
#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
pub(crate) fn repeat_wait(
    released: Option<std::time::Instant>,
    now: std::time::Instant,
) -> Option<std::time::Duration> {
    (released? + REPEAT).checked_duration_since(now)
}

/// The notification to leave on the desktop once nobody listens, if it has to
/// change: the same without its reply field, and quiet. A server that showed
/// no field is left alone, since an update may bring the banner back.
#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
pub(crate) fn linux_released(shown: &Notification, replies: bool) -> Option<Notification> {
    (replies && shown.reply.is_some()).then(|| Notification {
        reply: None,
        sound: crate::Sound::Silent,
        ..shown.clone()
    })
}

/// A signal from the Freedesktop notification server about one notification.
#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Signal {
    /// `ActivationToken(id, token)`, which GNOME and KDE send just before
    /// `ActionInvoked` (notification specification 1.2).
    ActivationToken(u32, String),
    /// `ActionInvoked(id, action)`: a click, `default` for the notification
    /// itself.
    ActionInvoked(u32, String),
    /// `NotificationReplied(id, text)`, KDE's inline reply. Plasma sends
    /// `NotificationClosed` right after it.
    NotificationReplied(u32, String),
    /// `NotificationClosed(id, reason)`.
    NotificationClosed(u32),
}

/// One notification's events from the server's signals, in the order they
/// came: the activation token goes with the click that follows it.
#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
pub(crate) struct Clicks {
    id: u32,
    replies: bool,
    token: Option<String>,
}
#[cfg(any(target_os = "linux", target_os = "freebsd", test))]
impl Clicks {
    /// `replies` is whether the server offers inline replies.
    pub(crate) fn new(id: u32, replies: bool) -> Self {
        Self {
            id,
            replies,
            token: None,
        }
    }
    /// The event `signal` ends the notification with, if any. Signals about
    /// other notifications are ignored.
    pub(crate) fn event(&mut self, signal: Signal) -> Option<crate::Event> {
        match signal {
            Signal::ActivationToken(id, token) if id == self.id => {
                self.token = Some(token).filter(|token| !token.is_empty());
                None
            }
            // The field was opened; its text comes in a signal of its own.
            Signal::ActionInvoked(id, action)
                if id == self.id && self.replies && action == INLINE_REPLY =>
            {
                None
            }
            Signal::ActionInvoked(id, action) if id == self.id => {
                Some(crate::Event::clicked(action, self.token.take()))
            }
            Signal::NotificationReplied(id, text) if id == self.id => {
                Some(crate::Event::Replied { text })
            }
            Signal::NotificationClosed(id) if id == self.id => Some(crate::Event::Dismissed),
            _ => None,
        }
    }
}
#[cfg(test)]
mod click_tests {
    use super::*;
    use crate::Event;

    fn events(id: u32, signals: Vec<Signal>) -> Vec<Event> {
        let mut clicks = Clicks::new(id, true);
        signals
            .into_iter()
            .filter_map(|signal| clicks.event(signal))
            .collect()
    }

    /// GNOME's order (ZapFast #1072): the token, then the click.
    #[test]
    fn the_token_goes_with_the_click_that_follows_it() {
        assert_eq!(
            events(
                7,
                vec![
                    Signal::ActivationToken(7, "gnome-shell/1".into()),
                    Signal::ActionInvoked(7, "default".into()),
                ]
            ),
            [Event::Activated {
                activation_token: Some("gnome-shell/1".into())
            }]
        );
        assert_eq!(
            events(
                7,
                vec![
                    Signal::ActivationToken(7, "kde/2".into()),
                    Signal::ActionInvoked(7, "reply".into()),
                ]
            ),
            [Event::Action {
                id: "reply".into(),
                activation_token: Some("kde/2".into())
            }]
        );
    }

    #[test]
    fn a_server_without_tokens_clicks_without_one() {
        assert_eq!(
            events(7, vec![Signal::ActionInvoked(7, "default".into())]),
            [Event::Activated {
                activation_token: None
            }]
        );
        assert_eq!(
            events(
                7,
                vec![
                    Signal::ActivationToken(7, String::new()),
                    Signal::ActionInvoked(7, "default".into()),
                ]
            ),
            [Event::Activated {
                activation_token: None
            }],
            "an empty token is none"
        );
    }

    #[test]
    fn another_notifications_token_is_not_taken() {
        assert_eq!(
            events(
                7,
                vec![
                    Signal::ActivationToken(8, "for-eight".into()),
                    Signal::ActionInvoked(8, "default".into()),
                    Signal::NotificationClosed(8),
                    Signal::ActionInvoked(7, "default".into()),
                ]
            ),
            [Event::Activated {
                activation_token: None
            }]
        );
    }

    #[test]
    fn a_reply_carries_its_text_and_comes_before_the_close() {
        assert_eq!(
            events(
                7,
                vec![
                    Signal::NotificationReplied(8, "for eight".into()),
                    Signal::ActionInvoked(7, INLINE_REPLY.into()),
                    Signal::NotificationReplied(7, "On my way 🙂".into()),
                    Signal::NotificationClosed(7),
                ]
            ),
            [
                Event::Replied {
                    text: "On my way 🙂".into()
                },
                Event::Dismissed
            ],
            "opening the field is not a click, and another's reply is not ours"
        );
    }

    /// Without the capability, `inline-reply` is a button's id like any other.
    #[test]
    fn a_button_named_like_the_reply_field_still_works_elsewhere() {
        let mut clicks = Clicks::new(7, false);
        assert_eq!(
            clicks.event(Signal::ActionInvoked(7, INLINE_REPLY.into())),
            Some(Event::clicked(INLINE_REPLY.into(), None))
        );
    }

    #[test]
    fn a_reply_field_is_asked_for_only_where_the_server_offers_one() {
        let plain = Notification::new("Ada");
        let asking = Notification::new("Ada").reply("Reply");
        assert_eq!(linux_actions(&plain, true), ["default", "Open"]);
        assert_eq!(
            linux_actions(&asking, true),
            ["inline-reply", "Reply", "default", "Open"]
        );
        assert_eq!(linux_actions(&asking, false), ["default", "Open"]);
        assert_eq!(
            linux_actions(&asking.action("default", "Show"), true),
            ["default", "Show", "inline-reply", "Reply"],
            "the ordinary click stays"
        );
    }

    /// Only `Notification::reply` asks for the field, so that each one shown is
    /// listened to and taken away.
    #[test]
    fn a_button_never_becomes_a_reply_field() {
        let button = Notification::new("Ada").action(INLINE_REPLY, "Answer");
        assert_eq!(linux_actions(&button, true), ["default", "Open"]);
        assert_eq!(
            linux_actions(&button, false),
            ["inline-reply", "Answer", "default", "Open"]
        );
        assert_eq!(
            linux_actions(&button.reply("Reply"), true),
            ["inline-reply", "Reply", "default", "Open"]
        );
    }

    #[test]
    fn a_released_notification_changes_only_where_it_showed_a_reply_field() {
        let asking = Notification::new("Ada").body("Hi").reply("Reply");
        let released = linux_released(&asking, true).expect("a reply field to take away");
        assert_eq!(linux_actions(&released, true), ["default", "Open"]);
        assert_eq!((released.title, released.body), ("Ada".into(), "Hi".into()));
        assert_eq!(released.sound, crate::Sound::Silent);
        assert!(linux_released(&asking, false).is_none());
        assert!(linux_released(&Notification::new("Ada"), true).is_none());
    }

    #[test]
    fn only_what_a_release_got_refused_is_shown_again() {
        let ms = std::time::Duration::from_millis;
        let released = std::time::Instant::now();
        assert_eq!(repeat_wait(None, released), None);
        assert_eq!(repeat_wait(Some(released), released), Some(REPEAT));
        assert_eq!(
            repeat_wait(Some(released), released + ms(50)),
            Some(REPEAT - ms(50))
        );
        assert_eq!(repeat_wait(Some(released), released + REPEAT * 2), None);
    }

    #[test]
    fn closing_dismisses() {
        assert_eq!(
            events(
                7,
                vec![
                    Signal::ActivationToken(7, "unused".into()),
                    Signal::NotificationClosed(7),
                ]
            ),
            [Event::Dismissed]
        );
    }
}
