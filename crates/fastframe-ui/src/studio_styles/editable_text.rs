//! Studio's editable text: plain until hovered, a well while renaming.

use egui::{CornerRadius, Stroke, StrokeKind, Ui, Vec2};

use super::input::halo;
use crate::{EditableTextConfiguration, EditableTextStyle, editable_text_styles, tokens};

/// Studio's editable text, for what the
/// [`editable_text_styles`](crate::editable_text_styles) style of the
/// same name asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditableText {
    /// A faint fill under the pointer; while renaming, the
    /// [`Input`](super::Input) well with its signal edge.
    #[default]
    Field,
    /// A seam under the text while hovered, the signal colour while
    /// renaming.
    Underline,
}

impl EditableTextStyle for EditableText {
    fn paint(&self, ui: &Ui, field: &EditableTextConfiguration) {
        let theme = tokens(ui.ctx());
        let painter = field.painter();
        let s = field.state;
        match self {
            Self::Field => {
                let radius = CornerRadius::from(2.0);
                if s.editing {
                    painter.rect(
                        field.rect,
                        radius,
                        super::well(&theme),
                        Stroke::new(1.0, theme.ring),
                        StrokeKind::Inside,
                    );
                    painter.add(halo(field.rect, 2.0, theme.ring, &theme));
                } else {
                    if s.hovered && s.enabled {
                        painter.rect_filled(field.rect, radius, theme.secondary.hover);
                    }
                    if s.focused {
                        super::focus_ring(painter, field.rect, 2.0, &theme);
                    }
                }
            }
            Self::Underline => {
                let color = if s.editing || s.focused {
                    theme.ring
                } else if s.hovered && s.enabled {
                    super::blend(super::edge(&theme), theme.foreground, 0.3)
                } else {
                    return;
                };
                painter.hline(
                    field.rect.x_range(),
                    field.rect.bottom() - 0.5,
                    Stroke::new(1.0, color),
                );
            }
        }
    }

    fn margin(&self) -> Vec2 {
        match self {
            Self::Field => editable_text_styles::Field.margin(),
            Self::Underline => editable_text_styles::Underline.margin(),
        }
    }
}
