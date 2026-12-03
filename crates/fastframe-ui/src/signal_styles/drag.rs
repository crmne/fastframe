//! Signal's drag ghosts and drop targets.

use egui::{CornerRadius, Frame, Margin, Stroke, Ui, Vec2};

use crate::color::with_opacity;
use crate::{DragStyle, DropConfiguration, Tokens, drag_styles, tokens};

/// Signal's drag and drop, for what the
/// [`drag_styles`](crate::drag_styles) style of the same name asks for.
/// The row style came from the apps already and keeps its drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Drag {
    /// The ghost a floating plate with the popup shadow; a drop target a
    /// dashed signal edge that lights with the signal's wash and glow
    /// under the drag.
    #[default]
    Standard,
    /// The ghost ringed in the signal, flat; a target a solid signal edge.
    Outline,
}

impl DragStyle for Drag {
    fn ghost_frame(&self, theme: &Tokens) -> Frame {
        let frame = Frame::new()
            .fill(theme.popover)
            .corner_radius(CornerRadius::from(theme.shape.radius_lg))
            .inner_margin(Margin::symmetric(10, 6));
        match self {
            Self::Standard => frame
                .stroke(Stroke::new(1.0, super::edge(theme)))
                .shadow(super::elevation(theme).popover),
            Self::Outline => frame.stroke(Stroke::new(2.0, theme.primary.background)),
        }
    }

    fn ghost_opacity(&self) -> f32 {
        match self {
            Self::Standard => 0.94,
            Self::Outline => 1.0,
        }
    }

    fn ghost_offset(&self) -> Vec2 {
        drag_styles::Standard.ghost_offset()
    }

    fn paint_drop(&self, ui: &Ui, target: &DropConfiguration) {
        let theme = tokens(ui.ctx());
        if target.state.refused {
            return;
        }
        let accent = theme.primary.background;
        let radius = theme.shape.radius_lg;
        if target.state.hovered {
            super::glow(
                target.painter(),
                target.rect,
                egui::CornerRadius::from(radius),
                accent,
                &theme,
            );
            target.painter().rect_filled(
                target.rect,
                radius,
                super::selection_wash(&theme, accent),
            );
        }
        let alpha = if target.state.hovered { 1.0 } else { 0.5 };
        match self {
            Self::Standard => target.paint_dashed(
                radius,
                Stroke::new(1.5, with_opacity(accent, alpha)),
                5.0,
                4.0,
            ),
            Self::Outline => {
                target.painter().rect_stroke(
                    target.rect,
                    radius,
                    Stroke::new(
                        if target.state.hovered { 2.0 } else { 1.0 },
                        with_opacity(accent, alpha),
                    ),
                    egui::StrokeKind::Inside,
                );
            }
        }
    }
}
