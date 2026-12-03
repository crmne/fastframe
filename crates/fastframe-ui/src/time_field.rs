//! A time of day typed into segments (hours, minutes, optionally seconds
//! and AM/PM), as gpui-kit's `TimeField`.

use std::borrow::Cow;
use std::fmt;

use egui::{
    Align2, Color32, CornerRadius, Event, EventFilter, FocusDirection, FontId, Key, Painter, Rect,
    Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

use crate::checkbox::input_background;
use crate::color::with_opacity;
use crate::{Size, Tokens, paint, tokens};

/// A time of day, to the second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Time {
    hour: u8,
    minute: u8,
    second: u8,
}

impl Time {
    /// Midnight.
    pub const MIDNIGHT: Self = Self {
        hour: 0,
        minute: 0,
        second: 0,
    };

    /// The time, or `None` past 23:59:59.
    #[must_use]
    pub fn new(hour: u8, minute: u8, second: u8) -> Option<Self> {
        (hour < 24 && minute < 60 && second < 60).then_some(Self {
            hour,
            minute,
            second,
        })
    }

    /// The hour, from 0 to 23.
    #[must_use]
    pub fn hour(self) -> u8 {
        self.hour
    }

    /// The minute, from 0 to 59.
    #[must_use]
    pub fn minute(self) -> u8 {
        self.minute
    }

    /// The second, from 0 to 59.
    #[must_use]
    pub fn second(self) -> u8 {
        self.second
    }

    /// The time as text at `precision` on `cycle`: `09:30`, `09:30:15`,
    /// `09:30 AM`.
    #[must_use]
    pub fn format(self, precision: TimePrecision, cycle: HourCycle) -> String {
        let hour = match cycle {
            HourCycle::H23 => self.hour,
            HourCycle::H12 => (self.hour + 11) % 12 + 1,
        };
        let mut text = format!("{hour:02}:{:02}", self.minute);
        if precision == TimePrecision::Second {
            text.push_str(&format!(":{:02}", self.second));
        }
        if cycle == HourCycle::H12 {
            text.push_str(if self.hour < 12 { " AM" } else { " PM" });
        }
        text
    }
}

impl fmt::Display for Time {
    /// `HH:MM:SS`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

/// The smallest unit a [`TimeField`] edits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimePrecision {
    /// Hours and minutes, such as `09:30`. The default.
    #[default]
    Minute,
    /// Hours, minutes and seconds, such as `09:30:15`.
    Second,
}

impl TimePrecision {
    /// `time` without the parts finer than this precision.
    #[must_use]
    pub fn truncate(self, time: Time) -> Time {
        match self {
            Self::Minute => Time { second: 0, ..time },
            Self::Second => time,
        }
    }
}

/// How a [`TimeField`] counts the hours of a day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HourCycle {
    /// A 24-hour clock from `00` to `23`. The default.
    #[default]
    H23,
    /// A 12-hour clock from `12` to `11`, with an AM/PM segment.
    H12,
}

/// One editable part of a [`TimeField`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Segment {
    Hour,
    Minute,
    Second,
    Period,
}

/// The editing rules, apart from egui so they test on their own: gpui-kit's
/// `SegmentEditor`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Editor {
    pub(crate) time: Time,
    pub(crate) precision: TimePrecision,
    pub(crate) cycle: HourCycle,
    pub(crate) segment: Segment,
    /// The first digit typed into the segment, awaiting a second.
    pub(crate) pending: Option<u8>,
}

impl Editor {
    /// The segments shown, in reading order.
    pub(crate) fn segments(&self) -> &'static [Segment] {
        use Segment::*;
        match (self.precision, self.cycle) {
            (TimePrecision::Minute, HourCycle::H23) => &[Hour, Minute],
            (TimePrecision::Second, HourCycle::H23) => &[Hour, Minute, Second],
            (TimePrecision::Minute, HourCycle::H12) => &[Hour, Minute, Period],
            (TimePrecision::Second, HourCycle::H12) => &[Hour, Minute, Second, Period],
        }
    }

    /// The range a segment's shown value takes.
    fn bounds(&self, segment: Segment) -> (u8, u8) {
        match (segment, self.cycle) {
            (Segment::Hour, HourCycle::H23) => (0, 23),
            (Segment::Hour, HourCycle::H12) => (1, 12),
            (Segment::Minute | Segment::Second, _) => (0, 59),
            (Segment::Period, _) => (0, 1),
        }
    }

    /// A segment's shown value: the hour on the cycle, and 0 for AM or 1
    /// for PM.
    pub(crate) fn value(&self, segment: Segment) -> u8 {
        let hour = self.time.hour;
        match (segment, self.cycle) {
            (Segment::Hour, HourCycle::H23) => hour,
            (Segment::Hour, HourCycle::H12) => (hour + 11) % 12 + 1,
            (Segment::Minute, _) => self.time.minute,
            (Segment::Second, _) => self.time.second,
            (Segment::Period, _) => hour / 12,
        }
    }

    pub(crate) fn label(&self, segment: Segment) -> String {
        match segment {
            Segment::Period if self.value(segment) == 0 => "AM".to_owned(),
            Segment::Period => "PM".to_owned(),
            _ => format!("{:02}", self.value(segment)),
        }
    }

    fn with_value(&self, segment: Segment, value: u8) -> Time {
        let time = self.time;
        let pm = time.hour / 12 * 12;
        match (segment, self.cycle) {
            (Segment::Hour, HourCycle::H23) => Time {
                hour: value.min(23),
                ..time
            },
            // 12 AM is midnight and 12 PM is noon.
            (Segment::Hour, HourCycle::H12) => Time {
                hour: value % 12 + pm,
                ..time
            },
            (Segment::Period, _) => Time {
                hour: time.hour % 12 + value.min(1) * 12,
                ..time
            },
            (Segment::Minute, _) => Time {
                minute: value.min(59),
                ..time
            },
            (Segment::Second, _) => Time {
                second: value.min(59),
                ..time
            },
        }
    }

    fn replace(&mut self, value: u8) {
        self.time = self.with_value(self.segment, value);
    }

    /// Selects the segment `offset` along; `false` past either end.
    pub(crate) fn move_segment(&mut self, offset: isize) -> bool {
        let segments = self.segments();
        let index = segments
            .iter()
            .position(|s| *s == self.segment)
            .unwrap_or(0);
        match index
            .checked_add_signed(offset)
            .and_then(|i| segments.get(i))
        {
            Some(next) => {
                self.segment = *next;
                self.pending = None;
                true
            }
            None => false,
        }
    }

    /// Steps the segment by `delta`, wrapping within it, with no carry into
    /// the next unit.
    pub(crate) fn step(&mut self, delta: i32) {
        self.pending = None;
        let (min, max) = self.bounds(self.segment);
        let span = i32::from(max - min) + 1;
        let value = (i32::from(self.value(self.segment)) - i32::from(min) + delta).rem_euclid(span);
        self.replace(value as u8 + min);
    }

    /// Types a digit: a first digit waits for a second unless no second
    /// could follow, and a complete value moves to the next segment.
    pub(crate) fn digit(&mut self, digit: u8) {
        if self.segment == Segment::Period {
            return;
        }
        let (min, max) = self.bounds(self.segment);
        let (value, complete) = match self.pending.take() {
            Some(first) if (min..=max).contains(&(first * 10 + digit)) => {
                (first * 10 + digit, true)
            }
            _ => (digit, u16::from(digit) * 10 > u16::from(max)),
        };
        if !complete {
            self.pending = Some(digit);
        }
        self.replace(value);
        if complete {
            self.move_segment(1);
        }
    }

    /// Types `a` or `p` into the AM/PM segment.
    pub(crate) fn period(&mut self, pm: bool) {
        if self.segment == Segment::Period {
            self.replace(u8::from(pm));
        }
    }

    /// Resets the segment to zero, or 12 and AM on a 12-hour clock.
    pub(crate) fn clear(&mut self) {
        self.pending = None;
        self.replace(0);
    }
}

/// An input field's height for `size`: the look's control height, so a
/// field lines up with the buttons beside it.
pub(crate) fn field_height(theme: &Tokens, size: Size) -> f32 {
    theme.shape.controls.heights[size]
}

/// The text size inside an input field.
pub(crate) fn field_text_size(theme: &Tokens, size: Size) -> f32 {
    theme.shape.controls.text_sizes[size]
}

/// How an input field is drawn this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FieldState {
    pub(crate) focused: bool,
    pub(crate) disabled: bool,
    pub(crate) invalid: bool,
}

/// An input field's fill, border and text colours, as gpui-kit's
/// `input_style`.
pub(crate) fn field_look(theme: &Tokens, state: FieldState) -> (Color32, Color32, Color32) {
    let (background, foreground) = if state.disabled {
        (with_opacity(theme.input, 0.8), theme.muted_foreground)
    } else {
        (input_background(theme), theme.foreground)
    };
    let border = if state.invalid {
        theme.danger.background
    } else if state.focused && !state.disabled {
        theme.ring
    } else {
        theme.input
    };
    (background, border, foreground)
}

/// Paints an input field's box and, when focused, its ring.
pub(crate) fn paint_field(painter: &Painter, rect: Rect, theme: &Tokens, state: FieldState) {
    let (background, border, _) = field_look(theme, state);
    let opacity = if state.disabled { 0.5 } else { 1.0 };
    painter.rect(
        rect,
        CornerRadius::from(theme.shape.radius),
        with_opacity(background, opacity),
        Stroke::new(1.0, with_opacity(border, opacity)),
        StrokeKind::Inside,
    );
    if state.focused && !state.disabled {
        paint::focus_ring(painter, rect, theme.shape.radius, theme);
    }
}

/// What a time field remembers between frames.
#[derive(Clone, Copy, Debug, Default)]
struct Memory {
    segment: Option<Segment>,
    pending: Option<u8>,
}

/// A time of day typed into segments: hours and minutes, optionally
/// seconds, on a 24-hour clock or a 12-hour one with AM/PM.
///
/// The field is one Tab stop. Inside it one segment is selected: Up and
/// Down step it, wrapping without carrying into the next unit; Left,
/// Right, Tab and Shift+Tab move between segments (Tab leaves the field
/// from the last one); digits type two to a segment and move on once no
/// further digit fits; `a` and `p` set AM or PM; Backspace and Delete
/// reset the segment. The response is changed when the time changes.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{HourCycle, Time, TimeField, TimePrecision};
///
/// let mut alarm = Time::new(7, 30, 0).unwrap();
/// ui.add(TimeField::new(&mut alarm).hour_cycle(HourCycle::H12).label("Alarm"));
/// ui.add(TimeField::new(&mut alarm).precision(TimePrecision::Second).id_salt("precise"));
/// # }
/// ```
#[must_use = "add it with `ui.add(field)`"]
#[derive(Debug)]
pub struct TimeField<'a> {
    time: &'a mut Time,
    precision: TimePrecision,
    cycle: HourCycle,
    size: Size,
    disabled: bool,
    invalid: bool,
    label: Cow<'a, str>,
    id_salt: Option<egui::IdSalt>,
}

impl<'a> TimeField<'a> {
    /// A field editing `time` to the minute on a 24-hour clock.
    pub fn new(time: &'a mut Time) -> Self {
        Self {
            time,
            precision: TimePrecision::Minute,
            cycle: HourCycle::H23,
            size: Size::Medium,
            disabled: false,
            invalid: false,
            label: Cow::Borrowed(""),
            id_salt: None,
        }
    }

    /// Edits seconds as well with [`TimePrecision::Second`].
    pub fn precision(mut self, precision: TimePrecision) -> Self {
        self.precision = precision;
        self
    }

    /// A 12-hour clock with an AM/PM segment with [`HourCycle::H12`].
    pub fn hour_cycle(mut self, cycle: HourCycle) -> Self {
        self.cycle = cycle;
        self
    }

    /// The size.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Greys the field out and ignores the pointer and keys.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draws the border in the danger colour.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// The name assistive technology announces.
    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = label.into();
        self
    }

    /// Tells two fields bound to the same place apart.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }
}

/// The widest of `texts` in `font`.
fn widest(ui: &Ui, font: &FontId, texts: &[&str]) -> f32 {
    texts
        .iter()
        .map(|text| {
            ui.painter()
                .layout_no_wrap((*text).to_owned(), font.clone(), Color32::WHITE)
                .size()
                .x
        })
        .fold(0.0, f32::max)
}

impl egui::Widget for TimeField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        let enabled = ui.is_enabled() && !self.disabled;
        let font = FontId::proportional(field_text_size(&theme, self.size));
        let height = field_height(&theme, self.size);
        // Each segment as wide as its widest value, so the field never
        // shifts as digits change (gpui-kit's tabular figures).
        let digit_width = (0..10)
            .map(|d| widest(ui, &font, &[&format!("{d}{d}")]))
            .fold(0.0, f32::max)
            .ceil();
        let period_width = widest(ui, &font, &["AM", "PM"]).ceil();
        let colon_width = widest(ui, &font, &[":"]).ceil();
        let mut editor = Editor {
            time: self.precision.truncate(*self.time),
            precision: self.precision,
            cycle: self.cycle,
            segment: Segment::Hour,
            pending: None,
        };
        let segments = editor.segments();
        // px_1 round the segments, px_0p5 inside each, ml_1 before AM/PM.
        let segment_width = |segment: Segment| {
            4.0 + if segment == Segment::Period {
                period_width
            } else {
                digit_width
            }
        };
        let width = 8.0
            + segments.iter().map(|s| segment_width(*s)).sum::<f32>()
            + segments
                .iter()
                .skip(1)
                .map(|s| {
                    if *s == Segment::Period {
                        4.0
                    } else {
                        colon_width
                    }
                })
                .sum::<f32>();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(vec2(width.ceil(), height), sense);
        let id = match self.id_salt {
            Some(salt) => ui.make_persistent_id(salt),
            None => response.id,
        };
        let mut memory = ui
            .data(|data| data.get_temp::<Memory>(id))
            .unwrap_or_default();
        editor.segment = memory
            .segment
            .filter(|s| segments.contains(s))
            .unwrap_or(segments[0]);
        editor.pending = memory.pending;
        let before = editor.time;

        // Where each segment sits, for clicks and painting.
        let mut x = rect.left() + 4.0;
        let mut rects = Vec::new();
        for (index, &segment) in segments.iter().enumerate() {
            if index > 0 {
                x += if segment == Segment::Period {
                    4.0
                } else {
                    colon_width
                };
            }
            let w = segment_width(segment);
            rects.push((
                segment,
                Rect::from_min_size(pos2(x, rect.center().y - 10.0), vec2(w, 20.0)),
            ));
            x += w;
        }

        if enabled {
            if response.clicked() {
                // A press on a segment selects it; elsewhere, the first.
                let pointer = response.interact_pointer_pos();
                let picked = pointer.and_then(|p| {
                    rects
                        .iter()
                        .find(|(_, r)| r.expand2(vec2(1.0, 6.0)).contains(p))
                        .map(|(s, _)| *s)
                });
                editor.segment = picked.unwrap_or(segments[0]);
                editor.pending = None;
                response.request_focus();
            }
            if response.gained_focus() && !response.clicked() {
                // Tabbing in selects the segment nearest the way in.
                let backwards = ui.input(|i| i.modifiers.shift);
                editor.segment = if backwards {
                    segments[segments.len() - 1]
                } else {
                    segments[0]
                };
                editor.pending = None;
            }
            if response.has_focus() {
                ui.memory_mut(|memory| {
                    memory.set_focus_lock_filter(
                        response.id,
                        EventFilter {
                            tab: true,
                            horizontal_arrows: true,
                            vertical_arrows: true,
                            escape: false,
                        },
                    );
                });
                let events = ui.input(|i| {
                    i.filtered_events(&EventFilter {
                        tab: true,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: false,
                    })
                });
                for event in events {
                    match event {
                        Event::Key {
                            key,
                            pressed: true,
                            modifiers,
                            ..
                        } => match key {
                            Key::ArrowUp => editor.step(1),
                            Key::ArrowDown => editor.step(-1),
                            Key::ArrowLeft => {
                                editor.move_segment(-1);
                            }
                            Key::ArrowRight => {
                                editor.move_segment(1);
                            }
                            Key::Tab => {
                                let offset = if modifiers.shift { -1 } else { 1 };
                                if !editor.move_segment(offset) {
                                    // Leave the field from either end.
                                    let direction = if modifiers.shift {
                                        FocusDirection::Previous
                                    } else {
                                        FocusDirection::Next
                                    };
                                    ui.memory_mut(|m| m.move_focus(direction));
                                }
                            }
                            Key::Backspace | Key::Delete => editor.clear(),
                            _ => {}
                        },
                        Event::Text(text) => {
                            for c in text.chars() {
                                match c {
                                    '0'..='9' => editor.digit(c as u8 - b'0'),
                                    'a' | 'A' => editor.period(false),
                                    'p' | 'P' => editor.period(true),
                                    _ => {}
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        if editor.time != before {
            *self.time = editor.time;
            response.mark_changed();
        }
        memory.segment = Some(editor.segment);
        memory.pending = editor.pending;
        ui.data_mut(|data| data.insert_temp(id, memory));

        let text = editor.time.format(self.precision, self.cycle);
        let label = self.label.clone();
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::TimeInput, enabled, &label);
            info.current_text_value = Some(text.clone());
            info
        });

        if ui.is_rect_visible(rect) {
            let focused = response.has_focus();
            let state = FieldState {
                focused,
                disabled: !enabled,
                invalid: self.invalid,
            };
            let painter = ui.painter_at(rect.expand(4.0));
            paint_field(&painter, rect, &theme, state);
            let (_, _, foreground) = field_look(&theme, state);
            let foreground = if enabled {
                foreground
            } else {
                with_opacity(foreground, 0.5)
            };
            let ink = paint::cap_ink(ui.ctx(), &font);
            for (index, &(segment, r)) in rects.iter().enumerate() {
                if index > 0 && segment != Segment::Period {
                    paint::text_with_ink(
                        &painter,
                        pos2(r.left() - colon_width / 2.0, rect.center().y),
                        Align2::CENTER_CENTER,
                        ":",
                        font.clone(),
                        foreground,
                        ink,
                    );
                }
                if focused && segment == editor.segment {
                    painter.rect_filled(
                        r,
                        CornerRadius::from(theme.shape.radius / 2.0),
                        theme.selection,
                    );
                }
                paint::text_with_ink(
                    &painter,
                    r.center(),
                    Align2::CENTER_CENTER,
                    editor.label(segment),
                    font.clone(),
                    foreground,
                    ink,
                );
            }
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor(precision: TimePrecision, cycle: HourCycle) -> Editor {
        Editor {
            time: Time::MIDNIGHT,
            precision,
            cycle,
            segment: Segment::Hour,
            pending: None,
        }
    }

    fn hms(h: u8, m: u8, s: u8) -> Time {
        Time::new(h, m, s).unwrap()
    }

    fn type_keys(editor: &mut Editor, keys: &str) {
        for c in keys.chars() {
            match c {
                'a' => editor.period(false),
                'p' => editor.period(true),
                c => editor.digit(c as u8 - b'0'),
            }
        }
    }

    #[test]
    fn a_digit_that_cannot_start_two_digits_completes_the_segment() {
        let mut e = editor(TimePrecision::Minute, HourCycle::H23);
        type_keys(&mut e, "3");
        assert_eq!(e.time, hms(3, 0, 0));
        assert_eq!(e.segment, Segment::Minute);
        type_keys(&mut e, "45");
        assert_eq!(e.time, hms(3, 45, 0));
    }

    #[test]
    fn two_digits_fill_a_segment() {
        let mut e = editor(TimePrecision::Second, HourCycle::H23);
        type_keys(&mut e, "1");
        assert_eq!(e.segment, Segment::Hour, "1 may start 10 to 19");
        type_keys(&mut e, "7");
        assert_eq!((e.time, e.segment), (hms(17, 0, 0), Segment::Minute));
        type_keys(&mut e, "0509");
        assert_eq!(e.time, hms(17, 5, 9));
    }

    #[test]
    fn an_out_of_range_pair_restarts_from_the_second_digit() {
        let mut e = editor(TimePrecision::Minute, HourCycle::H23);
        type_keys(&mut e, "2");
        type_keys(&mut e, "9");
        // 29 is no hour, so 9 stands alone and completes.
        assert_eq!((e.time.hour(), e.segment), (9, Segment::Minute));
    }

    #[test]
    fn stepping_wraps_without_carry() {
        let mut e = editor(TimePrecision::Minute, HourCycle::H23);
        e.step(-1);
        assert_eq!(e.time, hms(23, 0, 0));
        e.segment = Segment::Minute;
        e.step(-1);
        assert_eq!(e.time, hms(23, 59, 0));
        e.step(1);
        assert_eq!(
            e.time,
            hms(23, 0, 0),
            "minutes wrap without moving the hour"
        );
    }

    #[test]
    fn a_twelve_hour_clock_maps_hours() {
        let mut e = editor(TimePrecision::Minute, HourCycle::H12);
        for (hour, shown, period) in [
            (0, "12", "AM"),
            (9, "09", "AM"),
            (12, "12", "PM"),
            (23, "11", "PM"),
        ] {
            e.time = hms(hour, 0, 0);
            assert_eq!(e.label(Segment::Hour), shown);
            assert_eq!(e.label(Segment::Period), period);
        }
        e.time = hms(11, 0, 0);
        e.step(1);
        assert_eq!(e.time, hms(0, 0, 0), "11 AM steps to 12 AM");
        e.segment = Segment::Period;
        type_keys(&mut e, "p");
        assert_eq!(e.time, hms(12, 0, 0));
        e.segment = Segment::Hour;
        type_keys(&mut e, "12");
        assert_eq!(e.time, hms(12, 0, 0), "12 PM is noon");
        e.segment = Segment::Hour;
        type_keys(&mut e, "3");
        assert_eq!(e.time, hms(15, 0, 0));
    }

    #[test]
    fn segments_follow_precision_and_cycle() {
        assert_eq!(
            editor(TimePrecision::Second, HourCycle::H12).segments(),
            &[
                Segment::Hour,
                Segment::Minute,
                Segment::Second,
                Segment::Period
            ]
        );
        let mut e = editor(TimePrecision::Minute, HourCycle::H23);
        assert!(e.move_segment(1));
        assert!(!e.move_segment(1));
        assert!(e.move_segment(-1));
        assert!(!e.move_segment(-1));
    }

    #[test]
    fn clearing_resets_the_segment() {
        let mut e = editor(TimePrecision::Minute, HourCycle::H23);
        e.time = hms(14, 30, 0);
        e.segment = Segment::Minute;
        e.clear();
        assert_eq!(e.time, hms(14, 0, 0));
    }

    #[test]
    fn times_format_at_each_precision() {
        let t = hms(21, 5, 9);
        assert_eq!(t.format(TimePrecision::Minute, HourCycle::H23), "21:05");
        assert_eq!(
            t.format(TimePrecision::Second, HourCycle::H12),
            "09:05:09 PM"
        );
        assert_eq!(t.to_string(), "21:05:09");
        assert!(Time::new(24, 0, 0).is_none());
    }

    #[test]
    fn invalid_and_focused_fields_change_the_border() {
        let theme = Tokens::light();
        let plain = field_look(&theme, FieldState::default());
        assert_eq!(plain.1, theme.input);
        let focused = field_look(
            &theme,
            FieldState {
                focused: true,
                ..FieldState::default()
            },
        );
        assert_eq!(focused.1, theme.ring);
        let invalid = field_look(
            &theme,
            FieldState {
                invalid: true,
                focused: true,
                ..FieldState::default()
            },
        );
        assert_eq!(invalid.1, theme.danger.background);
    }

    #[test]
    fn a_time_field_is_as_tall_as_an_input() {
        let mut heights = Vec::new();
        crate::test_ui(|ui| {
            let mut time = Time::MIDNIGHT;
            for size in [Size::Small, Size::Medium, Size::Large] {
                heights.push(ui.add(TimeField::new(&mut time).size(size)).rect.height());
            }
        });
        assert_eq!(heights, vec![32.0, 36.0, 40.0]);
    }
}
