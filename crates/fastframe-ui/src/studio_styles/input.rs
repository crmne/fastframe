//! Studio's text field: a sunken well.

use egui::epaint::RectShape;
use egui::{CornerRadius, Shape, Stroke, StrokeKind, Ui};

use super::well;
use crate::color::with_opacity;
use crate::{InputConfiguration, InputStyle, Size, Tokens, tokens};

/// Studio's text field frame, for what
/// [`input_styles::Bordered`](crate::input_styles::Bordered) asks for: a
/// sunken well (darker than the panel in dark themes, white in light
/// ones) edged by a seam, which turns to the signal colour with a
/// one-point halo while it has the keyboard, and to the danger colour
/// when its value is wrong.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Input {
    /// The well.
    #[default]
    Bordered,
}

/// The seam and halo of a well in this state.
pub(super) fn well_edge(
    theme: &Tokens,
    focused: bool,
    hovered: bool,
    invalid: bool,
) -> (egui::Color32, Option<egui::Color32>) {
    if invalid {
        (theme.danger.background, Some(theme.danger.background))
    } else if focused {
        (theme.ring, Some(theme.ring))
    } else {
        (super::well_rim(theme, hovered), None)
    }
}

/// The halo round a focused well: one point of the signal colour, faint.
pub(super) fn halo(rect: egui::Rect, radius: f32, color: egui::Color32, theme: &Tokens) -> Shape {
    Shape::Rect(RectShape::stroke(
        rect,
        CornerRadius::from(radius + 1.0),
        Stroke::new(
            1.0,
            with_opacity(color, if theme.dark { 0.45 } else { 0.35 }),
        ),
        StrokeKind::Outside,
    ))
}

impl InputStyle for Input {
    fn paint(&self, ui: &Ui, field: &InputConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let s = field.state;
        let background = if s.enabled {
            well(&theme)
        } else {
            with_opacity(theme.muted, 0.7)
        };
        let (border, halo_color) = well_edge(
            &theme,
            s.focused && s.enabled,
            s.hovered && s.enabled,
            s.invalid,
        );
        let mut shapes = vec![Shape::Rect(RectShape::new(
            field.rect,
            CornerRadius::from(field.corner_radius),
            background,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        ))];
        if let Some(color) = halo_color.filter(|_| field.focus_ring) {
            shapes.push(halo(field.rect, field.corner_radius, color, &theme));
        }
        field.paint_behind(Shape::Vec(shapes));
    }

    fn padding(&self, _: &crate::ControlSizes, size: Size) -> f32 {
        match size {
            Size::XSmall => 6.0,
            Size::Small => 8.0,
            Size::Medium => 10.0,
            Size::Large => 12.0,
        }
    }
}
