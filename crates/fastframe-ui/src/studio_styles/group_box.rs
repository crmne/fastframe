//! Studio's group boxes: an inspector section, a block a shade off the
//! pane under its title.

use egui::{Color32, CornerRadius, Stroke, StrokeKind, Ui};

use crate::{GroupBoxConfiguration, GroupBoxStyle, TextStyle, Tokens, theme};

/// Studio's group boxes. [`GroupBox::Panel`] is the look's default; the
/// rest draw what the [`group_box_styles`](crate::group_box_styles) style
/// of the same name asks for. Every one sets its title as the theme's
/// [`section`](crate::TextStyles::section) caption: 11-point semibold in
/// mixed case, as Final Cut's inspector titles its sections.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GroupBox {
    /// An inspector section's block: a shade off the pane, told apart by
    /// its tone rather than a line, with square-ish corners: a region of
    /// a tool, not a card floating on it.
    #[default]
    Panel,
    /// No surface, just the caption.
    Plain,
    /// The panel's fill without its seam.
    Fill,
    /// The seam without a fill.
    Outline,
}

impl GroupBoxStyle for GroupBox {
    fn paint(&self, ui: &Ui, group: &GroupBoxConfiguration<'_>) {
        let theme = theme(ui.ctx());
        let (fill, edge) = match self {
            Self::Plain => return,
            Self::Panel => (theme.group_box, None),
            Self::Fill => (theme.group_box, None),
            Self::Outline => (Color32::TRANSPARENT, Some(theme.border)),
        };
        let rect = super::snap(group.painter(), group.rect);
        let stroke = edge.map_or(Stroke::NONE, |color| {
            Stroke::new(super::hairline(group.painter()), color)
        });
        group.paint_behind(egui::epaint::RectShape::new(
            rect,
            CornerRadius::from(theme.shape.radius),
            fill,
            stroke,
            StrokeKind::Inside,
        ));
    }

    fn padding(&self) -> f32 {
        match self {
            Self::Plain => 0.0,
            _ => 8.0,
        }
    }

    fn title_gap(&self) -> f32 {
        6.0
    }

    fn title_style(&self, theme: &Tokens) -> Option<TextStyle> {
        Some(theme.shape.text_styles.section)
    }
}
