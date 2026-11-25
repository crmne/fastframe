//! The motion helpers the animated components share: reduced motion, the
//! paced repaint of looping animations, and their timing curves. The
//! spinner itself is drawn by [`Progress`](crate::Progress).

use std::time::Duration;

use egui::Ui;

use crate::paint;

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
}
