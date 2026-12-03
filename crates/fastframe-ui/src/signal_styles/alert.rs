//! Signal's alerts: a plate edged in its tint.

use egui::{CornerRadius, Stroke, StrokeKind, Ui, vec2};

use crate::color::with_opacity;
use crate::typography::Weight;
use crate::{AlertConfiguration, AlertLayout, AlertStyle, Size, Tint, Tokens, tokens};

/// Signal's alerts, for what the [`alert_styles`](crate::alert_styles)
/// style of the same name asks for. A tinted alert is a plate faintly
/// tinted with a hairline of its tint, the icon in the tint and the words
/// in the ink, so a long message stays readable. An untinted one is a
/// neutral plate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Alert {
    /// A plate with the large radius, its title over its message.
    #[default]
    Standard,
    /// One centred line across the window's width, square.
    Banner,
    /// A compact plate at caption size, lit with the signal when it names
    /// no tint.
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
    fn layout(&self, ui: &Ui, tint: Option<Tint>, size: Size) -> AlertLayout {
        let theme = tokens(ui.ctx());
        let callout = *self == Self::Callout;
        let text = if callout {
            12.0
        } else {
            theme.shape.controls.text_sizes[size]
        };
        let (padding, gap) = match (self, size) {
            (Self::Callout, _) | (_, Size::XSmall | Size::Small) => (vec2(10.0, 8.0), 8.0),
            (_, Size::Medium) => (vec2(12.0, 10.0), 10.0),
            (_, Size::Large) => (vec2(16.0, 12.0), 12.0),
        };
        let soft = super::blend(theme.foreground, theme.muted_foreground, 0.35);
        let _ = tint;
        AlertLayout {
            padding,
            gap,
            icon_size: if callout { 14.0 } else { 16.0 },
            line_gap: 2.0,
            title_font: super::font(ui.ctx(), text, Weight::SemiBold),
            message_font: egui::FontId::proportional(text),
            title_color: theme.foreground,
            message_color: soft,
            shows_title: *self != Self::Banner,
            centred: *self == Self::Banner,
        }
    }

    fn paint(&self, ui: &Ui, alert: &AlertConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let tone = tone(&theme, alert.tint, *self == Self::Callout);
        let (fill, edge, icon) = match tone {
            Some(color) => (
                super::blend(
                    theme.group_box.background,
                    color,
                    if theme.dark { 0.09 } else { 0.06 },
                ),
                with_opacity(color, if theme.dark { 0.38 } else { 0.34 }),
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
            _ => theme.shape.radius_lg,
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
