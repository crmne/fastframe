//! The Linux StatusNotifierItem, on ksni's own thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ksni::blocking::TrayMethods;

use crate::{Config, EntryUpdate, Event, Look, MenuIcon, MenuItem, Router};

/// The size of the pixmap handed to the tray host, which scales it.
const ICON_SIZE: usize = 64;

pub(crate) struct Host {
    handle: ksni::blocking::Handle<Item>,
    /// Whether a StatusNotifier watcher has the item now.
    shown: Arc<AtomicBool>,
}

impl Host {
    pub(crate) fn start(config: Config, router: Router) -> Result<Self, ksni::Error> {
        let sandbox = sandboxed(
            std::path::Path::new("/.flatpak-info").exists(),
            std::env::var_os("FLATPAK_ID").is_some(),
        );
        let (icon_name, icon_theme_path) = if config.themed_icon {
            themed_icon(config.id, sandbox, &icon_dirs())
        } else {
            (String::new(), String::new())
        };
        let shown = Arc::new(AtomicBool::new(true));
        let look = Look::new(&config);
        let item = Item {
            id: config.id,
            icon_name,
            icon_theme_path,
            title: config.title,
            tooltip: None,
            look,
            menu: config.menu,
            router,
            shown: Arc::clone(&shown),
        };
        // Flatpak lets an app talk to the watcher but not own ksni's
        // generated StatusNotifierItem name; register the unique connection
        // name instead, as ksni requires for sandboxed apps (Spotifast
        // 1c03c21). An app started at login can beat the panel, so a missing
        // watcher is not an error: the item registers when one appears, and
        // `shown` tracks it.
        let handle = item
            .disable_dbus_name(sandbox)
            .assume_sni_available(true)
            .spawn()?;
        Ok(Self { handle, shown })
    }

    pub(crate) fn is_shown(&self) -> bool {
        self.shown.load(Ordering::Acquire)
    }

    pub(crate) fn set_enabled(&mut self, id: &str, enabled: bool) {
        self.handle.update(|item| {
            crate::set_enabled(&mut item.menu, id, enabled);
        });
    }

    /// One `handle.update`, so ksni compares the menu once and tells the
    /// panel once.
    pub(crate) fn update_entries(&mut self, updates: &[EntryUpdate]) {
        self.handle.update(|item| {
            crate::apply_entry_updates(&mut item.menu, updates);
        });
    }

    /// ksni compares the item's properties after the change and tells the
    /// panel when its icon or icon name changed, so the item stays.
    pub(crate) fn set_look(&mut self, look: Look) {
        self.handle.update(|item| item.look = look);
    }

    pub(crate) fn set_tooltip(&mut self, text: String) {
        self.handle.update(|item| item.tooltip = Some(text));
    }

    pub(crate) fn set_label(&mut self, id: &str, label: String) {
        self.handle.update(|item| {
            crate::set_label(&mut item.menu, id, label);
        });
    }

    /// ksni compares the item's menu properties after the change, so a panel
    /// is told only when an entry's PNG data actually differs.
    pub(crate) fn set_menu_icon(&mut self, id: &str, icon: Option<MenuIcon>) {
        self.handle.update(move |item| {
            crate::set_menu_icon(&mut item.menu, id, icon);
        });
    }

    pub(crate) fn set_visible(&mut self, id: &str, visible: bool) {
        self.handle.update(|item| {
            crate::set_visible(&mut item.menu, id, visible);
        });
    }

    /// The item runs on its own thread from the start.
    pub(crate) fn attach(&mut self) {}
}

/// Whether the app runs inside Flatpak's sandbox.
fn sandboxed(flatpak_info: bool, flatpak_id: bool) -> bool {
    flatpak_info || flatpak_id
}

/// The icon theme name a tray host can look up and the folder that holds
/// its file, or both empty for none.
///
/// Many hosts draw only what they find through the icon theme and never fall
/// back to the pixmap (fastframe#4), so name the app's icon when the desktop
/// has it: a Flatpak exports its icon under the app id, and a package
/// installs one under the app's own id. A portable copy has neither, and its
/// host gets the pixmap alone, as before.
///
/// A host that trusts the name can still miss it: Quickshell (Omarchy's bar)
/// drops the pixmap once a name is set, and Qt remembers a name it once
/// failed to find until the bar restarts, so an icon installed after that
/// lookup draws as a missing image. The folder goes out as IconThemePath,
/// which such hosts read directly when the theme has no answer. The
/// sandbox cannot see where the host keeps Flatpak's exports, so a Flatpak
/// names its icon alone.
fn themed_icon(id: &str, sandbox: bool, dirs: &[std::path::PathBuf]) -> (String, String) {
    if sandbox {
        return (
            std::env::var("FLATPAK_ID").unwrap_or_default(),
            String::new(),
        );
    }
    let holds = |apps: &std::path::Path| {
        ["svg", "png"]
            .iter()
            .any(|ext| apps.join(format!("{id}.{ext}")).is_file())
    };
    let folder = dirs.iter().find_map(|dir| {
        let hicolor = dir.join("icons/hicolor");
        let mut sizes: Vec<_> = std::fs::read_dir(&hicolor)
            .into_iter()
            .flatten()
            .flatten()
            .map(|size| size.file_name().to_string_lossy().into_owned())
            .collect();
        // The sharpest copy first: a host reading the file itself does not
        // scale a small bitmap up well.
        sizes.sort_by_key(|size| std::cmp::Reverse(icon_size(size)));
        sizes
            .iter()
            .map(|size| hicolor.join(size).join("apps"))
            .chain([dir.join("pixmaps")])
            .find(|apps| holds(apps))
    });
    match folder {
        Some(folder) => (id.to_owned(), folder.to_string_lossy().into_owned()),
        None => (String::new(), String::new()),
    }
}

/// How large a hicolor size folder's icons are, `scalable` largest of all.
fn icon_size(folder: &str) -> u32 {
    if folder == "scalable" {
        return u32::MAX;
    }
    let digits: String = folder.chars().take_while(char::is_ascii_digit).collect();
    let size: u32 = digits.parse().unwrap_or(0);
    // `48x48@2` holds 96-pixel icons.
    let scale = folder
        .rsplit_once('@')
        .and_then(|(_, scale)| scale.parse().ok())
        .unwrap_or(1);
    size.saturating_mul(scale)
}

/// The XDG data directories an icon theme is read from, the user's first.
fn icon_dirs() -> Vec<std::path::PathBuf> {
    let home = std::env::var_os("XDG_DATA_HOME")
        .filter(|dir| !dir.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::Path::new(&home).join(".local/share"))
        });
    let system = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
    home.into_iter()
        .chain(
            system
                .split(':')
                .filter(|dir| !dir.is_empty())
                .map(std::path::PathBuf::from),
        )
        .collect()
}

struct Item {
    id: &'static str,
    icon_name: String,
    /// The folder holding the named icon's file, for hosts that read it.
    icon_theme_path: String,
    title: String,
    tooltip: Option<String>,
    look: Look,
    menu: Vec<MenuItem>,
    router: Router,
    shown: Arc<AtomicBool>,
}

/// A tooltip as StatusNotifier hosts show it: the first line is its title,
/// the rest its detail.
fn tool_tip(text: &str) -> ksni::ToolTip {
    let (title, description) = text.split_once('\n').unwrap_or((text, ""));
    ksni::ToolTip {
        title: title.to_owned(),
        description: description.to_owned(),
        ..ksni::ToolTip::default()
    }
}

impl ksni::Tray for Item {
    fn id(&self) -> String {
        self.id.to_owned()
    }

    fn title(&self) -> String {
        self.title.clone()
    }

    /// The installed icon is the full-colour one, so a white or black
    /// rendition goes without a name, or a host would draw the colour icon.
    fn icon_name(&self) -> String {
        if self.look.nameable() {
            self.icon_name.clone()
        } else {
            String::new()
        }
    }

    /// Goes with the name: a white or black rendition has neither.
    fn icon_theme_path(&self) -> String {
        if self.look.nameable() {
            self.icon_theme_path.clone()
        } else {
            String::new()
        }
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        self.tooltip.as_deref().map(tool_tip).unwrap_or_default()
    }

    fn watcher_online(&self) {
        self.shown.store(true, Ordering::Release);
    }

    fn watcher_offline(&self, _reason: ksni::OfflineReason) -> bool {
        // Keep the item: it registers again when a watcher comes back.
        self.shown.store(false, Ordering::Release);
        true
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![ksni::Icon {
            width: ICON_SIZE as i32,
            height: ICON_SIZE as i32,
            data: argb(&self.look.pixels(ICON_SIZE, false).0),
        }]
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.router.send(Event::Toggle);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        self.menu
            .iter()
            .map(|item| match item {
                MenuItem::Action {
                    id,
                    label,
                    visible,
                    enabled,
                    icon,
                } => {
                    let id: &'static str = id;
                    ksni::menu::StandardItem {
                        label: dbusmenu_label(label),
                        visible: *visible,
                        enabled: *enabled,
                        icon_data: icon.as_ref().map(png_data).unwrap_or_default(),
                        activate: Box::new(move |item: &mut Self| {
                            item.router.send(Event::Menu(id));
                        }),
                        ..Default::default()
                    }
                    .into()
                }
                MenuItem::Separator => ksni::MenuItem::Separator,
            })
            .collect()
    }
}

/// A label as DBusMenu reads it: a single `_` marks the next letter as the
/// keyboard shortcut and disappears, so a literal one is doubled. Labels
/// carry names such as `q3_plan.md`, never shortcuts.
fn dbusmenu_label(label: &str) -> String {
    label.replace('_', "__")
}

/// RGBA pixels as the network-byte-order ARGB32 ksni expects.
fn argb(rgba: &[u8]) -> Vec<u8> {
    let (pixels, _) = rgba.as_chunks::<4>();
    pixels
        .iter()
        .flat_map(|&[r, g, b, a]| [a, r, g, b])
        .collect()
}

/// The PNG data DBusMenu carries for an entry's icon, at the icon's own size.
fn png_data(icon: &MenuIcon) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, icon.width(), icon.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let encoded = encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(icon.rgba()));
    if let Err(error) = encoded {
        log::warn!("the tray entry icon could not be encoded: {error}");
        return Vec::new();
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_become_argb_in_network_order() {
        assert_eq!(
            argb(&[1, 2, 3, 4, 5, 6, 7, 8, 9]),
            [4, 1, 2, 3, 8, 5, 6, 7],
            "a trailing partial pixel is dropped"
        );
    }

    #[test]
    fn an_installed_icon_is_named_and_a_missing_one_is_not() {
        let root =
            std::env::temp_dir().join(format!("fastframe-tray-icons-{}", std::process::id()));
        let apps = root.join("icons/hicolor/scalable/apps");
        std::fs::create_dir_all(&apps).unwrap();
        std::fs::write(apps.join("zapfast.svg"), "<svg/>").unwrap();
        let dirs = [root.join("missing"), root.clone()];
        assert_eq!(
            themed_icon("zapfast", false, &dirs),
            ("zapfast".into(), apps.to_string_lossy().into_owned())
        );
        assert_eq!(
            themed_icon("spotifast", false, &dirs),
            (String::new(), String::new())
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A host reading the file itself gets the sharpest copy installed.
    #[test]
    fn the_theme_path_is_the_largest_installed_size() {
        let root =
            std::env::temp_dir().join(format!("fastframe-tray-icon-sizes-{}", std::process::id()));
        let hicolor = root.join("icons/hicolor");
        for size in ["16x16", "256x256", "48x48@2", "64x64"] {
            let apps = hicolor.join(size).join("apps");
            std::fs::create_dir_all(&apps).unwrap();
            std::fs::write(apps.join("zapfast.png"), "").unwrap();
        }
        std::fs::create_dir_all(hicolor.join("scalable/apps")).unwrap();
        let (name, path) = themed_icon("zapfast", false, std::slice::from_ref(&root));
        assert_eq!(name, "zapfast");
        assert_eq!(path, hicolor.join("256x256/apps").to_string_lossy());

        std::fs::write(hicolor.join("scalable/apps/zapfast.svg"), "<svg/>").unwrap();
        let (_, path) = themed_icon("zapfast", false, std::slice::from_ref(&root));
        assert_eq!(path, hicolor.join("scalable/apps").to_string_lossy());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn size_folders_order_by_their_pixels() {
        assert_eq!(icon_size("scalable"), u32::MAX);
        assert_eq!(icon_size("256x256"), 256);
        assert_eq!(icon_size("48x48@2"), 96);
        assert_eq!(icon_size("symbolic"), 0);
    }

    #[test]
    fn either_flatpak_marker_means_sandboxed() {
        assert!(sandboxed(true, false));
        assert!(sandboxed(false, true));
        assert!(!sandboxed(false, false));
    }

    #[test]
    fn the_menu_mirrors_the_model_and_its_entries_send_their_ids() {
        use ksni::Tray as _;
        let (sender, events) = std::sync::mpsc::channel();
        let menu = vec![
            MenuItem::action("show", "Show or hide ZapFast"),
            MenuItem::Separator,
            MenuItem::action("quit", "Quit"),
        ];
        let router = Router::new(sender, std::sync::Arc::new(|| {}), &menu);
        let mut item = Item {
            id: "zapfast",
            icon_name: String::new(),
            icon_theme_path: String::new(),
            title: "ZapFast".into(),
            tooltip: None,
            look: Look {
                icon: |size| vec![0; size * size * 4],
                template: None,
                colour: crate::IconColour::Original,
            },
            menu,
            router,
            shown: Arc::new(AtomicBool::new(true)),
        };
        assert_eq!(item.id(), "zapfast");
        assert_eq!(item.title(), "ZapFast");
        let pixmap = item.icon_pixmap();
        assert_eq!(pixmap[0].data.len(), ICON_SIZE * ICON_SIZE * 4);

        let entries = item.menu();
        assert_eq!(entries.len(), 3);
        assert!(matches!(entries[1], ksni::MenuItem::Separator));
        let ksni::MenuItem::Standard(quit) = &entries[2] else {
            panic!("an entry");
        };
        assert_eq!(quit.label, "Quit");
        (quit.activate)(&mut item);
        item.activate(0, 0);
        assert_eq!(
            events.try_iter().collect::<Vec<_>>(),
            [Event::Menu("quit"), Event::Toggle]
        );
    }

    #[test]
    fn greyed_entries_tooltips_and_the_panel_coming_and_going() {
        use ksni::Tray as _;
        let (sender, _events) = std::sync::mpsc::channel();
        let menu = vec![
            MenuItem::action("status", "Agent online").enabled(false),
            MenuItem::action("pause", "Pause"),
        ];
        let router = Router::new(sender, Arc::new(|| {}), &menu);
        let item = Item {
            id: "cww-app",
            icon_name: String::new(),
            icon_theme_path: String::new(),
            title: "Chat with Work".into(),
            tooltip: Some("Chat with Work\nOnline, 3 files indexed".into()),
            look: Look {
                icon: |size| vec![0; size * size * 4],
                template: None,
                colour: crate::IconColour::Original,
            },
            menu,
            router,
            shown: Arc::new(AtomicBool::new(true)),
        };
        let entries = item.menu();
        let ksni::MenuItem::Standard(status) = &entries[0] else {
            panic!("an entry");
        };
        assert!(!status.enabled, "a status line is greyed out");
        let ksni::MenuItem::Standard(pause) = &entries[1] else {
            panic!("an entry");
        };
        assert!(pause.enabled);

        let tip = item.tool_tip();
        assert_eq!(tip.title, "Chat with Work");
        assert_eq!(tip.description, "Online, 3 files indexed");
        assert_eq!(tool_tip("Paused").description, "");

        // The panel goes away (or was never up, as at login) and comes back.
        assert!(
            item.watcher_offline(ksni::OfflineReason::No),
            "the item stays"
        );
        assert!(!item.shown.load(Ordering::Acquire));
        item.watcher_online();
        assert!(item.shown.load(Ordering::Acquire));
    }

    /// DBusMenu takes `_` for a shortcut marker and drops it, so a file name
    /// in the menu would lose its underscores.
    #[test]
    fn underscores_in_labels_are_shown_as_written() {
        assert_eq!(dbusmenu_label("Open q3_plan.md"), "Open q3__plan.md");
        assert_eq!(dbusmenu_label("Quit"), "Quit");
    }

    /// ksni keeps hidden entries in the menu with `visible` off, so the host
    /// hides and shows them in place.
    #[test]
    fn hidden_entries_are_sent_hidden_and_can_be_shown() {
        use ksni::Tray as _;
        let (sender, _events) = std::sync::mpsc::channel();
        let menu = vec![
            MenuItem::action("show", "Show or hide ZapFast"),
            MenuItem::action("lock", "Lock ZapFast").visible(false),
        ];
        let router = Router::new(sender, std::sync::Arc::new(|| {}), &menu);
        let mut item = Item {
            id: "zapfast",
            icon_name: String::new(),
            icon_theme_path: String::new(),
            title: "ZapFast".into(),
            tooltip: None,
            look: Look {
                icon: |size| vec![0; size * size * 4],
                template: None,
                colour: crate::IconColour::Original,
            },
            menu,
            router,
            shown: Arc::new(AtomicBool::new(true)),
        };
        let shown = |item: &Item| -> Vec<bool> {
            item.menu()
                .iter()
                .map(|entry| match entry {
                    ksni::MenuItem::Standard(entry) => entry.visible,
                    _ => panic!("an entry"),
                })
                .collect()
        };
        assert_eq!(shown(&item), [true, false]);
        crate::set_visible(&mut item.menu, "lock", true);
        assert_eq!(shown(&item), [true, true]);
    }

    /// A white or black icon drops the installed icon's name, which a host
    /// would draw in colour instead, and gets it back with the original.
    #[test]
    fn a_monochrome_icon_is_drawn_from_pixels_and_never_named() {
        use ksni::Tray as _;
        let (sender, _events) = std::sync::mpsc::channel();
        let router = Router::new(sender, Arc::new(|| {}), &[]);
        let mut item = Item {
            id: "spotifast",
            icon_name: "spotifast".into(),
            icon_theme_path: "/usr/share/icons/hicolor/scalable/apps".into(),
            title: "Spotifast".into(),
            tooltip: None,
            look: Look {
                icon: |size| vec![30; size * size * 4],
                template: Some(|size| [0, 0, 0, 200].repeat(size * size)),
                colour: crate::IconColour::Original,
            },
            menu: Vec::new(),
            router,
            shown: Arc::new(AtomicBool::new(true)),
        };
        assert_eq!(item.icon_name(), "spotifast");
        assert_eq!(
            item.icon_theme_path(),
            "/usr/share/icons/hicolor/scalable/apps"
        );
        assert_eq!(item.icon_pixmap()[0].data[..4], [30, 30, 30, 30]);

        item.look.colour = crate::IconColour::White;
        assert_eq!(item.icon_name(), "");
        assert_eq!(item.icon_theme_path(), "");
        assert_eq!(item.icon_pixmap()[0].data[..4], [200, 255, 255, 255]);

        item.look.colour = crate::IconColour::Original;
        assert_eq!(item.icon_name(), "spotifast");
    }

    #[test]
    fn entry_icons_reach_the_panel_as_png() {
        use ksni::Tray as _;
        let (sender, _events) = std::sync::mpsc::channel();
        let rgba = vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 128, 255, 255, 255, 0,
        ];
        let icon = crate::MenuIcon::from_rgba(rgba.clone(), 2, 2).expect("2 by 2");
        let menu = vec![
            MenuItem::action("play", "Play").icon(icon),
            MenuItem::action("quit", "Quit"),
        ];
        let router = Router::new(sender, std::sync::Arc::new(|| {}), &menu);
        let item = Item {
            id: "zapfast",
            icon_name: String::new(),
            title: "ZapFast".into(),
            tooltip: None,
            look: Look {
                icon: |size| vec![0; size * size * 4],
                template: None,
                colour: crate::IconColour::Original,
            },
            menu,
            router,
            shown: Arc::new(AtomicBool::new(true)),
        };
        let entries = item.menu();
        let ksni::MenuItem::Standard(play) = &entries[0] else {
            panic!("an entry");
        };
        let ksni::MenuItem::Standard(quit) = &entries[1] else {
            panic!("an entry");
        };
        assert!(quit.icon_data.is_empty(), "an entry without an icon");
        assert_eq!(&play.icon_data[..8], b"\x89PNG\r\n\x1a\n");

        let decoder = png::Decoder::new(std::io::Cursor::new(play.icon_data.as_slice()));
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((frame.width, frame.height), (2, 2));
        assert_eq!(frame.color_type, png::ColorType::Rgba);
        assert_eq!(&pixels[..frame.buffer_size()], rgba);
    }
}
