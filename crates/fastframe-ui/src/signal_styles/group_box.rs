//! Signal's group boxes: a flat plate under a silkscreen caption.

use egui::{Color32, CornerRadius, Stroke, StrokeKind, Ui};

use crate::{GroupBoxConfiguration, GroupBoxStyle, TextStyle, Tokens, tokens};

/// Signal's group boxes. [`GroupBox::Plate`] is the look's default; the
/// rest draw what the [`group_box_styles`](crate::group_box_styles) style
/// of the same name asks for. Every one sets its title as the theme's
/// [`section`](crate::TextStyles::section) caption: 10.5-point bold
/// capitals tracked wide, like a label printed on a panel (Solco's and
/// TonePush's captions, spaced further).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GroupBox {
    /// A flat plate a step off the page, with a hairline edge and the
    /// large radius (8 points). Plates sit flat: depth is for keys.
    #[default]
    Plate,
    /// No surface, just the caption.
    Plain,
    /// The plate's fill without its edge.
    Fill,
    /// The edge without a fill.
    Outline,
}

impl GroupBoxStyle for GroupBox {
    fn paint(&self, ui: &Ui, group: &GroupBoxConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let (fill, edge) = match self {
            Self::Plain => return,
            Self::Plate => (theme.group_box.background, Some(theme.border)),
            Self::Fill => (theme.muted, None),
            Self::Outline => (Color32::TRANSPARENT, Some(theme.border)),
        };
        let rect = super::snap(group.painter(), group.rect);
        let stroke = edge.map_or(Stroke::NONE, |color| {
            Stroke::new(super::hairline(group.painter()), color)
        });
        group.paint_behind(egui::epaint::RectShape::new(
            rect,
            CornerRadius::from(theme.shape.radius_lg),
            fill,
            stroke,
            StrokeKind::Inside,
        ));
    }

    fn padding(&self) -> f32 {
        match self {
            Self::Plain => 0.0,
            _ => 14.0,
        }
    }

    fn title_gap(&self) -> f32 {
        8.0
    }

    fn title_style(&self, theme: &Tokens) -> Option<TextStyle> {
        Some(theme.shape.text_styles.section)
    }
}
