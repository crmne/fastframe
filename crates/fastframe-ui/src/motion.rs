//! Motion tokens: how long the components' transitions take and the curve
//! they follow, in a look's [`Shape`](crate::Shape), and the helpers that
//! animate with them.
//!
//! A component names a [`Speed`], not a number of seconds, so a look can
//! make the whole interface quicker or calmer at once. Every helper holds
//! still when the app asks for reduced motion: egui has no setting of its
//! own for it, so an app asks by setting [`egui::Style::animation_time`] to
//! zero, which also stops egui's own transitions. While a screen reader is
//! attached, looping decorative animations (spinners, typing dots,
//! shimmers) step at about ten frames a second instead
//! ([`request_frame_after`]).
//!
//! A looping busy indicator (a spinner, a turning ring, a shimmer, typing
//! dots) draws at [`indicator_time`]: the clock snapped to a frame budget,
//! [`STEPPED_FPS`] for one that steps between poses and at most
//! [`SMOOTH_FPS`] for one that moves continuously, with the next frame asked
//! for when the drawing next changes ([`repaint_at`]), and held still while
//! the window is in the background. An app's test reads the frame a pass
//! asked for, and whether an indicator asked for it, with
//! [`requested_frame`].
//!
//! ```
//! # fn ui(ui: &mut egui::Ui, open: bool, left: f32) {
//! use fastframe_ui::{Curve, Speed, motion};
//!
//! let id = ui.id().with("panel");
//! // 0 to 1 over the look's quick duration, eased out.
//! let shown = motion::animate_bool(ui, id.with("shown"), open, Speed::Quick, Curve::EaseOut);
//! // A value gliding to where it is going, as egui's `animate_value_with_time`.
//! let x = motion::animate(ui, id.with("x"), left, Speed::Standard);
//! // Or the seconds alone, for egui's own animation calls.
//! let seconds = Speed::Slow.seconds(ui);
//! # let _ = (shown, x, seconds);
//! # }
//! ```

use std::time::Duration;

use egui::emath::easing;
use egui::{Context, Id, Ui};

/// How quick a transition is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Speed {
    /// Something small appearing: a popover, a tooltip, a hover reveal.
    /// 150 ms by default.
    Quick,
    /// Something moving in place: a sliding indicator, a panel folding, an
    /// overlay leaving. 200 ms by default.
    #[default]
    Standard,
    /// Something large travelling: a carousel's slide, a scroll bar
    /// widening. 300 ms by default.
    Slow,
}

impl Speed {
    /// This speed's duration in `ui`'s theme, in seconds, or zero when `ui`
    /// asks for reduced motion.
    #[must_use]
    pub fn seconds(self, ui: &Ui) -> f32 {
        if reduced_motion(ui) {
            0.0
        } else {
            crate::tokens(ui.ctx()).shape.motion.seconds(self)
        }
    }

    /// The same for code that has only the context, such as an overlay
    /// drawn in an area of its own: reduced motion is read from the
    /// context's global style.
    #[must_use]
    pub fn seconds_in(self, ctx: &Context) -> f32 {
        if ctx.global_style().animation_time <= 0.0 {
            0.0
        } else {
            crate::tokens(ctx).shape.motion.seconds(self)
        }
    }
}

/// How a transition moves from start to end over its duration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Curve {
    /// At one speed throughout.
    Linear,
    /// Quick at first, settling at the end (cubic). The default.
    #[default]
    EaseOut,
    /// Gathering speed, then settling (cubic).
    EaseInOut,
    /// The default entrance, `cubic-bezier(0.16, 1, 0.3, 1)`: most of the
    /// way at once, then a long settle.
    Enter,
    /// A spring that overshoots by about six per cent and settles back,
    /// within the duration.
    Spring,
}

impl Curve {
    /// How far along the transition is at `t` through its duration, both
    /// from 0 to 1 (a spring passes 1 on the way).
    #[must_use]
    pub fn at(self, t: f32) -> f32 {
        (self.function())(t)
    }

    /// The curve as egui's easing functions are given.
    #[must_use]
    pub fn function(self) -> fn(f32) -> f32 {
        match self {
            Self::Linear => easing::linear,
            Self::EaseOut => easing::cubic_out,
            Self::EaseInOut => easing::cubic_in_out,
            Self::Enter => crate::dialog::ease_enter,
            Self::Spring => spring,
        }
    }
}

/// An underdamped spring's step response (damping ratio about 0.66),
/// reaching 1 at the end of the duration.
fn spring(t: f32) -> f32 {
    const DECAY: f32 = 7.0;
    const FREQUENCY: f32 = 8.0;
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let envelope = (-DECAY * t).exp();
    1.0 - envelope * ((FREQUENCY * t).cos() + DECAY / FREQUENCY * (FREQUENCY * t).sin())
}

/// The look's motion tokens: the duration of each [`Speed`], in seconds,
/// and the curve components follow when they have no reason to pick one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// [`Speed::Quick`], 0.15 s (the popover and sheet entrance).
    pub quick: f32,
    /// [`Speed::Standard`], 0.2 s.
    pub standard: f32,
    /// [`Speed::Slow`], 0.3 s.
    pub slow: f32,
    /// The curve for transitions that do not pick their own.
    pub curve: Curve,
}

impl Motion {
    /// The duration of `speed`, in seconds.
    #[must_use]
    pub fn seconds(&self, speed: Speed) -> f32 {
        match speed {
            Speed::Quick => self.quick,
            Speed::Standard => self.standard,
            Speed::Slow => self.slow,
        }
    }
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            quick: 0.15,
            standard: 0.2,
            slow: 0.3,
            curve: Curve::EaseOut,
        }
    }
}

/// Whether animations in `ui` hold still: its style's
/// [`animation_time`](egui::Style::animation_time) is zero.
#[must_use]
pub fn reduced_motion(ui: &Ui) -> bool {
    ui.style().animation_time <= 0.0
}

/// The wait between frames of a decorative animation while a screen reader
/// is attached: about ten frames a second, which leaves the window's thread
/// about as free as when idle (see [`request_frame_after`]).
pub const STEP: Duration = Duration::from_millis(100);

/// Whether a screen reader, or another assistive client, reads the window.
/// egui has no public flag, but it builds accessibility nodes only while
/// AccessKit is active, and the root's node always exists then, so asking
/// for it adds nothing to the tree.
#[must_use]
pub fn screen_reader_attached(ctx: &Context) -> bool {
    ctx.accesskit_node_builder(egui::accesskit_root_id(), |_| ())
        .is_some()
}

/// Asks for the next frame of a decorative animation (typing dots, a
/// spinner, a shimmer, a marquee) `delay` from now, or at least a
/// [`STEP`] from now while a screen reader is attached.
///
/// On Windows a window that redraws every frame keeps its thread busy
/// drawing or blocked in the vsync swap, and that thread is the only one
/// that can answer the `WM_GETOBJECT` messages a screen reader sends, so
/// NVDA freezes for a second or two per key press while, say, a contact is
/// typing (ZapFast's finding). Animations whose phase follows the clock
/// (`ui.input(|input| input.time)`), as the components' do, then move in
/// steps rather than slow down. Without a reader this is egui's
/// [`request_repaint_after`](Context::request_repaint_after). Under
/// reduced motion the components hold still and ask for nothing at all.
///
/// ```
/// # fn dots(ui: &egui::Ui) {
/// // About 30 frames a second, or ten with a screen reader.
/// fastframe_ui::motion::request_frame_after(ui.ctx(), std::time::Duration::from_millis(33));
/// # }
/// ```
#[track_caller]
pub fn request_frame_after(ctx: &Context, delay: Duration) {
    let delay = if screen_reader_attached(ctx) {
        delay.max(STEP)
    } else {
        delay
    };
    ctx.request_repaint_after(delay);
}

/// Frames a second for a busy indicator that steps from one still pose to
/// the next, such as a spinner whose lit spoke moves round: about the rate
/// macOS's own spinner steps at. Faster gains nothing a person sees, as
/// each pose holds until the next step.
pub const STEPPED_FPS: f64 = 10.0;

/// Frames a second, at most, for a busy indicator that moves continuously,
/// such as a turning ring, a sliding bar, a shimmer or typing dots: smooth
/// to the eye at about a quarter of the CPU of drawing every frame.
pub const SMOOTH_FPS: f64 = 30.0;

/// How close to a tick, in ticks, a frame's time counts as that tick: a
/// frame asked for at a tick can start a hair before it, from rounding in
/// the clock, and should still draw that tick's pose.
const TICK_SLACK: f64 = 1e-3;

/// Asks for the next frame at `at`, a time in seconds on the frame clock
/// ([`egui::InputState::time`]), such as when an indicator's drawing next
/// changes or a timer runs out. A time already passed asks for the next
/// frame as soon as possible, once.
///
/// egui 0.37 and later wait exactly the delay asked for; 0.36 and earlier
/// took a predicted frame time off it (`request_repaint_after(33 ms)` woke
/// after about 16 ms), so a delay meant for 30 frames a second drew about
/// 60. Asking for a time rather than a delay also keeps a pace from
/// drifting: a frame that starts late does not push the next one back.
///
/// ```
/// # fn ui(ui: &egui::Ui) {
/// // Redraw when the next whole second starts, for a clock showing seconds.
/// let now = ui.input(|input| input.time);
/// fastframe_ui::motion::repaint_at(ui.ctx(), now.floor() + 1.0);
/// # }
/// ```
#[track_caller]
pub fn repaint_at(ctx: &Context, at: f64) {
    ctx.request_repaint_after(delay_until(ctx, at));
}

/// How long from this frame until `at` on the frame clock: never zero,
/// as egui answers a zero delay with two frames.
fn delay_until(ctx: &Context, at: f64) -> Duration {
    let now = ctx.input(|input| input.time);
    let soonest = Duration::from_millis(1);
    Duration::try_from_secs_f64(at - now).map_or(soonest, |delay| delay.max(soonest))
}

/// The next frame a pass asked for, as [`requested_frame`] reads it after
/// the pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RequestedFrame {
    /// How long after the pass the window is to be drawn again, for any
    /// reason; `None` when nothing asked for another frame.
    pub delay: Option<Duration>,
    /// How long after the pass a busy indicator ([`indicator_time`], which
    /// every spinner, looping progress, shimmer and skeleton of the
    /// components draws at) asked for its next frame; `None` when none
    /// did. When it equals [`delay`](Self::delay), an indicator is what
    /// keeps the frames coming.
    pub indicator: Option<Duration>,
}

/// Where [`indicator_time`] notes the soonest frame an indicator asked
/// for in a pass: the pass's number and the delay.
fn indicator_request_id(viewport: egui::ViewportId) -> Id {
    Id::NULL
        .with("fastframe-ui-indicator-request")
        .with(viewport)
}

/// The next frame the pass that made `output` on `ctx` asked for in the
/// root viewport, and the one a busy indicator asked for, for an app's
/// test to check that a screen keeps drawing, or stops, as it should.
/// Call it after the pass, before the next one.
///
/// ```
/// use std::time::Duration;
/// use fastframe_ui::{Progress, motion};
///
/// let ctx = egui::Context::default();
/// let mut frame = motion::RequestedFrame::default();
/// // The first passes ask for more at once, to settle the layout.
/// for time in [1.0, 1.02, 1.04, 1.06] {
///     let input = egui::RawInput { time: Some(time), ..Default::default() };
///     let mut output = ctx.run_ui(input, |ui| {
///         ui.add(Progress::new());
///     });
///     frame = motion::requested_frame(&ctx, &output);
///     output.textures_delta.clear();
/// }
/// // The spinner steps ten times a second, and is what asked: its next
/// // step is at 1.1 seconds.
/// let next = frame.indicator.expect("the spinner asked");
/// assert!(next.abs_diff(Duration::from_millis(40)) < Duration::from_micros(10));
/// assert_eq!(frame.delay, frame.indicator);
/// ```
#[must_use]
pub fn requested_frame(ctx: &Context, output: &egui::FullOutput) -> RequestedFrame {
    let viewport = egui::ViewportId::ROOT;
    let delay = output
        .viewport_output
        .get(&viewport)
        .map(|viewport| viewport.repaint_delay)
        .filter(|delay| *delay != Duration::MAX);
    // egui counts a pass once it ends, so the pass just run is one back.
    let pass = ctx.cumulative_pass_nr_for(viewport).checked_sub(1);
    let indicator = ctx
        .data(|data| data.get_temp::<(u64, Duration)>(indicator_request_id(viewport)))
        .filter(|(asked, _)| Some(*asked) == pass)
        .map(|(_, delay)| delay);
    RequestedFrame { delay, indicator }
}

/// Notes that an indicator asked for a frame `delay` from now, for
/// [`requested_frame`], keeping the soonest of the pass.
fn note_indicator_request(ctx: &Context, delay: Duration) {
    let pass = ctx.cumulative_pass_nr_for(ctx.viewport_id());
    let id = indicator_request_id(ctx.viewport_id());
    ctx.data_mut(|data| {
        let noted = data.get_temp_mut_or_insert_with(id, || (pass, delay));
        if noted.0 != pass || delay < noted.1 {
            *noted = (pass, delay);
        }
    });
}

/// Whether looping indicators in the current window move: it has the
/// keyboard focus and is neither minimized nor wholly covered. What egui
/// does not know (a headless context, a platform that cannot tell) counts
/// as yes. egui's own text cursor stops blinking the same way.
pub(crate) fn window_active(ctx: &Context) -> bool {
    ctx.input(|input| {
        let viewport = input.viewport();
        input.focused && viewport.minimized != Some(true) && viewport.occluded != Some(true)
    })
}

/// `fps`, or at most a frame a [`STEP`] while a screen reader is attached.
fn paced(ctx: &Context, fps: f64) -> f64 {
    if screen_reader_attached(ctx) {
        fps.min(1.0 / STEP.as_secs_f64())
    } else {
        fps
    }
}

/// The tick of a grid of `fps` a second that `time` falls in.
fn tick(time: f64, fps: f64) -> f64 {
    (time * fps + TICK_SLACK).floor()
}

/// The time, in seconds, to draw a looping busy indicator at, having asked
/// for the frame at which its drawing next changes: `None` under reduced
/// motion, when the indicator should draw its still pose instead.
///
/// The clock is snapped to a grid of `fps` ticks a second, counted from
/// the clock's zero, so the drawing changes only at a tick and the next
/// frame is asked for at the next tick ([`repaint_at`]). Every indicator
/// on a grid shares its frames, and a frame drawn between ticks for some
/// other reason (a hover, a key) draws the same pose. Pass
/// [`STEPPED_FPS`] for an indicator that steps between poses, at its step
/// rate, or [`SMOOTH_FPS`] for one that moves continuously. While a screen
/// reader is attached the grid is at most ten a second (see
/// [`request_frame_after`]).
///
/// While the window is in the background (not focused, minimized or
/// covered) the indicator holds the pose it had when the window left the
/// foreground and asks for nothing, so a busy window in the background
/// costs nothing; it moves on from the clock's time when the window comes
/// back.
///
/// Ask for it only while the indicator is on screen
/// ([`Ui::is_rect_visible`]): asking is what keeps the frames coming.
///
/// ```
/// # fn ui(ui: &egui::Ui, rect: egui::Rect) {
/// use fastframe_ui::motion;
///
/// // Three typing dots, a wave going through them every 1.2 seconds.
/// if ui.is_rect_visible(rect) {
///     let time = motion::indicator_time(ui, motion::SMOOTH_FPS);
///     for dot in 0..3 {
///         let lift = time.map_or(0.0, |time| {
///             ((time / 1.2 - f64::from(dot) * 0.15) * std::f64::consts::TAU).sin().max(0.0)
///         });
///         let centre = rect.left_center() + egui::vec2(4.0 + 8.0 * dot as f32, -3.0 * lift as f32);
///         ui.painter().circle_filled(centre, 3.0, ui.visuals().text_color());
///     }
/// }
/// # }
/// ```
#[track_caller]
pub fn indicator_time(ui: &Ui, fps: f64) -> Option<f64> {
    if reduced_motion(ui) {
        return None;
    }
    let ctx = ui.ctx();
    let fps = paced(ctx, fps);
    let now = ui.input(|input| input.time);
    let tick = tick(now, fps);
    // The middle of the tick, so a pose that changes on the grid (a spoke
    // lit every tenth of a second) never lands on a step's edge.
    let time = (tick + 0.5) / fps;
    let held = Id::NULL
        .with("fastframe-ui-held-indicator-time")
        .with(ctx.viewport_id());
    if window_active(ctx) {
        if ctx.data(|data| data.get_temp::<f64>(held)).is_some() {
            ctx.data_mut(|data| data.remove::<f64>(held));
        }
        let delay = delay_until(ctx, (tick + 1.0) / fps);
        ctx.request_repaint_after(delay);
        note_indicator_request(ctx, delay);
        Some(time)
    } else {
        Some(ctx.data_mut(|data| *data.get_temp_mut_or_insert_with(held, || time)))
    }
}

/// `target`, reached over `speed`'s duration from wherever the value
/// stood: egui's `animate_value_with_time` with the look's duration, and
/// at once under reduced motion. It asks for frames while it moves.
pub fn animate(ui: &Ui, id: Id, target: f32, speed: Speed) -> f32 {
    ui.ctx()
        .animate_value_with_time(id, target, speed.seconds(ui))
}

/// From 0 to 1 while `on` (and back while not) over `speed`'s duration,
/// along `curve`: egui's `animate_bool_with_time_and_easing` with the
/// look's duration, and at once under reduced motion. It asks for frames
/// while it moves.
pub fn animate_bool(ui: &Ui, id: Id, on: bool, speed: Speed, curve: Curve) -> f32 {
    ui.ctx()
        .animate_bool_with_time_and_easing(id, on, speed.seconds(ui), curve.function())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spinner::reading;

    #[test]
    fn the_curves_start_at_zero_and_end_at_one() {
        for curve in [
            Curve::Linear,
            Curve::EaseOut,
            Curve::EaseInOut,
            Curve::Enter,
            Curve::Spring,
        ] {
            assert!(curve.at(0.0).abs() < 1e-3, "{curve:?}");
            assert!((curve.at(1.0) - 1.0).abs() < 1e-3, "{curve:?}");
        }
    }

    #[test]
    fn the_spring_overshoots_a_little_and_settles() {
        let peak = (0..=100)
            .map(|i| Curve::Spring.at(i as f32 / 100.0))
            .fold(0.0_f32, f32::max);
        assert!(peak > 1.03 && peak < 1.1, "{peak}");
        assert!((Curve::Spring.at(0.99) - 1.0).abs() < 0.01);
    }

    #[test]
    fn reduced_motion_makes_every_speed_instant() {
        crate::shadcn_test_ui(|ui| {
            assert!((Speed::Quick.seconds(ui) - 0.15).abs() < 1e-6);
            assert!((Speed::Slow.seconds_in(ui.ctx()) - 0.3).abs() < 1e-6);
            ui.style_mut().animation_time = 0.0;
            assert_eq!(Speed::Slow.seconds(ui), 0.0);
        });
    }

    /// Asking whether a reader is attached follows AccessKit and adds no
    /// node to the tree (ZapFast's `the_probe_follows_accesskit_and_adds_no_node`).
    #[test]
    fn the_screen_reader_probe_follows_accesskit_and_adds_no_node() {
        let nodes = |reader: bool, probe: bool| {
            let ctx = reading(reader);
            let mut attached = None;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.label("text");
                if probe {
                    attached = Some(screen_reader_attached(ui.ctx()));
                }
            });
            output.textures_delta.clear();
            let count = output
                .platform_output
                .accesskit_update
                .map(|update| update.nodes.len());
            (attached, count)
        };
        assert_eq!(nodes(false, true), (Some(false), None));
        let (attached, probed) = nodes(true, true);
        assert_eq!(attached, Some(true));
        assert!(probed.is_some());
        assert_eq!(probed, nodes(true, false).1);
    }

    /// Without a reader every delay is what was asked for; with one, at
    /// least a step, and a slower animation keeps its own pace.
    #[test]
    fn decorative_frames_wait_at_least_a_step_with_a_reader() {
        let delay = |reader: bool, millis: u64| {
            let ctx = reading(reader);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                request_frame_after(ui.ctx(), Duration::from_millis(millis));
            });
            output.textures_delta.clear();
            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
        };
        assert_eq!(delay(false, 0), Duration::ZERO);
        assert_eq!(delay(false, 33), Duration::from_millis(33));
        assert_eq!(delay(true, 0), STEP);
        assert_eq!(delay(true, 33), STEP);
        assert_eq!(delay(true, 150), Duration::from_millis(150));
    }

    /// One frame of `add` at `time`, the window `focused` or not, on `ctx`:
    /// what it returned and how long after it egui is asked to repaint.
    fn pass<R>(
        ctx: &Context,
        time: f64,
        focused: bool,
        mut add: impl FnMut(&mut Ui) -> R,
    ) -> (R, Duration) {
        let input = egui::RawInput {
            time: Some(time),
            focused,
            // A 60 Hz display's frame, which egui 0.36 took off every delay.
            predicted_dt: 1.0 / 60.0,
            ..Default::default()
        };
        let mut result = None;
        let mut output = ctx.run_ui(input, |ui| result = Some(add(ui)));
        output.textures_delta.clear();
        let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        (
            result.unwrap_or_else(|| unreachable!("the pass ran")),
            delay,
        )
    }

    /// The frame comes when asked for: a 33 ms wait is 33 ms, not that
    /// less a predicted frame time, and a time already passed is a frame
    /// as soon as possible, once.
    #[test]
    fn repaint_at_asks_for_the_frame_at_that_time() {
        let ctx = reading(false);
        let ((), delay) = pass(&ctx, 2.0, true, |ui| repaint_at(ui.ctx(), 2.033));
        assert!(
            delay.abs_diff(Duration::from_millis(33)) < Duration::from_micros(10),
            "{delay:?}"
        );
        let ((), delay) = pass(&ctx, 3.0, true, |ui| repaint_at(ui.ctx(), 2.5));
        assert_eq!(delay, Duration::from_millis(1));
    }

    /// The time an indicator draws at is the middle of its tick on a grid
    /// counted from the clock's zero, and the next frame is asked for at
    /// the next tick, however far into the tick the frame came.
    #[test]
    fn an_indicator_draws_on_its_grid_and_asks_for_the_next_tick() {
        let ctx = reading(false);
        for (now, drawn, next) in [(5.0, 5.05, 5.1), (5.07, 5.05, 5.1), (5.09995, 5.15, 5.2)] {
            let (time, delay) = pass(&ctx, now, true, |ui| indicator_time(ui, STEPPED_FPS));
            let time = time.unwrap_or_else(|| unreachable!("it moves"));
            assert!((time - drawn).abs() < 1e-9, "{now}: {time}");
            let at = now + delay.as_secs_f64();
            assert!((at - next).abs() < 1e-6, "{now}: {at}");
        }
        let (time, _) = pass(&ctx, 5.0, true, |ui| indicator_time(ui, SMOOTH_FPS));
        assert!((time.unwrap_or_default() - 5.0 - 0.5 / SMOOTH_FPS).abs() < 1e-9);

        ctx.global_style_mut(|style| style.animation_time = 0.0);
        let (time, delay) = pass(&ctx, 6.0, true, |ui| indicator_time(ui, SMOOTH_FPS));
        assert_eq!(
            (time, delay),
            (None, Duration::MAX),
            "reduced motion holds still"
        );
    }

    /// One pass of `add` at `time` on `ctx`, as [`requested_frame`] reads
    /// it.
    fn requested(
        ctx: &Context,
        time: f64,
        focused: bool,
        add: impl FnMut(&mut Ui),
    ) -> RequestedFrame {
        let input = egui::RawInput {
            time: Some(time),
            focused,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, add);
        output.textures_delta.clear();
        requested_frame(ctx, &output)
    }

    /// A test reads the frame a pass asked for and whether an indicator
    /// asked for it, without reading egui's repaint causes; what an
    /// indicator asked for in an earlier pass does not count.
    #[test]
    fn a_test_reads_the_frame_an_indicator_asked_for() {
        let ctx = reading(false);
        let tick = Duration::from_millis(100);
        let close = |delay: Option<Duration>, to: Duration| {
            delay.is_some_and(|delay| delay.abs_diff(to) < Duration::from_micros(10))
        };

        let frame = requested(&ctx, 2.0, true, |ui| {
            indicator_time(ui, STEPPED_FPS);
        });
        assert!(
            close(frame.delay, tick) && close(frame.indicator, tick),
            "{frame:?}"
        );

        // Something sooner asked as well: the indicator did not.
        let frame = requested(&ctx, 3.0, true, |ui| {
            indicator_time(ui, STEPPED_FPS);
            indicator_time(ui, SMOOTH_FPS);
            ui.ctx().request_repaint_after(Duration::from_millis(5));
        });
        assert_eq!(frame.delay, Some(Duration::from_millis(5)));
        assert!(
            close(frame.indicator, Duration::from_secs_f64(1.0 / SMOOTH_FPS)),
            "{frame:?}"
        );

        // Another reason, and no indicator, this pass.
        let frame = requested(&ctx, 4.0, true, |ui| {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        });
        assert_eq!(
            frame,
            RequestedFrame {
                delay: Some(Duration::from_millis(250)),
                indicator: None
            }
        );

        // Nothing at all, and an indicator in a window in the background.
        assert_eq!(
            requested(&ctx, 5.0, true, |_| {}),
            RequestedFrame::default()
        );
        let frame = requested(&ctx, 6.0, false, |ui| {
            indicator_time(ui, STEPPED_FPS);
        });
        assert_eq!(frame, RequestedFrame::default());
    }

    /// In a window in the background an indicator keeps the pose it had
    /// when the window left the foreground, whatever frames come, and asks
    /// for none; back in front, it moves on from the clock.
    #[test]
    fn an_indicator_holds_still_while_its_window_is_in_the_background() {
        let ctx = reading(false);
        let time =
            |now: f64, focused: bool| pass(&ctx, now, focused, |ui| indicator_time(ui, SMOOTH_FPS));
        time(1.0, true);
        let (left, delay) = time(1.2, false);
        assert_eq!(delay, Duration::MAX);
        let (later, delay) = time(4.7, false);
        assert_eq!(
            (later, delay),
            (left, Duration::MAX),
            "held while a hover redraws it"
        );
        let (back, delay) = time(9.0, true);
        assert!(back.unwrap_or_default() > 9.0, "{back:?}");
        assert!(delay < Duration::from_millis(40), "{delay:?}");
    }
}
