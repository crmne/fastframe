//! A turning loading indicator, as gpui-kit's `Spinner` draws it, and the
//! motion helpers the animated components share.

use std::f32::consts::TAU;
use std::time::Duration;

use egui::{Color32, Image, Painter, Rect, Response, Role, Sense, Stroke, Ui, Vec2, WidgetInfo};

use crate::{Size, paint, theme};

/// How long one turn takes, in seconds (gpui-kit's 0.8 s).
const TURN_SECONDS: f64 = 0.8;

/// Whether animations hold still. egui has no reduced-motion setting of its
/// own, so an app asks for it by setting [`egui::Style::animation_time`] to
/// zero, which also stops egui's own transitions.
pub(crate) fn reduced_motion(ui: &Ui) -> bool {
    ui.style().animation_time <= 0.0
}

/// Asks for the next frame of a looping animation, paced at
/// [`paint::SPINNER_FPS`] rather than every frame.
pub(crate) fn request_frame(ui: &Ui) {
    ui.ctx()
        .request_repaint_after(Duration::from_secs_f64(1.0 / paint::SPINNER_FPS));
}

/// The fraction through a loop of `period` seconds at `time` seconds.
pub(crate) fn phase(time: f64, period: f64) -> f32 {
    (time / period).fract() as f32
}

/// gpui's `ease_in_out`: quadratic in, quadratic out.
pub(crate) fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        2.0 * t * t
    } else {
        let x = -2.0 * t + 2.0;
        1.0 - x * x / 2.0
    }
}

/// The side of a spinner of `size`, in points: gpui-kit's icon sizes.
fn side(size: Size) -> f32 {
    match size {
        Size::XSmall => 12.0,
        Size::Small => 14.0,
        Size::Medium => 16.0,
        Size::Large => 24.0,
    }
}

/// The angle a spinner is turned to at `time`, in radians.
fn angle_at(time: f64, ease: fn(f32) -> f32) -> f32 {
    ease(phase(time, TURN_SECONDS)) * TAU
}

/// Draws Lucide's `loader` glyph (eight spokes) in `rect`, turned by
/// `angle` radians.
pub(crate) fn paint_loader(painter: &Painter, rect: Rect, color: Color32, angle: f32) {
    let scale = rect.width().min(rect.height()) / 24.0;
    let width = 2.0 * scale;
    let center = rect.center();
    for spoke in 0..8 {
        let a = angle + spoke as f32 * TAU / 8.0 - TAU / 4.0;
        let direction = Vec2::angled(a);
        let inner = center + direction * 6.0 * scale;
        let outer = center + direction * 10.0 * scale;
        painter.line_segment([inner, outer], Stroke::new(width, color));
        // Round caps, as the glyph's `stroke-linecap="round"`.
        painter.circle_filled(inner, width / 2.0, color);
        painter.circle_filled(outer, width / 2.0, color);
    }
}

/// Draws a spinner in `rect` and asks for the next frame while it shows.
/// With reduced motion it draws still and asks for nothing.
pub(crate) fn paint_turning(
    ui: &Ui,
    painter: &Painter,
    rect: Rect,
    color: Color32,
    ease: fn(f32) -> f32,
    icon: Option<Image<'_>>,
) {
    let still = reduced_motion(ui);
    let angle = if still {
        0.0
    } else {
        angle_at(ui.input(|input| input.time), ease)
    };
    match icon {
        Some(icon) => {
            let side = rect.width().min(rect.height());
            let rect = Rect::from_center_size(rect.center(), Vec2::splat(side));
            icon.tint(color)
                .rotate(angle, Vec2::splat(0.5))
                .paint_at(ui, rect);
        }
        None => paint_loader(painter, rect, color, angle),
    }
    if !still && ui.is_rect_visible(rect) {
        request_frame(ui);
    }
}

/// A spinning loading indicator: Lucide's `loader` glyph, or an icon of
/// your own, turning once every 0.8 seconds.
///
/// It repaints at 30 frames a second only while it is on screen, and holds
/// still when the app asks for reduced motion (an
/// [`egui::Style::animation_time`] of zero).
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Size, Spinner};
///
/// ui.add(Spinner::new());
/// ui.add(Spinner::new().size(Size::Large).color(egui::Color32::LIGHT_BLUE));
/// ui.add(Spinner::new().diameter(64.0).label("Loading messages"));
/// # }
/// ```
#[must_use = "add it with `ui.add(spinner)`"]
pub struct Spinner<'a> {
    size: Size,
    diameter: Option<f32>,
    icon: Option<Image<'a>>,
    color: Option<Color32>,
    ease: fn(f32) -> f32,
    label: Option<String>,
}

impl Default for Spinner<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> Spinner<'a> {
    /// A medium spinner in the theme's foreground colour.
    pub fn new() -> Self {
        Self {
            size: Size::Medium,
            diameter: None,
            icon: None,
            color: None,
            ease: ease_in_out,
            label: None,
        }
    }

    /// The size: 12, 14, 16 or 24 points across.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Shorthand for [`Size::Small`].
    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    /// Shorthand for [`Size::Large`].
    pub fn large(self) -> Self {
        self.size(Size::Large)
    }

    /// Exactly this many points across, instead of a [`Size`].
    pub fn diameter(mut self, points: f32) -> Self {
        self.diameter = Some(points);
        self
    }

    /// Turns this icon instead of the default glyph. Pick one that reads as
    /// a loading indicator.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The colour. The theme's foreground by default.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// The timing curve of each turn, from the fraction of the turn's time
    /// passed to the fraction turned. Ease in and out by default.
    pub fn ease(mut self, ease: fn(f32) -> f32) -> Self {
        self.ease = ease;
        self
    }

    /// What a screen reader announces, such as "Loading messages".
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl egui::Widget for Spinner<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let side = self.diameter.unwrap_or_else(|| side(self.size)).round();
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
        response.widget_info(|| match &self.label {
            Some(label) => WidgetInfo::labeled(Role::ProgressIndicator, ui.is_enabled(), label),
            None => WidgetInfo::new(Role::ProgressIndicator),
        });
        if ui.is_rect_visible(rect) {
            let color = self.color.unwrap_or_else(|| theme(ui.ctx()).foreground);
            paint_turning(ui, ui.painter(), rect, color, self.ease, self.icon);
        }
        response
    }
}

/// How long after a settled frame of `add` egui is asked to repaint, with
/// reduced motion on or off. For the animated components' tests.
#[cfg(test)]
pub(crate) fn repaint_delay(still: bool, mut add: impl FnMut(&mut Ui)) -> Duration {
    let ctx = egui::Context::default();
    if still {
        ctx.global_style_mut(|style| style.animation_time = 0.0);
    }
    let mut delay = Duration::MAX;
    // The first frame lays out and asks for another; the second settles.
    for frame in 0..3 {
        let input = egui::RawInput {
            time: Some(f64::from(frame) * 0.5),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| add(ui));
        output.textures_delta.clear();
        delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    }
    delay
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_in_out_starts_and_ends_still() {
        assert_eq!(ease_in_out(0.0), 0.0);
        assert_eq!(ease_in_out(0.5), 0.5);
        assert_eq!(ease_in_out(1.0), 1.0);
        assert!(ease_in_out(0.1) < 0.1);
        assert!(ease_in_out(0.9) > 0.9);
    }

    #[test]
    fn a_turn_takes_eight_tenths_of_a_second() {
        assert_eq!(angle_at(0.0, ease_in_out), 0.0);
        assert!((angle_at(0.4, ease_in_out) - TAU / 2.0).abs() < 1e-4);
        assert!(angle_at(0.8, ease_in_out).abs() < 1e-4);
        let linear: fn(f32) -> f32 = |t| t;
        assert!((angle_at(0.2, linear) - TAU / 4.0).abs() < 1e-4);
    }

    #[test]
    fn spinners_are_as_large_as_gpui_kit_icons() {
        let mut sides = Vec::new();
        crate::test_ui(|ui| {
            for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                sides.push(ui.add(Spinner::new().size(size)).rect.width());
            }
            sides.push(ui.add(Spinner::new().diameter(64.0)).rect.height());
        });
        assert_eq!(sides, vec![12.0, 14.0, 16.0, 24.0, 64.0]);
    }

    #[test]
    fn a_still_spinner_asks_for_no_frames() {
        let delay = repaint_delay(true, |ui| {
            ui.add(Spinner::new());
        });
        assert!(delay > Duration::from_secs(1), "{delay:?}");
    }

    #[test]
    fn a_turning_spinner_asks_for_a_paced_frame() {
        let delay = repaint_delay(false, |ui| {
            ui.add(Spinner::new());
        });
        assert!(
            delay <= Duration::from_secs_f64(1.0 / paint::SPINNER_FPS),
            "{delay:?}"
        );
        assert!(delay > Duration::from_millis(10), "{delay:?}");
    }
}
