//! Studio's menus: a close-set floating panel whose row under the pointer
//! lights in the signal colour.

use egui::{Color32, CornerRadius, Frame, Stroke, Ui};

use crate::color::with_opacity;
use crate::{ButtonRole, MenuItemColors, MenuItemConfiguration, MenuStyle, Tokens, tokens};

/// Studio's menu, for what [`menu_styles::Standard`](crate::menu_styles::Standard)
/// asks for: the popover surface with 6-point corners, the look's popup
/// shadow and a seam edge, 28-point rows (24 in a small menu). The row
/// under the pointer or keyboard is filled with the signal colour and its
/// words in the colour's ink, so it reads at a glance in a long menu; a
/// destructive row is in the danger colour, and filled with it when
/// highlighted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Menu;

impl MenuStyle for Menu {
    fn paint(&self, ui: &Ui, item: &MenuItemConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let s = item.state;
        let destructive = item.role == ButtonRole::Destructive;
        if s.enabled && (item.highlighted || item.open) {
            let fill = if destructive {
                theme.danger.background
            } else {
                theme.primary.background
            };
            let ink = if destructive {
                theme.danger.foreground
            } else {
                theme.primary.foreground
            };
            item.paint_highlight(fill);
            item.paint_content(ui, MenuItemColors::new(ink, with_opacity(ink, 0.75)));
            return;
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
            with_opacity(ink, 0.4)
        }
    }

    fn frame(&self, theme: &Tokens) -> Frame {
        Frame::new()
            .fill(theme.popover)
            .stroke(Stroke::new(1.0, theme.border))
            // Final Cut's popovers and menus: 6-point corners.
            .corner_radius(CornerRadius::from(6.0))
            .shadow(super::elevation(theme).popover)
    }
}
