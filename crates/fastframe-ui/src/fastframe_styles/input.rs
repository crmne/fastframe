//! fastframe's text field: a well set into the surface.

use egui::epaint::RectShape;
use egui::{Color32, CornerRadius, Shape, Stroke, StrokeKind, Ui};

use crate::color::with_opacity;
use crate::{InputConfiguration, InputStyle, Size, tokens};

/// fastframe's text field frame, for what
/// [`input_styles::Bordered`](crate::input_styles::Bordered) asks for. The
/// field is a well (TonePush's): white on paper in light, darker than the
/// page in dark, under a hairline that turns to the accent with a soft
/// three-point halo while it has the keyboard (TonePush's search field),
/// and to the danger colour when its value is wrong.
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
        let well = if theme.dark {
            super::blend(theme.background, Color32::BLACK, 0.3)
        } else {
            theme.popover
        };
        // A group's text and buttons sit on the well too, so every kind
        // of field draws the same well.
        let background = if s.enabled {
            well
        } else {
            with_opacity(theme.muted, 0.7)
        };
        let (border, halo) = if s.invalid {
            (theme.danger.background, Some(theme.danger.background))
        } else if s.focused && s.enabled {
            (theme.ring, Some(theme.ring))
        } else if s.hovered && s.enabled {
            (super::blend(theme.input, theme.foreground, 0.18), None)
        } else {
            (theme.input, None)
        };
        let radius = CornerRadius::from(field.corner_radius);
        let mut shapes = vec![Shape::Rect(RectShape::new(
            field.rect,
            radius,
            background,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        ))];
        if let Some(halo) = halo.filter(|_| field.focus_ring) {
            shapes.push(Shape::Rect(RectShape::stroke(
                field.rect,
                CornerRadius::from(field.corner_radius + 1.5),
                Stroke::new(
                    3.0,
                    with_opacity(halo, if theme.dark { 0.35 } else { 0.22 }),
                ),
                StrokeKind::Outside,
            )));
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
