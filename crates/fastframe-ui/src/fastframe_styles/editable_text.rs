//! fastframe's editable text: plain until hovered, a well while renaming.

use egui::{CornerRadius, Stroke, StrokeKind, Ui, Vec2};

use crate::color::with_opacity;
use crate::{EditableTextConfiguration, EditableTextStyle, editable_text_styles, tokens};

/// fastframe's editable text, for what the
/// [`editable_text_styles`](crate::editable_text_styles) style of the
/// same name asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditableText {
    /// A soft neutral fill under the pointer; while renaming, the
    /// [`Input`](super::Input) well with its accent edge and halo.
    #[default]
    Field,
    /// A hairline under the text while hovered, the accent while
    /// renaming (TonePush's inline fields).
    Underline,
}

impl EditableTextStyle for EditableText {
    fn paint(&self, ui: &Ui, field: &EditableTextConfiguration) {
        let theme = tokens(ui.ctx());
        let painter = field.painter();
        let s = field.state;
        match self {
            Self::Field => {
                let radius = CornerRadius::from(5.0);
                if s.editing {
                    let well = if theme.dark {
                        super::blend(theme.background, egui::Color32::BLACK, 0.3)
                    } else {
                        theme.popover
                    };
                    painter.rect(
                        field.rect,
                        radius,
                        well,
                        Stroke::new(1.0, theme.ring),
                        StrokeKind::Inside,
                    );
                    painter.rect_stroke(
                        field.rect,
                        CornerRadius::from(6.5),
                        Stroke::new(
                            3.0,
                            with_opacity(theme.ring, if theme.dark { 0.35 } else { 0.22 }),
                        ),
                        StrokeKind::Outside,
                    );
                } else {
                    if s.hovered && s.enabled {
                        painter.rect_filled(field.rect, radius, theme.secondary.background);
                    }
                    if s.focused {
                        super::focus_ring(painter, field.rect, 5.0, &theme);
                    }
                }
            }
            Self::Underline => {
                let color = if s.editing || s.focused {
                    theme.ring
                } else if s.hovered && s.enabled {
                    theme.input
                } else {
                    return;
                };
                let width = if s.editing { 1.5 } else { 1.0 };
                painter.hline(
                    field.rect.x_range(),
                    field.rect.bottom() - width / 2.0,
                    Stroke::new(width, color),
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
