//! A thin rule between pieces of content, as gpui-kit's `Separator` draws
//! it: solid or dashed, horizontal or vertical, with an optional label.

use egui::{
    Color32, Galley, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo, pos2,
};
use std::sync::Arc;

use crate::tokens;

/// The dash and the gap of a dashed rule, in points (gpui-kit's 4 and 2).
const DASH: f32 = 4.0;
const GAP: f32 = 2.0;
/// The space either side of a label, along and across the rule.
const LABEL_PADDING: Vec2 = Vec2::new(8.0, 4.0);

/// A one-point rule in the theme's border colour.
///
/// A horizontal rule spans the available width, a vertical one the
/// available height; [`Separator::length`] fixes either. A label sits in a
/// gap in the middle of the rule.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::Separator;
///
/// ui.add(Separator::horizontal());
/// ui.add(Separator::horizontal().dashed().label("Or continue with"));
/// ui.horizontal(|ui| {
///     ui.label("Docs");
///     ui.add(Separator::vertical().length(16.0));
///     ui.label("Source");
/// });
/// # }
/// ```
#[must_use = "add it with `ui.add(separator)`"]
#[derive(Debug)]
pub struct Separator {
    vertical: bool,
    dashed: bool,
    label: Option<String>,
    color: Option<Color32>,
    length: Option<f32>,
}

impl Separator {
    /// A horizontal rule, between stacked content.
    pub fn horizontal() -> Self {
        Self {
            vertical: false,
            dashed: false,
            label: None,
            color: None,
            length: None,
        }
    }

    /// A vertical rule, between content in a row.
    pub fn vertical() -> Self {
        Self {
            vertical: true,
            ..Self::horizontal()
        }
    }

    /// Dashes instead of a solid line.
    pub fn dashed(mut self) -> Self {
        self.dashed = true;
        self
    }

    /// Text in the middle of the rule, in small muted type.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The line's colour. The theme's border colour by default.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// The rule's length, in points, instead of the available space.
    pub fn length(mut self, length: f32) -> Self {
        self.length = Some(length);
        self
    }
}

/// The parts of a rule of `length` points from `start` along its axis,
/// leaving a gap of `gap` points in the middle for a label.
pub(crate) fn segments(start: f32, length: f32, gap: f32) -> Vec<(f32, f32)> {
    if gap <= 0.0 {
        return vec![(start, start + length)];
    }
    let middle = start + length / 2.0;
    let half = (gap / 2.0).min(length / 2.0);
    vec![(start, middle - half), (middle + half, start + length)]
        .into_iter()
        .filter(|(from, to)| to > from)
        .collect()
}

impl egui::Widget for Separator {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        let color = self.color.unwrap_or(theme.border);
        let galley: Option<Arc<Galley>> = self.label.as_ref().map(|label| {
            crate::bidi::reorder(ui.painter().layout_no_wrap(
                label.clone(),
                theme.shape.text_styles.caption.font_id(ui.ctx()),
                theme.muted_foreground,
            ))
        });
        let label_size = galley.as_ref().map_or(Vec2::ZERO, |galley| {
            (galley.size() + 2.0 * LABEL_PADDING).ceil()
        });

        let available = ui.available_size_before_wrap();
        let size = if self.vertical {
            let length = self.length.unwrap_or(available.y.max(label_size.y));
            Vec2::new(label_size.x.max(1.0), length)
        } else {
            let length = self.length.unwrap_or(available.x.max(label_size.x));
            Vec2::new(length, label_size.y.max(1.0))
        };
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let spoken = self.label.clone().unwrap_or_default();
        response.widget_info(|| WidgetInfo::labeled(Role::Splitter, ui.is_enabled(), &spoken));
        if !ui.is_rect_visible(rect) {
            return response;
        }

        let painter = ui.painter();
        let stroke = Stroke::new(1.0, color);
        let line = |from: Pos2, to: Pos2| {
            if self.dashed {
                painter.extend(Shape::dashed_line(&[from, to], stroke, DASH, GAP));
            } else {
                painter.line_segment([from, to], stroke);
            }
        };
        if self.vertical {
            let x = painter.round_to_pixel_center(rect.center().x);
            for (from, to) in segments(rect.top(), rect.height(), label_size.y) {
                line(pos2(x, from), pos2(x, to));
            }
        } else {
            let y = painter.round_to_pixel_center(rect.center().y);
            for (from, to) in segments(rect.left(), rect.width(), label_size.x) {
                line(pos2(from, y), pos2(to, y));
            }
        }
        if let Some(galley) = galley {
            let text = Rect::from_center_size(rect.center(), galley.size());
            painter.galley_with_override_text_color(
                text.min.round(),
                galley,
                theme.muted_foreground,
            );
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_leaves_a_gap_in_the_middle() {
        assert_eq!(segments(0.0, 100.0, 0.0), vec![(0.0, 100.0)]);
        assert_eq!(segments(0.0, 100.0, 20.0), vec![(0.0, 40.0), (60.0, 100.0)]);
        assert!(segments(0.0, 10.0, 40.0).is_empty());
    }

    #[test]
    fn a_rule_is_one_point_thick() {
        let mut sizes = Vec::new();
        crate::test_ui(|ui| {
            sizes.push(ui.add(Separator::horizontal().length(200.0)).rect.size());
            sizes.push(ui.add(Separator::vertical().length(100.0)).rect.size());
        });
        assert_eq!(sizes, vec![Vec2::new(200.0, 1.0), Vec2::new(1.0, 100.0)]);
    }

    #[test]
    fn a_labelled_rule_makes_room_for_its_label() {
        let mut height = 0.0;
        crate::test_ui(|ui| {
            height = ui.add(Separator::horizontal().label("Or")).rect.height();
        });
        assert!(height > 12.0);
    }
}
