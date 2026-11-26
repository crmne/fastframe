//! Studio's tags: small square-ish labels.

use egui::{Color32, CornerRadius, Stroke, StrokeKind, Ui};

use crate::{TagConfiguration, TagStyle, theme};

/// Studio's tags, for what the [`tag_styles`](crate::tag_styles) style of
/// the same name asks for: labels with 2-point corners (square when a
/// tag asks for no rounding, round when it asks for more than the
/// theme's), in the tag's own colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tag {
    /// The tag's soft fill, no edge.
    #[default]
    Filled,
    /// The tag's edge, no fill.
    Outline,
}

impl TagStyle for Tag {
    fn paint(&self, ui: &Ui, tag: &TagConfiguration<'_>) {
        let theme = theme(ui.ctx());
        let outline = *self == Self::Outline;
        let colors = tag.colors(&theme, outline);
        let radius = if tag.corner_radius < 1.0 {
            CornerRadius::ZERO
        } else if tag.corner_radius > theme.shape.radius_lg {
            CornerRadius::from(tag.rect.height() / 2.0)
        } else {
            CornerRadius::from(2.0)
        };
        let (fill, stroke) = if outline {
            (Color32::TRANSPARENT, Stroke::new(1.0, colors.border))
        } else {
            (colors.fill, Stroke::NONE)
        };
        tag.painter()
            .rect(tag.rect, radius, fill, stroke, StrokeKind::Inside);
        tag.paint_text(colors.foreground);
    }
}
