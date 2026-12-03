//! A tray item with the app's own menu: a StatusNotifierItem on Linux, a
//! notification-area icon on Windows, a menu-bar item on macOS.
//!
//! The app supplies its name, its icon, and the menu; the tray reports what
//! was clicked as [`Event`]s on a channel and calls a wake function so the
//! interface reads them promptly, even while no window exists.
//!
//! ```no_run
//! use fastframe_tray::{Config, EntryUpdate, Event, IconColour, MenuIcon, MenuItem, Tray};
//!
//! fn icon(size: usize) -> Vec<u8> {
//!     vec![255; size * size * 4] // The app draws its RGBA icon here.
//! }
//!
//! let play_icon = MenuIcon::from_rgba(icon(16), 16, 16);
//! let config = Config {
//!     id: "zapfast",
//!     title: "ZapFast".into(),
//!     icon,
//!     template_icon: None,
//!     themed_icon: true,
//!     menu: vec![
//!         MenuItem::action("show", "Show or hide ZapFast"),
//!         MenuItem::Separator,
//!         MenuItem::action("play", "Play").icon(play_icon.expect("16 by 16 pixels")),
//!         MenuItem::Separator,
//!         MenuItem::action("quit", "Quit"),
//!     ],
//! };
//! // `None` when the tray cannot be made at all.
//! let mut tray = Tray::spawn(config, || { /* repaint the window */ });
//! // Whether closing the window should keep the app running: a panel shows
//! // the item now (on Linux one may appear later, as at login).
//! let keep_running = tray.as_ref().is_some_and(Tray::is_shown);
//!
//! // Each frame, and each headless tick:
//! if let Some(tray) = &tray {
//!     for event in tray.events() {
//!         match event {
//!             Event::Toggle => { /* show or hide the window */ }
//!             Event::Show => { /* show the window */ }
//!             Event::Menu("quit") => { /* quit */ }
//!             Event::Menu(_) => {}
//!         }
//!     }
//! }
//! // Entries can change their label, icon, enabled state, or come and go in
//! // their place, and the item can change its icon and tooltip:
//! if let Some(tray) = &mut tray {
//!     tray.set_label("show", "Show ZapFast");
//!     tray.set_menu_icon("play", MenuIcon::from_rgba(icon(16), 16, 16));
//!     tray.set_enabled("show", true);
//!     tray.set_visible("show", true);
//!     tray.set_icon(icon, None);
//!     tray.set_tooltip("ZapFast\nConnected");
//!     // A white or black rendition, to match the panel:
//!     tray.set_icon_colour(IconColour::White);
//!     // Or change several entries in one update, applied in order:
//!     tray.update_entries(&[
//!         EntryUpdate::Label("show", "Show ZapFast".into()),
//!         EntryUpdate::Visible("play", false),
//!         EntryUpdate::Icon("play", None),
//!     ]);
//! }
//! // When a window has been made (macOS creates the item then):
//! if let Some(tray) = &mut tray {
//!     tray.attach();
//! }
//! // While no window exists, wait with `fastframe_tray::idle` so macOS keeps
//! // serving the item.
//! fastframe_tray::idle(std::time::Duration::from_millis(150));
//! ```
//!
//! Per platform:
//!
//! - **Linux**: ksni on its own thread. The item registers even before the
//!   panel is up (an app started at login can beat it), and shows once a
//!   StatusNotifier host appears; [`Tray::is_shown`] says whether one shows
//!   it now. Inside Flatpak the item registers its unique bus name, since the
//!   sandbox does not let it own one.
//! - **Windows**: tray-icon on its own thread with a message loop. A left
//!   click asks to [`Event::Show`] (each release of a double-click arrives
//!   separately, possibly on both sides of window creation, so a toggle
//!   would flicker); the menu opens on right click.
//! - **macOS**: status items live on the main thread and only while AppKit's
//!   event loop runs, so the item is made by the first [`Tray::attach`] (or,
//!   for an app with no window yet, [`Tray::create_item`]), and
//!   [`idle`] runs AppKit's loop while no window exists. A Dock click asks to
//!   [`Event::Show`]. Either click on the menu-bar item opens its menu.
//!
//! The menu handler of tray-icon (muda) is process-wide, and muda keeps the
//! first one installed, ignoring the rest. An app that builds its own muda
//! menus (a macOS menu bar) must install its handler before the tray makes
//! its item, and pass each event to [`claim_menu_event`] first.

use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(windows, target_os = "macos"))]
mod native;
#[cfg(windows)]
mod windows;

/// Draws the app's icon: square RGBA pixels, `size` on each side.
pub type DrawIcon = fn(size: usize) -> Vec<u8>;

/// What the tray shows. The app supplies every label, already translated.
#[derive(Clone, Debug)]
pub struct Config {
    /// The app's short id (`zapfast`): the StatusNotifier id and the tray
    /// thread's name.
    pub id: &'static str,
    /// The app's name (`ZapFast`): the item's title and tooltip.
    pub title: String,
    /// The full-colour icon (Linux, FreeBSD, Windows, and macOS without a
    /// template).
    pub icon: DrawIcon,
    /// A macOS template image: black on transparent, which macOS recolours
    /// to match the menu bar. `None` uses [`Config::icon`] as it is. It is
    /// also the shape [`IconColour::White`] and [`IconColour::Black`] paint.
    pub template_icon: Option<DrawIcon>,
    /// On Linux and FreeBSD, also name the app's installed icon to the panel,
    /// for the hosts that draw only icons they look up by name. Turn it off
    /// for an app whose tray icon differs from its app icon (a glyph, or one
    /// that changes with [`Tray::set_icon`]), since a host that has the name
    /// draws that instead of the pixels. A white or black icon
    /// ([`Tray::set_icon_colour`]) is never named.
    pub themed_icon: bool,
    /// The menu, top to bottom.
    pub menu: Vec<MenuItem>,
}

/// An entry's icon: straight (not premultiplied) RGBA pixels, row by row
/// from the top.
///
/// Equality compares the pixels by content, so two icons built from the same
/// bytes are equal even though each owns its own copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuIcon {
    rgba: Arc<[u8]>,
    width: u32,
    height: u32,
}

impl MenuIcon {
    /// An icon of `width` by `height` pixels, from `width * height * 4` RGBA
    /// bytes.
    ///
    /// Returns `None` when either side is zero or `rgba` is not exactly
    /// `width * height * 4` bytes.
    #[must_use]
    pub fn from_rgba(rgba: Vec<u8>, width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 {
            return None;
        }
        let pixels = usize::try_from(width)
            .ok()?
            .checked_mul(usize::try_from(height).ok()?)?;
        if rgba.len() != pixels.checked_mul(4)? {
            return None;
        }
        Some(Self {
            rgba: rgba.into(),
            width,
            height,
        })
    }

    /// The icon's width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// The icon's height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The icon's RGBA pixels, four bytes each, row by row from the top.
    #[must_use]
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

/// One entry of the tray menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuItem {
    /// A clickable entry. Clicking it sends [`Event::Menu`] with `id`.
    Action {
        /// What [`Event::Menu`] carries back. Unique within the menu.
        id: &'static str,
        /// What the entry says. Change it with [`Tray::set_label`].
        label: String,
        /// Whether the menu shows it. Change it with [`Tray::set_visible`].
        visible: bool,
        /// Whether it can be chosen; a disabled entry is greyed out, as for a
        /// status line. Change it with [`Tray::set_enabled`].
        enabled: bool,
        /// The icon shown beside the label, if any. Change it with
        /// [`Tray::set_menu_icon`].
        icon: Option<MenuIcon>,
    },
    /// A line between groups of entries.
    Separator,
}

impl MenuItem {
    /// A clickable entry, shown and enabled, without an icon.
    pub fn action(id: &'static str, label: impl Into<String>) -> Self {
        Self::Action {
            id,
            label: label.into(),
            visible: true,
            enabled: true,
            icon: None,
        }
    }

    /// The same entry, enabled or greyed out from the start.
    #[must_use]
    pub fn enabled(mut self, can_choose: bool) -> Self {
        if let Self::Action { enabled, .. } = &mut self {
            *enabled = can_choose;
        }
        self
    }

    /// The same entry, shown or hidden from the start. A separator is always
    /// shown.
    #[must_use]
    pub fn visible(mut self, shown: bool) -> Self {
        if let Self::Action { visible, .. } = &mut self {
            *visible = shown;
        }
        self
    }

    /// The same entry with `icon` shown beside its label. A separator has no
    /// icon and is unchanged.
    #[must_use]
    pub fn icon(mut self, icon: MenuIcon) -> Self {
        if let Self::Action { icon: current, .. } = &mut self {
            *current = Some(icon);
        }
        self
    }
}

/// One change to a menu entry, for [`Tray::update_entries`]. The variants
/// name the same changes as [`Tray::set_label`], [`Tray::set_visible`] and
/// [`Tray::set_menu_icon`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryUpdate {
    /// Changes what the entry says.
    Label(&'static str, String),
    /// Shows or hides the entry, keeping its place in the menu.
    Visible(&'static str, bool),
    /// Shows an icon beside the entry's label, or removes it with `None`.
    Icon(&'static str, Option<MenuIcon>),
}

/// What the person did with the tray item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A left click on Linux or FreeBSD: show the window if it is hidden,
    /// hide it otherwise.
    Toggle,
    /// Bring the window up: a left click on Windows, or a Dock click on
    /// macOS (even for a minimized window, which AppKit reports as visible).
    Show,
    /// A menu entry was chosen.
    Menu(&'static str),
}

/// Which rendition of the icon the item shows, so a person can match it to
/// their panel. Change it with [`Tray::set_icon_colour`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum IconColour {
    /// The icon as configured: [`Config::icon`], or on macOS
    /// [`Config::template_icon`] when there is one, which the menu bar draws
    /// black or white to match itself.
    #[default]
    Original,
    /// The icon's shape in white, for a dark panel: [`Config::template_icon`]
    /// (or, without one, [`Config::icon`]) with every pixel white and its
    /// transparency kept. On macOS an ordinary image, which the menu bar
    /// does not recolour.
    White,
    /// The icon's shape in black, for a light panel, as for
    /// [`IconColour::White`].
    Black,
}

#[cfg_attr(
    not(any(
        target_os = "linux",
        target_os = "freebsd",
        windows,
        target_os = "macos"
    )),
    allow(dead_code)
)]
impl IconColour {
    /// The colour every pixel is painted, or `None` to keep the icon's own.
    fn paint(self) -> Option<[u8; 3]> {
        match self {
            Self::Original => None,
            Self::White => Some([255, 255, 255]),
            Self::Black => Some([0, 0, 0]),
        }
    }
}

/// The icons the app supplied and the rendition it asked for.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    not(any(
        target_os = "linux",
        target_os = "freebsd",
        windows,
        target_os = "macos"
    )),
    allow(dead_code)
)]
struct Look {
    icon: DrawIcon,
    template: Option<DrawIcon>,
    colour: IconColour,
}

#[cfg_attr(
    not(any(
        target_os = "linux",
        target_os = "freebsd",
        windows,
        target_os = "macos"
    )),
    allow(dead_code)
)]
impl Look {
    fn new(config: &Config) -> Self {
        Self {
            icon: config.icon,
            template: config.template_icon,
            colour: IconColour::Original,
        }
    }

    /// The RGBA pixels to show at `size`, and whether they are a macOS
    /// template image (only ever on macOS).
    fn pixels(&self, size: usize, macos: bool) -> (Vec<u8>, bool) {
        match (self.colour.paint(), self.template) {
            (None, Some(template)) if macos => (template(size), true),
            (None, _) => ((self.icon)(size), false),
            (Some(rgb), template) => (paint(template.unwrap_or(self.icon)(size), rgb), false),
        }
    }

    /// Whether a Linux panel may draw the app's named icon instead.
    #[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
    fn nameable(&self) -> bool {
        self.colour == IconColour::Original
    }
}

/// Paints every pixel of `rgba` in `rgb`, keeping its transparency, so the
/// shape stays and its colours go.
#[cfg_attr(
    not(any(
        target_os = "linux",
        target_os = "freebsd",
        windows,
        target_os = "macos"
    )),
    allow(dead_code)
)]
fn paint(mut rgba: Vec<u8>, rgb: [u8; 3]) -> Vec<u8> {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel[..3].copy_from_slice(&rgb);
    }
    rgba
}

/// The tray item. Dropping it removes the item on Linux and Windows; the
/// macOS item lives until the process ends.
pub struct Tray {
    events: Receiver<Event>,
    #[cfg(any(
        target_os = "linux",
        target_os = "freebsd",
        windows,
        target_os = "macos"
    ))]
    host: Host,
    #[cfg(any(
        target_os = "linux",
        target_os = "freebsd",
        windows,
        target_os = "macos"
    ))]
    look: Look,
}

impl std::fmt::Debug for Tray {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tray").finish_non_exhaustive()
    }
}

impl Tray {
    /// Registers the item, or returns `None` when it cannot be made (no
    /// session bus, or an OS error). On Linux and FreeBSD the item registers
    /// even while no panel shows it yet; ask [`is_shown`](Self::is_shown)
    /// before letting a closed window keep the app running.
    ///
    /// `wake` is called after each event is queued, from the tray's thread.
    pub fn spawn(config: Config, wake: impl Fn() + Send + Sync + 'static) -> Option<Self> {
        let (sender, events) = std::sync::mpsc::channel();
        let router = Router::new(sender, Arc::new(wake), &config.menu);
        #[cfg(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        ))]
        let look = Look::new(&config);
        #[cfg(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        ))]
        match Host::start(config, router) {
            Ok(host) => Some(Self { events, host, look }),
            Err(error) => {
                log::info!("no system tray available: {error}");
                None
            }
        }
        #[cfg(not(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        )))]
        {
            let _ = (config, router, events);
            log::info!("no system tray on this platform");
            None
        }
    }

    /// The events since the last call, oldest first.
    pub fn events(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }

    /// Applies several entry changes in one update, in the order given, so
    /// the panel or native menu is touched once rather than once per
    /// property. Unknown ids are ignored, and an empty batch does nothing.
    ///
    /// A batch applies in order: a label set twice ends with the last one,
    /// and hiding an entry before showing it leaves it shown. Callers that
    /// rearrange entries do the hiding before the showing.
    pub fn update_entries(&mut self, updates: &[EntryUpdate]) {
        #[cfg(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        ))]
        if !updates.is_empty() {
            self.host.update_entries(updates);
        }
        #[cfg(not(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        )))]
        let _ = updates;
    }

    /// Changes what the entry `id` says (Play or Pause, say). Unknown ids
    /// are ignored.
    pub fn set_label(&mut self, id: &str, label: impl Into<String>) {
        #[cfg(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        ))]
        self.host.set_label(id, label.into());
        #[cfg(not(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        )))]
        let _ = (id, label);
    }

    /// Shows or hides the entry `id` (an action that only applies while a
    /// setting is on, say), keeping its place in the menu. Unknown ids are
    /// ignored.
    pub fn set_visible(&mut self, id: &str, visible: bool) {
        #[cfg(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        ))]
        self.host.set_visible(id, visible);
        #[cfg(not(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        )))]
        let _ = (id, visible);
    }

    /// Greys out the entry `id`, or lets it be chosen again. Unknown ids are
    /// ignored.
    pub fn set_enabled(&mut self, id: &str, enabled: bool) {
        #[cfg(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        ))]
        self.host.set_enabled(id, enabled);
        #[cfg(not(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        )))]
        let _ = (id, enabled);
    }

    /// Shows `icon` beside the entry `id`'s label, or removes it with
    /// `None`. Unknown ids are ignored. The icon keeps its own size, which
    /// the menu scales as it draws it.
    pub fn set_menu_icon(&mut self, id: &str, icon: Option<MenuIcon>) {
        #[cfg(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        ))]
        self.host.set_menu_icon(id, icon);
        #[cfg(not(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        )))]
        let _ = (id, icon);
    }

    /// Changes the icon (dimmed while offline, say), with its macOS template
    /// image as in [`Config`]. The rendition chosen with
    /// [`set_icon_colour`](Self::set_icon_colour) stays.
    pub fn set_icon(&mut self, icon: DrawIcon, template_icon: Option<DrawIcon>) {
        #[cfg(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        ))]
        {
            self.look.icon = icon;
            self.look.template = template_icon;
            self.host.set_look(self.look);
        }
        #[cfg(not(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        )))]
        let _ = (icon, template_icon);
    }

    /// Shows the icon as it is, or in white or black to match the panel
    /// (see [`IconColour`]), in place: the item and its menu stay. The item
    /// starts with [`IconColour::Original`].
    pub fn set_icon_colour(&mut self, colour: IconColour) {
        #[cfg(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        ))]
        if self.look.colour != colour {
            self.look.colour = colour;
            self.host.set_look(self.look);
        }
        #[cfg(not(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        )))]
        let _ = colour;
    }

    /// Changes the tooltip, which is the app's title until this is called.
    /// On Linux and FreeBSD the first line is the tooltip's title and the
    /// rest its detail; elsewhere the text is shown as it is.
    pub fn set_tooltip(&mut self, text: impl Into<String>) {
        #[cfg(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        ))]
        self.host.set_tooltip(text.into());
        #[cfg(not(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        )))]
        let _ = text;
    }

    /// Whether a panel shows the item now, so closing the window can keep
    /// the app running. On Linux and FreeBSD a panel may come and go (it
    /// starts after an app launched at login, or a desktop has none); on
    /// Windows and macOS the item is always shown.
    #[must_use]
    pub fn is_shown(&self) -> bool {
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        return self.host.is_shown();
        #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
        true
    }

    /// Makes the item now, without bringing the app forward, for an app that
    /// starts with no window (in the background at login). On macOS the item
    /// is otherwise made by the first [`attach`](Self::attach), which also
    /// activates the app; keep AppKit running with [`idle`] meanwhile.
    /// Elsewhere the item exists from [`spawn`](Self::spawn), and this does
    /// nothing.
    pub fn create_item(&mut self) {
        #[cfg(target_os = "macos")]
        self.host.create_item();
    }

    /// A window exists. On macOS the first call makes the item, and each
    /// call brings the application forward; elsewhere it does nothing.
    pub fn attach(&mut self) {
        #[cfg(any(
            target_os = "linux",
            target_os = "freebsd",
            windows,
            target_os = "macos"
        ))]
        self.host.attach();
    }
}

/// The Dock icon alone, for a macOS app that keeps running with its window
/// closed but shows no menu-bar item: the Dock is how the person sees it is
/// running and gets the window back.
///
/// A click on the Dock icon is [`Event::Show`], as with a [`Tray`] on macOS,
/// even for a minimized window (AppKit calls that visible). Elsewhere a
/// `Dock` never reports anything: those platforms bring the window back
/// through a [`Tray`] instead.
///
/// ```no_run
/// use fastframe_tray::{Dock, Event};
///
/// let mut dock = Dock::spawn(|| { /* repaint the window, or wake the app */ });
/// // When a window has been made (winit's application delegate exists then):
/// dock.attach();
/// // Each frame, and each headless tick:
/// for event in dock.events() {
///     if event == Event::Show { /* open or raise the window */ }
/// }
/// // While no window exists, wait with `fastframe_tray::idle`, so AppKit
/// // keeps answering the Dock.
/// fastframe_tray::idle(std::time::Duration::from_millis(150));
/// ```
pub struct Dock {
    events: Receiver<Event>,
    #[cfg(target_os = "macos")]
    router: Router,
}

impl std::fmt::Debug for Dock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Dock").finish_non_exhaustive()
    }
}

impl Dock {
    /// Gets ready to hear Dock clicks. `wake` is called after each one is
    /// queued, so the app reads it promptly with or without a window.
    pub fn spawn(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let (sender, events) = std::sync::mpsc::channel();
        #[cfg(target_os = "macos")]
        {
            Self {
                events,
                router: Router::new(sender, Arc::new(wake), &[]),
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (sender, wake);
            Self { events }
        }
    }

    /// The Dock clicks since the last call, oldest first.
    pub fn events(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }

    /// A window exists. On macOS this installs the Dock's reopen handler on
    /// winit's application delegate, which exists once the first window has
    /// been made; later calls change nothing. Elsewhere it does nothing.
    ///
    /// A [`Tray`] made on macOS installs the same handler, and the most
    /// recent of the two to attach receives the clicks; an app needs only
    /// one of them.
    pub fn attach(&mut self) {
        #[cfg(target_os = "macos")]
        macos::attach_dock(&self.router);
    }
}

/// Waits `duration` while no window exists.
///
/// On macOS this runs AppKit's event loop, so the menu-bar item, the Dock
/// and the app menus keep answering. On Windows it answers the thread's
/// window messages, so Windows never calls the app hung while it sits in
/// the tray (winit keeps a window on this thread between windows). On Linux
/// the tray has its own thread and this sleeps.
pub fn idle(duration: Duration) {
    #[cfg(target_os = "macos")]
    macos::pump(duration);
    #[cfg(windows)]
    windows::idle(duration);
    #[cfg(not(any(target_os = "macos", windows)))]
    std::thread::sleep(duration);
}

/// Routes a muda menu event to the tray when its id is one of the tray's,
/// and returns whether it was.
///
/// The tray installs muda's process-wide handler when it makes its item
/// (Windows: [`Tray::spawn`]; macOS: the first [`Tray::attach`]), and passes
/// the handler it found there every event that is not its own. muda keeps the
/// last handler it is given, so an app with its own handler, for its macOS
/// menu bar say, that installs it after the tray replaces the tray's, and
/// must call this first (ZapFast #215). Calling it first works in either
/// order:
///
/// ```ignore
/// MenuEvent::set_event_handler(Some(Arc::new(|event: MenuEvent| {
///     if fastframe_tray::claim_menu_event(&event.id.0) {
///         return;
///     }
///     // The app's own menu ids.
/// })));
/// ```
///
/// Always `false` on Linux, where the tray does not use muda.
pub fn claim_menu_event(id: &str) -> bool {
    ROUTER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .is_some_and(|router| router.menu(id))
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
use linux::Host;
#[cfg(target_os = "macos")]
use macos::Host;
#[cfg(windows)]
use windows::Host;

type Wake = Arc<dyn Fn() + Send + Sync>;

/// The router muda's process-wide handler reaches, once an item exists.
static ROUTER: Mutex<Option<Router>> = Mutex::new(None);

/// Prefixes the tray's muda ids so they never collide with the app's.
const ID_PREFIX: &str = "fastframe-tray:";

/// The muda id of the tray entry `id`.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
fn menu_id(id: &str) -> String {
    format!("{ID_PREFIX}{id}")
}

/// Sends events to the app and wakes it.
#[derive(Clone)]
struct Router {
    events: Sender<Event>,
    wake: Wake,
    ids: Vec<&'static str>,
}

impl Router {
    fn new(events: Sender<Event>, wake: Wake, menu: &[MenuItem]) -> Self {
        let ids = menu
            .iter()
            .filter_map(|item| match item {
                MenuItem::Action { id, .. } => Some(*id),
                MenuItem::Separator => None,
            })
            .collect();
        Self { events, wake, ids }
    }

    fn send(&self, event: Event) {
        if self.events.send(event).is_ok() {
            (self.wake)();
        }
    }

    /// Sends [`Event::Menu`] for a muda id of this tray.
    fn menu(&self, muda_id: &str) -> bool {
        let Some(id) = muda_id
            .strip_prefix(ID_PREFIX)
            .and_then(|id| self.ids.iter().find(|known| **known == id))
        else {
            return false;
        };
        self.send(Event::Menu(id));
        true
    }

    /// Makes this the router for [`claim_menu_event`].
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    fn install(&self) {
        *ROUTER
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(self.clone());
    }
}

/// A native icon's primary-click action, or `None` to open its menu.
#[cfg(any(windows, target_os = "macos", test))]
fn native_left_click(on_macos: bool) -> Option<Event> {
    if on_macos { None } else { Some(Event::Show) }
}

/// Applies `updates` to `menu` in order, ignoring unknown ids.
#[cfg(any(target_os = "linux", target_os = "freebsd", target_os = "macos", test))]
fn apply_entry_updates(menu: &mut [MenuItem], updates: &[EntryUpdate]) {
    for update in updates {
        match update {
            EntryUpdate::Label(id, label) => {
                set_label(menu, id, label.clone());
            }
            EntryUpdate::Visible(id, visible) => {
                set_visible(menu, id, *visible);
            }
            EntryUpdate::Icon(id, icon) => {
                set_menu_icon(menu, id, icon.clone());
            }
        }
    }
}

/// Changes the label of `id` in `menu`; whether it was there.
#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "macos",
    windows,
    test
))]
fn set_label(menu: &mut [MenuItem], id: &str, new: String) -> bool {
    for item in menu {
        if let MenuItem::Action {
            id: known, label, ..
        } = item
            && *known == id
        {
            *label = new;
            return true;
        }
    }
    false
}

/// Enables or greys out `id` in `menu`; whether it was there.
#[cfg(any(target_os = "linux", target_os = "freebsd", target_os = "macos", test))]
fn set_enabled(menu: &mut [MenuItem], id: &str, can_choose: bool) -> bool {
    for item in menu {
        if let MenuItem::Action {
            id: known, enabled, ..
        } = item
            && *known == id
        {
            *enabled = can_choose;
            return true;
        }
    }
    false
}

/// Shows `icon` beside `id` in `menu`, or removes it; whether it changed.
#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "macos",
    windows,
    test
))]
fn set_menu_icon(menu: &mut [MenuItem], id: &str, icon: Option<MenuIcon>) -> bool {
    for item in menu {
        if let MenuItem::Action {
            id: known,
            icon: current,
            ..
        } = item
            && *known == id
        {
            let changed = *current != icon;
            *current = icon;
            return changed;
        }
    }
    false
}

/// Shows or hides `id` in `menu`; whether its visibility changed.
#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "macos",
    windows,
    test
))]
fn set_visible(menu: &mut [MenuItem], id: &str, shown: bool) -> bool {
    for item in menu {
        if let MenuItem::Action {
            id: known, visible, ..
        } = item
            && *known == id
        {
            let changed = *visible != shown;
            *visible = shown;
            return changed;
        }
    }
    false
}

/// Where the entry `id` sits among the entries `menu` shows: the position a
/// native menu, which holds only what it shows, inserts it at.
#[cfg(any(target_os = "macos", windows, test))]
fn shown_position(menu: &[MenuItem], id: &str) -> Option<usize> {
    let mut position = 0;
    for item in menu {
        match item {
            MenuItem::Action { id: known, .. } if *known == id => return Some(position),
            MenuItem::Action { visible: false, .. } => {}
            MenuItem::Action { .. } | MenuItem::Separator => position += 1,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn router() -> (Router, Receiver<Event>, Arc<AtomicUsize>) {
        let (sender, events) = std::sync::mpsc::channel();
        let woken = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&woken);
        let menu = [
            MenuItem::action("show", "Show"),
            MenuItem::Separator,
            MenuItem::action("quit", "Quit"),
        ];
        let wake: Wake = Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        });
        (Router::new(sender, wake, &menu), events, woken)
    }

    /// Elsewhere than macOS a `Dock` hears nothing and its calls do
    /// nothing, so an app can hold one on every platform.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn a_dock_off_macos_reports_nothing() {
        let mut dock = Dock::spawn(|| {});
        dock.attach();
        assert!(dock.events().is_empty());
    }

    #[test]
    fn every_event_is_queued_and_wakes_the_app() {
        let (router, events, woken) = router();
        router.send(Event::Show);
        router.send(Event::Toggle);
        assert_eq!(
            events.try_iter().collect::<Vec<_>>(),
            [Event::Show, Event::Toggle]
        );
        assert_eq!(woken.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_closed_app_is_not_woken() {
        let (router, events, woken) = router();
        drop(events);
        router.send(Event::Show);
        assert_eq!(woken.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn only_the_trays_own_menu_ids_are_claimed() {
        let (router, events, _) = router();
        assert!(router.menu(&menu_id("quit")));
        assert!(!router.menu("quit"), "an app menu id with the same name");
        assert!(!router.menu(&menu_id("unknown")));
        assert!(!router.menu("about"));
        assert_eq!(events.try_iter().collect::<Vec<_>>(), [Event::Menu("quit")]);
    }

    #[test]
    fn claiming_goes_through_the_installed_router() {
        let (router, events, _) = router();
        router.install();
        assert!(claim_menu_event(&menu_id("show")));
        assert!(!claim_menu_event("show"));
        assert_eq!(events.try_recv(), Ok(Event::Menu("show")));
        *ROUTER.lock().unwrap() = None;
        assert!(!claim_menu_event(&menu_id("show")));
    }

    /// A macOS menu click must not also toggle the window. On Windows each
    /// release of a double-click asks to show, so the second cannot hide it.
    #[test]
    fn native_clicks_open_the_menu_on_macos_and_show_the_window_on_windows() {
        assert_eq!(native_left_click(true), None);
        assert_eq!(native_left_click(false), Some(Event::Show));
    }

    #[test]
    fn labels_change_by_id() {
        let mut menu = vec![
            MenuItem::action("play", "Play"),
            MenuItem::Separator,
            MenuItem::action("quit", "Quit"),
        ];
        assert!(set_label(&mut menu, "play", "Pause".into()));
        assert!(!set_label(&mut menu, "missing", "x".into()));
        assert_eq!(menu[0], MenuItem::action("play", "Pause"));
        assert_eq!(menu[2], MenuItem::action("quit", "Quit"));
    }

    #[test]
    fn entries_start_shown_unless_asked_and_separators_stay() {
        assert_eq!(
            MenuItem::action("lock", "Lock").visible(false),
            MenuItem::Action {
                id: "lock",
                label: "Lock".into(),
                visible: false,
                enabled: true,
                icon: None,
            }
        );
        assert_eq!(MenuItem::Separator.visible(false), MenuItem::Separator);
    }

    #[test]
    fn entries_can_be_greyed_out_from_the_start_or_later() {
        let mut menu = vec![
            MenuItem::action("status", "Online").enabled(false),
            MenuItem::action("pause", "Pause"),
        ];
        assert!(matches!(menu[0], MenuItem::Action { enabled: false, .. }));
        assert!(set_enabled(&mut menu, "pause", false));
        assert!(set_enabled(&mut menu, "status", true));
        assert!(!set_enabled(&mut menu, "missing", false));
        assert_eq!(menu[0], MenuItem::action("status", "Online"));
        assert_eq!(menu[1], MenuItem::action("pause", "Pause").enabled(false));
        assert_eq!(MenuItem::Separator.enabled(false), MenuItem::Separator);
    }

    #[test]
    fn visibility_changes_by_id_and_reports_a_change() {
        let mut menu = vec![
            MenuItem::action("show", "Show"),
            MenuItem::action("lock", "Lock").visible(false),
        ];
        assert!(set_visible(&mut menu, "lock", true));
        assert!(!set_visible(&mut menu, "lock", true), "already shown");
        assert!(!set_visible(&mut menu, "missing", false));
        assert_eq!(menu[1], MenuItem::action("lock", "Lock"));
        assert!(set_visible(&mut menu, "lock", false));
        assert_eq!(menu[1], MenuItem::action("lock", "Lock").visible(false));
    }

    #[test]
    fn an_icon_is_checked_and_kept_by_the_entry() {
        let rgba = vec![1, 2, 3, 4, 5, 6, 7, 8];
        let icon = MenuIcon::from_rgba(rgba.clone(), 2, 1).expect("2 by 1");
        assert_eq!((icon.width(), icon.height()), (2, 1));
        assert_eq!(icon.rgba(), rgba);
        assert_eq!(
            icon,
            MenuIcon::from_rgba(rgba.clone(), 2, 1).expect("the same pixels")
        );
        assert_ne!(
            icon,
            MenuIcon::from_rgba(vec![1, 2, 3, 4, 5, 6, 7, 9], 2, 1).expect("one pixel differs")
        );
        assert_eq!(MenuIcon::from_rgba(Vec::new(), 0, 0), None);
        assert_eq!(MenuIcon::from_rgba(Vec::new(), 1, 1), None);
        assert_eq!(MenuIcon::from_rgba(vec![0; 3], 1, 1), None);
        assert_eq!(MenuIcon::from_rgba(vec![0; 9], 1, 1), None);

        let entry = MenuItem::action("play", "Play").icon(icon.clone());
        assert_eq!(
            entry,
            MenuItem::Action {
                id: "play",
                label: "Play".into(),
                visible: true,
                enabled: true,
                icon: Some(icon.clone()),
            }
        );
        assert_eq!(MenuItem::Separator.icon(icon), MenuItem::Separator);
    }

    #[test]
    fn entry_icons_change_by_id_and_report_a_change() {
        let icon = MenuIcon::from_rgba(vec![10, 20, 30, 255], 1, 1).expect("1 by 1");
        let mut menu = vec![
            MenuItem::action("play", "Play"),
            MenuItem::action("quit", "Quit"),
        ];
        assert_eq!(menu[0], MenuItem::action("play", "Play"), "no icon yet");
        assert!(set_menu_icon(&mut menu, "play", Some(icon.clone())));
        assert_eq!(menu[0], MenuItem::action("play", "Play").icon(icon.clone()));
        assert!(
            !set_menu_icon(&mut menu, "play", Some(icon.clone())),
            "already shown"
        );
        assert!(
            !set_menu_icon(&mut menu, "missing", Some(icon)),
            "unknown id"
        );
        assert_eq!(menu[1], MenuItem::action("quit", "Quit"));
        assert!(set_menu_icon(&mut menu, "play", None));
        assert_eq!(menu[0], MenuItem::action("play", "Play"), "removed");
        assert!(!set_menu_icon(&mut menu, "play", None), "already gone");
    }

    #[test]
    fn a_batch_applies_labels_visibility_and_icons() {
        let icon = MenuIcon::from_rgba(vec![9, 8, 7, 255], 1, 1).expect("1 by 1");
        let mut menu = vec![
            MenuItem::action("play", "Play"),
            MenuItem::action("lock", "Lock"),
            MenuItem::action("quit", "Quit"),
        ];
        apply_entry_updates(
            &mut menu,
            &[
                EntryUpdate::Label("play", "Pause".into()),
                EntryUpdate::Visible("lock", false),
                EntryUpdate::Icon("play", Some(icon.clone())),
            ],
        );
        assert_eq!(menu[0], MenuItem::action("play", "Pause").icon(icon));
        assert_eq!(menu[1], MenuItem::action("lock", "Lock").visible(false));
        assert_eq!(menu[2], MenuItem::action("quit", "Quit"));
    }

    #[test]
    fn a_batch_applies_in_the_order_given() {
        let icon = MenuIcon::from_rgba(vec![1, 2, 3, 4], 1, 1).expect("1 by 1");
        let mut menu = vec![MenuItem::action("play", "Play")];
        apply_entry_updates(
            &mut menu,
            &[
                EntryUpdate::Label("play", "First".into()),
                EntryUpdate::Visible("play", false),
                EntryUpdate::Icon("play", Some(icon)),
                EntryUpdate::Label("play", "Second".into()),
                EntryUpdate::Visible("play", true),
                EntryUpdate::Icon("play", None),
            ],
        );
        assert_eq!(menu[0], MenuItem::action("play", "Second"));
    }

    #[test]
    fn a_batch_ignores_unknown_ids() {
        let icon = MenuIcon::from_rgba(vec![1, 2, 3, 4], 1, 1).expect("1 by 1");
        let mut menu = vec![MenuItem::action("play", "Play")];
        apply_entry_updates(
            &mut menu,
            &[
                EntryUpdate::Label("missing", "Nope".into()),
                EntryUpdate::Visible("missing", false),
                EntryUpdate::Icon("missing", Some(icon)),
            ],
        );
        assert_eq!(menu, [MenuItem::action("play", "Play")]);
    }

    #[test]
    fn an_empty_batch_changes_nothing() {
        let mut menu = vec![
            MenuItem::action("play", "Play"),
            MenuItem::action("lock", "Lock").visible(false),
        ];
        let before = menu.clone();
        apply_entry_updates(&mut menu, &[]);
        assert_eq!(menu, before);
    }

    /// muda menus hold only what they show, so a shown entry goes back in
    /// after the shown entries and separators before it.
    #[test]
    fn a_shown_entry_goes_back_after_what_is_shown_before_it() {
        let menu = [
            MenuItem::action("show", "Show"),
            MenuItem::action("play", "Play").visible(false),
            MenuItem::action("lock", "Lock"),
            MenuItem::Separator,
            MenuItem::action("quit", "Quit"),
        ];
        assert_eq!(shown_position(&menu, "show"), Some(0));
        assert_eq!(shown_position(&menu, "play"), Some(1));
        assert_eq!(shown_position(&menu, "lock"), Some(1));
        assert_eq!(shown_position(&menu, "quit"), Some(3));
        assert_eq!(shown_position(&menu, "missing"), None);
    }

    fn coloured(size: usize) -> Vec<u8> {
        [30, 215, 96, 255].repeat(size * size)
    }

    /// Black on transparent, with a half-transparent edge pixel.
    fn template(size: usize) -> Vec<u8> {
        let mut rgba = [0, 0, 0, 0].repeat(size * size);
        rgba[3] = 255;
        rgba[7] = 128;
        rgba
    }

    fn look(template_icon: Option<DrawIcon>, colour: IconColour) -> Look {
        Look {
            icon: coloured,
            template: template_icon,
            colour,
        }
    }

    #[test]
    fn painting_keeps_the_shape_and_drops_the_colours() {
        let rgba = vec![30, 215, 96, 255, 1, 2, 3, 128, 9, 9, 9, 0];
        assert_eq!(
            paint(rgba, [255, 255, 255]),
            [255, 255, 255, 255, 255, 255, 255, 128, 255, 255, 255, 0]
        );
    }

    /// The original icon is today's: the colour icon, and on macOS the
    /// template image the menu bar recolours.
    #[test]
    fn the_original_icon_is_the_colour_one_or_the_macos_template() {
        let original = look(Some(template), IconColour::Original);
        assert_eq!(original.pixels(2, false), (coloured(2), false));
        assert_eq!(original.pixels(2, true), (template(2), true));
        let no_template = look(None, IconColour::Original);
        assert_eq!(no_template.pixels(2, true), (coloured(2), false));
        assert!(original.nameable());
        assert_eq!(IconColour::default(), IconColour::Original);
    }

    /// White and black paint the template's shape, as plain images on every
    /// platform, and fall back to the colour icon's shape without one.
    #[test]
    fn white_and_black_paint_the_template_shape_everywhere() {
        for macos in [false, true] {
            let (white, template_image) = look(Some(template), IconColour::White).pixels(2, macos);
            assert!(!template_image);
            assert_eq!(&white[..8], [255, 255, 255, 255, 255, 255, 255, 128]);
            assert_eq!(&white[8..12], [255, 255, 255, 0]);
            let (black, _) = look(Some(template), IconColour::Black).pixels(2, macos);
            assert_eq!(&black[..8], [0, 0, 0, 255, 0, 0, 0, 128]);
        }
        let (shape, _) = look(None, IconColour::Black).pixels(1, false);
        assert_eq!(shape, [0, 0, 0, 255]);
        assert!(!look(None, IconColour::White).nameable());
    }
}
