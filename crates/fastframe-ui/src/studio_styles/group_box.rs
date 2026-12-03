//! Studio's group boxes: flat under their title by default, or a block a
//! shade off the pane when asked.

use egui::{Color32, CornerRadius, Stroke, StrokeKind, Ui};

use crate::{GroupBoxConfiguration, GroupBoxStyle, TextStyle, Tokens, tokens};

/// Studio's group boxes. The look draws [`GroupBox::Plain`] by default,
/// so settings and panels are grouped by space and hairlines, not boxes;
/// the rest draw what the [`group_box_styles`](crate::group_box_styles)
/// style of the same name asks for, and [`GroupBox::Panel`] is there to
/// ask for by name. Every one sets its title as the theme's
/// [`section`](crate::TextStyles::section) caption: semibold in mixed
/// case.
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
        let theme = tokens(ui.ctx());
        let (fill, edge) = match self {
            Self::Plain => return,
            Self::Panel => (theme.group_box.background, None),
            Self::Fill => (theme.group_box.background, None),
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
