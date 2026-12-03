//! fastframe's menus: a floating surface with soft rows.

use egui::{Color32, CornerRadius, Frame, Stroke, Ui};

use crate::color::with_opacity;
use crate::{ButtonRole, MenuItemColors, MenuItemConfiguration, MenuStyle, Tokens, tokens};

/// fastframe's menu, for what [`menu_styles::Standard`](crate::menu_styles::Standard)
/// asks for: the popover surface with macOS's 8-point corners, the look's
/// popup shadow and a hairline edge, its 28-point rows highlighted with a
/// neutral fill (as all four apps do) and a destructive row in the danger
/// colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Menu;

impl MenuStyle for Menu {
    fn paint(&self, ui: &Ui, item: &MenuItemConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let s = item.state;
        if s.enabled && (item.highlighted || item.open) {
            item.paint_highlight(highlight(&theme, item.role == ButtonRole::Destructive));
        }
        let secondary = if s.enabled {
            theme.muted_foreground
        } else {
            with_opacity(theme.muted_foreground, 0.5)
        };
        item.paint_content(
            ui,
            MenuItemColors::new(self.foreground(&theme, item), secondary),
        );
    }

    fn foreground(&self, theme: &Tokens, item: &MenuItemConfiguration<'_>) -> Color32 {
        let ink = if item.role == ButtonRole::Destructive {
            theme.danger.background
        } else {
            theme.popover_foreground
        };
        if item.state.enabled {
            ink
        } else {
            with_opacity(ink, 0.45)
        }
    }

    fn frame(&self, theme: &Tokens) -> Frame {
        Frame::new()
            .fill(theme.popover)
            .stroke(Stroke::new(1.0, super::edge(theme)))
            // macOS's menus: 8-point corners.
            .corner_radius(CornerRadius::from(8.0))
            .shadow(super::elevation(theme).popover)
    }
}

fn highlight(theme: &Tokens, destructive: bool) -> Color32 {
    if destructive {
        with_opacity(theme.danger.background, if theme.dark { 0.18 } else { 0.1 })
    } else if theme.dark {
        theme.secondary.hover
    } else {
        theme.secondary.background
    }
}
