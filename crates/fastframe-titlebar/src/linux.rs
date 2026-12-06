//! GNOME's or KWin's button layout, the icon theme's window icons, and
//! KWin's own buttons on KDE Plasma.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::{Button, Desktop, Layout};

pub(crate) const MINIMIZE: usize = 0;
pub(crate) const MAXIMIZE: usize = 1;
pub(crate) const RESTORE: usize = 2;
pub(crate) const CLOSE: usize = 3;

/// The icon theme names, by the indices above.
const NAMES: [&str; 4] = [
    "window-minimize-symbolic",
    "window-maximize-symbolic",
    "window-restore-symbolic",
    "window-close-symbolic",
];

const URIS: [&str; 4] = [
    "bytes://fastframe-titlebar-theme-minimize.svg",
    "bytes://fastframe-titlebar-theme-maximize.svg",
    "bytes://fastframe-titlebar-theme-restore.svg",
    "bytes://fastframe-titlebar-theme-close.svg",
];

/// kde-gtk-config's names for KWin's buttons, and for their states.
const KWIN_BUTTONS: [&str; 4] = ["minimize", "maximize", "maximized", "close"];
const KWIN_STATES: [&str; 6] = [
    "normal",
    "hover",
    "active",
    "backdrop-normal",
    "backdrop-hover",
    "backdrop-active",
];

static LAYOUT: OnceLock<Layout> = OnceLock::new();
static ICONS: OnceLock<[Option<Vec<u8>>; 4]> = OnceLock::new();
/// Each of KWin's buttons as its file name and SVG, in [`kwin_files`]' order.
type KwinButtons = Vec<(String, Vec<u8>)>;

static KWIN: OnceLock<Option<KwinButtons>> = OnceLock::new();
/// Whether KWin's buttons were drawn for a dark title bar, when that shows.
static KWIN_DARK: OnceLock<Option<bool>> = OnceLock::new();

pub(crate) fn init() {
    LAYOUT.get_or_init(read_layout);
    ICONS.get_or_init(read_icons);
    let buttons = KWIN.get_or_init(read_kwin_buttons);
    KWIN_DARK.get_or_init(|| {
        let (_, minimize) = buttons.as_ref()?.first()?;
        drawn_dark(std::str::from_utf8(minimize).ok()?)
    });
}

/// Whether [`init`] found KWin's buttons, on KDE Plasma, drawn for a `dark`
/// title bar or a light one. They come in the desktop's colours, so an app
/// themed apart from the desktop gets the round ones, drawn in its own.
pub(crate) fn has_kwin_buttons(dark: bool) -> bool {
    matches!(KWIN.get(), Some(Some(_)))
        && KWIN_DARK
            .get()
            .copied()
            .flatten()
            .is_none_or(|drawn| drawn == dark)
}

/// Whether a KWin button's glyph is light, so drawn for a dark title bar:
/// `None` when the SVG names no colour but Qt's black for empty groups.
fn drawn_dark(svg: &str) -> Option<bool> {
    let hex = svg
        .split("stroke=\"#")
        .skip(1)
        .filter_map(|rest| rest.get(..6))
        .find(|hex| *hex != "000000")?;
    let [_, red, green, blue] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
    Some(299 * u32::from(red) + 587 * u32::from(green) + 114 * u32::from(blue) > 127_500)
}

/// One of KWin's buttons, in the picture kde-gtk-config drew for its state:
/// hovered, pressed, or in a window that is not active.
pub(crate) fn kwin_button(
    ui: &mut egui::Ui,
    button: Button,
    maximized: bool,
    label: &str,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::Vec2::splat(crate::KWIN_IMAGE), egui::Sense::click());
    let focused = ui.input(|input| input.viewport().focused.unwrap_or(true));
    let hovered = response.hovered();
    let pressed = hovered && response.is_pointer_button_down_on();
    if let Some(Some(pictures)) = KWIN.get() {
        let (name, svg) = &pictures[kwin_index(button, maximized, focused, hovered, pressed)];
        egui::Image::from_bytes(
            format!("bytes://fastframe-titlebar-kwin-{name}"),
            svg.as_slice(),
        )
        .paint_at(ui, rect);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response
}

/// The files kde-gtk-config writes for KWin's buttons: each button in each
/// state, such as `close-backdrop-hover.svg`.
fn kwin_files() -> impl Iterator<Item = String> {
    KWIN_BUTTONS.into_iter().flat_map(|button| {
        KWIN_STATES
            .into_iter()
            .map(move |state| format!("{button}-{state}.svg"))
    })
}

/// Where a button's picture for this state is in [`kwin_files`]' order.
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

/// KWin's buttons on KDE Plasma, which kde-gtk-config draws into GTK 3's
/// assets folder for the active window decoration.
fn read_kwin_buttons() -> Option<KwinButtons> {
    if !fastframe_desktop::is_kde() {
        return None;
    }
    let dirs = directories::BaseDirs::new()?;
    kwin_buttons_in(&dirs.config_dir().join("gtk-3.0").join("assets"))
}

/// Every one of KWin's buttons from `folder`, or none when any is missing or
/// is not an SVG, so the buttons never mix two looks.
fn kwin_buttons_in(folder: &Path) -> Option<KwinButtons> {
    kwin_files()
        .map(|name| {
            let svg = std::fs::read(folder.join(&name)).ok()?;
            let text = std::str::from_utf8(&svg).ok()?;
            (text.contains("<svg") && text.contains("</svg>")).then_some((name, svg))
        })
        .collect()
}

pub(crate) fn layout() -> &'static Layout {
    LAYOUT.get_or_init(Layout::standard)
}

pub(crate) fn icon(index: usize) -> Option<egui::Image<'static>> {
    let bytes: &'static [u8] = ICONS.get()?[index].as_deref()?;
    Some(egui::Image::from_bytes(URIS[index], bytes))
}

/// The layout of the desktop the session names, read from KWin's `kwinrc`
/// files on KDE Plasma and GNOME's setting on GNOME.
fn read_layout() -> Layout {
    let desktop = if fastframe_desktop::is_kde() {
        Desktop::Kde
    } else if fastframe_desktop::is_gnome() {
        Desktop::Gnome
    } else {
        Desktop::Other
    };
    crate::desktop_layout(
        desktop,
        || fastframe_desktop::setting("org.gnome.desktop.wm.preferences", "button-layout"),
        |path| {
            directories::BaseDirs::new()
                .and_then(|dirs| std::fs::read_to_string(dirs.config_dir().join(path)).ok())
        },
    )
}

fn read_icons() -> [Option<Vec<u8>>; 4] {
    let theme = fastframe_desktop::setting("org.gnome.desktop.interface", "icon-theme")
        .map(|theme| theme.trim().trim_matches('\'').to_owned())
        .filter(|theme| !theme.contains('/') && theme != "." && theme != "..")
        .unwrap_or_else(|| "Adwaita".into());
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(dirs) = directories::BaseDirs::new() {
        roots.push(dirs.data_dir().join("icons"));
        roots.push(dirs.home_dir().join(".icons"));
    }
    roots.extend(
        std::env::split_paths(
            &std::env::var_os("XDG_DATA_DIRS")
                .unwrap_or_else(|| "/usr/local/share:/usr/share".into()),
        )
        .map(|root| root.join("icons")),
    );
    NAMES.map(|name| find_icon(&roots, &theme, name))
}

fn find_icon(roots: &[PathBuf], theme: &str, name: &str) -> Option<Vec<u8>> {
    for theme in [theme, "Adwaita"] {
        for root in roots {
            for folder in [
                "symbolic/ui",
                "symbolic/actions",
                "scalable/actions",
                "16x16/actions",
            ] {
                let path = root.join(theme).join(folder).join(format!("{name}.svg"));
                if let Ok(svg) = std::fs::read_to_string(path)
                    && let Some(white) = tintable(&svg)
                {
                    return Some(white);
                }
            }
        }
    }
    None
}

/// GTK recolours symbolic icons itself; an SVG loader does not. Filling
/// every shape white lets egui's tint colour the glyph.
fn tintable(svg: &str) -> Option<Vec<u8>> {
    svg.contains("</svg>").then(|| {
        let fill = concat!(
            "<style>path,rect,circle,ellipse,polygon,polyline",
            " { fill: white !important; }</style></svg>",
        );
        svg.replace("</svg>", fill).into_bytes()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kwin_button_state_has_its_own_file() {
        let files: Vec<String> = kwin_files().collect();
        assert_eq!(files.len(), 24);
        let file = |button, maximized, focused, hovered, pressed| {
            files[kwin_index(button, maximized, focused, hovered, pressed)].as_str()
        };
        assert_eq!(
            file(Button::Minimize, false, true, false, false),
            "minimize-normal.svg"
        );
        assert_eq!(
            file(Button::Close, false, true, true, false),
            "close-hover.svg"
        );
        assert_eq!(
            file(Button::Close, false, true, true, true),
            "close-active.svg"
        );
        assert_eq!(
            file(Button::Maximize, false, true, false, false),
            "maximize-normal.svg"
        );
        assert_eq!(
            file(Button::Maximize, true, true, false, false),
            "maximized-normal.svg",
            "a maximized window's button restores it"
        );
        assert_eq!(
            file(Button::Maximize, true, false, true, true),
            "maximized-backdrop-active.svg"
        );
        assert_eq!(
            file(Button::Minimize, false, false, false, false),
            "minimize-backdrop-normal.svg",
            "an inactive window's buttons"
        );
    }

    #[test]
    fn kwin_buttons_tell_a_dark_title_bar_from_their_glyph() {
        let glyph = |colour: &str| {
            format!(
                "<svg><g stroke=\"#000000\"></g><g stroke=\"{colour}\"><polyline points=\"4,7 9,12 14,7\"/></g></svg>"
            )
        };
        assert_eq!(drawn_dark(&glyph("#cdcdcd")), Some(true), "Breeze Dark");
        assert_eq!(drawn_dark(&glyph("#232629")), Some(false), "Breeze Light");
        assert_eq!(drawn_dark("<svg><g stroke=\"#000000\"></g></svg>"), None);
        assert_eq!(drawn_dark("<svg/>"), None);
    }

    #[test]
    fn kwin_buttons_are_read_all_or_none() {
        let folder = tempfile::tempdir().unwrap();
        let svg = "<svg viewBox=\"0 0 50 50\"><circle cx=\"25\" cy=\"25\" r=\"22\"/></svg>";
        for name in kwin_files() {
            std::fs::write(folder.path().join(name), svg).unwrap();
        }
        let buttons = kwin_buttons_in(folder.path()).unwrap();
        assert_eq!(buttons.len(), 24);
        assert_eq!(buttons[0].0, "minimize-normal.svg");
        assert_eq!(buttons[0].1, svg.as_bytes());

        std::fs::write(folder.path().join("close-hover.svg"), "not a picture").unwrap();
        assert_eq!(
            kwin_buttons_in(folder.path()),
            None,
            "a file that is not an SVG"
        );
        std::fs::remove_file(folder.path().join("close-hover.svg")).unwrap();
        assert_eq!(kwin_buttons_in(folder.path()), None, "a missing file");
        assert_eq!(kwin_buttons_in(&folder.path().join("missing")), None);
    }

    #[test]
    fn a_theme_icon_is_found_in_the_first_theme_that_has_it() {
        let root = tempfile::tempdir().unwrap();
        let roots = [root.path().join("empty"), root.path().to_owned()];
        let actions = root.path().join("Adwaita/symbolic/ui");
        std::fs::create_dir_all(&actions).unwrap();
        std::fs::write(
            actions.join("window-close-symbolic.svg"),
            "<svg><path d=\"M0 0\"/></svg>",
        )
        .unwrap();
        std::fs::write(actions.join("window-minimize-symbolic.svg"), "not svg").unwrap();
        let close = find_icon(&roots, "Missing", "window-close-symbolic").unwrap();
        let close = String::from_utf8(close).unwrap();
        assert!(close.contains("fill: white !important"), "{close}");
        assert!(close.ends_with("</style></svg>"), "{close}");
        assert_eq!(
            find_icon(&roots, "Missing", "window-minimize-symbolic"),
            None
        );
        assert_eq!(
            find_icon(&roots, "Missing", "window-restore-symbolic"),
            None
        );
    }
}
