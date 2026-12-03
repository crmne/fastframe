//! Voice input controls, as gpui-kit's speech component draws them: a
//! dictation button, a level indicator and a scrolling waveform, plus
//! ZapFast's voice-note waveform with a playback scrubber.
//!
//! Only the interface lives here. The app captures audio however it likes
//! and hands the samples (or levels it measured itself) to a
//! [`SpeechLevels`] each frame; nothing in this module opens a microphone.

use std::collections::VecDeque;

use egui::{
    Color32, Key, Painter, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
    pos2, vec2,
};

use crate::button::{Scheme, State as ButtonState, look};
use crate::color::with_opacity;
use crate::spinner::{reduced_motion, request_live_frame};
use crate::{Button, Size, paint, tokens};

/// How often a level is measured, in seconds (gpui-kit's 80 ms).
const LEVEL_INTERVAL: f64 = 0.08;
/// How many levels are kept: enough to fill any waveform.
const LEVEL_HISTORY: usize = 256;
/// How many levels the drawn playhead trails the newest one, so it can
/// glide between levels that arrive unevenly.
const PLAYHEAD_LAG: f64 = 1.75;
/// How much of the playhead's phase error is corrected per level.
const PLAYHEAD_PHASE_GAIN: f64 = 0.1;
/// How much of the pace error is corrected per level.
const PLAYHEAD_PACE_GAIN: f64 = 0.01;
/// The furthest the playhead trails, in levels.
const PLAYHEAD_MAX_LEAD: f32 = 3.0;
/// Levels below this read as silence.
const NOISE_FLOOR: f32 = 0.06;
/// How fast a level rises towards a louder one.
const ATTACK: f32 = 0.85;
/// How fast a level falls towards a quieter one.
const RELEASE: f32 = 0.3;

/// The audio levels a speech session has heard, for the button, indicator
/// and waveform to draw.
///
/// Push the captured samples (or levels the app measured itself) with the
/// frame's time, `ui.input(|input| input.time)`. The meter turns every
/// 80 ms of audio into one level between 0 and 1: loudness in decibels over
/// a 50 dB range, gated below the noise floor, rising fast and falling
/// slowly, as gpui-kit's meter does.
///
/// ```
/// use fastframe_ui::SpeechLevels;
///
/// let mut levels = SpeechLevels::new().format(48_000, 1);
/// let samples = vec![0.25_f32; 3_840];
/// levels.push_samples(&samples, 0.0);
/// assert_eq!(levels.levels().len(), 1);
/// ```
#[derive(Clone, Debug)]
pub struct SpeechLevels {
    window: usize,
    sum: f64,
    count: usize,
    smoothed: f32,
    levels: VecDeque<f32>,
    recorded: u64,
    anchor: Option<f64>,
    pace: f64,
}

impl Default for SpeechLevels {
    fn default() -> Self {
        Self::new()
    }
}

impl SpeechLevels {
    /// An empty meter for 16 kHz mono audio.
    pub fn new() -> Self {
        Self {
            window: window_for(16_000, 1),
            sum: 0.0,
            count: 0,
            smoothed: 0.0,
            levels: VecDeque::with_capacity(LEVEL_HISTORY),
            recorded: 0,
            anchor: None,
            pace: LEVEL_INTERVAL,
        }
    }

    /// The same meter for interleaved audio at this sample rate and
    /// channel count. Forgets what it heard.
    #[must_use]
    pub fn format(self, sample_rate: u32, channels: u16) -> Self {
        Self {
            window: window_for(sample_rate, channels),
            ..Self::new()
        }
    }

    /// Forgets every level, for a new session, keeping the audio format.
    pub fn reset(&mut self) {
        *self = Self {
            window: self.window,
            ..Self::new()
        };
    }

    /// Adds captured samples, between -1 and 1, heard at `time` seconds.
    /// Returns whether a new level was measured.
    pub fn push_samples(&mut self, samples: &[f32], time: f64) -> bool {
        let mut measured = false;
        for &sample in samples {
            let sample = f64::from(sample.clamp(-1.0, 1.0));
            self.sum += sample * sample;
            self.count += 1;
            if self.count == self.window {
                let rms = (self.sum / self.count as f64).sqrt();
                self.sum = 0.0;
                self.count = 0;
                self.record(level_of_rms(rms), time);
                measured = true;
            }
        }
        measured
    }

    /// Adds one level the app measured itself, between 0 and 1, at `time`
    /// seconds. Send one about every 80 ms.
    pub fn push_level(&mut self, level: f32, time: f64) {
        self.record(level.clamp(0.0, 1.0), time);
    }

    fn record(&mut self, raw: f32, time: f64) {
        self.smoothed = smooth(self.smoothed, gate(raw));
        if self.levels.len() == LEVEL_HISTORY {
            self.levels.pop_front();
        }
        self.levels.push_back(self.smoothed);
        self.recorded += 1;
        self.align_playhead(time);
    }

    /// Keeps the playhead's clock in step with the levels as they arrive:
    /// a small phase correction per level and a slower one of its pace, so
    /// uneven arrivals do not jerk it.
    fn align_playhead(&mut self, now: f64) {
        let Some(anchor) = self.anchor else {
            self.anchor = Some(now - LEVEL_INTERVAL);
            return;
        };
        let error = (now - anchor) - self.recorded as f64 * self.pace;
        let pace = (self.pace + error * PLAYHEAD_PACE_GAIN)
            .clamp(LEVEL_INTERVAL / 2.0, LEVEL_INTERVAL * 2.0);
        let elapsed_levels = (now - anchor) / self.pace;
        let anchor = now - elapsed_levels * pace;
        self.pace = pace;
        self.anchor = Some(anchor + error * PLAYHEAD_PHASE_GAIN);
    }

    /// How many levels the drawn playhead trails the newest one at `time`
    /// seconds, or `None` before any level.
    #[must_use]
    pub fn lead_at(&self, time: f64) -> Option<f32> {
        let anchor = self.anchor?;
        let playhead = (time - anchor) / self.pace - PLAYHEAD_LAG;
        let lead = (self.recorded as f64 - playhead) as f32;
        Some(lead.clamp(0.0, PLAYHEAD_MAX_LEAD))
    }

    /// The levels kept, oldest first.
    pub fn levels(&self) -> impl ExactSizeIterator<Item = f32> + '_ {
        self.levels.iter().copied()
    }

    /// The newest level, or 0 before any.
    #[must_use]
    pub fn level(&self) -> f32 {
        self.levels.back().copied().unwrap_or(0.0)
    }

    /// How many levels were measured since the last reset, including those
    /// no longer kept.
    #[must_use]
    pub fn recorded(&self) -> u64 {
        self.recorded
    }
}

/// How many interleaved samples make one level.
fn window_for(sample_rate: u32, channels: u16) -> usize {
    let per_second = f64::from(sample_rate) * f64::from(channels.max(1));
    ((per_second * LEVEL_INTERVAL).round() as usize).max(1)
}

/// A root mean square amplitude as a level: -50 dB and below is 0, full
/// scale is 1.
pub(crate) fn level_of_rms(rms: f64) -> f32 {
    if rms <= 0.0 {
        return 0.0;
    }
    let db = 20.0 * rms.log10();
    ((db + 50.0) / 50.0).clamp(0.0, 1.0) as f32
}

fn gate(level: f32) -> f32 {
    if level < NOISE_FLOOR { 0.0 } else { level }
}

/// Moves `previous` towards `raw`: quickly up, slowly down.
pub(crate) fn smooth(previous: f32, raw: f32) -> f32 {
    let rate = if raw > previous { ATTACK } else { RELEASE };
    previous + (raw - previous) * rate
}

/// The loudness of `samples` in `count` equal slices, each between 0 and 1
/// relative to the loudest, for an [`AudioWaveform`]: ZapFast's voice-note
/// bars. Silence gives `count` zeros.
#[must_use]
pub fn waveform_peaks(samples: &[f32], count: usize) -> Vec<f32> {
    if count == 0 {
        return Vec::new();
    }
    if samples.is_empty() {
        return vec![0.0; count];
    }
    let slice = samples.len().div_ceil(count);
    let loudness: Vec<f32> = samples
        .chunks(slice)
        .map(|chunk| (chunk.iter().map(|s| s * s).sum::<f32>() / chunk.len() as f32).sqrt())
        .collect();
    let loudest = loudness.iter().copied().fold(0.0_f32, f32::max);
    let mut peaks: Vec<f32> = loudness
        .iter()
        .map(|value| if loudest > 0.0 { value / loudest } else { 0.0 })
        .collect();
    peaks.resize(count, 0.0);
    peaks
}

/// Where a speech session is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpeechStatus {
    /// Not listening. The default.
    #[default]
    Idle,
    /// Asked to listen, waiting for the microphone or recogniser.
    Connecting,
    /// Listening.
    Recording,
    /// Finishing: the last words are being recognised.
    Stopping,
}

impl SpeechStatus {
    /// Whether a session is under way, in any state but idle.
    #[must_use]
    pub fn is_active(self) -> bool {
        self != Self::Idle
    }

    /// Whether audio is being captured: connecting or recording.
    #[must_use]
    pub fn is_capturing(self) -> bool {
        matches!(self, Self::Connecting | Self::Recording)
    }

    /// The status after the dictation button is pressed: idle starts
    /// connecting, capturing starts stopping, and stopping waits.
    #[must_use]
    pub fn toggled(self) -> Self {
        match self {
            Self::Idle => Self::Connecting,
            Self::Connecting | Self::Recording => Self::Stopping,
            Self::Stopping => Self::Stopping,
        }
    }
}

/// The indicator's four bars, and how each follows the voice.
const BARS: usize = 4;
/// How tall each bar is for a loud voice: fullest in the middle.
const WEIGHTS: [f32; BARS] = [0.65, 1.0, 0.85, 0.55];
/// How many levels each bar trails the playhead, so they rise in turn.
const LAGS: [f32; BARS] = [1.0, 0.0, 0.5, 1.5];
/// The bars' heights with reduced motion.
const STILL: [f32; BARS] = [0.4, 0.7, 0.55, 0.35];
/// How high the bars breathe in silence.
const BREATH: f32 = 0.12;
/// How fast they breathe, in radians a second.
const BREATH_RATE: f32 = 2.4;
/// The phase between neighbouring bars' breaths.
const BREATH_SPREAD: f32 = 0.9;
/// A bar's width as a share of the indicator's side.
const BAR_RATIO: f32 = 0.085;
/// The gap between bars as a share of the side.
const GAP_RATIO: f32 = 0.075;
/// The tallest bar as a share of the side.
const HEIGHT_RATIO: f32 = 0.46;

/// The indicator's bar heights, between 0 and 1: each bar follows the voice
/// a little behind the playhead and breathes softly in silence.
fn bar_heights(levels: &[f32], recorded: u64, lead: Option<f32>) -> [f32; BARS] {
    let (Some(lead), Some(last)) = (lead, levels.len().checked_sub(1)) else {
        return [0.0; BARS];
    };
    let playhead = last as f32 - lead;
    let at = |position: f32| {
        let position = position.clamp(0.0, last as f32);
        let below = position.floor() as usize;
        let above = (below + 1).min(last);
        let fraction = position - below as f32;
        levels[below] + (levels[above] - levels[below]) * fraction
    };
    let seconds = (recorded as f32 - lead) * LEVEL_INTERVAL as f32;
    let quiet = 1.0 - (at(playhead) * 4.0).min(1.0);
    std::array::from_fn(|index| {
        let voice = at(playhead - LAGS[index]) * WEIGHTS[index];
        let phase = seconds * BREATH_RATE + index as f32 * BREATH_SPREAD;
        let breath = BREATH * (0.5 + 0.5 * phase.sin()) * quiet;
        voice.max(breath).clamp(0.0, 1.0)
    })
}

/// The indicator's bars in `rect`, side by side around its centre and
/// growing from its middle line.
fn indicator_rects(rect: Rect, heights: &[f32; BARS]) -> [Rect; BARS] {
    let side = rect.width().min(rect.height());
    let bar = side * BAR_RATIO;
    let gap = side * GAP_RATIO;
    let full = side * HEIGHT_RATIO;
    let total = bar * BARS as f32 + gap * (BARS - 1) as f32;
    let left = rect.center().x - total / 2.0;
    let middle = rect.center().y;
    std::array::from_fn(|index| {
        let height = bar + (full - bar) * heights[index];
        Rect::from_min_size(
            pos2(left + (bar + gap) * index as f32, middle - height / 2.0),
            vec2(bar, height),
        )
    })
}

fn indicator_heights(ui: &Ui, levels: &SpeechLevels) -> [f32; BARS] {
    if reduced_motion(ui) {
        return STILL;
    }
    let time = ui.input(|input| input.time);
    let history: Vec<f32> = levels.levels().collect();
    bar_heights(&history, levels.recorded(), levels.lead_at(time))
}

/// Fills each rect as a capsule.
fn paint_capsules(painter: &Painter, rects: &[Rect], color: Color32) {
    for rect in rects {
        let radius = rect.width().min(rect.height()) / 2.0;
        painter.rect_filled(*rect, radius, color);
    }
}

/// Rounds `x` to the nearest physical pixel.
fn snap(x: f32, pixels_per_point: f32) -> f32 {
    (x * pixels_per_point).round() / pixels_per_point
}

/// Four bars that dance with the voice, as gpui-kit's `SpeechIndicator`
/// draws them inside the dictation button while it listens.
///
/// It repaints at 30 frames a second while capturing and holds still with
/// reduced motion (an [`egui::Style::animation_time`] of zero).
///
/// ```
/// # fn ui(ui: &mut egui::Ui, levels: &fastframe_ui::SpeechLevels) {
/// use fastframe_ui::SpeechIndicator;
///
/// ui.add(SpeechIndicator::new(levels).size(fastframe_ui::Size::Small));
/// # }
/// ```
#[must_use = "add it with `ui.add(indicator)`"]
#[derive(Debug)]
pub struct SpeechIndicator<'a> {
    levels: &'a SpeechLevels,
    size: Size,
    color: Option<Color32>,
    animate: bool,
}

impl<'a> SpeechIndicator<'a> {
    /// An indicator following `levels`.
    pub fn new(levels: &'a SpeechLevels) -> Self {
        Self {
            levels,
            size: Size::Medium,
            color: None,
            animate: true,
        }
    }

    /// The size: 20, 24 or 32 points square.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// The bars' colour, the foreground by default.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// Whether it keeps repainting: `false` once the session stops
    /// capturing. On by default.
    pub fn animate(mut self, animate: bool) -> Self {
        self.animate = animate;
        self
    }
}

impl egui::Widget for SpeechIndicator<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, response) = ui.allocate_exact_size(
            Vec2::splat(crate::tokens(ui.ctx()).shape.controls.heights[self.size]),
            Sense::hover(),
        );
        let level = self.levels.level();
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::Meter, ui.is_enabled(), "Voice level");
            info.value = Some(f64::from(level) * 100.0);
            info
        });
        if ui.is_rect_visible(rect) {
            let color = self.color.unwrap_or_else(|| tokens(ui.ctx()).foreground);
            let heights = indicator_heights(ui, self.levels);
            paint_capsules(ui.painter(), &indicator_rects(rect, &heights), color);
            if self.animate && !reduced_motion(ui) {
                request_live_frame(ui);
            }
        }
        response
    }
}

/// Lucide's `mic`, drawn on its 24-unit grid.
fn mic_glyph(painter: &Painter, rect: Rect, color: Color32) {
    let at = |x: f32, y: f32| {
        pos2(
            rect.left() + x / 24.0 * rect.width(),
            rect.top() + y / 24.0 * rect.height(),
        )
    };
    let unit = rect.width() / 24.0;
    let stroke = Stroke::new((rect.width() / 12.0).max(1.0), color);
    // The capsule: x 9 to 15, y 2 to 15, three units round.
    painter.rect_stroke(
        Rect::from_min_max(at(9.0, 2.0), at(15.0, 15.0)),
        3.0 * unit,
        stroke,
        StrokeKind::Middle,
    );
    // The cradle: down each side to y 12, then half a circle of radius 7
    // under the capsule.
    let mut cradle = vec![at(19.0, 10.0)];
    let segments = 16;
    for step in 0..=segments {
        let angle = std::f32::consts::PI * step as f32 / segments as f32;
        cradle.push(at(12.0 + 7.0 * angle.cos(), 12.0 + 7.0 * angle.sin()));
    }
    cradle.push(at(5.0, 10.0));
    painter.add(egui::Shape::line(cradle, stroke));
    painter.line_segment([at(12.0, 19.0), at(12.0, 22.0)], stroke);
}

/// Lucide's `square`.
fn square_glyph(painter: &Painter, rect: Rect, color: Color32) {
    let unit = rect.width() / 24.0;
    let square = Rect::from_min_max(
        rect.min + Vec2::splat(3.0 * unit),
        rect.max - Vec2::splat(3.0 * unit),
    );
    painter.rect_stroke(
        square,
        2.0 * unit,
        Stroke::new((rect.width() / 12.0).max(1.0), color),
        StrokeKind::Middle,
    );
}

/// Draws nothing, for the button while the indicator takes its place.
fn no_glyph(_: &Painter, _: Rect, _: Color32) {}

/// What the dictation button shows inside itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Face {
    /// The microphone: press to start.
    Microphone,
    /// The stop square.
    Stop,
    /// The dancing bars, while listening.
    Indicator,
}

/// What the button shows: the bars while capturing, unless the pointer is
/// over it or it has keyboard focus, which show the stop square; the stop
/// square while stopping; the microphone otherwise.
fn face(status: SpeechStatus, hovered: bool, focused: bool) -> Face {
    if status.is_capturing() {
        if hovered || focused {
            Face::Stop
        } else {
            Face::Indicator
        }
    } else if status == SpeechStatus::Stopping {
        Face::Stop
    } else {
        Face::Microphone
    }
}

/// What the button is called, for its tooltip and screen readers.
fn button_label(status: SpeechStatus, available: bool) -> &'static str {
    if !status.is_active() && !available {
        "Dictation unavailable"
    } else if status.is_capturing() {
        "Stop dictation"
    } else {
        "Dictate"
    }
}

/// The dictation button, as gpui-kit's `SpeechButton`: a ghost icon button
/// showing a microphone, which while listening shows the voice's level as
/// four dancing bars (a stop square under the pointer or keyboard focus),
/// and a spinner while the last words are recognised.
///
/// The app owns the session: it starts or stops capture when the button is
/// clicked (or pressed with Space or Enter), and feeds the audio to a
/// [`SpeechLevels`]. [`SpeechStatus::toggled`] gives the usual next status.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, status: &mut fastframe_ui::SpeechStatus, levels: &fastframe_ui::SpeechLevels) {
/// use fastframe_ui::SpeechButton;
///
/// if ui.add(SpeechButton::new(*status, levels).small()).clicked() {
///     *status = status.toggled();
/// }
/// # }
/// ```
#[must_use = "add it with `ui.add(button)`"]
#[derive(Debug)]
pub struct SpeechButton<'a> {
    status: SpeechStatus,
    levels: &'a SpeechLevels,
    size: Size,
    disabled: bool,
    available: bool,
}

impl<'a> SpeechButton<'a> {
    /// A button for a session in `status`, drawing `levels`.
    pub fn new(status: SpeechStatus, levels: &'a SpeechLevels) -> Self {
        Self {
            status,
            levels,
            size: Size::Medium,
            disabled: false,
            available: true,
        }
    }

    /// The size: 20, 24 or 32 points square.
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

    /// Greys the button out and ignores clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether dictation can start here: `false` disables an idle button
    /// and names it "Dictation unavailable", for a platform or app without
    /// a recogniser. On by default.
    pub fn available(mut self, available: bool) -> Self {
        self.available = available;
        self
    }
}

impl egui::Widget for SpeechButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let status = self.status;
        let available = status.is_active() || self.available;
        let label = button_label(status, self.available);
        let enabled = ui.is_enabled() && !self.disabled && available;
        let id = ui.next_auto_id();
        let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
        let focused = ui.memory(|memory| memory.has_focus(id));
        let face = face(status, hovered && enabled, focused);
        let glyph = match face {
            Face::Microphone => mic_glyph,
            Face::Stop => square_glyph,
            Face::Indicator => no_glyph,
        };
        let response = ui.add(
            Button::glyph_only(glyph)
                .style(&crate::button_styles::Ghost)
                .size(self.size)
                .selected(status.is_capturing())
                .loading(status == SpeechStatus::Stopping)
                .disabled(!enabled),
        );
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::Button, enabled, label);
            info.selected = Some(status.is_capturing());
            info
        });
        if face == Face::Indicator && ui.is_rect_visible(response.rect) {
            let theme = tokens(ui.ctx());
            let color = look(&theme, Scheme::Ghost, false, ButtonState::Selected).foreground;
            let heights = indicator_heights(ui, self.levels);
            paint_capsules(
                ui.painter(),
                &indicator_rects(response.rect, &heights),
                color,
            );
        }
        if status.is_capturing() && !reduced_motion(ui) && ui.is_rect_visible(response.rect) {
            request_live_frame(ui);
        }
        response.on_hover_text(label)
    }
}

/// How far apart a waveform's bars are, in bar widths (gpui-kit's 2.5).
const WAVE_GAP_RATIO: f32 = 2.5;
/// A waveform's width unless given one, in points.
const WAVE_WIDTH: f32 = 96.0;

/// The waveform's bars in `rect`: the newest at the trailing edge, older
/// ones to its left, shifted right by `scroll` bar pitches (negative while
/// the playhead trails), each as tall as its level and at least a dot.
fn wave_rects(rect: Rect, levels: &[f32], scroll: f32, bar: f32, gap: f32) -> Vec<Rect> {
    let pitch = bar + gap;
    let height = rect.height();
    let middle = rect.center().y;
    let count = ((rect.width() + gap) / pitch - scroll.min(0.0))
        .ceil()
        .max(0.0) as usize
        + 1;
    (0..count)
        .filter_map(|from_end| {
            let right = rect.right() - pitch * (from_end as f32 + scroll);
            let left = right - bar;
            if left < rect.left() - 0.5 || left >= rect.right() {
                return None;
            }
            let level = levels[levels.len().checked_sub(from_end + 1)?];
            let bar_height = (height * level.clamp(0.0, 1.0)).max(bar);
            Some(Rect::from_min_size(
                pos2(left, middle - bar_height / 2.0),
                vec2(bar, bar_height),
            ))
        })
        .collect()
}

/// The voice's recent levels as bars scrolling in from the trailing edge,
/// as gpui-kit's `SpeechWaveform` draws them (its bars appearance) and as
/// ZapFast's recording strip shows a voice note being recorded.
///
/// The bars are the primary colour while capturing and muted otherwise.
/// It repaints at 30 frames a second while capturing and holds still with
/// reduced motion.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, levels: &fastframe_ui::SpeechLevels) {
/// use fastframe_ui::{Size, SpeechWaveform};
///
/// ui.add(SpeechWaveform::new(levels).capturing(true).size(Size::XSmall).width(48.0));
/// # }
/// ```
#[must_use = "add it with `ui.add(waveform)`"]
#[derive(Debug)]
pub struct SpeechWaveform<'a> {
    levels: &'a SpeechLevels,
    size: Size,
    width: Option<f32>,
    capturing: bool,
    color: Option<Color32>,
}

impl<'a> SpeechWaveform<'a> {
    /// A waveform of `levels`.
    pub fn new(levels: &'a SpeechLevels) -> Self {
        Self {
            levels,
            size: Size::Medium,
            width: None,
            capturing: false,
            color: None,
        }
    }

    /// The height: 12, 16, 20 or 24 points from extra small to large.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// The width in points, 96 by default. Use
    /// `ui.available_width()` to fill a row.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Whether the session is capturing: the bars scroll and take the
    /// primary colour.
    pub fn capturing(mut self, capturing: bool) -> Self {
        self.capturing = capturing;
        self
    }

    /// The bars' colour, instead of primary or muted.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    fn height(&self) -> f32 {
        match self.size {
            Size::XSmall => 12.0,
            Size::Small => 16.0,
            Size::Medium => 20.0,
            Size::Large => 24.0,
        }
    }
}

impl egui::Widget for SpeechWaveform<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let height = self.height();
        let width = self.width.unwrap_or(WAVE_WIDTH).max(0.0);
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let level = self.levels.level();
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::Meter, ui.is_enabled(), "Voice level");
            info.value = Some(f64::from(level) * 100.0);
            info
        });
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let theme = tokens(ui.ctx());
        let animate = self.capturing && !reduced_motion(ui);
        let color = self.color.unwrap_or(if self.capturing {
            theme.primary.background
        } else {
            theme.muted_foreground
        });
        let bar = (height * 0.125).round().clamp(2.0, 4.0);
        let gap = (bar * WAVE_GAP_RATIO).round();
        let levels: Vec<f32> = self.levels.levels().collect();
        let time = ui.input(|input| input.time);
        let scroll = self
            .levels
            .lead_at(time)
            .filter(|_| animate)
            .map_or(0.0, |lead| -lead);
        let painter = ui.painter_at(rect);
        let ppp = ui.ctx().pixels_per_point();
        let rects: Vec<Rect> = wave_rects(rect, &levels, scroll, bar, gap)
            .into_iter()
            .map(|r| {
                // Snap the scrolled bars so they keep their width as they
                // move; only their place moves in whole pixels.
                let left = snap(r.left(), ppp);
                Rect::from_min_size(pos2(left, r.top()), r.size())
            })
            .collect();
        paint_capsules(&painter, &rects, color);
        if animate {
            request_live_frame(ui);
        }
        response
    }
}

/// The distance between bar centres in an [`AudioWaveform`] (ZapFast's).
const SCRUB_PITCH: f32 = 3.0;
/// A scrubber bar's width.
const SCRUB_BAR: f32 = 2.0;
/// The scrubber knob's radius.
const SCRUB_KNOB: f32 = 5.0;
/// How far an arrow key moves the position.
const SCRUB_STEP: f32 = 0.05;

/// The peak each of `count` bars shows, picked evenly from `peaks`.
fn resample(peaks: &[f32], count: usize) -> Vec<f32> {
    if peaks.is_empty() {
        return vec![0.0; count];
    }
    (0..count)
        .map(|index| peaks[index * peaks.len() / count].clamp(0.0, 1.0))
        .collect()
}

/// The position a key press moves `position` to, if it moves it.
fn scrub_key(position: f32, key: Key) -> Option<f32> {
    let moved = match key {
        Key::ArrowLeft | Key::ArrowDown => position - SCRUB_STEP,
        Key::ArrowRight | Key::ArrowUp => position + SCRUB_STEP,
        Key::Home => 0.0,
        Key::End => 1.0,
        _ => return None,
    };
    Some(moved.clamp(0.0, 1.0))
}

/// The position under the pointer at `x` in `rect`.
fn scrub_fraction(rect: Rect, x: f32) -> f32 {
    if rect.width() > 0.0 {
        ((x - rect.left()) / rect.width()).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// A recorded clip's waveform with a playback scrubber, as ZapFast draws a
/// voice note: thin bars, the played part in the primary colour, and a knob
/// at the position while playing. Click or drag to seek; with keyboard
/// focus the arrows step by 5% and Home and End jump to either end.
///
/// `peaks` are the clip's loudness between 0 and 1, any number of them
/// ([`waveform_peaks`] makes them from samples); `position` is how far
/// through the clip playback is, between 0 and 1. The response is changed
/// when the user seeks.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, peaks: &[f32], position: &mut f32) {
/// use fastframe_ui::AudioWaveform;
///
/// if ui.add(AudioWaveform::new(peaks, position).width(200.0).knob(true)).changed() {
///     // seek the player
/// }
/// # }
/// ```
#[must_use = "add it with `ui.add(waveform)`"]
#[derive(Debug)]
pub struct AudioWaveform<'a> {
    peaks: &'a [f32],
    position: &'a mut f32,
    width: Option<f32>,
    height: f32,
    knob: bool,
}

impl<'a> AudioWaveform<'a> {
    /// A waveform of `peaks` with playback at `position`.
    pub fn new(peaks: &'a [f32], position: &'a mut f32) -> Self {
        Self {
            peaks,
            position,
            width: None,
            height: 30.0,
            knob: false,
        }
    }

    /// The width in points; the available width by default.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// The height in points, 30 by default.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Shows the knob at the position, for a clip that is playing or
    /// paused.
    pub fn knob(mut self, knob: bool) -> Self {
        self.knob = knob;
        self
    }
}

impl egui::Widget for AudioWaveform<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let width = self.width.unwrap_or_else(|| ui.available_width()).max(0.0);
        let enabled = ui.is_enabled();
        let sense = if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(vec2(width, self.height), sense);
        let before = *self.position;
        if enabled {
            if let Some(pointer) = response.interact_pointer_pos()
                && (response.clicked() || response.dragged())
            {
                *self.position = scrub_fraction(rect, pointer.x);
            }
            if response.has_focus() {
                let pressed = ui.input(|input| {
                    [
                        Key::ArrowLeft,
                        Key::ArrowRight,
                        Key::ArrowUp,
                        Key::ArrowDown,
                        Key::Home,
                        Key::End,
                    ]
                    .into_iter()
                    .find(|key| input.key_pressed(*key))
                });
                if let Some(moved) = pressed.and_then(|key| scrub_key(*self.position, key)) {
                    *self.position = moved;
                }
            }
            response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        let position = self.position.clamp(0.0, 1.0);
        if position != before {
            response.mark_changed();
        }
        response
            .widget_info(|| WidgetInfo::slider(enabled, f64::from(position) * 100.0, "Playback"));
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let theme = tokens(ui.ctx());
        let played = theme.primary.background;
        let quiet = with_opacity(theme.muted_foreground, 0.5);
        let painter = ui.painter_at(rect.expand(4.0));
        let ppp = ui.ctx().pixels_per_point();
        let count = (rect.width() / SCRUB_PITCH).floor() as usize;
        let played_until = rect.left() + position * rect.width();
        for (index, level) in resample(self.peaks, count).into_iter().enumerate() {
            let height = (2.0 + level * (self.height - 4.0)).max(2.0);
            let x = snap(rect.left() + index as f32 * SCRUB_PITCH, ppp);
            let bar = Rect::from_min_size(
                pos2(x, rect.center().y - height / 2.0),
                vec2(SCRUB_BAR, height),
            );
            let color = if position > 0.0 && bar.center().x <= played_until {
                played
            } else {
                quiet
            };
            painter.rect_filled(bar, SCRUB_BAR / 2.0, color);
        }
        if self.knob && rect.width() >= 2.0 * SCRUB_KNOB {
            let x = played_until.clamp(rect.left() + SCRUB_KNOB, rect.right() - SCRUB_KNOB);
            painter.circle_filled(pos2(x, rect.center().y), SCRUB_KNOB, played);
        }
        if crate::keyboard_focused(&response) {
            paint::focus_ring(&painter, rect, theme.shape.radius, &theme);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(amplitude: f32, len: usize) -> Vec<f32> {
        (0..len)
            .map(|index| {
                if index % 2 == 0 {
                    amplitude
                } else {
                    -amplitude
                }
            })
            .collect()
    }

    #[test]
    fn one_level_per_interval_across_pushes() {
        let mut meter = SpeechLevels::new();
        let window = window_for(16_000, 1);
        assert!(!meter.push_samples(&tone(0.03, window / 3), 0.0));
        assert!(meter.push_samples(&tone(0.03, window), 0.0));
        assert!(meter.push_samples(&tone(0.03, window + window / 6), 0.0));
        assert_eq!(meter.levels().len(), 2);
        assert!(meter.lead_at(0.0).is_some());
    }

    #[test]
    fn the_window_follows_the_stream_format() {
        assert_eq!(window_for(16_000, 1), 1_280);
        assert_eq!(window_for(48_000, 2), 7_680);
        assert_eq!(window_for(0, 0), 1);
    }

    #[test]
    fn levels_rise_fast_and_fall_slowly() {
        let up = smooth(0.0, 1.0);
        assert!(up >= 0.85);
        let down = smooth(1.0, 0.0);
        assert!(down >= 0.65, "{down}");
        assert!(smooth(down, 0.0) < down);
    }

    #[test]
    fn background_noise_reads_as_silence() {
        let mut meter = SpeechLevels::new();
        meter.push_samples(&tone(0.001, window_for(16_000, 1)), 0.0);
        assert_eq!(meter.levels().next(), Some(0.0));
    }

    #[test]
    fn level_maps_decibels_to_the_unit_range() {
        assert_eq!(level_of_rms(0.0), 0.0);
        assert_eq!(level_of_rms(1.0), 1.0);
        assert!((level_of_rms(0.1) - 0.6).abs() < 0.01);
    }

    #[test]
    fn history_is_bounded_and_reset_forgets_it() {
        let mut meter = SpeechLevels::new();
        meter.push_samples(
            &tone(0.25, window_for(16_000, 1) * (LEVEL_HISTORY + 10)),
            0.0,
        );
        assert_eq!(meter.levels().len(), LEVEL_HISTORY);
        assert_eq!(meter.recorded(), LEVEL_HISTORY as u64 + 10);
        meter.reset();
        assert_eq!(meter.levels().len(), 0);
        assert_eq!(meter.lead_at(1.0), None);
        assert_eq!(meter.level(), 0.0);
    }

    #[test]
    fn levels_from_the_app_are_smoothed_too() {
        let mut meter = SpeechLevels::new();
        meter.push_level(1.0, 0.0);
        assert!((meter.level() - ATTACK).abs() < 1e-6);
        meter.push_level(0.03, 0.08);
        assert!(meter.level() < ATTACK && meter.level() > 0.5);
    }

    #[test]
    fn the_playhead_moves_at_an_even_pace_between_levels() {
        let mut meter = SpeechLevels::new();
        meter.push_level(0.5, 10.0);
        let lead = |ms: f64| {
            meter
                .lead_at(10.0 + ms / 1_000.0)
                .expect("a level was pushed")
        };
        assert!((lead(0.0) - 1.75).abs() < 1e-3, "{}", lead(0.0));
        assert!((lead(40.0) - 1.25).abs() < 1e-3, "{}", lead(40.0));
        assert!((lead(80.0) - 0.75).abs() < 1e-3, "{}", lead(80.0));
        assert_eq!(lead(1_000.0), 0.0);
    }

    #[test]
    fn uneven_arrivals_do_not_jerk_the_playhead() {
        let mut meter = SpeechLevels::new();
        meter.push_level(0.5, 0.0);
        let before = meter.lead_at(0.06).expect("a level was pushed");
        meter.push_level(0.5, 0.06);
        let after = meter.lead_at(0.06).expect("a level was pushed");
        assert!((after - before - 1.0).abs() < 0.05, "{before} to {after}");
    }

    #[test]
    fn the_playhead_settles_on_the_pace_levels_arrive_at() {
        for interval in [0.072, 0.092] {
            let mut meter = SpeechLevels::new();
            for index in 0..300 {
                meter.push_level(0.5, f64::from(index) * interval);
            }
            let last = 299.0 * interval;
            let at_arrival = meter.lead_at(last).expect("a level was pushed");
            let between = meter
                .lead_at(last + interval / 2.0)
                .expect("a level was pushed");
            assert!((at_arrival - 1.75).abs() < 0.1, "{interval}: {at_arrival}");
            assert!((between - 1.25).abs() < 0.1, "{interval}: {between}");
        }
    }

    #[test]
    fn the_bars_are_dots_before_any_audio() {
        assert_eq!(bar_heights(&[], 0, None), [0.0; BARS]);
        assert_eq!(bar_heights(&[0.5], 1, None), [0.0; BARS]);
    }

    #[test]
    fn the_bars_follow_a_loud_voice_fullest_in_the_middle() {
        assert_eq!(bar_heights(&[1.0; 8], 8, Some(0.0)), WEIGHTS);
    }

    #[test]
    fn the_bars_rise_one_after_another() {
        let heights = bar_heights(&[0.0, 0.0, 0.0, 1.0], 4, Some(0.0));
        assert!(heights[1] > 0.9);
        assert!(heights[0] < heights[1]);
        assert!(heights[3] < heights[2]);
    }

    #[test]
    fn the_bars_breathe_in_silence_but_stay_low() {
        let silence = [0.0; 8];
        let early = bar_heights(&silence, 8, Some(0.0));
        let later = bar_heights(&silence, 12, Some(0.0));
        assert_ne!(early, later);
        assert!(early.iter().chain(&later).all(|height| *height <= BREATH));
    }

    #[test]
    fn indicator_bars_sit_around_the_centre_and_grow_from_the_middle() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), Vec2::splat(24.0));
        let rects = indicator_rects(rect, &[0.0, 1.0, 0.5, 0.0]);
        let left = rects[0].left();
        let right = rects[3].right();
        assert!((left + right - 24.0).abs() < 1e-4);
        assert!(rects.iter().all(|r| (r.center().y - 12.0).abs() < 1e-4));
        assert!((rects[1].height() - 24.0 * HEIGHT_RATIO).abs() < 1e-4);
        assert!((rects[0].height() - rects[0].width()).abs() < 1e-4);
    }

    #[test]
    fn a_short_history_grows_from_the_trailing_edge() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(98.0, 20.0));
        let rects = wave_rects(rect, &[0.2, 0.9], 0.0, 2.0, 5.0);
        assert_eq!(rects.len(), 2);
        assert_eq!(rects[0].right(), rect.right());
        assert_eq!(rects[0].height(), 18.0);
        assert_eq!(rects[1].right(), rect.right() - 7.0);
        assert_eq!(rects[1].height(), 4.0);
    }

    #[test]
    fn a_long_history_fills_the_width() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(96.0, 20.0));
        let rects = wave_rects(rect, &[0.0; 64], 0.0, 2.0, 5.0);
        assert_eq!(rects.len(), 14);
        assert!(rects.iter().all(|r| r.left() >= rect.left() - 0.5));
        assert!(rects.iter().all(|r| r.height() == 2.0));
    }

    #[test]
    fn a_trailing_playhead_shifts_the_bars_right() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(96.0, 20.0));
        let still = wave_rects(rect, &[0.5; 64], 0.0, 2.0, 5.0);
        let moving = wave_rects(rect, &[0.5; 64], -0.5, 2.0, 5.0);
        // Half a pitch to the right: the newest bar waits past the edge
        // until the playhead reaches it.
        assert_eq!(still[0].right(), 96.0);
        assert_eq!(moving[0].right(), 92.5);
    }

    #[test]
    fn status_toggles_like_gpui_kit() {
        use SpeechStatus as S;
        assert_eq!(S::Idle.toggled(), S::Connecting);
        assert_eq!(S::Connecting.toggled(), S::Stopping);
        assert_eq!(S::Recording.toggled(), S::Stopping);
        assert_eq!(S::Stopping.toggled(), S::Stopping);
        assert!(S::Recording.is_capturing() && S::Connecting.is_capturing());
        assert!(!S::Stopping.is_capturing() && S::Stopping.is_active());
        assert!(!S::Idle.is_active());
    }

    #[test]
    fn the_button_shows_bars_while_listening_and_stop_under_the_pointer() {
        use SpeechStatus as S;
        assert_eq!(face(S::Idle, false, false), Face::Microphone);
        assert_eq!(face(S::Idle, true, true), Face::Microphone);
        assert_eq!(face(S::Recording, false, false), Face::Indicator);
        assert_eq!(face(S::Connecting, false, false), Face::Indicator);
        assert_eq!(face(S::Recording, true, false), Face::Stop);
        assert_eq!(face(S::Recording, false, true), Face::Stop);
        assert_eq!(face(S::Stopping, false, false), Face::Stop);
    }

    #[test]
    fn the_button_is_named_for_what_a_press_does() {
        use SpeechStatus as S;
        assert_eq!(button_label(S::Idle, true), "Dictate");
        assert_eq!(button_label(S::Idle, false), "Dictation unavailable");
        assert_eq!(button_label(S::Recording, false), "Stop dictation");
        assert_eq!(button_label(S::Stopping, true), "Dictate");
    }

    #[test]
    fn peaks_follow_the_loudness_relative_to_the_loudest() {
        let mut samples = tone(0.1, 100);
        samples.extend(tone(0.5, 100));
        let peaks = waveform_peaks(&samples, 2);
        assert_eq!(peaks.len(), 2);
        assert!((peaks[1] - 1.0).abs() < 1e-6);
        assert!((peaks[0] - 0.2).abs() < 1e-4);
        assert_eq!(waveform_peaks(&[], 3), vec![0.0; 3]);
        assert_eq!(waveform_peaks(&[0.0; 10], 4), vec![0.0; 4]);
        assert!(waveform_peaks(&samples, 0).is_empty());
        // Fewer samples than bars pads with silence.
        assert_eq!(waveform_peaks(&[0.5, 0.5], 4).len(), 4);
    }

    #[test]
    fn peaks_are_resampled_evenly_to_the_bars_drawn() {
        assert_eq!(resample(&[0.1, 0.9], 4), vec![0.1, 0.1, 0.9, 0.9]);
        assert_eq!(resample(&[0.1, 0.5, 0.9, 0.3], 2), vec![0.1, 0.9]);
        assert_eq!(resample(&[], 2), vec![0.0, 0.0]);
        assert_eq!(resample(&[2.0], 1), vec![1.0]);
    }

    #[test]
    fn keys_step_and_jump_the_playback_position() {
        assert_eq!(scrub_key(0.5, Key::ArrowRight), Some(0.55));
        assert_eq!(scrub_key(0.02, Key::ArrowLeft), Some(0.0));
        assert_eq!(scrub_key(0.98, Key::ArrowUp), Some(1.0));
        assert_eq!(scrub_key(0.4, Key::Home), Some(0.0));
        assert_eq!(scrub_key(0.4, Key::End), Some(1.0));
        assert_eq!(scrub_key(0.4, Key::A), None);
    }

    #[test]
    fn a_click_seeks_to_the_pointer() {
        let rect = Rect::from_min_size(pos2(10.0, 0.0), vec2(100.0, 30.0));
        assert_eq!(scrub_fraction(rect, 60.0), 0.5);
        assert_eq!(scrub_fraction(rect, 0.0), 0.0);
        assert_eq!(scrub_fraction(rect, 500.0), 1.0);
        let empty = Rect::from_min_size(pos2(10.0, 0.0), vec2(0.0, 30.0));
        assert_eq!(scrub_fraction(empty, 10.0), 0.0);
    }

    #[test]
    fn the_widgets_take_their_sizes() {
        let levels = SpeechLevels::new();
        let mut position = 0.25;
        let mut sizes = Vec::new();
        crate::test_ui(|ui| {
            sizes.push(
                ui.add(SpeechButton::new(SpeechStatus::Recording, &levels).small())
                    .rect
                    .size(),
            );
            sizes.push(ui.add(SpeechIndicator::new(&levels)).rect.size());
            sizes.push(
                ui.add(SpeechWaveform::new(&levels).size(Size::XSmall).width(48.0))
                    .rect
                    .size(),
            );
            sizes.push(ui.add(SpeechWaveform::new(&levels)).rect.size());
            sizes.push(
                ui.add(AudioWaveform::new(&[0.5, 1.0], &mut position).width(120.0))
                    .rect
                    .size(),
            );
        });
        assert_eq!(
            sizes,
            vec![
                vec2(32.0, 32.0),
                vec2(36.0, 36.0),
                vec2(48.0, 12.0),
                vec2(96.0, 20.0),
                vec2(120.0, 30.0),
            ]
        );
        assert_eq!(position, 0.25);
    }

    #[test]
    fn the_capturing_widgets_still_with_reduced_motion() {
        let mut levels = SpeechLevels::new();
        levels.push_level(0.5, 0.0);
        let still = crate::spinner::repaint_delay(true, |ui| {
            ui.add(SpeechButton::new(SpeechStatus::Recording, &levels));
            ui.add(SpeechWaveform::new(&levels).capturing(true));
        });
        assert_eq!(still, std::time::Duration::MAX);
        let moving = crate::spinner::repaint_delay(false, |ui| {
            ui.add(SpeechWaveform::new(&levels).capturing(true));
        });
        assert!(moving < std::time::Duration::from_secs(1));
    }
}
