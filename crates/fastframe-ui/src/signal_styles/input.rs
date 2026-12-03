//! Signal's text field: a well that lights when it has the keyboard.

use egui::{CornerRadius, Shape, Stroke, StrokeKind, Ui};

use super::{glow_shape, well_fill, well_shapes};
use crate::color::with_opacity;
use crate::{InputConfiguration, InputStyle, Size, tokens};

/// Signal's text field frame, for what
/// [`input_styles::Bordered`](crate::input_styles::Bordered) asks for: a
/// well with machined corners, shaded along its top, white on bone in
/// light and darker than the page in dark. While it has the keyboard its
/// edge lights with the signal and glows; while its value is wrong the
/// edge is the danger colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Input {
    /// The well.
    #[default]
    Bordered,
}

impl InputStyle for Input {
    fn paint(&self, ui: &Ui, field: &InputConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let s = field.state;
        let background = if s.enabled {
            well_fill(&theme)
        } else {
            with_opacity(theme.muted, 0.7)
        };
        let lit = if s.invalid {
            Some(theme.danger.background)
        } else if s.focused && s.enabled {
            Some(theme.ring)
        } else {
            None
        };
        let border = match lit {
            Some(color) => color,
            None if s.hovered && s.enabled => super::blend(theme.input, theme.foreground, 0.2),
            None => theme.input,
        };
        let radius = CornerRadius::from(field.corner_radius);
        let mut shapes = Vec::with_capacity(5);
        if let Some(color) = lit.filter(|_| field.focus_ring) {
            shapes.push(glow_shape(field.rect, radius, color, &theme));
        }
        shapes.extend(well_shapes(field.rect, radius, background, border, &theme));
        if lit.is_some() {
            // A second point of the lit edge, so focus reads at a glance.
            shapes.push(Shape::rect_stroke(
                field.rect,
                radius,
                Stroke::new(1.5, border),
                StrokeKind::Inside,
            ));
        }
        field.paint_behind(Shape::Vec(shapes));
    }

    fn padding(&self, _: &crate::ControlSizes, size: Size) -> f32 {
        match size {
            Size::XSmall => 8.0,
            Size::Small => 10.0,
            Size::Medium => 12.0,
            Size::Large => 14.0,
        }
    }
}
