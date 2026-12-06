//! Signal's date pickers: the field drawn as the look's well.

use egui::{CornerRadius, Stroke, StrokeKind, Ui};

use super::{glow, well, well_fill};
use crate::color::with_opacity;
use crate::{DatePickerConfiguration, DatePickerStyle, tokens};

/// Signal's date pickers, for what the
/// [`date_picker_styles`](crate::date_picker_styles) style of the same
/// name asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DatePicker {
    /// The date in a field drawn as Signal's [`Input`](super::Input) well,
    /// its edge lit while it has the keyboard or its calendar is open.
    #[default]
    Field,
    /// The calendar in place on a flat plate with the large radius.
    Graphical,
}

impl DatePickerStyle for DatePicker {
    fn paint(&self, ui: &Ui, picker: &DatePickerConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        match self {
            Self::Field => {
                if picker.state.appearance {
                    let s = picker.state;
                    let fill = if s.enabled {
                        well_fill(&theme)
                    } else {
                        with_opacity(theme.muted, 0.7)
                    };
                    let lit = (s.focused || s.open) && s.enabled;
                    let border = if lit { theme.ring } else { theme.input };
                    let radius = CornerRadius::from(theme.shape.radius);
                    let painter = picker.painter();
                    if lit && s.focused {
                        glow(painter, picker.rect, radius, theme.ring, &theme);
                    }
                    well(painter, picker.rect, radius, fill, border, &theme);
                    if lit {
                        painter.rect_stroke(
                            picker.rect,
                            radius,
                            Stroke::new(1.5, border),
                            StrokeKind::Inside,
                        );
                    }
                }
                picker.paint_value(ui, &theme);
                picker.paint_icon(&theme);
            }
            Self::Graphical => {
                let rect = super::snap(picker.painter(), picker.rect);
                picker.painter().rect(
                    rect,
                    CornerRadius::from(theme.shape.radius_lg),
                    theme.group_box.background,
                    Stroke::new(super::hairline(picker.painter()), theme.border),
                    StrokeKind::Inside,
                );
            }
        }
    }

    fn inline(&self) -> bool {
        *self == Self::Graphical
    }
}
