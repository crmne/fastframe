//! Sliders in the shadcn look: a thin rounded bar filled up to a round
//! thumb, horizontal or vertical, with one value or a range.

use std::borrow::Cow;
use std::ops::RangeInclusive;

use egui::emath::GuiRounding as _;
use egui::{
    Color32, CornerRadius, EventFilter, Key, Pos2, Rect, Response, Sense, Stroke, Ui, WidgetInfo,
    pos2, vec2,
};

use crate::color::with_opacity;
use crate::{Tokens, tokens};

/// What a slider is bound to.
enum Value<'a> {
    /// One value.
    Single(&'a mut f32),
    /// A start and an end, start never past end.
    Range(&'a mut [f32; 2]),
}

/// A slider bound to an `f32`, or to a `[start, end]` range.
///
/// Pressing anywhere on the bar moves the nearest thumb there, and
/// dragging moves it on. While it has focus, the arrow keys move a step
/// (the range's end thumb, for a range), Page Up and Page Down ten steps,
/// and Home and End to the ends. The response is changed whenever the value
/// moves; [`Slider::committed`] tells a finished gesture from one still
/// under way, for work too costly to redo on every step of a drag.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::Slider;
///
/// let mut volume = 75.0;
/// let response = ui.add(Slider::new(&mut volume, 0.0..=100.0).step(1.0).label("Volume"));
/// if Slider::committed(&response) {
///     // save the volume
/// }
///
/// let mut price = [12.0, 45.0];
/// ui.add(Slider::range(&mut price, 0.0..=100.0).step(1.0));
/// # }
/// ```
#[must_use = "add it with `ui.add(slider)`"]
pub struct Slider<'a> {
    value: Value<'a>,
    bounds: RangeInclusive<f32>,
    step: Option<f32>,
    stops: Vec<f32>,
    vertical: bool,
    reverse: bool,
    logarithmic: bool,
    length: Option<f32>,
    bar_color: Option<Color32>,
    thumb_color: Option<Color32>,
    label: Cow<'a, str>,
    disabled: bool,
    thumb_on_hover: bool,
}

impl<'a> std::fmt::Debug for Slider<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Slider").finish_non_exhaustive()
    }
}

/// The width of the ring round a hovered, pressed or focused thumb.
const RING: f32 = 3.0;
/// The length of a vertical slider unless set, in points.
const VERTICAL_LENGTH: f32 = 120.0;
/// Steps Page Up and Page Down move.
const PAGE_STEPS: i32 = 10;

impl<'a> Slider<'a> {
    /// A horizontal slider for one value inside `bounds`, as wide as the
    /// space it is given.
    pub fn new(value: &'a mut f32, bounds: RangeInclusive<f32>) -> Self {
        Self::with_value(Value::Single(value), bounds)
    }

    /// A slider with two thumbs, for a `[start, end]` range inside
    /// `bounds`. The thumbs never pass each other.
    pub fn range(value: &'a mut [f32; 2], bounds: RangeInclusive<f32>) -> Self {
        Self::with_value(Value::Range(value), bounds)
    }

    fn with_value(value: Value<'a>, bounds: RangeInclusive<f32>) -> Self {
        Self {
            value,
            bounds,
            step: None,
            stops: Vec::new(),
            vertical: false,
            reverse: false,
            logarithmic: false,
            length: None,
            bar_color: None,
            thumb_color: None,
            label: Cow::Borrowed(""),
            disabled: false,
            thumb_on_hover: false,
        }
    }

    /// Snaps the value to multiples of `step` counted from the minimum,
    /// and moves that far per arrow key. Without a step the value is
    /// continuous and a key moves a hundredth of the range.
    pub fn step(mut self, step: f32) -> Self {
        self.step = (step > 0.0 && step.is_finite()).then_some(step);
        self
    }

    /// Snaps the value to the nearest of these stops, and moves one stop
    /// per arrow key, for a detent dial over a few fixed values. Overrides
    /// [`Slider::step`].
    pub fn stops(mut self, stops: impl Into<Vec<f32>>) -> Self {
        let mut stops: Vec<f32> = stops
            .into()
            .into_iter()
            .filter(|stop| stop.is_finite())
            .collect();
        stops.sort_by(f32::total_cmp);
        stops.dedup();
        self.stops = stops;
        self
    }

    /// Runs the slider bottom to top, 120 points tall unless
    /// [`Slider::length`] says otherwise, when `vertical`.
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    /// Fills from the thumb to the maximum instead, to show what remains.
    /// Has no effect on a range.
    pub fn reverse(mut self, reverse: bool) -> Self {
        self.reverse = reverse;
        self
    }

    /// Spreads the values logarithmically, giving small values as much of
    /// the bar as large ones: for volume, frequency or zoom. Needs a
    /// minimum above zero, or the slider stays linear.
    pub fn logarithmic(mut self) -> Self {
        self.logarithmic = true;
        self
    }

    /// The slider's length along its bar, in points.
    pub fn length(mut self, length: f32) -> Self {
        self.length = Some(length);
        self
    }

    /// The bar's colour, in place of the theme's `slider_bar`.
    pub fn bar_color(mut self, color: Color32) -> Self {
        self.bar_color = Some(color);
        self
    }

    /// The thumb's colour, in place of the theme's `slider_thumb`.
    pub fn thumb_color(mut self, color: Color32) -> Self {
        self.thumb_color = Some(color);
        self
    }

    /// The name assistive technology announces for the slider.
    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = label.into();
        self
    }

    /// Shows the thumb only while the pointer is over the slider, it is
    /// dragged or it has the keyboard, growing out of the bar's end of the
    /// fill: a bare bar the rest of the time, as a media player's progress
    /// bar is (Apple Music's, Spotify's). Pressing anywhere on the bar
    /// still seeks there.
    pub fn thumb_on_hover(mut self, thumb_on_hover: bool) -> Self {
        self.thumb_on_hover = thumb_on_hover;
        self
    }

    /// Hides the thumbs and ignores the pointer and keys, keeping the
    /// value visible.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the change in `response` finishes a gesture: a drag or a
    /// press let go of, or a key or assistive technology step. `false`
    /// while the pointer is still held down.
    #[must_use]
    pub fn committed(response: &Response) -> bool {
        response.drag_stopped()
            || response.clicked()
            || (response.changed() && !response.is_pointer_button_down_on())
    }
}

/// How values spread along the bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Scale {
    pub(crate) min: f32,
    pub(crate) max: f32,
    pub(crate) logarithmic: bool,
}

impl Scale {
    fn new(bounds: &RangeInclusive<f32>, logarithmic: bool) -> Self {
        let (min, max) = (*bounds.start(), *bounds.end());
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
        Self {
            min,
            max,
            logarithmic: logarithmic && min > 0.0,
        }
    }

    /// Where `value` sits along the bar, from 0 at the minimum to 1.
    pub(crate) fn fraction(self, value: f32) -> f32 {
        let value = value.clamp(self.min, self.max);
        if self.max <= self.min {
            return 0.0;
        }
        if self.logarithmic {
            ((value / self.min).ln() / (self.max / self.min).ln()).clamp(0.0, 1.0)
        } else {
            (value - self.min) / (self.max - self.min)
        }
    }

    /// The value at `fraction` of the way along the bar.
    pub(crate) fn value(self, fraction: f32) -> f32 {
        let fraction = fraction.clamp(0.0, 1.0);
        if self.logarithmic {
            (self.min * (self.max / self.min).powf(fraction)).clamp(self.min, self.max)
        } else {
            self.min + (self.max - self.min) * fraction
        }
    }
}

/// `value` on the nearest stop, or on the nearest step counted from the
/// minimum, inside the bounds.
pub(crate) fn snap(value: f32, scale: Scale, step: Option<f32>, stops: &[f32]) -> f32 {
    if !value.is_finite() {
        return scale.min;
    }
    if !stops.is_empty() {
        return stops
            .iter()
            .copied()
            .min_by(|a, b| (a - value).abs().total_cmp(&(b - value).abs()))
            .unwrap_or(value)
            .clamp(scale.min, scale.max);
    }
    let value = match step {
        Some(step) => scale.min + ((value - scale.min) / step).round() * step,
        None => value,
    };
    value.clamp(scale.min, scale.max)
}

/// A key's move: some steps either way, or to an end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyMove {
    Steps(i32),
    Home,
    End,
}

/// The value after a key's move from `value`.
pub(crate) fn key_value(
    value: f32,
    scale: Scale,
    step: Option<f32>,
    stops: &[f32],
    key: KeyMove,
) -> f32 {
    let steps = match key {
        KeyMove::Home => return stops.first().copied().unwrap_or(scale.min).max(scale.min),
        KeyMove::End => return stops.last().copied().unwrap_or(scale.max).min(scale.max),
        KeyMove::Steps(steps) => steps,
    };
    if !stops.is_empty() {
        let nearest = snap(value, scale, None, stops);
        let index = stops.iter().position(|stop| *stop == nearest).unwrap_or(0) as i32;
        let index = (index + steps).clamp(0, stops.len() as i32 - 1);
        return stops[index as usize].clamp(scale.min, scale.max);
    }
    let step = step.unwrap_or((scale.max - scale.min) / 100.0);
    snap(
        value + step * steps as f32,
        scale,
        Some(step).filter(|step| *step > 0.0),
        &[],
    )
}

/// The key moves pressed this frame, in order.
fn key_moves(ui: &Ui) -> Vec<KeyMove> {
    ui.input(|input| {
        let mut moves = Vec::new();
        let count = |key| input.num_presses(key) as i32;
        let steps = count(Key::ArrowRight) + count(Key::ArrowUp)
            - count(Key::ArrowLeft)
            - count(Key::ArrowDown)
            + PAGE_STEPS * (count(Key::PageUp) - count(Key::PageDown));
        if input.key_pressed(Key::Home) {
            moves.push(KeyMove::Home);
        }
        if input.key_pressed(Key::End) {
            moves.push(KeyMove::End);
        }
        if steps != 0 {
            moves.push(KeyMove::Steps(steps));
        }
        moves
    })
}

/// The colours a slider draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Look {
    pub(crate) track: Color32,
    pub(crate) fill: Color32,
    pub(crate) thumb_edge: Color32,
    pub(crate) thumb: Color32,
    pub(crate) ring: Color32,
}

/// The colours of a slider: the bar's colour at a fifth for the track
/// (two fifths while pressed), in full for the fill, and at half for the
/// thumb's edge.
pub(crate) fn look(
    theme: &Tokens,
    bar: Option<Color32>,
    thumb: Option<Color32>,
    pressed: bool,
) -> Look {
    let bar = bar.unwrap_or(theme.controls.slider_bar);
    Look {
        track: with_opacity(bar, if pressed { 0.4 } else { 0.2 }),
        fill: bar,
        thumb_edge: with_opacity(bar, 0.5),
        thumb: thumb.unwrap_or(theme.controls.slider_thumb),
        ring: with_opacity(theme.ring, 0.5),
    }
}

/// The filled part of the bar, as fractions along it.
pub(crate) fn fill_span(start: f32, end: f32, range: bool, reverse: bool) -> (f32, f32) {
    if range {
        (start, end)
    } else if reverse {
        (end, 1.0)
    } else {
        (0.0, end)
    }
}

/// Whether a press at `fraction` grabs a range's start thumb: it is nearer
/// the start than the end.
pub(crate) fn grabs_start(fraction: f32, start: f32, end: f32) -> bool {
    fraction < start + (end - start) / 2.0
}

impl egui::Widget for Slider<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        // The track's thickness across the bar (24 points by default), the
        // bar's and the thumb's diameter, from the look's slider metrics.
        let crate::metrics::SliderMetrics {
            track,
            bar: thickness,
            thumb,
        } = theme.shape.metrics.slider;
        let scale = Scale::new(&self.bounds, self.logarithmic);
        let enabled = ui.is_enabled() && !self.disabled;
        let is_range = matches!(self.value, Value::Range(_));
        let length = self.length.unwrap_or_else(|| {
            if self.vertical {
                VERTICAL_LENGTH
            } else if ui.available_width().is_finite() {
                ui.available_width()
            } else {
                ui.spacing().slider_width
            }
        });
        let size = if self.vertical {
            vec2(track, length)
        } else {
            vec2(length, track)
        };
        let sense = if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(size, sense);
        let id = response.id;
        let ppp = ui.pixels_per_point();
        let bar = if self.vertical {
            Rect::from_center_size(rect.center(), vec2(thickness, rect.height()))
        } else {
            Rect::from_center_size(rect.center(), vec2(rect.width(), thickness))
        }
        .round_to_pixels(ppp);
        let fraction_at = |pos: Pos2| {
            if self.vertical {
                (bar.bottom() - pos.y) / bar.height().max(1.0)
            } else {
                (pos.x - bar.left()) / bar.width().max(1.0)
            }
        };
        let point_at = |fraction: f32| {
            if self.vertical {
                pos2(bar.center().x, bar.bottom() - fraction * bar.height())
            } else {
                pos2(bar.left() + fraction * bar.width(), bar.center().y)
            }
        };

        let (mut start, mut end) = match &self.value {
            Value::Single(value) => (scale.min, **value),
            Value::Range(value) => (value[0], value[1]),
        };
        let before = (start, end);
        let snap_value = |value: f32| snap(value, scale, self.step, &self.stops);
        let grab_id = id.with("grabs_start");

        if enabled {
            if let Some(pos) = response.interact_pointer_pos() {
                let fraction = fraction_at(pos).clamp(0.0, 1.0);
                let start_thumb = is_range
                    && ui.memory_mut(|memory| {
                        *memory.data.get_temp_mut_or_insert_with(grab_id, || {
                            grabs_start(fraction, scale.fraction(start), scale.fraction(end))
                        })
                    });
                let value = snap_value(scale.value(fraction));
                if start_thumb {
                    start = value.min(end);
                } else {
                    end = if is_range { value.max(start) } else { value };
                }
                if response.drag_started() || response.is_pointer_button_down_on() {
                    response.request_focus();
                }
            } else {
                ui.memory_mut(|memory| memory.data.remove::<bool>(grab_id));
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
                for key in key_moves(ui) {
                    end = key_value(end, scale, self.step, &self.stops, key);
                }
            }

            let (increments, decrements, set) = ui.input(|input| {
                use egui::accesskit::{Action, ActionData};
                let set = input
                    .accesskit_action_requests(id, Action::SetValue)
                    .filter_map(|request| match request.data {
                        Some(ActionData::NumericValue(value)) => Some(value as f32),
                        _ => None,
                    })
                    .last();
                (
                    input.num_accesskit_action_requests(id, Action::Increment) as i32,
                    input.num_accesskit_action_requests(id, Action::Decrement) as i32,
                    set,
                )
            });
            if increments != decrements {
                end = key_value(
                    end,
                    scale,
                    self.step,
                    &self.stops,
                    KeyMove::Steps(increments - decrements),
                );
            }
            if let Some(value) = set {
                end = snap_value(value);
            }
            if is_range {
                end = end.max(start);
            }
        }

        if (start, end) != before {
            match self.value {
                Value::Single(value) => *value = end,
                Value::Range(value) => *value = [start, end],
            }
            response.mark_changed();
        }

        let label = self.label.clone();
        response.widget_info(|| WidgetInfo::slider(enabled, f64::from(end), &label));
        let step = if self.stops.is_empty() {
            self.step
        } else {
            None
        };
        ui.ctx().accesskit_node_builder(id, |node| {
            use egui::accesskit::Action;
            node.set_min_numeric_value(f64::from(scale.min));
            node.set_max_numeric_value(f64::from(scale.max));
            if let Some(step) = step {
                node.set_numeric_value_step(f64::from(step));
            }
            if enabled {
                node.add_action(Action::SetValue);
                if end < scale.max {
                    node.add_action(Action::Increment);
                }
                if end > if is_range { start } else { scale.min } {
                    node.add_action(Action::Decrement);
                }
            }
        });

        if !ui.is_rect_visible(rect.expand(thumb)) {
            return response;
        }
        let pressed = response.is_pointer_button_down_on();
        let look = look(&theme, self.bar_color, self.thumb_color, pressed);
        let painter = ui.painter();
        let radius = if theme.shape.radius > 0.0 {
            thickness / 2.0
        } else {
            0.0
        };
        painter.rect_filled(bar, CornerRadius::from(radius), look.track);
        let (from, to) = fill_span(
            scale.fraction(start),
            scale.fraction(end),
            is_range,
            self.reverse,
        );
        let fill = Rect::from_two_pos(point_at(from), point_at(to)).expand2(if self.vertical {
            vec2(thickness / 2.0, 0.0)
        } else {
            vec2(0.0, thickness / 2.0)
        });
        if to > from {
            painter.rect_filled(
                fill.round_to_pixels(ppp),
                CornerRadius::from(radius),
                look.fill,
            );
        }

        // How much of the thumb shows: all of it unless it waits for the
        // pointer or the keyboard.
        let shown = if self.thumb_on_hover {
            ui.ctx().animate_bool_responsive(
                id.with("thumb shown"),
                response.hovered() || pressed || response.has_focus(),
            )
        } else {
            1.0
        };
        if enabled && shown > 0.0 {
            let thumb = thumb * shown;
            let hover = response.hover_pos();
            let grabbing_start = ui.memory(|memory| memory.data.get_temp::<bool>(grab_id));
            let thumbs: &[(bool, f32)] = if is_range {
                &[(true, start), (false, end)]
            } else {
                &[(false, end)]
            };
            for &(is_start, value) in thumbs {
                let center = point_at(scale.fraction(value)).round_to_pixels(ppp);
                let hovered = hover.is_some_and(|pos| pos.distance(center) <= thumb / 2.0);
                let held = pressed && grabbing_start.unwrap_or(false) == is_start;
                // The keys move the end thumb, so it carries the focus ring.
                let focused = response.has_focus() && !is_start;
                let ring = ui.ctx().animate_bool_responsive(
                    id.with(("ring", is_start)),
                    hovered || held || focused,
                );
                paint_thumb(painter, center, thumb, &look, ring, &theme);
            }
        }
        response
    }
}

/// Paints a thumb `thumb` points across: a ring growing out from it by
/// `ring` of [`RING`], the look's raised shadow when it has one, a
/// half-strength edge, and the thumb's colour inside.
fn paint_thumb(
    painter: &egui::Painter,
    center: Pos2,
    thumb: f32,
    look: &Look,
    ring: f32,
    theme: &crate::Tokens,
) {
    if ring > 0.0 {
        let width = RING * ring;
        painter.circle_stroke(
            center,
            thumb / 2.0 + width / 2.0,
            Stroke::new(width, with_opacity(look.ring, ring)),
        );
    }
    let raised = theme.shadows().raised;
    if raised != egui::Shadow::NONE {
        let rect = Rect::from_center_size(center, egui::Vec2::splat(thumb));
        painter.add(raised.as_shape(rect, egui::CornerRadius::from(thumb / 2.0)));
    }
    painter.circle_filled(center, thumb / 2.0, look.thumb_edge);
    painter.circle_filled(center, thumb / 2.0 - 1.0, look.thumb);
}

/// The id the range thumb being dragged is kept under, for tests.
#[cfg(test)]
fn grab_id(id: egui::Id) -> egui::Id {
    id.with("grabs_start")
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINEAR: Scale = Scale {
        min: 0.0,
        max: 100.0,
        logarithmic: false,
    };

    #[test]
    fn the_track_is_the_bar_colour_at_a_fifth() {
        let theme = Tokens::light();
        let resting = look(&theme, None, None, false);
        assert_eq!(resting.track, with_opacity(theme.controls.slider_bar, 0.2));
        assert_eq!(resting.fill, theme.controls.slider_bar);
        assert_eq!(resting.thumb, theme.controls.slider_thumb);
        assert_eq!(
            resting.thumb_edge,
            with_opacity(theme.controls.slider_bar, 0.5)
        );
        assert_eq!(
            look(&theme, None, None, true).track,
            with_opacity(theme.controls.slider_bar, 0.4)
        );
    }

    #[test]
    fn custom_colours_replace_the_bar_and_thumb() {
        let theme = Tokens::dark();
        let custom = look(&theme, Some(Color32::RED), Some(Color32::BLUE), false);
        assert_eq!(custom.fill, Color32::RED);
        assert_eq!(custom.thumb, Color32::BLUE);
    }

    #[test]
    fn values_snap_to_steps_from_the_minimum() {
        let scale = Scale::new(&(-255.0..=255.0), false);
        assert_eq!(snap(80.0, scale, Some(15.0), &[]), 75.0);
        assert_eq!(snap(1000.0, scale, Some(15.0), &[]), 255.0);
        assert_eq!(snap(-1000.0, scale, None, &[]), -255.0);
        assert_eq!(snap(f32::NAN, scale, None, &[]), -255.0);
    }

    #[test]
    fn values_snap_to_the_nearest_stop() {
        let stops = [0.0, 25.0, 60.0, 100.0];
        assert_eq!(snap(40.0, LINEAR, None, &stops), 25.0);
        assert_eq!(snap(45.0, LINEAR, Some(1.0), &stops), 60.0);
    }

    #[test]
    fn keys_move_a_step_a_page_or_to_the_ends() {
        assert_eq!(
            key_value(50.0, LINEAR, Some(5.0), &[], KeyMove::Steps(1)),
            55.0
        );
        assert_eq!(
            key_value(50.0, LINEAR, Some(5.0), &[], KeyMove::Steps(-10)),
            0.0
        );
        assert_eq!(key_value(50.0, LINEAR, None, &[], KeyMove::Steps(1)), 51.0);
        assert_eq!(key_value(50.0, LINEAR, None, &[], KeyMove::Home), 0.0);
        assert_eq!(key_value(50.0, LINEAR, None, &[], KeyMove::End), 100.0);
        assert_eq!(
            key_value(99.0, LINEAR, Some(5.0), &[], KeyMove::Steps(PAGE_STEPS)),
            100.0
        );
    }

    #[test]
    fn keys_move_one_stop_at_a_time() {
        let stops = [0.0, 25.0, 60.0, 100.0];
        assert_eq!(
            key_value(25.0, LINEAR, None, &stops, KeyMove::Steps(1)),
            60.0
        );
        assert_eq!(
            key_value(25.0, LINEAR, None, &stops, KeyMove::Steps(-5)),
            0.0
        );
        assert_eq!(key_value(30.0, LINEAR, None, &stops, KeyMove::End), 100.0);
    }

    #[test]
    fn a_logarithmic_scale_spreads_orders_of_magnitude_evenly() {
        let scale = Scale::new(&(1.0..=1000.0), true);
        assert!((scale.value(1.0 / 3.0) - 10.0).abs() < 0.01);
        assert!((scale.fraction(100.0) - 2.0 / 3.0).abs() < 0.001);
        assert!(
            !Scale::new(&(0.0..=10.0), true).logarithmic,
            "needs a positive minimum"
        );
    }

    #[test]
    fn reversed_bounds_and_an_empty_range_stay_sane() {
        let scale = Scale::new(&(10.0..=0.0), false);
        assert_eq!((scale.min, scale.max), (0.0, 10.0));
        let empty = Scale::new(&(5.0..=5.0), false);
        assert_eq!(empty.fraction(5.0), 0.0);
    }

    #[test]
    fn the_fill_runs_from_the_start_the_thumb_or_between_thumbs() {
        assert_eq!(fill_span(0.0, 0.4, false, false), (0.0, 0.4));
        assert_eq!(fill_span(0.0, 0.4, false, true), (0.4, 1.0));
        assert_eq!(fill_span(0.2, 0.6, true, true), (0.2, 0.6));
    }

    #[test]
    fn a_press_grabs_the_nearer_range_thumb() {
        assert!(grabs_start(0.1, 0.2, 0.6));
        assert!(!grabs_start(0.5, 0.2, 0.6));
    }

    #[test]
    fn a_slider_takes_the_width_it_is_given() {
        let mut horizontal = Rect::NOTHING;
        let mut vertical = Rect::NOTHING;
        crate::test_ui(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width(200.0);
                let mut value = 5.0;
                horizontal = ui.add(Slider::new(&mut value, 0.0..=10.0)).rect;
                vertical = ui
                    .add(Slider::new(&mut value, 0.0..=10.0).vertical(true))
                    .rect;
            });
        });
        assert_eq!(horizontal.size(), vec2(200.0, 24.0));
        assert_eq!(vertical.size(), vec2(24.0, 120.0));
    }

    /// How many circles (a thumb's edge and face, its ring) a frame of a
    /// slider painted, with the pointer at `pointer`.
    fn circles(thumb_on_hover: bool, pointer: Option<Pos2>) -> usize {
        let ctx = egui::Context::default();
        ctx.global_style_mut(|style| style.animation_time = 0.0);
        let mut count = 0;
        for _ in 0..3 {
            let input = egui::RawInput {
                events: pointer.map(egui::Event::PointerMoved).into_iter().collect(),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let mut value = 0.4;
                ui.add(
                    Slider::new(&mut value, 0.0..=1.0)
                        .length(200.0)
                        .thumb_on_hover(thumb_on_hover),
                );
            });
            fn count_circles(shape: &egui::Shape) -> usize {
                match shape {
                    egui::Shape::Vec(shapes) => shapes.iter().map(count_circles).sum(),
                    egui::Shape::Circle(_) => 1,
                    _ => 0,
                }
            }
            count = output
                .shapes
                .iter()
                .map(|clipped| count_circles(&clipped.shape))
                .sum();
            output.textures_delta.clear();
        }
        count
    }

    #[test]
    fn a_thumb_on_hover_shows_only_under_the_pointer() {
        // The slider sits at the top left; its bar runs along y = 12.
        let over = Some(pos2(60.0, 12.0));
        let away = Some(pos2(600.0, 400.0));
        assert!(
            circles(false, away) > 0,
            "a plain slider always has its thumb"
        );
        assert_eq!(circles(true, away), 0, "no thumb away from the pointer");
        assert!(circles(true, over) > 0, "the thumb shows under the pointer");
    }

    #[test]
    fn no_grab_is_remembered_without_a_press() {
        let mut remembered = None;
        crate::test_ui(|ui| {
            let mut value = [2.0, 8.0];
            let response = ui.add(Slider::range(&mut value, 0.0..=10.0));
            remembered = ui.memory(|memory| memory.data.get_temp::<bool>(grab_id(response.id)));
        });
        assert_eq!(remembered, None);
    }
}
