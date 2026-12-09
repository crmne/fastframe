//! The title bar an egui app draws itself.
//!
//! On macOS the apps run their content under a hidden title bar
//! (`with_fullsize_content_view(true)`, `with_titlebar_shown(false)`) and keep
//! the native traffic lights, which only AppKit's own buttons can offer in
//! full (the zoom button's tiling menu, Option-click, the inactive look). On
//! Windows and Linux the user can turn the platform's frame off
//! (`with_decorations(false)`), and the app then draws the buttons too. This
//! crate supplies what such a header needs:
//!
//! - [`drag`] makes a header area move the window, and answers a double
//!   click: on macOS as System Settings says, through AppKit's own drag;
//!   elsewhere by maximizing or restoring;
//! - [`footprint`] says how much room the buttons take at each end (the
//!   traffic lights on macOS), so the header keeps its controls clear of
//!   them;
//! - [`controls`] draws the minimize, maximize and close buttons on Windows
//!   and Linux: Windows' square caption buttons at the top right, or GNOME's
//!   round ones in the desktop's button layout, with the icon theme's glyphs,
//!   or on KDE Plasma the KWin decoration's own buttons;
//! - [`resize`] lets the window's edges and corners resize it on Windows and
//!   Linux;
//! - [`window_menu`] opens the desktop's window menu where a right-click on
//!   the header asked for it, on Windows and on Linux under Wayland.
//!
//! On Windows and Linux the choice is the user's: [`set_enabled`] records it
//! before the window is made, and the drawn title bar does nothing while it
//! is off and in full screen. On macOS [`drag`] and [`footprint`] always
//! work outside full screen, and [`align_traffic_lights`], called every
//! frame, centres the traffic lights in the header ([`align_traffic_lights_at`]
//! also moves them further in).
//!
//! ```no_run
//! # struct Settings { custom_titlebar: bool }
//! # let settings = Settings { custom_titlebar: true };
//! // At startup, before the first window:
//! fastframe_titlebar::init();
//! fastframe_titlebar::set_enabled(settings.custom_titlebar);
//! let viewport = egui::ViewportBuilder::default()
//!     .with_decorations(!fastframe_titlebar::enabled());
//! # let _ = viewport;
//!
//! // Once per context, with the app's other icons:
//! # let ctx = egui::Context::default();
//! fastframe_titlebar::install(&ctx);
//!
//! // Each frame, in the header:
//! # fn header(ui: &mut egui::Ui, header: egui::Rect) {
//! fastframe_titlebar::drag(ui, header); // before the header's own widgets
//! // ... the header's widgets ...
//! let style = fastframe_titlebar::Style {
//!     icon: egui::Color32::GRAY,
//!     button: egui::Color32::from_gray(60),
//!     header_height: 48.0,
//! };
//! fastframe_titlebar::controls(ui, &style, &fastframe_titlebar::Labels::default());
//! fastframe_titlebar::resize(ui);
//! # }
//!
//! // Each frame, after the header:
//! # fn after(frame: &eframe::Frame, ctx: &egui::Context) {
//! fastframe_titlebar::window_menu(frame, ctx);
//! # }
//! ```

#![warn(missing_debug_implementations)]

use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Align2, Rect, vec2};

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod linux;
mod macos;

pub use macos::{TRAFFIC_LIGHTS_WIDTH, align_traffic_lights, align_traffic_lights_at};

/// One caption button's slot: Windows' button width, and the room a GNOME
/// button takes with its spacing.
const BUTTON: f32 = 36.0;
/// How far from the window's edge a press resizes it.
const RESIZE_BORDER: f32 = 5.0;
/// How far along an edge from a corner a press resizes both ways.
const RESIZE_CORNER: f32 = 10.0;
/// GNOME's buttons sit this far from the window's edges.
const LINUX_MARGIN: f32 = 14.0;
/// GNOME's caption row: a button with its margin.
const LINUX_HEIGHT: f32 = BUTTON + RESIZE_BORDER;
/// KWin's buttons as kde-gtk-config draws them: the picture, whose circle
/// (45 of its 50 units) comes to about Breeze's 20 pixels, and its slot with
/// the gap to the next one.
#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
const KWIN_IMAGE: f32 = 22.0;
#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
const KWIN_SLOT: f32 = 26.0;

/// How the caption buttons look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    /// Square buttons filling the header's height.
    // Only the tests draw the other platform's buttons.
    #[cfg_attr(any(target_os = "linux", target_os = "freebsd"), allow(dead_code))]
    Windows,
    /// Round buttons with the icon theme's glyphs.
    #[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
    Gnome,
    /// The active KWin decoration's own buttons, centred in the header.
    #[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
    Kwin,
}

#[cfg_attr(
    not(any(target_os = "linux", target_os = "freebsd")),
    allow(unused_variables)
)]
fn look(ctx: &egui::Context) -> Look {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    return if linux::has_kwin_buttons(ctx.global_style().visuals.dark_mode) {
        Look::Kwin
    } else {
        Look::Gnome
    };
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    Look::Windows
}

/// kde-gtk-config's names for KWin's buttons, and for their states. These
/// and the helpers below are pure, so their tests run on every platform.
#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
const KWIN_BUTTONS: [&str; 4] = ["minimize", "maximize", "maximized", "close"];
#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
const KWIN_STATES: [&str; 6] = [
    "normal",
    "hover",
    "active",
    "backdrop-normal",
    "backdrop-hover",
    "backdrop-active",
];

/// Whether a KWin button's glyph is light, so drawn for a dark title bar:
/// `None` when the SVG names no colour but Qt's black for empty groups.
#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
fn drawn_dark(svg: &str) -> Option<bool> {
    let hex = svg
        .split("stroke=\"#")
        .skip(1)
        .filter_map(|rest| rest.get(..6))
        .find(|hex| *hex != "000000")?;
    let [_, red, green, blue] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
    Some(299 * u32::from(red) + 587 * u32::from(green) + 114 * u32::from(blue) > 127_500)
}

/// The files kde-gtk-config writes for KWin's buttons: each button in each
/// state, such as `close-backdrop-hover.svg`.
#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
fn kwin_files() -> impl Iterator<Item = String> {
    KWIN_BUTTONS.into_iter().flat_map(|button| {
        KWIN_STATES
            .into_iter()
            .map(move |state| format!("{button}-{state}.svg"))
    })
}

/// Where a button's picture for this state is in [`kwin_files`]' order.
#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
fn kwin_index(
    button: Button,
    maximized: bool,
    focused: bool,
    hovered: bool,
    pressed: bool,
) -> usize {
    let button = match button {
        Button::Minimize => 0,
        Button::Maximize if maximized => 2,
        Button::Maximize => 1,
        Button::Close => 3,
    };
    let state = if pressed {
        2
    } else if hovered {
        1
    } else {
        0
    };
    let backdrop = if focused { 0 } else { 3 };
    button * KWIN_STATES.len() + state + backdrop
}

static CHOSEN: AtomicBool = AtomicBool::new(false);

/// Records whether the user wants the app's own title bar. Windows made from
/// now on follow it: create them with `with_decorations(!enabled())`.
pub fn set_enabled(on: bool) {
    CHOSEN.store(on, Ordering::Relaxed);
}

/// Whether windows draw their own title bar: chosen, and on Windows or
/// Linux.
#[must_use]
pub fn enabled() -> bool {
    enabled_for(
        cfg!(any(
            windows,
            any(target_os = "linux", target_os = "freebsd")
        )),
        CHOSEN.load(Ordering::Relaxed),
    )
}

const fn enabled_for(supported: bool, chosen: bool) -> bool {
    supported && chosen
}

/// Whether this window shows the app's own title bar now: enabled, and not
/// in fullscreen.
#[must_use]
pub fn visible(ctx: &egui::Context) -> bool {
    let fullscreen = ctx.input(|input| input.viewport().fullscreen.unwrap_or(false));
    enabled() && !fullscreen
}

/// Reads the desktop's preferences the buttons follow: on GNOME and KDE
/// Plasma, the button layout, and the icon theme's window icons; on KDE
/// Plasma also the KWin decoration's own buttons, as kde-gtk-config draws
/// them for GTK apps. Call it once at startup, before
/// the first frame; it asks the desktop portal, which can take up to half a
/// second per setting. Elsewhere it does nothing.
pub fn init() {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    linux::init();
}

/// Serves the buttons' fallback icons to egui. Call it once per context,
/// after installing egui's SVG loaders, as for the app's own icons.
pub fn install(ctx: &egui::Context) {
    fastframe_icons::install::<Icon>(ctx);
}

fastframe_icons::icons! {
    /// The buttons' icons where the desktop gives none.
    enum Icon {
        prefix: "fastframe-titlebar-",
        directory: "",
        Minimize => lucide "minus",
        Maximize => lucide "square",
        Restore => lucide "copy",
        Close => lucide "x",
    }
}

/// A caption button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// Minimizes the window.
    Minimize,
    /// Maximizes the window, or restores a maximized one.
    Maximize,
    /// Closes the window.
    Close,
}

/// Which buttons sit at each end of the title bar, outside in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// The buttons at the left end, from the edge inwards.
    pub left: Vec<Button>,
    /// The buttons at the right end, from the inside out to the edge.
    pub right: Vec<Button>,
}

impl Layout {
    /// Minimize, maximize and close on the right, as Windows and most
    /// desktops place them.
    pub fn standard() -> Self {
        Self {
            left: Vec::new(),
            right: vec![Button::Minimize, Button::Maximize, Button::Close],
        }
    }

    /// Reads a GNOME `button-layout` such as `appmenu:minimize,close`,
    /// quoted or not. Names other than the three buttons are skipped, and a
    /// button named twice keeps its first place. `None` without the colon
    /// that separates the two ends.
    pub fn from_gnome(layout: &str) -> Option<Self> {
        let layout = layout.trim().trim_matches('\'');
        let (left, right) = layout.split_once(':')?;
        let buttons = |side: &str| {
            side.split(',')
                .filter_map(|name| match name.trim() {
                    "minimize" => Some(Button::Minimize),
                    "maximize" => Some(Button::Maximize),
                    "close" => Some(Button::Close),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        Some(Self::first_places(buttons(left), buttons(right)))
    }

    /// Reads KWin's button layout from the text of its `kwinrc`: the
    /// `ButtonsOnLeft` and `ButtonsOnRight` keys of the
    /// `[org.kde.kdecoration2]` group, one letter per button (`I` minimize,
    /// `A` maximize, `X` close). Other letters are skipped, and a button
    /// named twice keeps its first place. A missing key takes KWin's default
    /// (minimize, maximize and close on the right), so an empty text reads
    /// as [`Layout::standard`]. KConfig's markers, such as the `[$i]` of an
    /// immutable `ButtonsOnLeft[$i]=X`, are read past.
    pub fn from_kwinrc(kwinrc: &str) -> Self {
        let (left, right) = kwin_buttons(kwinrc);
        Self::from_kwin_letters(left.unwrap_or(KWIN_LEFT), right.unwrap_or(KWIN_RIGHT))
    }

    /// The layout of KWin's letters for each end.
    fn from_kwin_letters(left: &str, right: &str) -> Self {
        let buttons = |side: &str| {
            side.chars()
                .filter_map(|letter| match letter {
                    'I' => Some(Button::Minimize),
                    'A' => Some(Button::Maximize),
                    'X' => Some(Button::Close),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        Self::first_places(buttons(left), buttons(right))
    }

    /// The layout of `left` and `right`, each button in its first place only.
    fn first_places(left: Vec<Button>, right: Vec<Button>) -> Self {
        let mut seen = Vec::new();
        let mut keep = |buttons: Vec<Button>| {
            buttons
                .into_iter()
                .filter(|button| {
                    let first = !seen.contains(button);
                    seen.push(*button);
                    first
                })
                .collect()
        };
        Self {
            left: keep(left),
            right: keep(right),
        }
    }
}

/// KWin's own button letters for the left and right ends: the window menu
/// and on-all-desktops at the left, help, minimize, maximize and close at
/// the right.
const KWIN_LEFT: &str = "MS";
const KWIN_RIGHT: &str = "HIAX";

/// The `ButtonsOnLeft` and `ButtonsOnRight` values of a `kwinrc` text's
/// `[org.kde.kdecoration2]` group, `None` for a key it lacks. A key set
/// twice keeps its last value, as in KConfig.
fn kwin_buttons(kwinrc: &str) -> (Option<&str>, Option<&str>) {
    let (mut left, mut right) = (None, None);
    let mut group = "";
    for line in kwinrc.lines().map(str::trim) {
        if line.starts_with('[') {
            group = kconfig_name(line)
                .strip_prefix('[')
                .and_then(|name| name.strip_suffix(']'))
                .unwrap_or_default();
        } else if group == "org.kde.kdecoration2"
            && let Some((key, value)) = line.split_once('=')
        {
            match kconfig_name(key.trim()) {
                "ButtonsOnLeft" => left = Some(value.trim()),
                "ButtonsOnRight" => right = Some(value.trim()),
                _ => {}
            }
        }
    }
    (left, right)
}

/// A KConfig key or group header without its trailing option markers, such
/// as the `[$i]` that makes `ButtonsOnLeft[$i]` immutable, or the `[$i]` of
/// a whole group's `[org.kde.kdecoration2][$i]`.
fn kconfig_name(name: &str) -> &str {
    let mut name = name;
    while let Some(marker) = name.rfind("[$")
        && name.ends_with(']')
    {
        name = name[..marker].trim_end();
    }
    name
}

/// The user's KWin settings, in the config folder.
#[cfg_attr(
    not(any(target_os = "linux", target_os = "freebsd", test)),
    expect(dead_code, reason = "only Linux reads a desktop's layout")
)]
const KWINRC: &str = "kwinrc";
/// The Plasma global theme's KWin defaults, in the config folder, which the
/// user's own settings override.
#[cfg_attr(
    not(any(target_os = "linux", target_os = "freebsd", test)),
    expect(dead_code, reason = "only Linux reads a desktop's layout")
)]
const KDEDEFAULTS_KWINRC: &str = "kdedefaults/kwinrc";

/// The desktop whose button layout the title bar follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(any(target_os = "linux", target_os = "freebsd", test)),
    expect(dead_code, reason = "only Linux reads a desktop's layout")
)]
enum Desktop {
    /// GNOME, through its `button-layout` setting.
    Gnome,
    /// KDE Plasma, through KWin's `kwinrc`.
    Kde,
    /// Any other desktop, which gets [`Layout::standard`].
    Other,
}

/// The buttons `desktop` shows. `gnome` reads GNOME's `button-layout`, and
/// `kwinrc` the text of one of KWin's files by its path in the config
/// folder: [`KWINRC`], the user's own, then [`KDEDEFAULTS_KWINRC`], the
/// Plasma global theme's defaults. Each reader is asked only on its own
/// desktop. Each KWin key comes from the first file that sets it, else from
/// KWin's defaults, and the layout is taken as it is, even with no buttons.
/// GNOME's falls back to close alone (GNOME's default) when it has no
/// buttons or none is set.
#[cfg_attr(
    not(any(target_os = "linux", target_os = "freebsd", test)),
    expect(dead_code, reason = "only Linux reads a desktop's layout")
)]
fn desktop_layout(
    desktop: Desktop,
    gnome: impl FnOnce() -> Option<String>,
    kwinrc: impl Fn(&str) -> Option<String>,
) -> Layout {
    match desktop {
        Desktop::Kde => {
            let (user, theme) = (kwinrc(KWINRC), kwinrc(KDEDEFAULTS_KWINRC));
            let (user, theme) = (
                user.as_deref().map(kwin_buttons).unwrap_or_default(),
                theme.as_deref().map(kwin_buttons).unwrap_or_default(),
            );
            Layout::from_kwin_letters(
                user.0.or(theme.0).unwrap_or(KWIN_LEFT),
                user.1.or(theme.1).unwrap_or(KWIN_RIGHT),
            )
        }
        Desktop::Gnome => gnome()
            .and_then(|layout| Layout::from_gnome(&layout))
            .filter(|layout| !layout.left.is_empty() || !layout.right.is_empty())
            .unwrap_or_else(|| Layout {
                left: Vec::new(),
                right: vec![Button::Close],
            }),
        Desktop::Other => Layout::standard(),
    }
}

/// The buttons this desktop shows: GNOME's or KDE Plasma's layout as
/// [`init`] read it on Linux, otherwise [`Layout::standard`].
#[must_use]
pub fn layout() -> &'static Layout {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    return linux::layout();
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    {
        static STANDARD: std::sync::OnceLock<Layout> = std::sync::OnceLock::new();
        STANDARD.get_or_init(Layout::standard)
    }
}

/// How the buttons look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// The glyphs' colour. Windows' buttons look right in the app's
    /// secondary text colour, GNOME's in its text colour. KWin's buttons
    /// keep their own colours.
    pub icon: egui::Color32,
    /// Linux: the round buttons' fill. KWin's buttons keep their own.
    pub button: egui::Color32,
    /// Windows: the height of the header the buttons fill. KDE Plasma:
    /// the height KWin's buttons are centred in.
    pub header_height: f32,
}

/// The buttons' tooltips and accessible names, in the app's language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Labels<'a> {
    /// Minimize.
    pub minimize: &'a str,
    /// Maximize.
    pub maximize: &'a str,
    /// Restore, on Maximize while the window is maximized.
    pub restore: &'a str,
    /// Close.
    pub close: &'a str,
}

impl Default for Labels<'static> {
    fn default() -> Self {
        Self {
            minimize: "Minimize",
            maximize: "Maximize",
            restore: "Restore",
            close: "Close",
        }
    }
}

/// The room the buttons take at each end of the title bar: the traffic
/// lights on macOS, the drawn buttons while the title bar is [`visible`] on
/// Windows and Linux, and zero where there are none and in full screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Footprint {
    /// Width taken at the left end.
    pub left: f32,
    /// Width taken at the right end.
    pub right: f32,
    /// Height of the caption row the buttons sit in.
    pub height: f32,
}

/// Where a header puts its own controls beside the buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reserve {
    /// Width to leave free at the header's right end, beside the buttons.
    pub inline_width: f32,
    /// How far to move the header down, under the caption row, when it is
    /// too narrow to share the row with the buttons.
    pub push_down: f32,
}

impl Footprint {
    /// Where a header `width` wide, whose own controls need `min_content`,
    /// goes beside the right-hand buttons: in the same row when both fit,
    /// otherwise under the caption row.
    pub fn reserve(&self, width: f32, min_content: f32) -> Reserve {
        if self.right <= 0.0 {
            Reserve::default()
        } else if width < min_content + self.right {
            Reserve {
                inline_width: 0.0,
                push_down: self.height,
            }
        } else {
            Reserve {
                inline_width: self.right,
                push_down: 0.0,
            }
        }
    }
}

/// The buttons' room in this window. `header_height` is the height of the
/// header the buttons sit in (as in [`Style`]); on macOS it is the footprint's
/// height, beside the traffic lights' width.
#[must_use]
pub fn footprint(ctx: &egui::Context, header_height: f32) -> Footprint {
    if cfg!(target_os = "macos") {
        let inset = macos::traffic_light_inset(ctx);
        return Footprint {
            left: inset,
            right: 0.0,
            height: if inset > 0.0 { header_height } else { 0.0 },
        };
    }
    if !visible(ctx) {
        return Footprint::default();
    }
    footprint_for(look(ctx), layout(), header_height)
}

fn footprint_for(look: Look, layout: &Layout, header_height: f32) -> Footprint {
    let (slot, margin, height) = match look {
        Look::Windows => (BUTTON, RESIZE_BORDER, header_height),
        Look::Gnome => (BUTTON, LINUX_MARGIN, LINUX_HEIGHT),
        Look::Kwin => (KWIN_SLOT, LINUX_MARGIN, header_height),
    };
    let side = |buttons: &[Button]| {
        if buttons.is_empty() {
            0.0
        } else {
            buttons.len() as f32 * slot + margin
        }
    };
    Footprint {
        left: side(&layout.left),
        right: side(&layout.right),
        height,
    }
}

/// Makes `rect` move the window, and answers a double click on it. Call it
/// before the widgets inside `rect`, so they keep their clicks.
///
/// On macOS the drag starts on the press itself, as AppKit requires, and a
/// double click does what System Settings says (zoom, fill, minimize or
/// nothing). On Windows and Linux a double click maximizes or restores the
/// window, a right-click asks [`window_menu`] for the desktop's window menu,
/// and both work only while the drawn title bar is [`visible`], as the drag
/// does. Nothing happens in full screen. Only the pointer can use the area:
/// it is no stop for the Tab key.
pub fn drag(ui: &mut egui::Ui, rect: Rect) {
    let fullscreen = ui
        .ctx()
        .input(|input| input.viewport().fullscreen.unwrap_or(false));
    let macos = cfg!(target_os = "macos");
    if fullscreen || !(macos || visible(ui.ctx())) {
        return;
    }
    if macos {
        macos::record_presses();
    }
    let response = area(ui, rect);
    if macos {
        // A quick click can be pressed and released within one pass.
        let (pressed, down) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
            )
        });
        if pressed
            && (response.is_pointer_button_down_on() || response.clicked())
            && macos::title_bar_press(ui.ctx(), down)
        {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
    } else if let Some(at) = window_menu_press(ui, &response) {
        note_window_menu(ui.ctx(), at);
    } else if response.double_clicked() {
        let maximized = ui
            .ctx()
            .input(|input| input.viewport().maximized.unwrap_or(false));
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    } else if response.drag_started() {
        start_drag(ui.ctx());
    }
}

/// Hands the window drag to the system. It takes the pointer until the
/// button goes up, so egui never hears the release: left as it is, the drag
/// would still be egui's at the next press, which then starts none.
fn start_drag(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    ctx.stop_dragging();
}

/// Where a right-click on the [`drag`] area was pressed. The press itself,
/// not the release, as a compositor checks a window menu against the press.
fn window_menu_press(ui: &egui::Ui, response: &egui::Response) -> Option<egui::Pos2> {
    let pressed = ui.input(|input| input.pointer.secondary_pressed());
    if !(pressed && response.hovered()) {
        return None;
    }
    ui.input(|input| input.pointer.interact_pos())
}

fn window_menu_id() -> egui::Id {
    egui::Id::unique("fastframe-titlebar-window-menu")
}

/// Keeps a right-click's position for [`window_menu`], in the root viewport
/// only: eframe gives [`window_menu`] the root's window alone, so a child
/// viewport's click would open the root window's menu.
fn note_window_menu(ctx: &egui::Context, at: egui::Pos2) {
    if ctx.viewport_id() == egui::ViewportId::ROOT {
        ctx.data_mut(|data| data.insert_temp(window_menu_id(), at));
    }
}

/// The right-click [`window_menu`] should answer, taken once. None outside
/// the root viewport, whose window is the only one eframe's frame holds.
fn take_window_menu(ctx: &egui::Context) -> Option<egui::Pos2> {
    if ctx.viewport_id() != egui::ViewportId::ROOT {
        return None;
    }
    ctx.data_mut(|data| data.remove_temp::<egui::Pos2>(window_menu_id()))
}

/// Opens the desktop's window menu (move, resize, keep above, close and so
/// on) where a right-click on a [`drag`] area asked for it, as a native
/// title bar does: the compositor's own on Wayland, the system menu on
/// Windows. Call it every frame, after the header. It does nothing
/// otherwise, on macOS, whose title bar has no such menu, and on X11, where
/// winit offers none.
///
/// It serves the root viewport only. eframe's frame holds the root's window
/// alone, so in a child viewport (and for a right-click on a child
/// viewport's header) it does nothing rather than open the root window's
/// menu.
pub fn window_menu(frame: &eframe::Frame, ctx: &egui::Context) {
    let Some(at) = take_window_menu(ctx) else {
        return;
    };
    #[cfg(not(target_os = "macos"))]
    if let Some(window) = frame.winit_window() {
        let at = at * ctx.zoom_factor();
        window.show_window_menu(winit::dpi::LogicalPosition::new(at.x, at.y));
    }
    #[cfg(target_os = "macos")]
    let _ = (frame, at);
}

/// The area [`drag`] senses: clicks and drags, but no stop for the Tab key,
/// as a native title bar is none.
fn area(ui: &mut egui::Ui, rect: Rect) -> egui::Response {
    ui.interact(
        rect,
        ui.scope_id().with("fastframe-titlebar-drag"),
        egui::Sense::CLICK | egui::Sense::DRAG,
    )
}

/// Draws the caption buttons over the window's top corners, above every
/// panel, and acts on their clicks.
pub fn controls(ui: &mut egui::Ui, style: &Style, labels: &Labels<'_>) {
    if visible(ui.ctx()) {
        caption_buttons(ui, style, labels);
    }
}

/// Draws the caption buttons, whether or not the title bar is chosen.
fn caption_buttons(ui: &mut egui::Ui, style: &Style, labels: &Labels<'_>) {
    let maximized = ui
        .ctx()
        .input(|input| input.viewport().maximized.unwrap_or(false));
    let look = look(ui.ctx());
    let (inset, height) = windows_buttons(maximized, style.header_height);
    let (margin, top, spacing) = match look {
        Look::Windows => (inset, inset, 0.0),
        Look::Gnome => (LINUX_MARGIN, LINUX_MARGIN, 8.0),
        Look::Kwin => (
            LINUX_MARGIN,
            (style.header_height - KWIN_IMAGE) / 2.0,
            KWIN_SLOT - KWIN_IMAGE,
        ),
    };
    let layout = layout();
    for (right, buttons) in [(false, &layout.left), (true, &layout.right)] {
        if buttons.is_empty() {
            continue;
        }
        let (id, anchor, offset) = if right {
            ("fastframe-titlebar-right", Align2::RIGHT_TOP, -margin)
        } else {
            ("fastframe-titlebar-left", Align2::LEFT_TOP, margin)
        };
        egui::Area::new(egui::Id::unique(id))
            .anchor(anchor, vec2(offset, top))
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                ui.spacing_mut().item_spacing.x = spacing;
                // Equal padding keeps a 28-point GNOME button round.
                if look == Look::Gnome {
                    ui.spacing_mut().button_padding = vec2(6.0, 6.0);
                }
                // A row as tall as the app's controls would push KWin's
                // smaller buttons below the header's centre line.
                #[cfg(any(target_os = "linux", target_os = "freebsd"))]
                if look == Look::Kwin {
                    ui.spacing_mut().interact_size.y = KWIN_IMAGE;
                }
                ui.horizontal(|ui| {
                    for &button in buttons {
                        caption_button(ui, button, maximized, height, style, labels, look);
                    }
                });
            });
    }
}

/// How far in from the window's top and right edges Windows' buttons start,
/// and how tall they are: from the edges themselves down to the header's
/// foot while the window is maximized, so a pointer pushed along the top
/// edge or into the corner lands on them, as on Windows' own title bar.
/// Otherwise they start where the resize border ends.
fn windows_buttons(maximized: bool, header_height: f32) -> (f32, f32) {
    let inset = if maximized { 0.0 } else { RESIZE_BORDER };
    (inset, header_height - inset)
}

fn caption_button(
    ui: &mut egui::Ui,
    button: Button,
    maximized: bool,
    height: f32,
    style: &Style,
    labels: &Labels<'_>,
    look: Look,
) {
    let (icon, label, command) = match button {
        Button::Minimize => (
            Icon::Minimize,
            labels.minimize,
            egui::ViewportCommand::Minimized(true),
        ),
        Button::Maximize if maximized => (
            Icon::Restore,
            labels.restore,
            egui::ViewportCommand::Maximized(false),
        ),
        Button::Maximize => (
            Icon::Maximize,
            labels.maximize,
            egui::ViewportCommand::Maximized(true),
        ),
        Button::Close => (Icon::Close, labels.close, egui::ViewportCommand::Close),
    };
    let response = match look {
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        Look::Kwin => linux::kwin_button(ui, button, maximized, label),
        // `look` gives KWin's buttons on Linux alone.
        #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
        Look::Kwin => unreachable!("KWin's buttons outside Linux"),
        Look::Gnome => {
            let image = theme_icon(icon)
                .unwrap_or_else(|| icon.image(style.icon, 16.0))
                .fit_to_exact_size(egui::Vec2::splat(16.0))
                .tint(style.icon)
                .alt_text(label);
            ui.add_sized(
                egui::Vec2::splat(28.0),
                egui::Button::image(image)
                    .fill(style.button)
                    .corner_radius(egui::CornerRadius::same(14)),
            )
        }
        Look::Windows => {
            let image = icon.image(style.icon, 14.0).alt_text(label);
            ui.scope(|ui| {
                caption_feedback(ui, button == Button::Close);
                ui.add_sized(
                    vec2(BUTTON, height),
                    egui::Button::image(image).frame_when_inactive(false),
                )
            })
            .inner
        }
    };
    if response.on_hover_text(label).clicked() {
        ui.ctx().send_viewport_cmd(command);
    }
}

/// The icon theme's glyph for `icon`, on GNOME.
fn theme_icon(icon: Icon) -> Option<egui::Image<'static>> {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    return linux::icon(match icon {
        Icon::Minimize => linux::MINIMIZE,
        Icon::Maximize => linux::MAXIMIZE,
        Icon::Restore => linux::RESTORE,
        Icon::Close => linux::CLOSE,
    });
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    {
        let _ = icon;
        None
    }
}

/// Windows' caption feedback: a light wash over Minimize and Maximize while
/// hovered, red under Close, each dimmer while pressed, square to meet the
/// window's edges.
fn caption_feedback(ui: &mut egui::Ui, close: bool) {
    let (hover, pressed) = if close {
        (
            egui::Color32::from_rgb(232, 17, 35),
            egui::Color32::from_rgb(174, 13, 26),
        )
    } else {
        (
            egui::Color32::from_white_alpha(55),
            egui::Color32::from_white_alpha(32),
        )
    };
    let visuals = &mut ui.style_mut().visuals.widgets;
    visuals.hovered.bg_fill = hover;
    visuals.hovered.weak_bg_fill = hover;
    visuals.hovered.bg_stroke = egui::Stroke::NONE;
    visuals.hovered.corner_radius = egui::CornerRadius::ZERO;
    visuals.active.bg_fill = pressed;
    visuals.active.weak_bg_fill = pressed;
    visuals.active.bg_stroke = egui::Stroke::NONE;
    visuals.active.corner_radius = egui::CornerRadius::ZERO;
}

/// Lets a press on the window's edges or corners resize it, with the
/// matching cursor while hovering there. Call it each frame after the
/// window's content. Does nothing unless the title bar is [`visible`], or
/// while the window is maximized.
pub fn resize(ui: &mut egui::Ui) {
    let maximized = ui
        .ctx()
        .input(|input| input.viewport().maximized.unwrap_or(false));
    if !visible(ui.ctx()) || maximized {
        return;
    }
    let Some(position) = ui.input(|input| input.pointer.hover_pos()) else {
        return;
    };
    let Some((direction, cursor)) = resize_direction(ui.ctx().content_rect(), position) else {
        return;
    };
    ui.ctx().set_cursor_icon(cursor);
    if ui.input(|input| input.pointer.primary_pressed()) {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
    }
}

fn resize_direction(
    window: Rect,
    position: egui::Pos2,
) -> Option<(egui::ResizeDirection, egui::CursorIcon)> {
    if !window.contains(position) {
        return None;
    }
    let [left, right, top, bottom] = [
        position.x - window.left(),
        window.right() - position.x,
        position.y - window.top(),
        window.bottom() - position.y,
    ];
    // The border is the first RESIZE_BORDER points in from each edge, so on
    // a restored window the caption buttons, which start where it ends,
    // share no row with it.
    let mut x = i8::from(right < RESIZE_BORDER) - i8::from(left < RESIZE_BORDER);
    let mut y = i8::from(bottom < RESIZE_BORDER) - i8::from(top < RESIZE_BORDER);
    // Near a corner, an edge press resizes both ways.
    if y != 0 {
        x = i8::from(right <= RESIZE_CORNER) - i8::from(left <= RESIZE_CORNER);
    }
    if x != 0 {
        y = i8::from(bottom <= RESIZE_CORNER) - i8::from(top <= RESIZE_CORNER);
    }
    use egui::{CursorIcon as C, ResizeDirection as D};
    match (x, y) {
        (-1, -1) => Some((D::NorthWest, C::ResizeNwSe)),
        (1, -1) => Some((D::NorthEast, C::ResizeNeSw)),
        (-1, 1) => Some((D::SouthWest, C::ResizeNeSw)),
        (1, 1) => Some((D::SouthEast, C::ResizeNwSe)),
        (-1, 0) => Some((D::West, C::ResizeHorizontal)),
        (1, 0) => Some((D::East, C::ResizeHorizontal)),
        (0, -1) => Some((D::North, C::ResizeVertical)),
        (0, 1) => Some((D::South, C::ResizeVertical)),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
