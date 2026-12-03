//! A pulsing placeholder for content that is loading, as gpui-kit's
//! `Skeleton` draws it.

use egui::{CornerRadius, Response, Role, Sense, Ui, Vec2, WidgetInfo};

use crate::color::with_opacity;
use crate::spinner::{ease_in_out, phase, reduced_motion, request_frame};
use crate::tokens;

/// How long one pulse takes, out and back, in seconds.
const PULSE_SECONDS: f64 = 2.0;

/// A block in the theme's skeleton colour that pulses between full and
/// half opacity every two seconds, standing in for text, an image or an
/// avatar while it loads.
///
/// It is as wide as the available space and 16 points tall unless sized,
/// with square corners unless rounded. It repaints at 30 frames a second
/// only while on screen, and holds still when the app asks for reduced
/// motion (an [`egui::Style::animation_time`] of zero) or the skeleton is
/// [`still`](Skeleton::still).
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::Skeleton;
///
/// ui.add(Skeleton::new().circle(48.0));
/// ui.add(Skeleton::new().width(200.0).rounded(6.0));
/// # }
/// ```
#[must_use = "add it with `ui.add(skeleton)`"]
#[derive(Debug)]
pub struct Skeleton {
    width: Option<f32>,
    height: f32,
    radius: f32,
    secondary: bool,
    still: bool,
}

impl Default for Skeleton {
    fn default() -> Self {
        Self::new()
    }
}

impl Skeleton {
    /// A full-width line, 16 points tall.
    pub fn new() -> Self {
        Self {
            width: None,
            height: 16.0,
            radius: 0.0,
            secondary: false,
            still: false,
        }
    }

    /// This many points wide, instead of the available width.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// This many points tall.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// This size, in points.
    pub fn size(self, size: impl Into<Vec2>) -> Self {
        let size = size.into();
        self.width(size.x).height(size.y)
    }

    /// The corner radius, in points.
    pub fn rounded(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// A circle `diameter` points across, standing in for an avatar.
    pub fn circle(self, diameter: f32) -> Self {
        self.size(Vec2::splat(diameter)).rounded(diameter / 2.0)
    }

    /// Half as strong, for a placeholder on a muted surface.
    pub fn secondary(mut self) -> Self {
        self.secondary = true;
        self
    }

    /// Holds still at full strength instead of pulsing, and asks for no
    /// frames, for placeholders that should not draw the eye.
    pub fn still(mut self) -> Self {
        self.still = true;
        self
    }
}

/// The opacity of a pulse `time` seconds in: from 1 down to 0.5 and back
/// every two seconds, eased at both ends (gpui-kit's `bounce(ease_in_out)`).
pub(crate) fn pulse_opacity(time: f64) -> f32 {
    let t = phase(time, PULSE_SECONDS) * 2.0;
    let out_and_back = if t > 1.0 { 2.0 - t } else { t };
    1.0 - ease_in_out(out_and_back) * 0.5
}

impl egui::Widget for Skeleton {
    fn ui(self, ui: &mut Ui) -> Response {
        let width = self.width.unwrap_or_else(|| ui.available_width());
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width, self.height), Sense::hover());
        // Decorative: what it stands in for is announced once it loads.
        response.widget_info(|| WidgetInfo::new(Role::GenericContainer));
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let theme = tokens(ui.ctx());
        let base = if self.secondary {
            with_opacity(theme.controls.skeleton, 0.5)
        } else {
            theme.controls.skeleton
        };
        let opacity = if self.still || reduced_motion(ui) {
            1.0
        } else {
            request_frame(ui);
            pulse_opacity(ui.input(|input| input.time))
        };
        ui.painter().rect_filled(
            rect,
            CornerRadius::from(self.radius),
            with_opacity(base, opacity),
        );
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skeleton_asked_to_hold_still_asks_for_no_frames() {
        use crate::spinner::repaint_delay;
        let pulsing = repaint_delay(false, |ui| {
            ui.add(Skeleton::new().width(80.0));
        });
        assert!(pulsing < std::time::Duration::from_secs(1));
        let still = repaint_delay(false, |ui| {
            ui.add(Skeleton::new().width(80.0).still());
        });
        assert_eq!(still, std::time::Duration::MAX);
    }

    #[test]
    fn the_pulse_fades_to_half_and_back_every_two_seconds() {
        assert_eq!(pulse_opacity(0.0), 1.0);
        assert!((pulse_opacity(1.0) - 0.5).abs() < 1e-4);
        assert!((pulse_opacity(2.0) - 1.0).abs() < 1e-4);
        assert!(pulse_opacity(0.5) > pulse_opacity(1.0));
        assert!((pulse_opacity(0.5) - pulse_opacity(1.5)).abs() < 1e-4);
    }

    #[test]
    fn a_skeleton_fills_the_width_unless_sized() {
        let mut sizes = Vec::new();
        crate::test_ui(|ui| {
            let available = ui.available_width();
            let line = ui.add(Skeleton::new()).rect.size();
            sizes.push((line.x == available, line.y));
            let circle = ui.add(Skeleton::new().circle(48.0)).rect.size();
            sizes.push((circle.x == 48.0, circle.y));
        });
        assert_eq!(sizes, vec![(true, 16.0), (true, 48.0)]);
    }

    #[test]
    fn a_still_skeleton_asks_for_no_frames() {
        let add = |ui: &mut Ui| {
            ui.add(Skeleton::new());
        };
        assert!(crate::spinner::repaint_delay(true, add) > std::time::Duration::from_secs(1));
        assert!(crate::spinner::repaint_delay(false, add) < std::time::Duration::from_secs(1));
    }
}
