//! Studio's alerts: a flat strip washed in its tint, the icon lit.

use egui::{CornerRadius, Stroke, StrokeKind, Ui, vec2};

use crate::color::with_opacity;
use crate::typography::Weight;
use crate::{AlertConfiguration, AlertLayout, AlertStyle, Size, Tint, Tokens, tokens};

/// Studio's alerts, for what the [`alert_styles`](crate::alert_styles)
/// style of the same name asks for. A tinted alert is a faint wash of its
/// tint edged by a line of it, the icon in the tint as a lit lamp and the
/// words in the ink; an untinted one is a flat panel. Corners are the
/// small radius; banners are square.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Alert {
    /// A strip with its title over its message.
    #[default]
    Standard,
    /// One centred line across the window's width, square.
    Banner,
    /// A compact strip at caption size, washed in the signal colour when
    /// it names no tint.
    Callout,
}

/// The colour an alert is washed in, if any.
fn tone(theme: &Tokens, tint: Option<Tint>, callout: bool) -> Option<egui::Color32> {
    match tint.filter(|tint| *tint != Tint::Secondary) {
        Some(tint) => Some(tint.fill(theme).background),
        None if callout => Some(theme.primary.background),
        None => None,
    }
}

impl AlertStyle for Alert {
    fn layout(&self, ui: &Ui, _tint: Option<Tint>, size: Size) -> AlertLayout {
        let theme = tokens(ui.ctx());
        let callout = *self == Self::Callout;
        let text = if callout {
            11.0
        } else {
            theme.shape.controls.text_sizes[size]
        };
        let (padding, gap) = match (self, size) {
            (Self::Callout, _) | (_, Size::XSmall | Size::Small) => (vec2(8.0, 6.0), 6.0),
            (_, Size::Medium) => (vec2(10.0, 8.0), 8.0),
            (_, Size::Large) => (vec2(12.0, 10.0), 10.0),
        };
        AlertLayout {
            padding,
            gap,
            icon_size: if callout { 12.0 } else { 14.0 },
            line_gap: 2.0,
            title_font: super::font(ui.ctx(), text, Weight::SemiBold),
            message_font: egui::FontId::proportional(text),
            title_color: theme.foreground,
            message_color: super::blend(theme.foreground, theme.muted_foreground, 0.4),
            shows_title: *self != Self::Banner,
            centred: *self == Self::Banner,
        }
    }

    fn paint(&self, ui: &Ui, alert: &AlertConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let tone = tone(&theme, alert.tint, *self == Self::Callout);
        let (fill, edge, icon) = match tone {
            // Opaque, over the panel colour, so the wash stays clean on a
            // grey page rather than muddying it.
            Some(color) => (
                super::blend(
                    theme.group_box.background,
                    color,
                    if theme.dark { 0.12 } else { 0.08 },
                ),
                with_opacity(color, if theme.dark { 0.45 } else { 0.4 }),
                color,
            ),
            None => (
                theme.group_box.background,
                theme.border,
                theme.muted_foreground,
            ),
        };
        let radius = match self {
            Self::Banner => 0.0,
            _ => theme.shape.radius,
        };
        let rect = super::snap(alert.painter(), alert.rect);
        alert.paint_behind(egui::epaint::RectShape::new(
            rect,
            CornerRadius::from(radius),
            fill,
            Stroke::new(super::hairline(alert.painter()), edge),
            StrokeKind::Inside,
        ));
        alert.paint_icon(ui, icon);
        alert.paint_close(
            &theme,
            with_opacity(theme.foreground, 0.08),
            theme.muted_foreground,
        );
    }
}
