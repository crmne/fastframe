//! fastframe's menus: a floating surface with soft rows.

use egui::{Color32, CornerRadius, Frame, Margin, Stroke, Ui};

use crate::color::with_opacity;
use crate::{ButtonRole, MenuItemConfiguration, MenuStyle, Tokens, theme};

/// fastframe's menu, for what [`menu_styles::Standard`](crate::menu_styles::Standard)
/// asks for: the popover surface with the large radius (TonePush's and
/// Solco's ten points), the look's popup shadow and a hairline edge, its
/// 28-point rows highlighted with a neutral fill (as all four apps do) and a
/// destructive row in the danger colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Menu;

impl MenuStyle for Menu {
    fn paint(&self, ui: &Ui, item: &MenuItemConfiguration<'_>) {
        let theme = theme(ui.ctx());
        let s = item.state;
        if s.enabled && (s.highlighted || s.open) {
            item.paint_highlight(highlight(&theme, item.role == ButtonRole::Destructive));
        }
        let secondary = if s.enabled {
            theme.muted_foreground
        } else {
            with_opacity(theme.muted_foreground, 0.5)
        };
        item.paint_content(ui, self.foreground(&theme, item), secondary);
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
            .corner_radius(CornerRadius::from(theme.shape.radius_lg))
            .inner_margin(Margin::same(5))
            .shadow(super::elevation(theme).popover)
    }

    /// 28 points, as all four apps' menu rows; 22 in a small menu.
    fn row_height(&self, small: bool) -> f32 {
        if small { 22.0 } else { 28.0 }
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
