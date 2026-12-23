//! Scrolling for egui apps that feels like the platform's.
//!
//! egui scrolls 40 points per wheel notch, a third of what Chrome scrolls
//! on Linux, and on Linux a touchpad stops dead when the fingers lift:
//! scrolling there feels slow next to macOS, where the system adds momentum
//! before egui sees a delta. [`Scrolling`] makes up for both, once per frame,
//! before the app lays anything out:
//!
//! - a wheel notch scrolls as far as it does in Chrome: [`WHEEL_STEP`]
//!   points, and on Windows the lines a notch scrolls in the system's mouse
//!   settings, unless the app set its own step;
//! - on Linux, touchpad gestures glide on after the fingers lift, slowing
//!   down, as on macOS, until the pointer moves away. egui-winit already scrolls them as far as GTK does,
//!   so by default they are not scaled again ([`TOUCHPAD_SCALE`]); the
//!   [`TOUCHPAD_SCALE_ENV`] variable or [`Scrolling::set_touchpad_scale`]
//!   picks another factor, for a touchpad or a system scroll speed the
//!   default does not suit;
//! - a touchpad gesture holds the axis it started on, so a vertical swipe
//!   does not drift sideways, and a modifier that turns the wheel sideways
//!   (Shift by default) turns the gesture and its glide with it.
//!
//! [`autoscroll`] adds Chromium's middle-click autoscroll on Windows, and on
//! Linux when the user chooses it.
//!
//! ```no_run
//! # struct App { scrolling: fastframe_scroll::Scrolling }
//! # impl App {
//! fn ui(&mut self, ui: &mut egui::Ui) {
//!     // First thing in the frame, before any scroll area reads the input.
//!     self.scrolling.apply(ui.ctx());
//!     egui::ScrollArea::vertical().show(ui, |ui| {
//!         // ...
//!     });
//! }
//! # }
//! ```

#![warn(missing_debug_implementations)]

use egui::{Context, Event, MouseWheelUnit, Pos2, TouchPhase, Vec2};

pub mod autoscroll;

/// Points a wheel notch scrolls, as far as Chrome scrolls CSS pixels per
/// notch: 120 on Linux (X11 and Wayland), 40 per line macOS reports (the
/// system accelerates the lines, and egui's own default is the same 40), and
/// 100 on Windows, for the system's default of three lines a notch
/// ([`windows_step`] follows the setting).
pub const WHEEL_STEP: f32 = if cfg!(target_os = "macos") {
    40.0
} else if cfg!(windows) {
    100.0
} else {
    120.0
};

/// Points a wheel notch scrolls on Windows when a notch scrolls `lines`
/// lines in the system's mouse settings: Chrome's 100/3 points a line.
/// `None` (the setting could not be read) and "one screen at a time"
/// (`u32::MAX`) give [`WHEEL_STEP`], as egui has no way to scroll a page per
/// notch; zero lines, which scrolls nothing in other apps, gives zero.
#[must_use]
pub fn windows_step(lines: Option<u32>) -> f32 {
    match lines {
        Some(u32::MAX) | None => WHEEL_STEP,
        Some(lines) => lines as f32 * 100.0 / 3.0,
    }
}

/// The points a wheel notch scrolls on this platform, with the system's
/// setting read once.
fn platform_step() -> f32 {
    #[cfg(windows)]
    {
        windows_step(windows::wheel_lines())
    }
    #[cfg(not(windows))]
    {
        WHEEL_STEP
    }
}

#[cfg(windows)]
mod windows;

/// How much further a Linux touchpad gesture scrolls than egui's deltas say.
///
/// Wayland reports a touchpad's scrolling in surface pixels and leaves the
/// speed to the toolkit. egui-winit scales those deltas as GTK 4 does, 2.5
/// times (emilk/egui, carried in crmne/egui until a release has it), so they
/// already scroll as far as the desktop's other apps and are taken as they
/// come. This used to be 1.8, applied to the unscaled deltas: 72% of GTK's
/// speed. An app on an egui-winit without that change scrolls a Wayland
/// touchpad 1.8 times slower than it did.
///
/// On X11, winit reports touchpad scrolling in wheel lines, as the X driver
/// counts them, so neither egui-winit nor this scale touches it: it follows
/// the wheel step, and GTK treats it as wheel scrolling too.
pub const TOUCHPAD_SCALE: f32 = 1.0;

/// Environment variable that replaces [`TOUCHPAD_SCALE`] when it holds a
/// positive number, such as `FASTFRAME_TOUCHPAD_SCALE=3`. Linux has no
/// system-wide touchpad scroll speed that apps can read, so this is where a
/// person matches an app's touchpad scrolling to their other apps.
pub const TOUCHPAD_SCALE_ENV: &str = "FASTFRAME_TOUCHPAD_SCALE";

/// A gesture that pauses this long, in seconds, has ended where the platform
/// never says when the fingers lift (X11). Measured on the frame's input
/// clock, so a frame that is slow to draw is not taken for a pause.
const GESTURE_GAP: f64 = 0.15;
/// The glide's exponential decay time, in seconds.
const GLIDE_DECAY: f32 = 0.35;
/// The release speed below which a lift starts no glide, points per second.
const GLIDE_START: f32 = 120.0;
/// The speed at which a glide stops, points per second.
const GLIDE_STOP: f32 = 40.0;
/// How long fingers may rest on the pad before lifting and still glide, in
/// seconds: the span the release speed is measured over.
const GLIDE_REST: f64 = 0.1;
/// How far the pointer may drift, in points, before it ends a glide: room for
/// a hand resting on a mouse, not enough to reach another pane unnoticed.
const GLIDE_DRIFT: f32 = 8.0;
/// A first movement this much wider than it is tall starts a sideways
/// gesture.
const SIDEWAYS: f32 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Horizontal,
    Vertical,
}

/// Scrolling state for one window: the gesture in progress and its glide.
///
/// Call [`apply`](Self::apply) once per frame, before anything that scrolls.
/// It rewrites the frame's `InputState::smooth_scroll_delta`, so every
/// `ScrollArea` picks the change up without knowing about it.
#[derive(Debug)]
pub struct Scrolling {
    /// Points a wheel notch scrolls, unless the app set its own.
    wheel_step: f32,
    /// How much further a touchpad gesture goes than its deltas say.
    touchpad_scale: f32,
    /// Whether Linux touchpad gestures get the scale and the glide.
    touchpad_help: bool,
    /// Whether the latest scroll input came in points, from a touchpad.
    from_trackpad: bool,
    /// Recent positions of the gesture, for its speed at the lift.
    history: egui::util::History<Vec2>,
    /// Where the gesture has scrolled to so far, for the history.
    travelled: Vec2,
    /// The speed still carrying the page after the fingers lifted.
    glide: Option<Vec2>,
    /// Where the pointer was when the glide started. egui hands the frame's
    /// scrolling to whatever is under the pointer, so a glide that outlived a
    /// move would carry on in another pane.
    glide_at: Option<Pos2>,
    /// Input time of the gesture's latest movement.
    last_movement: Option<f64>,
    /// The platform says when fingers touch and lift (Wayland does, X11 does
    /// not), so a pause with fingers resting is not taken for a lift.
    lift_announced: bool,
    /// The axis the gesture holds, and the input time it last moved on it.
    lock: Option<(Axis, f64)>,
}

impl Default for Scrolling {
    fn default() -> Self {
        Self::with(
            platform_step(),
            cfg!(any(target_os = "linux", target_os = "freebsd")),
        )
    }
}

impl Scrolling {
    fn with(wheel_step: f32, touchpad_help: bool) -> Self {
        Self {
            wheel_step,
            touchpad_scale: touchpad_scale_from(std::env::var(TOUCHPAD_SCALE_ENV).ok().as_deref()),
            touchpad_help,
            from_trackpad: false,
            history: egui::util::History::new(2..16, 0.1),
            travelled: Vec2::ZERO,
            glide: None,
            glide_at: None,
            last_movement: None,
            lift_announced: false,
            lock: None,
        }
    }

    /// Sets how much further a Linux touchpad gesture goes than its deltas
    /// say, in place of [`TOUCHPAD_SCALE`] or [`TOUCHPAD_SCALE_ENV`]. A value
    /// that is not a positive number is ignored.
    pub fn set_touchpad_scale(&mut self, scale: f32) {
        if scale.is_finite() && scale > 0.0 {
            self.touchpad_scale = scale;
        }
    }

    /// The factor Linux touchpad gestures are scaled by.
    #[must_use]
    pub fn touchpad_scale(&self) -> f32 {
        self.touchpad_scale
    }

    /// Whether the latest scroll input came from a touchpad (deltas in
    /// points) rather than a wheel (deltas in lines), for an app that pans
    /// with one and zooms with the other.
    #[must_use]
    pub fn from_trackpad(&self) -> bool {
        self.from_trackpad
    }

    /// Whether a lifted touchpad gesture is still gliding.
    #[must_use]
    pub fn gliding(&self) -> bool {
        self.glide.is_some()
    }

    /// Ends the gesture in progress: its glide stops and its axis is free.
    /// For an app that takes scrolling over, as middle-click autoscroll
    /// does. What the platform has said about lifts is kept.
    pub fn stop(&mut self) {
        self.glide = None;
        self.history.clear();
        self.travelled = Vec2::ZERO;
        self.last_movement = None;
        self.lock = None;
    }

    /// Applies this frame's scrolling: the wheel step, the touchpad scale and
    /// glide, and the axis lock. Call it once per frame, before anything
    /// scrolls.
    pub fn apply(&mut self, ctx: &Context) {
        // Checked each frame, so a window made again (with a new context)
        // gets the step too. The app's own step wins: only egui's default is
        // replaced.
        let default = egui::InputOptions::default().line_scroll_speed;
        if ctx.options(|options| options.input_options.line_scroll_speed) == default {
            ctx.options_mut(|options| options.input_options.line_scroll_speed = self.wheel_step);
        }

        let options = ctx.options(|options| options.input_options);
        let wheel = ctx.input(|input| read_wheel(&input.events, &options));
        let (now, first_pass) = (ctx.input(|input| input.time), ctx.current_pass_index() == 0);
        let moved = wheel.delta != Vec2::ZERO;
        self.lift_announced |= wheel.announced;
        if moved {
            self.from_trackpad = wheel.in_points;
        }

        let helped = self.touchpad_help && self.from_trackpad;
        if helped {
            ctx.input_mut(|input| input.smooth_scroll_delta *= self.touchpad_scale);
        }
        if helped && moved {
            self.glide = None;
            self.travelled += wheel.delta * self.touchpad_scale;
            self.history.add(now, self.travelled);
            self.last_movement = Some(now);
            // Where nothing says when the fingers lift, the quiet-gap check
            // below needs a frame to run in.
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(GESTURE_GAP / 2.0));
        } else if moved || ctx.input(|input| input.pointer.any_down()) {
            // A wheel notch or a press stops a glide.
            self.glide = None;
            self.history.clear();
            self.last_movement = None;
        }

        // A redone pass (after `Context::request_discard`) gets no input
        // events: that is no pause in the gesture, and the frame's glide step
        // was already taken. Where the platform announces the lift, resting
        // fingers are not taken for one either.
        let quiet = first_pass
            && !self.lift_announced
            && self.last_movement.is_some_and(|at| now - at > GESTURE_GAP);
        let pointer = ctx.input(|input| input.pointer.latest_pos());
        if wheel.lifted || quiet {
            self.release(now, wheel.lifted);
            self.glide_at = pointer;
        } else if self.glide.is_some() && drifted(self.glide_at, pointer) {
            self.glide = None;
        }
        if let Some(speed) = self.glide {
            if !moved && first_pass {
                let dt = ctx.input(|input| input.stable_dt).clamp(0.001, 0.05);
                ctx.input_mut(|input| input.smooth_scroll_delta += speed * dt);
                let slower = speed * (-dt / GLIDE_DECAY).exp();
                self.glide = (slower.length() > GLIDE_STOP).then_some(slower);
            }
            ctx.request_repaint();
        }

        self.lock_axis(ctx, &wheel, now);
    }

    /// The fingers lifted (or, without announcements, paused): only the
    /// movement just before carries on as a glide.
    fn release(&mut self, now: f64, announced: bool) {
        let rested = announced
            && self
                .history
                .iter()
                .last()
                .is_some_and(|(time, _)| now - time > GLIDE_REST);
        let mut speed = if rested {
            Vec2::ZERO
        } else {
            self.history.velocity().unwrap_or(Vec2::ZERO)
        };
        match self.lock.map(|(axis, _)| axis) {
            Some(Axis::Horizontal) => speed.y = 0.0,
            Some(Axis::Vertical) => speed.x = 0.0,
            None => {}
        }
        self.glide = (speed.length() > GLIDE_START).then_some(speed);
        self.history.clear();
        self.travelled = Vec2::ZERO;
        self.last_movement = None;
    }

    /// Holds a touchpad gesture on the axis it started on. Separate wheel
    /// notches may change direction at once, including when the modifier
    /// that turns them sideways is pressed or released.
    fn lock_axis(&mut self, ctx: &Context, wheel: &Wheel, now: f64) {
        let moved = wheel.delta != Vec2::ZERO;
        let held = wheel.forced.or_else(|| {
            self.lock
                .filter(|(_, at)| now - at < GESTURE_GAP && (!moved || wheel.in_points))
                .map(|(axis, _)| axis)
        });
        let axis = match held {
            Some(axis) => axis,
            None if moved && wheel.delta.x.abs() > wheel.delta.y.abs() * SIDEWAYS => {
                Axis::Horizontal
            }
            None if moved => Axis::Vertical,
            None => {
                self.lock = None;
                return;
            }
        };
        if moved {
            self.lock = Some((axis, now));
        }
        ctx.input_mut(|input| match axis {
            Axis::Horizontal => input.smooth_scroll_delta.y = 0.0,
            Axis::Vertical => input.smooth_scroll_delta.x = 0.0,
        });
    }
}

/// Whether the pointer has left the spot a glide started at. A pointer that
/// left the window has nothing under it to scroll, so its glide ends too.
fn drifted(from: Option<Pos2>, to: Option<Pos2>) -> bool {
    match (from, to) {
        (Some(from), Some(to)) => from.distance(to) > GLIDE_DRIFT,
        (from, to) => from != to,
    }
}

/// What a frame's wheel events add up to.
#[derive(Debug, Default)]
struct Wheel {
    /// The movement, turned the way egui turns it for the modifiers.
    delta: Vec2,
    /// Whether any delta came in points, as a touchpad's do.
    in_points: bool,
    /// Whether the fingers lifted.
    lifted: bool,
    /// Whether the platform said when fingers touched or lifted.
    announced: bool,
    /// The axis a modifier forces, as egui applies it to the smooth delta.
    forced: Option<Axis>,
}

/// The touchpad scale an environment value asks for, or [`TOUCHPAD_SCALE`]
/// when it is missing or not a positive number.
fn touchpad_scale_from(value: Option<&str>) -> f32 {
    value
        .and_then(|value| value.trim().parse::<f32>().ok())
        .filter(|scale| scale.is_finite() && *scale > 0.0)
        .unwrap_or(TOUCHPAD_SCALE)
}

fn read_wheel(events: &[Event], options: &egui::InputOptions) -> Wheel {
    let mut wheel = Wheel::default();
    for event in events {
        if let Event::MouseWheel {
            unit,
            delta,
            phase,
            modifiers,
            ..
        } = event
        {
            let horizontal = modifiers.matches_any(options.horizontal_scroll_modifier);
            let vertical = modifiers.matches_any(options.vertical_scroll_modifier);
            wheel.forced = match (horizontal, vertical) {
                (true, false) => Some(Axis::Horizontal),
                (false, true) => Some(Axis::Vertical),
                _ => None,
            };
            wheel.delta += match wheel.forced {
                Some(Axis::Horizontal) => Vec2::new(delta.x + delta.y, 0.0),
                Some(Axis::Vertical) => Vec2::new(0.0, delta.x + delta.y),
                None => *delta,
            };
            wheel.in_points |= *unit == MouseWheelUnit::Point;
            wheel.lifted |= matches!(phase, TouchPhase::End | TouchPhase::Cancel);
            wheel.announced |= *phase != TouchPhase::Move;
        }
    }
    wheel
}

#[cfg(test)]
mod tests;
