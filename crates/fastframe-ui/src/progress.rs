//! Progress bars and rings, as gpui-kit's `Progress` and `ProgressCircle`
//! draw them.

use std::f32::consts::TAU;

use egui::{
    Color32, CornerRadius, Id, Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, Vec2,
    WidgetInfo, WidgetText, pos2,
};

use crate::color::with_opacity;
use crate::spinner::{ease_in_out, phase, reduced_motion, request_frame};
use crate::{Size, theme};

/// How long a change of value takes to show, in seconds (gpui-kit's
/// normal duration).
const TRANSITION_SECONDS: f64 = 0.18;
/// One loop of the indeterminate animation, in seconds.
const LOADING_SECONDS: f64 = 1.0;
/// Where a still indeterminate bar sits, as fractions of its length.
const STILL_LOADING: (f32, f32) = (0.325, 0.675);

/// A horizontal bar filling to a percentage.
///
/// It fills the available width unless given one, and slides smoothly to a
/// new value. While loading it shows a sliding segment instead, which holds
/// still when the app asks for reduced motion (an
/// [`egui::Style::animation_time`] of zero). A screen reader hears its
/// value.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::Progress;
///
/// ui.add(Progress::new().value(42.0).label("Upload"));
/// ui.add(Progress::new().loading(true).width(240.0));
/// # }
/// ```
#[must_use = "add it with `ui.add(progress)`"]
pub struct Progress {
    value: f32,
    loading: bool,
    color: Option<Color32>,
    size: Size,
    width: Option<f32>,
    label: Option<String>,
}

impl Default for Progress {
    fn default() -> Self {
        Self::new()
    }
}

impl Progress {
    /// An empty, medium bar.
    pub fn new() -> Self {
        Self {
            value: 0.0,
            loading: false,
            color: None,
            size: Size::Medium,
            width: None,
            label: None,
        }
    }

    /// How far along, from 0 to 100.
    pub fn value(mut self, percent: f32) -> Self {
        self.value = percent.clamp(0.0, 100.0);
        self
    }

    /// Shows a sliding segment instead of the value, for work of unknown
    /// length.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// The fill colour; the track is a faint tint of it. The theme's
    /// progress bar colour by default.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// The thickness: 4, 6, 8 or 10 points.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// This many points long, instead of the available width.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// What a screen reader calls it, such as "Upload progress".
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// A ring filling clockwise from the top to a percentage.
///
/// It slides smoothly to a new value, and while loading shows a chasing
/// arc instead. Text, such as the percentage, sits in the middle.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::ProgressCircle;
///
/// ui.add(ProgressCircle::new().value(75.0));
/// ui.add(ProgressCircle::new().value(40.0).diameter(80.0).text("40%"));
/// # }
/// ```
#[must_use = "add it with `ui.add(progress)`"]
pub struct ProgressCircle {
    value: f32,
    loading: bool,
    color: Option<Color32>,
    size: Size,
    diameter: Option<f32>,
    text: Option<WidgetText>,
    label: Option<String>,
}

impl Default for ProgressCircle {
    fn default() -> Self {
        Self::new()
    }
}

impl ProgressCircle {
    /// An empty, medium ring.
    pub fn new() -> Self {
        Self {
            value: 0.0,
            loading: false,
            color: None,
            size: Size::Medium,
            diameter: None,
            text: None,
            label: None,
        }
    }

    /// How far along, from 0 to 100.
    pub fn value(mut self, percent: f32) -> Self {
        self.value = percent.clamp(0.0, 100.0);
        self
    }

    /// Shows a chasing arc instead of the value, for work of unknown length.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// The ring's colour; the track is a faint tint of it. The theme's
    /// progress bar colour by default.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// The size: 8, 12, 16 or 20 points across.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Exactly this many points across, instead of a [`Size`].
    pub fn diameter(mut self, points: f32) -> Self {
        self.diameter = Some(points);
        self
    }

    /// Text in the middle of the ring, such as the percentage.
    pub fn text(mut self, text: impl Into<WidgetText>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// What a screen reader calls it, such as "Analysis progress".
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// A value easing from one target to the next.
#[derive(Clone, Copy, Debug)]
struct Transition {
    from: f32,
    to: f32,
    start: f64,
}

impl Transition {
    fn value_at(self, now: f64, duration: f64) -> f32 {
        if duration <= 0.0 || now >= self.start + duration {
            return self.to;
        }
        let t = ((now - self.start) / duration) as f32;
        self.from + (self.to - self.from) * ease_move(t)
    }
}

/// gpui-kit's `easing_move` curve, `cubic-bezier(0.2, 0, 0, 1)`.
pub(crate) fn ease_move(x: f32) -> f32 {
    cubic_bezier((0.2, 0.0), (0.0, 1.0), x)
}

/// The CSS `cubic-bezier` timing function with control points `p1` and
/// `p2`, at `x`.
pub(crate) fn cubic_bezier(p1: (f32, f32), p2: (f32, f32), x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let curve = |a: f32, b: f32, t: f32| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    // The curve's x rises with t, so bisection finds the t for `x`.
    let (mut low, mut high) = (0.0_f32, 1.0_f32);
    for _ in 0..30 {
        let middle = (low + high) / 2.0;
        if curve(p1.0, p2.0, middle) < x {
            low = middle;
        } else {
            high = middle;
        }
    }
    curve(p1.1, p2.1, (low + high) / 2.0)
}

/// The value to draw this frame for `target`, easing from the last one.
fn transition(ui: &Ui, id: Id, target: f32) -> f32 {
    let now = ui.input(|input| input.time);
    let duration = if reduced_motion(ui) {
        0.0
    } else {
        TRANSITION_SECONDS
    };
    let mut state = ui
        .data(|data| data.get_temp::<Transition>(id))
        .unwrap_or(Transition {
            from: target,
            to: target,
            start: now,
        });
    if state.to != target {
        state = Transition {
            from: state.value_at(now, duration),
            to: target,
            start: now,
        };
    }
    ui.data_mut(|data| data.insert_temp(id, state));
    if now < state.start + duration {
        ui.ctx().request_repaint();
    }
    state.value_at(now, duration)
}

/// The filled part of an indeterminate bar `phase` through its loop, as
/// fractions of its length: growing from the start, then shrinking into
/// the end.
pub(crate) fn sliding_segment(phase: f32) -> (f32, f32) {
    let start = if phase > 0.5 {
        ease_in_out(((phase - 0.5) / 0.5).clamp(0.0, 1.0))
    } else {
        0.0
    };
    let end = 1.0 - ease_in_out(1.0 - phase);
    (start, end)
}

/// The arc of an indeterminate ring `phase` through its loop, as fractions
/// of a turn.
pub(crate) fn chasing_arc(phase: f32) -> (f32, f32) {
    let end = ease_in_out(phase);
    let start = ease_in_out(((phase - 0.5) / 0.5).clamp(0.0, 1.0));
    (start, end)
}

/// A bar's thickness for `size`, in points.
fn bar_height(size: Size) -> f32 {
    match size {
        Size::XSmall => 4.0,
        Size::Small => 6.0,
        Size::Medium => 8.0,
        Size::Large => 10.0,
    }
}

/// What a progress indicator tells a screen reader: its value, unless it
/// is indeterminate.
fn info(enabled: bool, label: Option<&str>, value: f32, loading: bool) -> WidgetInfo {
    let mut info = WidgetInfo::labeled(Role::ProgressIndicator, enabled, label.unwrap_or(""));
    info.value = (!loading).then_some(f64::from(value));
    info
}

impl egui::Widget for Progress {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let height = bar_height(self.size);
        let width = self.width.unwrap_or_else(|| ui.available_width());
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        response.widget_info(|| {
            info(
                ui.is_enabled(),
                self.label.as_deref(),
                self.value,
                self.loading,
            )
        });
        let shown = transition(ui, response.id.with("value"), self.value);
        if !ui.is_rect_visible(rect) {
            return response;
        }

        let color = self.color.unwrap_or(theme.progress_bar);
        // A pill of half its height, squared off when the theme is.
        let radius = if theme.radius == 0.0 {
            0.0
        } else {
            height / 2.0
        };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::from(radius), with_opacity(color, 0.2));
        let (from, to) = if !self.loading {
            (0.0, shown / 100.0)
        } else if reduced_motion(ui) {
            STILL_LOADING
        } else {
            request_frame(ui);
            sliding_segment(phase(ui.input(|input| input.time), LOADING_SECONDS))
        };
        if to > from {
            let fill = Rect::from_x_y_ranges(
                rect.left() + from * rect.width()..=rect.left() + to * rect.width(),
                rect.y_range(),
            );
            painter.rect_filled(fill, CornerRadius::from(radius), color);
        }
        response
    }
}

/// Draws the part of a ring from `from` to `to` (fractions of a turn,
/// clockwise from the top).
fn arc(painter: &Painter, center: Pos2, radius: f32, from: f32, to: f32, stroke: Stroke) {
    let sweep = (to - from).clamp(0.0, 1.0);
    if sweep <= 0.0 {
        return;
    }
    let steps = ((sweep * 64.0).ceil() as usize).max(2);
    let points: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let turn = from + sweep * i as f32 / steps as f32;
            let angle = turn * TAU - TAU / 4.0;
            pos2(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            )
        })
        .collect();
    if sweep >= 1.0 {
        painter.add(Shape::closed_line(points, stroke));
    } else {
        painter.add(Shape::line(points, stroke));
    }
}

/// A ring's diameter for `size`, in points.
fn ring_side(size: Size) -> f32 {
    match size {
        Size::XSmall => 8.0,
        Size::Small => 12.0,
        Size::Medium => 16.0,
        Size::Large => 20.0,
    }
}

impl egui::Widget for ProgressCircle {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let side = self
            .diameter
            .unwrap_or_else(|| ring_side(self.size))
            .round();
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
        response.widget_info(|| {
            info(
                ui.is_enabled(),
                self.label.as_deref(),
                self.value,
                self.loading,
            )
        });
        let shown = transition(ui, response.id.with("value"), self.value);
        if !ui.is_rect_visible(rect) {
            return response;
        }

        let color = self.color.unwrap_or(theme.progress_bar);
        let thickness = (side * 0.15).min(5.0);
        let radius = (side - thickness) / 2.0;
        let center = rect.center();
        let painter = ui.painter();
        arc(
            painter,
            center,
            radius,
            0.0,
            1.0,
            Stroke::new(thickness, with_opacity(color, 0.2)),
        );
        let (from, to) = if !self.loading {
            (0.0, shown / 100.0)
        } else if reduced_motion(ui) {
            STILL_LOADING
        } else {
            request_frame(ui);
            chasing_arc(phase(ui.input(|input| input.time), LOADING_SECONDS))
        };
        arc(
            painter,
            center,
            radius,
            from,
            to,
            Stroke::new(thickness, color),
        );

        if let Some(text) = self.text {
            let galley = text.into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::TextStyle::Body,
            );
            let position = (center - galley.size() / 2.0).round();
            painter.galley(position, galley, theme.foreground);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_move_curve_starts_fast_and_settles() {
        assert!(ease_move(0.0).abs() < 1e-3);
        assert!((ease_move(1.0) - 1.0).abs() < 1e-3);
        assert!(ease_move(0.25) > 0.5);
        let linear = cubic_bezier((0.0, 0.0), (1.0, 1.0), 0.3);
        assert!((linear - 0.3).abs() < 1e-3);
    }

    #[test]
    fn the_sliding_segment_grows_then_shrinks_into_the_end() {
        assert_eq!(sliding_segment(0.0), (0.0, 0.0));
        let (start, end) = sliding_segment(0.5);
        assert_eq!(start, 0.0);
        assert!((end - 0.5).abs() < 1e-4);
        let (start, end) = sliding_segment(1.0);
        assert!((start - 1.0).abs() < 1e-4);
        assert!((end - 1.0).abs() < 1e-4);
    }

    #[test]
    fn the_chasing_arc_leads_then_catches_up() {
        assert_eq!(chasing_arc(0.0), (0.0, 0.0));
        let (start, end) = chasing_arc(0.75);
        assert!(end > start);
        let (start, end) = chasing_arc(1.0);
        assert!((start - end).abs() < 1e-4);
    }

    #[test]
    fn a_value_change_eases_rather_than_jumps() {
        let step = Transition {
            from: 0.0,
            to: 100.0,
            start: 1.0,
        };
        assert!(step.value_at(1.0, TRANSITION_SECONDS).abs() < 1e-3);
        let halfway = step.value_at(1.0 + TRANSITION_SECONDS / 2.0, TRANSITION_SECONDS);
        assert!(halfway > 50.0 && halfway < 100.0);
        assert_eq!(step.value_at(2.0, TRANSITION_SECONDS), 100.0);
        assert_eq!(step.value_at(1.0, 0.0), 100.0);
    }

    #[test]
    fn a_screen_reader_hears_the_value_unless_loading() {
        assert_eq!(info(true, Some("Upload"), 40.0, false).value, Some(40.0));
        assert_eq!(info(true, Some("Upload"), 40.0, true).value, None);
        assert_eq!(
            info(true, Some("Upload"), 40.0, false).label.as_deref(),
            Some("Upload")
        );
    }

    #[test]
    fn bars_and_rings_follow_gpui_kit_sizes() {
        let mut sizes = Vec::new();
        crate::test_ui(|ui| {
            for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                sizes.push(
                    ui.add(Progress::new().size(size).width(100.0))
                        .rect
                        .height(),
                );
            }
            for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                sizes.push(ui.add(ProgressCircle::new().size(size)).rect.width());
            }
        });
        assert_eq!(sizes, vec![4.0, 6.0, 8.0, 10.0, 8.0, 12.0, 16.0, 20.0]);
    }
}
