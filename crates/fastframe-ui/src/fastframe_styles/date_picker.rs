//! fastframe's date pickers: the field drawn as the look's well.

use egui::{CornerRadius, Stroke, StrokeKind, Ui};

use crate::color::with_opacity;
use crate::{DatePickerConfiguration, DatePickerStyle, tokens};

/// fastframe's date pickers, for what the
/// [`date_picker_styles`](crate::date_picker_styles) style of the same
/// name asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DatePicker {
    /// The date in a field drawn as fastframe's
    /// [`Input`](super::Input) well, opening the calendar in a popover.
    #[default]
    Field,
    /// The calendar in place on a flat card with the large radius.
    Graphical,
}

impl DatePickerStyle for DatePicker {
    fn paint(&self, ui: &Ui, picker: &DatePickerConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        match self {
            Self::Field => {
                if picker.state.appearance {
                    let s = picker.state;
                    let well = if theme.dark {
                        super::blend(theme.background, egui::Color32::BLACK, 0.3)
                    } else {
                        theme.popover
                    };
                    let fill = if s.enabled {
                        well
                    } else {
                        with_opacity(theme.muted, 0.7)
                    };
                    let border = if (s.focused || s.open) && s.enabled {
                        theme.ring
                    } else {
                        theme.input
                    };
                    let radius = CornerRadius::from(theme.shape.radius);
                    let painter = picker.painter();
                    painter.rect(
                        picker.rect,
                        radius,
                        fill,
                        Stroke::new(1.0, border),
                        StrokeKind::Inside,
                    );
                    if s.focused && s.enabled {
                        painter.rect_stroke(
                            picker.rect,
                            CornerRadius::from(theme.shape.radius + 1.5),
                            Stroke::new(
                                3.0,
                                with_opacity(theme.ring, if theme.dark { 0.35 } else { 0.22 }),
                            ),
                            StrokeKind::Outside,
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
