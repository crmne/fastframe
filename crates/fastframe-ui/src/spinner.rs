//! The motion helpers the animated components share: reduced motion, the
//! paced frames of looping indicators, and their timing curves. The
//! spinner itself is drawn by [`Progress`](crate::Progress).

#[cfg(test)]
use std::time::Duration;

use egui::Ui;

pub(crate) use crate::motion::reduced_motion;
use crate::motion::{SMOOTH_FPS, indicator_time};

/// The time to draw a continuously moving indicator at (a shimmer, a
/// pulse, a sliding bar), on the [`SMOOTH_FPS`] grid, having asked for its
/// next frame: `None` under reduced motion
/// ([`motion::indicator_time`](crate::motion::indicator_time)).
pub(crate) fn smooth_time(ui: &Ui) -> Option<f64> {
    indicator_time(ui, SMOOTH_FPS)
}

/// Asks for the next frame of a live meter, [`SMOOTH_FPS`] from now, also
/// while its window is in the background: a dictation overlay shows the
/// voice while another app has the focus. Not a busy indicator, so not on
/// the indicators' grid: the levels it follows arrive at the app's pace,
/// and an app feeding them every 33 ms would otherwise get frames on both
/// paces.
pub(crate) fn request_live_frame(ui: &Ui) {
    crate::motion::request_frame_after(
        ui.ctx(),
        std::time::Duration::from_secs_f64(1.0 / SMOOTH_FPS),
    );
}

/// The fraction through a loop of `period` seconds at `time` seconds.
pub(crate) fn phase(time: f64, period: f64) -> f32 {
    (time / period).fract() as f32
}

/// The `ease_in_out` curve: quadratic in, quadratic out.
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

/// A context with AccessKit on, as when a screen reader is attached, or
/// off, past the passes egui asks for by itself after starting.
#[cfg(test)]
pub(crate) fn reading(reader: bool) -> egui::Context {
    let ctx = egui::Context::default();
    if reader {
        ctx.enable_accesskit();
    }
    for _ in 0..10 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| ());
        output.textures_delta.clear();
        if output.viewport_output[&egui::ViewportId::ROOT].repaint_delay == Duration::MAX {
            return ctx;
        }
    }
    panic!("egui kept asking for frames");
}

/// What a frame of `add` at `time` seconds paints, and how long after it
/// egui is asked to repaint, with a screen reader attached or not: two
/// frames to lay out first, then the one measured.
#[cfg(test)]
pub(crate) fn frame_at(
    reader: bool,
    time: f64,
    mut add: impl FnMut(&mut Ui),
) -> (Duration, Vec<egui::epaint::ClippedShape>) {
    let ctx = reading(reader);
    let mut last = None;
    for at in [time - 0.2, time - 0.1, time] {
        let input = egui::RawInput {
            time: Some(at),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| add(ui));
        output.textures_delta.clear();
        last = Some((
            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay,
            output.shapes,
        ));
    }
    last.unwrap_or_else(|| unreachable!("three frames ran"))
}

/// What `add` costs while it animates on its own: frames drawn and how
/// many of them drew something different from the frame before, over
/// `seconds` from a time that is on no frame grid, each frame drawn when
/// the last one asked for it (at most one a 60 Hz refresh), as eframe
/// drives a window, with the window `focused` or not.
#[cfg(test)]
pub(crate) fn run_for(seconds: f64, focused: bool, mut add: impl FnMut(&mut Ui)) -> (u32, u32) {
    let ctx = egui::Context::default();
    let start = 100.013;
    let mut time = start;
    let (mut frames, mut changed, mut last) = (0, 0, None);
    // Two frames to lay out, then the ones counted.
    for warm in [2, 1] {
        let input = egui::RawInput {
            time: Some(time - f64::from(warm) / 60.0),
            focused,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| add(ui)).textures_delta.clear();
    }
    while time < start + seconds {
        let input = egui::RawInput {
            time: Some(time),
            focused,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| add(ui));
        output.textures_delta.clear();
        let drawn = format!("{:?}", output.shapes);
        frames += 1;
        if last.as_ref().is_some_and(|last| *last != drawn) {
            changed += 1;
        }
        last = Some(drawn);
        let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        if delay == Duration::MAX {
            break;
        }
        time += delay.as_secs_f64().max(1.0 / 60.0);
    }
    (frames, changed)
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
