//! Studio's date pickers: the field drawn as the look's well.

use egui::{CornerRadius, Stroke, StrokeKind, Ui};

use super::input::{halo, well_edge};
use crate::color::with_opacity;
use crate::{DatePickerConfiguration, DatePickerStyle, tokens};

/// Studio's date pickers, for what the
/// [`date_picker_styles`](crate::date_picker_styles) style of the same
/// name asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DatePicker {
    /// The date in a field drawn as Studio's [`Input`](super::Input)
    /// well, opening the calendar in a popover.
    #[default]
    Field,
    /// The calendar in place on a flat panel edged by a seam.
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
                        super::well(&theme)
                    } else {
                        with_opacity(theme.muted, 0.7)
                    };
                    let (border, halo_color) =
                        well_edge(&theme, (s.focused || s.open) && s.enabled, false, false);
                    let painter = picker.painter();
                    painter.rect(
                        picker.rect,
                        CornerRadius::from(theme.shape.radius),
                        fill,
                        Stroke::new(1.0, border),
                        StrokeKind::Inside,
                    );
                    if let Some(color) = halo_color.filter(|_| s.focused) {
                        painter.add(halo(picker.rect, theme.shape.radius, color, &theme));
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
