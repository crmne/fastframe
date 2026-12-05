//! The tray-icon item shared by Windows and macOS.

use std::sync::Arc;

use tray_icon::menu::{Menu, MenuEvent, MenuEventHandler, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::{Config, Look, MenuItem, Router};

/// The icon's size in pixels, which the system scales for the tray: the
/// macOS menu bar draws 18-point icons, 36 pixels on the Retina screens it
/// mostly runs on, so a smaller image would be scaled up and soft.
const ICON_SIZE: usize = if cfg!(target_os = "macos") { 36 } else { 32 };

/// The item and its menu. Dropping it removes the item.
pub(crate) struct Item {
    icon: TrayIcon,
    entries: Entries,
}

impl Item {
    /// Changes an entry's label; unknown ids are ignored.
    pub(crate) fn set_label(&self, id: &str, label: &str) {
        self.entries.set_label(id, label);
    }

    /// Shows or hides an entry in its place; unknown ids are ignored.
    pub(crate) fn set_visible(&mut self, id: &str, visible: bool) {
        self.entries.set_visible(id, visible);
    }

    /// Greys an entry out or lets it be chosen; unknown ids are ignored.
    pub(crate) fn set_enabled(&self, id: &str, enabled: bool) {
        if let Some(entry) = self.entries.entry(id) {
            entry.set_enabled(enabled);
        }
    }

    /// Changes the icon in place: the macOS template image when there is
    /// one, or the white or black rendition.
    pub(crate) fn set_look(&self, look: Look) {
        let (pixels, template) = look.pixels(ICON_SIZE, cfg!(target_os = "macos"));
        let size = ICON_SIZE as u32;
        let result = Icon::from_rgba(pixels, size, size)
            .map_err(|error| error.to_string())
            .and_then(|icon| {
                #[cfg(target_os = "macos")]
                let set = if template {
                    self.icon.set_icon_templated(Some(icon))
                } else {
                    self.icon.set_icon(Some(icon))
                };
                #[cfg(not(target_os = "macos"))]
                let set = {
                    let _ = template;
                    self.icon.set_icon(Some(icon))
                };
                set.map_err(|error| error.to_string())
            });
        if let Err(error) = result {
            log::warn!("the tray icon could not be changed: {error}");
        }
    }

    /// Changes the tooltip.
    pub(crate) fn set_tooltip(&self, text: &str) {
        if let Err(error) = self.icon.set_tooltip(Some(text)) {
            log::warn!("the tray tooltip could not be changed: {error}");
        }
    }
}

/// The menu and its entries, kept for their labels and visibility.
struct Entries {
    /// The menu the item shows. muda has no hidden entries, so a hidden entry
    /// is taken out and put back.
    menu: Menu,
    /// What the menu holds, shown or not, in order.
    model: Vec<MenuItem>,
    entries: Vec<(&'static str, tray_icon::menu::MenuItem)>,
}

impl Entries {
    /// Makes the menu with the entries of `model` that are shown.
    fn new(model: &[MenuItem]) -> tray_icon::menu::Result<Self> {
        let menu = Menu::new();
        let mut entries = Vec::new();
        for item in model {
            match item {
                MenuItem::Action {
                    id,
                    label,
                    visible,
                    enabled,
                } => {
                    let entry = tray_icon::menu::MenuItem::with_id(
                        crate::menu_id(id),
                        label,
                        *enabled,
                        None,
                    );
                    if *visible {
                        menu.append(&entry)?;
                    }
                    entries.push((*id, entry));
                }
                MenuItem::Separator => menu.append(&PredefinedMenuItem::separator())?,
            }
        }
        Ok(Self {
            menu,
            model: model.to_vec(),
            entries,
        })
    }

    fn set_label(&self, id: &str, label: &str) {
        if let Some(entry) = self.entry(id) {
            entry.set_text(label);
        }
    }

    fn set_visible(&mut self, id: &str, visible: bool) {
        if !crate::set_visible(&mut self.model, id, visible) {
            return;
        }
        let Some(entry) = self.entry(id) else {
            return;
        };
        let result = if visible {
            crate::shown_position(&self.model, id)
                .map_or(Ok(()), |position| self.menu.insert(entry, position))
        } else {
            self.menu.remove(entry)
        };
        if let Err(error) = result {
            log::warn!("the tray entry {id} could not be shown or hidden: {error}");
        }
    }

    fn entry(&self, id: &str) -> Option<&tray_icon::menu::MenuItem> {
        self.entries
            .iter()
            .find(|(known, _)| *known == id)
            .map(|(_, entry)| entry)
    }
}

/// Makes the item on the current thread and routes its events to `router`.
pub(crate) fn build(
    config: &Config,
    look: Look,
    router: Router,
) -> Result<Item, Box<dyn std::error::Error>> {
    let size = ICON_SIZE as u32;
    let (pixels, template) = look.pixels(ICON_SIZE, cfg!(target_os = "macos"));
    let icon = Icon::from_rgba(pixels, size, size)?;
    let entries = Entries::new(&config.menu)?;
    // A macOS menu-bar item opens its menu on either click. On Windows the
    // menu opens on right click (Spotifast #310), while left click shows the
    // window and a middle click goes to the app.
    let left_click = crate::native_left_click(cfg!(target_os = "macos"));
    let middle_click = crate::native_middle_click(cfg!(target_os = "macos"));
    let builder = TrayIconBuilder::new();
    #[cfg(target_os = "macos")]
    let builder = if template {
        builder.with_icon_templated(icon)
    } else {
        builder.with_icon(icon)
    };
    #[cfg(not(target_os = "macos"))]
    let builder = {
        let _ = template;
        builder.with_icon(icon)
    };
    let icon = builder
        .with_tooltip(&config.title)
        .with_menu(Box::new(entries.menu.clone()))
        .with_menu_on_left_click(left_click.is_none())
        .build()?;

    router.install();
    // muda keeps the last handler it is given, so the tray takes the one
    // installed before it (the app's own menus') and passes it the rest.
    let previous = MenuEvent::set_event_handler(None);
    MenuEvent::set_event_handler(Some(menu_handler(previous)));
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        let TrayIconEvent::Click {
            button,
            button_state: MouseButtonState::Up,
            ..
        } = event
        else {
            return;
        };
        let action = match button {
            MouseButton::Left => left_click,
            MouseButton::Middle => middle_click,
            MouseButton::Right => None,
        };
        if let Some(action) = action {
            router.send(action);
        }
    }));

    Ok(Item { icon, entries })
}

/// muda's process-wide handler while the tray is up: the tray's own ids go
/// to the tray, and every other event to `previous`, the handler installed
/// before it.
fn menu_handler(previous: Option<MenuEventHandler>) -> MenuEventHandler {
    Arc::new(move |event: MenuEvent| {
        if !crate::claim_menu_event(&event.id.0)
            && let Some(previous) = &previous
        {
            previous(event);
        }
    })
}

#[cfg(test)]
mod handler_tests {
    use std::sync::Mutex;

    use tray_icon::menu::MenuId;

    use super::*;

    #[test]
    fn events_the_tray_does_not_claim_go_to_the_handler_before_it() {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let app: MenuEventHandler = Arc::new({
            let heard = Arc::clone(&heard);
            move |event: MenuEvent| heard.lock().unwrap().push(event.id.0)
        });
        let handler = menu_handler(Some(app));
        handler(MenuEvent {
            id: MenuId::new("app-about"),
        });
        assert_eq!(*heard.lock().unwrap(), ["app-about"]);

        // Without an earlier handler the event is dropped, not a panic.
        menu_handler(None)(MenuEvent {
            id: MenuId::new("app-about"),
        });
    }
}

// muda menus can be made off the main thread on Windows only; macOS needs
// AppKit's main thread, which tests do not run on.
#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn shown(entries: &Entries) -> Vec<String> {
        entries
            .menu
            .items()
            .iter()
            .map(|item| item.id().0.clone())
            .collect()
    }

    #[test]
    fn hidden_entries_leave_the_menu_and_come_back_in_place() {
        let mut entries = Entries::new(&[
            MenuItem::action("show", "Show"),
            MenuItem::action("lock", "Lock").visible(false),
            MenuItem::Separator,
            MenuItem::action("quit", "Quit"),
        ])
        .unwrap();
        let separator = shown(&entries)[1].clone();
        assert_eq!(
            shown(&entries),
            [
                crate::menu_id("show"),
                separator.clone(),
                crate::menu_id("quit")
            ]
        );
        entries.set_visible("lock", true);
        entries.set_visible("lock", true);
        assert_eq!(
            shown(&entries),
            [
                crate::menu_id("show"),
                crate::menu_id("lock"),
                separator.clone(),
                crate::menu_id("quit")
            ]
        );
        entries.set_visible("show", false);
        entries.set_visible("missing", false);
        assert_eq!(
            shown(&entries),
            [crate::menu_id("lock"), separator, crate::menu_id("quit")]
        );
    }
}
