# fastframe-notifications

One notification interface for GUI apps, TUIs and background agents on Linux,
macOS and Windows. Extracted from ZapFast's message notifications and Solco's
background task notifications. No window or egui dependency.

```rust,no_run
use fastframe_notifications::{App, Client, Event, Notification, Sound};
# let logo_png: &[u8] = &[];

let notifications = Client::new(
    App::new("com.example.app", "Example")
        .desktop_entry("example")
        .icon("example")
        // A PNG of the logo, such as include_bytes!("../assets/logo.png"),
        // and a saturated colour from the app's brand.
        .logo(logo_png, [0x6a, 0x4f, 0xd8]),
)?;
let notice = notifications.show_with(
    Notification::new("Export complete")
        .body("24 tracks copied")
        .key("export-42")
        .sound(Sound::Default),
    |event| {
        if let Event::Activated { activation_token } = event {
            // Send a message, with the token, into the app's event queue and
            // wake its UI.
        }
    },
)?;
// Keep `notice` while clicks matter. These calls never wait for the desktop.
notice.update(Notification::new("Export complete").body("Safe to eject"))?;
notice.close();
# Ok::<(), fastframe_notifications::Error>(())
```

`Client::new` starts one background runtime. Delivery, replacement, permission
queries and native callbacks stay off the caller's thread. Up to 64 operations
can be in flight, and the command queue is bounded. `Error::Busy` lets the app
retry or use its existing fallback. Updates on a handle coalesce to the latest
content. Apps should also release old handles, as ZapFast does after 32 waiting
messages, because some desktops retain notification history without reporting
dismissal.

A successful `show` means queued. `Event::Shown` means the OS accepted it,
not that a banner was displayed. Focus, Do Not Disturb, user preferences and
notification service policy still control presentation. `Event::Failed` reports
asynchronous failures without including private notification text. Callbacks
run on the worker, must stay short, and must not call a blocking permission
method. Send events to the app's queue. A panicking callback is contained.

`Notification::reply("Reply")` asks for a text field to answer in, and
`Event::Replied { text }` carries what was typed, once. It is the user's private
text: the crate never logs it, and an app should not either. A reply sent while
a `close` or a release is on its way is still reported.

Dropping the last handle releases its listener and leaves the delivered
notification in OS history, without its reply field, which nobody would hear. `close` removes it, including when delivery was
still in flight. Closing before delivery starts suppresses it. A completion
update immediately followed by dropping the handle is still applied. Reusing
a key serializes delivery with its predecessor and replaces the OS notification;
a stale handle cannot close its replacement.

## Permissions and identity

`permission().await` checks without prompting. `request_permission().await`
requests permission, normally after the user enables notifications. A synchronous
background thread can use `request_permission_blocking()`. Delivery never
requests permission itself. Permission denial is rechecked on later calls so
changes in system settings take effect without a restart.

On macOS the request asks for alerts, sounds and the app icon's badge. macOS
hides the Dock tile's badge from an app registered with Notification Center
unless badges are allowed, and offers the "Badge application icon" switch only
to an app that asked for it. An app answered before it asked for badges asks
again once per process; macOS does not prompt for that, and the answer stays
the user's.

Use the installed application's identity, not another program's identity.
On Windows, `App::new`'s ID must match the shortcut's AppUserModelID. fastframe
registers its display name for portable builds. Such an ID has no
notification settings until Windows has shown its toasts, so it reports
`Permission::NotDetermined` and toasts are still shown. Linux uses the desktop
entry, including Flatpak's exported identity, and the `icon` theme name.

`App::logo` gives the desktops that read the app's icon from a file a PNG of
the logo, and a colour from the app's brand. `Client::new` writes the file on
its worker, to `notification-logo.png` in a folder named after the app's ID in
the per-user cache (`%LOCALAPPDATA%` on Windows, `~/.cache` on Linux), and only
when it changed. Windows registers it as the AppUserModelID's `IconUri`, without
which toasts show a blank icon. It is not the PNG itself but an opaque square of
the colour with the logo centred in four fifths of it: in its dark theme
Windows 11 inverts the colours of an icon it judges monochrome, such as a
one-hue mark on transparency or a dark, mostly grey tile, and it left every
opaque icon framed in a saturated colour alone in both themes. A grey colour
does not help. Linux sends the PNG itself when neither the `hicolor` theme nor
`pixmaps` has the `icon` name, as in a portable archive or a development build;
installed packages keep following the theme. Linux reports `Permission::Unknown`
when the service is available because Freedesktop does not expose per-app
permission settings.

macOS requires a real signed application bundle. Unbundled command-line builds
return `BundleRequired` before accessing the native service. GUI apps already
run the main event loop. A daemon or TUI uses a signed bundled broker whose main
thread calls `run_main(future)` while its async work runs on another runtime.
A sandboxed worker should send authenticated IPC to that broker. No chooser,
AppleScript, Terminal impersonation, or busy-run-loop heuristic is used.

## Platform presentation

| Feature | Linux | macOS | Windows |
| --- | --- | --- | --- |
| Click and named actions while observed | Yes | Yes | Yes |
| Inline reply while observed | From servers that offer `inline-reply` (KDE Plasma) | No, shown without it | No, shown without it |
| Activation token with a click | From servers that send one (GNOME, KDE) | No | No |
| Replace and withdraw by key | Yes, within this client | Yes, including after restart | Yes, including after restart |
| Live progress | Percentage and plain text | Ordinary notifications | Ordinary notifications |
| App icon | Theme icon, or `logo` | Application bundle icon | `logo` on its colour |
| Avatar | Local image | Application icon | Local circular image |
| Default / silent sound | Yes | Yes | Yes |
| Named sound | Sound theme | File in bundle Resources | System default |

`capabilities()` exposes live-progress support and persistent key support. The
OS may ignore optional hints. Linux remembers at most 256 integer IDs without
retaining connections; keys cannot be recovered after a process restart. Apps
keep their own durable routing data for a stable key. Never put message bodies
or credentials in keys. Click callbacks belong to the running process; the
crate does not install an app-launch COM service or persist application routing.

## Activation tokens

A click on Linux comes with an xdg-activation token when the notification
server sends one: GNOME and KDE emit `ActivationToken` just before
`ActionInvoked` (notification specification 1.2), and
`Event::Activated { activation_token }` and `Event::Action { activation_token, .. }`
carry it. It is `None` on macOS, Windows and servers that send none.

GNOME shows the app as starting (a busy cursor and spinner) from the click
until a window is activated with that token, and gives up after about 30
seconds. An app that raises a window in answer to the click should do so with
the token, once, on its UI thread:

- **A new window** (a hidden app showing its window, or an app that reopens
  its window to bring it forward on Wayland, as ZapFast does): create it with
  winit's `WindowAttributesExtStartupNotify::with_activation_token(
  ActivationToken::from_raw(token))`. eframe from the apps' egui fork reads
  `XDG_ACTIVATION_TOKEN` (and X11's `DESKTOP_STARTUP_ID`) at every window it
  creates and clears them, so setting `XDG_ACTIVATION_TOKEN` to the token just
  before that window is created hands it over. winit applies it on Wayland
  and X11.
- **A window that is already open**: winit 0.30 cannot activate an existing
  window with a token. Its Wayland `Window::focus_window` does nothing, and
  `request_activation_token` asks the compositor for a new token to hand to
  another program, which neither raises the window nor ends the spinner.
  Setting the environment variables does nothing for a window that exists.
  Using the token there needs new winit API (`xdg_activation_v1.activate` on
  the window's surface); until then such an app falls back to
  `ViewportCommand::Focus`, and GNOME's spinner runs out its time.

Each token is single use. A token the app does not use expires on its own.

Keep account scoping, visibility, preferences, event deduplication, rate limits
and product text in the app. A daemon should be the single native delivery
owner when a GUI and TUI share it. Browser/native deduplication belongs to that
application's delivery protocol, not the OS backend.

## Tests

The logo tile's composition and the logo file's rewriting are tested on every
platform. Lifecycle tests use a fake backend and controlled futures. They cover close
before and during delivery, releasing observation without removing history,
coalesced updates, completion followed by release, failure reporting and bounded
admission. Text escaping and Windows ID/payload mappings run without native
services. No unit test contacts D-Bus, the registry or Notification Center.
