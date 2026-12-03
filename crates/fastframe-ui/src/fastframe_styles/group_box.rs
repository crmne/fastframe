//! fastframe's group boxes: a flat card under a tracked caption.

use egui::{Color32, CornerRadius, Stroke, StrokeKind, Ui};

use crate::{GroupBoxConfiguration, GroupBoxStyle, TextStyle, Tokens, tokens};

/// fastframe's group boxes. [`GroupBox::Card`] is the look's default;
/// the rest draw what the [`group_box_styles`](crate::group_box_styles)
/// style of the same name asks for. Every one sets its title as the
/// theme's [`section`](crate::TextStyles::section) caption: 11-point
/// semibold capitals, tracked, in the secondary colour (Solco's and
/// TonePush's).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GroupBox {
    /// A flat card with a hairline edge and the large radius, as all four
    /// apps draw their settings groups. Cards sit flat: depth is for what
    /// floats or can be pressed.
    #[default]
    Card,
    /// No surface, just the caption.
    Plain,
    /// The card's fill without its edge.
    Fill,
    /// The edge without a fill.
    Outline,
}

impl GroupBoxStyle for GroupBox {
    fn paint(&self, ui: &Ui, group: &GroupBoxConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let (fill, edge) = match self {
            Self::Plain => return,
            Self::Card => (theme.group_box.background, Some(card_edge(&theme))),
            // A step off the page, which white on paper would not be.
            Self::Fill => (
                if theme.dark {
                    theme.group_box.background
                } else {
                    theme.muted
                },
                None,
            ),
            Self::Outline => (Color32::TRANSPARENT, Some(card_edge(&theme))),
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

/// A card's edge: the border colour, a little stronger in dark themes
/// where the card is close to the page.
fn card_edge(theme: &Tokens) -> Color32 {
    theme.border
}
