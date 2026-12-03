//! Star ratings in the shadcn look: a row of outlined stars, filled up to
//! the rating, tinting under the pointer to preview a new one.

use std::borrow::Cow;

use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{
    Color32, EventFilter, Key, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};

use crate::{Size, Tokens, paint, tokens};

/// A row of stars bound to a rating from 0 to the maximum (5 unless set).
///
/// Clicking a star sets the rating to it, and clicking the current rating
/// clears it. Hovering previews the rating under the pointer. While it has
/// focus, the arrow keys step the rating and Home and End clear or fill
/// it.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::Rating;
///
/// let mut stars = 3;
/// if ui.add(Rating::new(&mut stars).label("Album rating")).changed() {
///     // save the rating
/// }
/// # }
/// ```
#[must_use = "add it with `ui.add(rating)`"]
#[derive(Debug)]
pub struct Rating<'a> {
    value: &'a mut usize,
    max: usize,
    size: Size,
    color: Option<Color32>,
    label: Cow<'a, str>,
    disabled: bool,
}

impl<'a> Rating<'a> {
    /// Five stars, bound to `value`.
    pub fn new(value: &'a mut usize) -> Self {
        Self {
            value,
            max: 5,
            size: Size::Medium,
            color: None,
            label: Cow::Borrowed(""),
            disabled: false,
        }
    }

    /// How many stars to show.
    pub fn max(mut self, max: usize) -> Self {
        self.max = max;
        self
    }

    /// The size: 12, 14, 16 or 24 point stars.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Shorthand for [`Size::Small`].
    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    /// Shorthand for [`Size::XSmall`].
    pub fn xsmall(self) -> Self {
        self.size(Size::XSmall)
    }

    /// Shorthand for [`Size::Large`].
    pub fn large(self) -> Self {
        self.size(Size::Large)
    }

    /// The colour of rated and previewed stars, in place of the theme's
    /// yellow.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// The name assistive technology announces for the rating.
    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = label.into();
        self
    }

    /// Ignores the pointer and keys, keeping the rating visible.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// A star's side, in points, from gpui-kit's icon sizes.
pub(crate) fn star_size(size: Size) -> f32 {
    match size {
        Size::XSmall => 12.0,
        Size::Small => 14.0,
        Size::Medium => 16.0,
        Size::Large => 24.0,
    }
}

/// The padding round each star, in points.
const PADDING: f32 = 2.0;

/// The rating after clicking star `star` (counting from 1): that star, or
/// none when it is already the rating.
pub(crate) fn clicked_value(value: usize, star: usize) -> usize {
    if value == star { 0 } else { star }
}

/// A key's change to a rating.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyMove {
    Steps(i32),
    Clear,
    Fill,
}

/// The rating after a key's move, inside `0..=max`.
pub(crate) fn key_value(value: usize, max: usize, key: KeyMove) -> usize {
    match key {
        KeyMove::Clear => 0,
        KeyMove::Fill => max,
        KeyMove::Steps(steps) => (value as i64 + i64::from(steps)).clamp(0, max as i64) as usize,
    }
}

/// How star `star` (counting from 1) draws: filled or outlined, and its
/// colour, following gpui-kit's `Rating`.
pub(crate) fn star_look(
    theme: &Tokens,
    color: Option<Color32>,
    star: usize,
    value: usize,
    hovered: usize,
) -> (bool, Color32) {
    let filled = star <= value;
    let lit = filled || star <= hovered;
    let color = if lit {
        color.unwrap_or(theme.hues.yellow)
    } else {
        theme.foreground
    };
    (filled, color)
}

/// Lucide's `star-fill` polygon, in its 24-unit view box.
const STAR: [(f32, f32); 10] = [
    (12.0, 2.0),
    (15.09, 8.26),
    (22.0, 9.27),
    (17.0, 14.14),
    (18.18, 21.02),
    (12.0, 17.77),
    (5.82, 21.02),
    (7.0, 14.14),
    (2.0, 9.27),
    (8.91, 8.26),
];

/// Paints a star filling `rect`, outlined with a 2-unit stroke as the
/// icon is, and filled too when `filled`.
fn paint_star(painter: &Painter, rect: Rect, filled: bool, color: Color32) {
    let unit = rect.width() / 24.0;
    let at = |(x, y): (f32, f32)| pos2(rect.left() + x * unit, rect.top() + y * unit);
    let points: Vec<Pos2> = STAR.iter().copied().map(at).collect();
    if filled {
        // The star is star-shaped round its middle, so a fan fills it.
        let mut mesh = Mesh::default();
        let vertex = |pos| Vertex {
            pos,
            uv: WHITE_UV,
            color,
        };
        mesh.vertices.push(vertex(at((12.0, 12.5))));
        mesh.vertices
            .extend(points.iter().map(|point| vertex(*point)));
        for index in 0..points.len() as u32 {
            mesh.add_triangle(0, 1 + index, 1 + (index + 1) % points.len() as u32);
        }
        painter.add(Shape::mesh(mesh));
    }
    let stroke = Stroke::new(2.0 * unit, color);
    // Round joins, as the icon's `stroke-linejoin="round"`.
    for point in &points {
        painter.circle_filled(*point, stroke.width / 2.0, color);
    }
    painter.add(Shape::closed_line(points, stroke));
}

impl egui::Widget for Rating<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        let star = star_size(self.size);
        let cell = star + 2.0 * PADDING;
        let enabled = ui.is_enabled() && !self.disabled;
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, mut response) =
            ui.allocate_exact_size(vec2(cell * self.max as f32, cell), sense);
        let id = response.id;
        let star_at =
            |pos: Pos2| (((pos.x - rect.left()) / cell).floor() as usize + 1).min(self.max);
        let before = (*self.value).min(self.max);
        let mut value = before;

        if enabled {
            if response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                value = clicked_value(value, star_at(pos));
            }
            if response.has_focus() {
                ui.memory_mut(|memory| {
                    memory.set_focus_lock_filter(
                        id,
                        EventFilter {
                            horizontal_arrows: true,
                            vertical_arrows: true,
                            ..Default::default()
                        },
                    );
                });
                let moves = ui.input(|input| {
                    let count = |key| input.num_presses(key) as i32;
                    let steps = count(Key::ArrowRight) + count(Key::ArrowUp)
                        - count(Key::ArrowLeft)
                        - count(Key::ArrowDown);
                    [
                        input.key_pressed(Key::Home).then_some(KeyMove::Clear),
                        input.key_pressed(Key::End).then_some(KeyMove::Fill),
                        (steps != 0).then_some(KeyMove::Steps(steps)),
                    ]
                });
                for key in moves.into_iter().flatten() {
                    value = key_value(value, self.max, key);
                }
            }
            let steps = ui.input(|input| {
                use egui::accesskit::Action;
                input.num_accesskit_action_requests(id, Action::Increment) as i32
                    - input.num_accesskit_action_requests(id, Action::Decrement) as i32
            });
            value = key_value(value, self.max, KeyMove::Steps(steps));
        }
        if value != *self.value {
            *self.value = value;
            response.mark_changed();
        }

        let label = self.label.clone();
        response.widget_info(|| WidgetInfo::slider(enabled, value as f64, &label));
        let max = self.max;
        ui.ctx().accesskit_node_builder(id, |node| {
            use egui::accesskit::Action;
            node.set_min_numeric_value(0.0);
            node.set_max_numeric_value(max as f64);
            node.set_numeric_value_step(1.0);
            if enabled {
                if value < max {
                    node.add_action(Action::Increment);
                }
                if value > 0 {
                    node.add_action(Action::Decrement);
                }
            }
        });

        if !ui.is_rect_visible(rect) {
            return response;
        }
        let hovered = if enabled {
            response.hover_pos().map_or(0, star_at)
        } else {
            0
        };
        let painter = ui.painter_at(rect.expand(4.0));
        for index in 1..=self.max {
            let (filled, color) = star_look(&theme, self.color, index, value, hovered);
            let min = pos2(
                rect.left() + (index - 1) as f32 * cell + PADDING,
                rect.top() + PADDING,
            );
            paint_star(
                &painter,
                Rect::from_min_size(min, Vec2::splat(star)),
                filled,
                color,
            );
        }
        if crate::keyboard_focused(&response) {
            paint::focus_ring(&painter, rect, theme.shape.radius * 0.5, &theme);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicking_a_star_rates_and_clicking_the_rating_clears() {
        assert_eq!(clicked_value(0, 3), 3);
        assert_eq!(clicked_value(4, 2), 2);
        assert_eq!(clicked_value(3, 3), 0);
    }

    #[test]
    fn keys_step_inside_the_range() {
        assert_eq!(key_value(2, 5, KeyMove::Steps(1)), 3);
        assert_eq!(key_value(5, 5, KeyMove::Steps(1)), 5);
        assert_eq!(key_value(1, 5, KeyMove::Steps(-3)), 0);
        assert_eq!(key_value(3, 5, KeyMove::Clear), 0);
        assert_eq!(key_value(3, 5, KeyMove::Fill), 5);
    }

    #[test]
    fn rated_stars_fill_and_hovered_stars_tint() {
        let theme = Tokens::light();
        let yellow = theme.hues.yellow;
        assert_eq!(star_look(&theme, None, 2, 3, 0), (true, yellow));
        assert_eq!(star_look(&theme, None, 4, 3, 0), (false, theme.foreground));
        assert_eq!(star_look(&theme, None, 4, 3, 5), (false, yellow));
        let green = theme.hues.green;
        assert_eq!(star_look(&theme, Some(green), 1, 1, 0), (true, green));
    }

    #[test]
    fn each_star_takes_its_size_plus_padding() {
        let mut rects = Vec::new();
        crate::test_ui(|ui| {
            let mut value = 2;
            rects.push(ui.add(Rating::new(&mut value)).rect);
            rects.push(ui.add(Rating::new(&mut value).max(10).large()).rect);
        });
        assert_eq!(rects[0].size(), vec2(5.0 * 20.0, 20.0));
        assert_eq!(rects[1].size(), vec2(10.0 * 28.0, 28.0));
    }

    #[test]
    fn a_rating_above_the_maximum_is_brought_down() {
        let mut value = 9;
        crate::test_ui(|ui| {
            let _ = ui.add(Rating::new(&mut value).max(5));
        });
        assert_eq!(value, 5);
    }
}
