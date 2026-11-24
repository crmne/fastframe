//! A field that shows a date and opens a calendar in a popover to pick
//! one, or a range, as gpui-kit's `DatePicker`.

use egui::emath::TSTransform;
use egui::{
    Align2, Area, Color32, CornerRadius, FontId, Frame, Key, LayerId, Margin, Order, Pos2, Rect,
    Response, Role, Sense, Shadow, Stroke, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use crate::calendar::{Calendar, CalendarLabels, Date, DateRange, Value, Weekday};
use crate::time_field::{FieldState, field_height, field_look, field_text_size, paint_field};
use crate::{Button, Icon, Size, Theme, theme};

/// How long the popover takes to slide in (150 ms, as gpui-kit).
const ENTER_TIME: f32 = 0.15;
/// How far it slides down as it appears, in points.
const ENTER_SLIDE: f32 = 8.0;
/// The space between the field and the popover, in points.
const OFFSET: f32 = 6.0;
/// The space the popover keeps from the window's edges, in points.
const MARGIN: f32 = 8.0;

/// A shortcut beside a date picker's calendar: a label and the date or
/// range it picks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatePreset {
    label: String,
    range: DateRange,
}

impl DatePreset {
    /// A preset picking one date.
    pub fn single(label: impl Into<String>, date: Date) -> Self {
        Self {
            label: label.into(),
            range: DateRange {
                start: Some(date),
                end: None,
            },
        }
    }

    /// A preset picking the range from `start` to `end`.
    pub fn range(label: impl Into<String>, start: Date, end: Date) -> Self {
        Self {
            label: label.into(),
            range: DateRange::new(start, end),
        }
    }
}

/// Where the popover goes: under the field, aligned to its start, or over
/// it when there is more room above, kept `MARGIN` inside `screen`.
pub(crate) fn place(anchor: Rect, size: Vec2, screen: Rect) -> Pos2 {
    let below = anchor.bottom() + OFFSET;
    let above = anchor.top() - OFFSET - size.y;
    let fits_below = below + size.y <= screen.bottom() - MARGIN;
    let room_above = anchor.top() - screen.top();
    let room_below = screen.bottom() - anchor.bottom();
    let y = if fits_below || room_below >= room_above {
        below
    } else {
        above.max(screen.top() + MARGIN)
    };
    let x = anchor
        .left()
        .min(screen.right() - MARGIN - size.x)
        .max(screen.left() + MARGIN);
    pos2(x.round(), y.round())
}

/// `date` as gpui-kit shows it by default: `2026/11/24`.
fn default_format(date: Date) -> String {
    format!("{:04}/{:02}/{:02}", date.year(), date.month(), date.day())
}

/// The text a picker shows for its value, or `None` while incomplete.
pub(crate) fn display(
    range: Option<DateRange>,
    single: Option<Date>,
    format: fn(Date) -> String,
) -> Option<String> {
    match (single, range) {
        (Some(date), None) => Some(format(date)),
        (
            None,
            Some(DateRange {
                start: Some(start),
                end: Some(end),
            }),
        ) => Some(format!("{} - {}", format(start), format(end))),
        _ => None,
    }
}

/// What a date picker is bound to.
enum Bound<'a> {
    Single(&'a mut Option<Date>),
    Range(&'a mut DateRange),
}

/// A field showing a date, or a range, that opens a [`Calendar`] in a
/// popover under it.
///
/// A click, Enter, Space or Down opens the popover and puts the keyboard
/// in the calendar; picking a date (both ends of a range) closes it and
/// gives the focus back to the field, as do Escape and a preset. A click
/// outside closes it too. With [`DatePicker::cleanable`], a cross clears
/// the value, as does Delete or Backspace on the field. The response is
/// changed when the value changes.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Date, DatePicker, DatePreset, DateRange};
///
/// let mut due: Option<Date> = None;
/// ui.add(DatePicker::new(&mut due).placeholder("Due date").cleanable(true));
///
/// let mut trip = DateRange::default();
/// let today = Date::new(2026, 11, 24).unwrap();
/// ui.add(
///     DatePicker::range(&mut trip)
///         .number_of_months(2)
///         .presets(vec![DatePreset::range("Next week", today.add_days(7), today.add_days(13))]),
/// );
/// # }
/// ```
#[must_use = "add it with `ui.add(picker)`"]
pub struct DatePicker<'a> {
    value: Bound<'a>,
    placeholder: String,
    cleanable: bool,
    size: Size,
    months: usize,
    first_day: Weekday,
    today: Option<Date>,
    min: Option<Date>,
    max: Option<Date>,
    disabled_weekdays: Vec<Weekday>,
    disabled_dates: Option<Box<dyn Fn(Date) -> bool + 'a>>,
    years: Option<std::ops::RangeInclusive<i32>>,
    labels: Option<&'a CalendarLabels>,
    presets: Vec<DatePreset>,
    format: fn(Date) -> String,
    width: Option<f32>,
    disabled: bool,
    appearance: bool,
    default_open: bool,
    id_salt: Option<egui::IdSalt>,
}

impl<'a> DatePicker<'a> {
    /// A picker for one date.
    pub fn new(date: &'a mut Option<Date>) -> Self {
        Self::with_value(Bound::Single(date))
    }

    /// A picker for a range of dates.
    pub fn range(range: &'a mut DateRange) -> Self {
        Self::with_value(Bound::Range(range))
    }

    fn with_value(value: Bound<'a>) -> Self {
        Self {
            value,
            placeholder: "Select a date".to_owned(),
            cleanable: false,
            size: Size::Medium,
            months: 1,
            first_day: Weekday::Sunday,
            today: Date::today_utc(),
            min: None,
            max: None,
            disabled_weekdays: Vec::new(),
            disabled_dates: None,
            years: None,
            labels: None,
            presets: Vec::new(),
            format: default_format,
            width: None,
            disabled: false,
            appearance: true,
            default_open: false,
            id_salt: None,
        }
    }

    /// The text shown while no date is picked. "Select a date" unless set.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Shows a cross that clears the value once one is picked.
    pub fn cleanable(mut self, cleanable: bool) -> Self {
        self.cleanable = cleanable;
        self
    }

    /// The field's and the calendar's size.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Shows this many months side by side in the popover.
    pub fn number_of_months(mut self, months: usize) -> Self {
        self.months = months.clamp(1, 12);
        self
    }

    /// The weekday the calendar's rows start on. Sunday by default.
    pub fn first_day_of_week(mut self, day: Weekday) -> Self {
        self.first_day = day;
        self
    }

    /// The date marked as today, as [`Calendar::today`].
    pub fn today(mut self, today: Option<Date>) -> Self {
        self.today = today;
        self
    }

    /// Disables every date before `min`.
    pub fn min(mut self, min: Date) -> Self {
        self.min = Some(min);
        self
    }

    /// Disables every date after `max`.
    pub fn max(mut self, max: Date) -> Self {
        self.max = Some(max);
        self
    }

    /// Disables these weekdays.
    pub fn disabled_weekdays(mut self, days: &[Weekday]) -> Self {
        self.disabled_weekdays = days.to_vec();
        self
    }

    /// Disables every date for which `disabled` is true.
    pub fn disabled_dates(mut self, disabled: impl Fn(Date) -> bool + 'a) -> Self {
        self.disabled_dates = Some(Box::new(disabled));
        self
    }

    /// The years the calendar's year view pages through.
    pub fn year_range(mut self, years: std::ops::RangeInclusive<i32>) -> Self {
        self.years = Some(years);
        self
    }

    /// Month and weekday names in place of the English ones.
    pub fn labels(mut self, labels: &'a CalendarLabels) -> Self {
        self.labels = Some(labels);
        self
    }

    /// Shortcuts listed beside the calendar.
    pub fn presets(mut self, presets: Vec<DatePreset>) -> Self {
        self.presets = presets;
        self
    }

    /// How a date reads in the field, in place of `2026/11/24`.
    pub fn format(mut self, format: fn(Date) -> String) -> Self {
        self.format = format;
        self
    }

    /// The field's width, in points. As wide as the space it is given
    /// unless set.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Greys the field out and ignores the pointer and keys.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draws the field without its box, for a picker inside another field.
    pub fn appearance(mut self, appearance: bool) -> Self {
        self.appearance = appearance;
        self
    }

    /// Opens the popover the first time the picker shows.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Tells two pickers bound to the same place apart.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }

    fn is_some(&self) -> bool {
        match &self.value {
            Bound::Single(date) => date.is_some(),
            Bound::Range(range) => range.start.is_some(),
        }
    }

    fn clear(&mut self) {
        match &mut self.value {
            Bound::Single(date) => **date = None,
            Bound::Range(range) => **range = DateRange::default(),
        }
    }

    fn text(&self) -> Option<String> {
        match &self.value {
            Bound::Single(date) => display(None, **date, self.format),
            Bound::Range(range) => display(Some(**range), None, self.format),
        }
    }
}

/// The popover's frame: gpui-kit's `popover_style`, popover fill, a
/// hairline ring, the theme's radius and a medium shadow, 12 points in.
fn popover_frame(theme: &Theme) -> Frame {
    Frame::new()
        .fill(theme.popover)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::from(theme.radius))
        .inner_margin(Margin::same(12))
        .shadow(if theme.shadow {
            Shadow {
                offset: [0, 4],
                blur: 12,
                spread: 0,
                color: Color32::from_black_alpha(30),
            }
        } else {
            Shadow::NONE
        })
}

impl egui::Widget for DatePicker<'_> {
    fn ui(mut self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let enabled = ui.is_enabled() && !self.disabled;
        let height = field_height(self.size);
        let width = self.width.unwrap_or_else(|| ui.available_width());
        let (rect, mut response) = ui.allocate_exact_size(
            vec2(width, height),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let id = match self.id_salt {
            Some(salt) => ui.make_persistent_id(salt),
            None => response.id,
        };
        let open_id = id.with("open");
        let stored = ui.data(|d| d.get_temp::<bool>(open_id));
        let mut open = enabled && stored.unwrap_or(self.default_open);
        // Opened by default: it was not open before this frame.
        let was_open = open && stored.is_some();
        let show_clean = self.cleanable && self.is_some() && enabled;
        let padding = self.size.padding();
        let icon_side = 12.0;
        let icon_rect = Rect::from_center_size(
            pos2(rect.right() - padding - icon_side / 2.0, rect.center().y),
            Vec2::splat(icon_side),
        );

        // The clear cross takes its click before the field does.
        let clean = show_clean.then(|| {
            let response = ui.interact(icon_rect.expand(4.0), id.with("clear"), Sense::CLICK);
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Clear"));
            response
        });
        let mut focus_field = false;
        if let Some(clean) = &clean
            && clean.clicked()
        {
            self.clear();
            response.mark_changed();
            open = false;
            focus_field = true;
        } else if response.clicked() {
            open = !open;
            response.request_focus();
        }
        if response.has_focus() && !open && enabled {
            let (opens, deletes) = ui.input(|i| {
                (
                    i.key_pressed(Key::Enter)
                        || i.key_pressed(Key::Space)
                        || i.key_pressed(Key::ArrowDown),
                    i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
                )
            });
            if opens {
                open = true;
            } else if deletes && self.cleanable && self.is_some() {
                self.clear();
                response.mark_changed();
            }
        }

        let calendar_id = id.with("calendar");
        if open && !was_open {
            // Open on the picked month, with the keyboard in the grid.
            ui.data_mut(|d| d.remove::<crate::calendar::ViewState>(calendar_id));
            ui.memory_mut(|m| m.request_focus(calendar_id.with("grid")));
        }

        if open {
            let layer_id = id.with("popover");
            let screen = ui.ctx().content_rect();
            let last_size = ui
                .ctx()
                .memory(|m| m.area_rect(layer_id))
                .map_or(vec2(260.0, 320.0), |r| r.size());
            let position = place(rect, last_size, screen);
            let animation_time = if ui.style().animation_time > 0.0 {
                ENTER_TIME
            } else {
                0.0
            };
            let progress =
                ui.ctx()
                    .animate_bool_with_time(layer_id.with("enter"), true, animation_time);
            let eased = 1.0 - (1.0 - progress).powi(3);
            let size = self.size;
            let months = self.months;
            let presets = std::mem::take(&mut self.presets);
            let mut picked = false;
            let mut changed = false;
            let area = Area::new(layer_id)
                .order(Order::Foreground)
                .fixed_pos(position)
                .constrain(false)
                .show(ui.ctx(), |ui| {
                    ui.set_opacity(eased);
                    popover_frame(&theme).show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing = vec2(12.0, 8.0);
                            if !presets.is_empty() {
                                ui.vertical(|ui| {
                                    ui.add_space(4.0);
                                    for preset in &presets {
                                        if ui
                                            .add(Button::ghost(preset.label.as_str()).small())
                                            .clicked()
                                        {
                                            match &mut self.value {
                                                Bound::Single(date) => **date = preset.range.start,
                                                Bound::Range(range) => **range = preset.range,
                                            }
                                            changed = true;
                                            picked = true;
                                        }
                                    }
                                });
                            }
                            let value = match &mut self.value {
                                Bound::Single(date) => Value::Single(date),
                                Bound::Range(range) => Value::Range(range),
                            };
                            let mut calendar = Calendar::with_value(value)
                                .uses_id(calendar_id)
                                .bare()
                                .size(size)
                                .number_of_months(months)
                                .first_day_of_week(self.first_day)
                                .today(self.today)
                                .disabled_weekdays(&self.disabled_weekdays);
                            if let Some(min) = self.min {
                                calendar = calendar.min(min);
                            }
                            if let Some(max) = self.max {
                                calendar = calendar.max(max);
                            }
                            if let Some(years) = self.years.clone() {
                                calendar = calendar.year_range(years);
                            }
                            if let Some(labels) = self.labels {
                                calendar = calendar.labels(labels);
                            }
                            if let Some(disabled) = self.disabled_dates.take() {
                                calendar = calendar.disabled_dates(disabled);
                            }
                            if ui.add(calendar).changed() {
                                changed = true;
                            }
                        });
                    });
                });
            let layer = LayerId::new(Order::Foreground, layer_id);
            ui.ctx().set_transform_layer(
                layer,
                TSTransform::from_translation(vec2(0.0, -ENTER_SLIDE * (1.0 - eased))),
            );
            if changed {
                response.mark_changed();
                let complete = match &self.value {
                    Bound::Single(date) => date.is_some(),
                    Bound::Range(range) => range.is_complete(),
                };
                if complete || picked {
                    open = false;
                    focus_field = true;
                }
            }
            // Escape closes and hands the keyboard back; a click outside
            // closes and leaves the focus where it went.
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                open = false;
                focus_field = true;
            }
            let popup = area.response.rect;
            let clicked_outside = ui.input(|i| {
                i.pointer.any_click()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !popup.contains(p) && !rect.contains(p))
            });
            if clicked_outside && was_open {
                open = false;
            }
        } else {
            ui.ctx()
                .animate_bool_with_time(id.with("popover").with("enter"), false, 0.0);
        }
        if focus_field {
            response.request_focus();
        }
        ui.data_mut(|d| d.insert_temp(open_id, open));

        let text = self.text();
        let placeholder = self.placeholder.clone();
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::DateInput, enabled, &placeholder);
            info.current_text_value = text.clone();
            info
        });

        if ui.is_rect_visible(rect) {
            let state = FieldState {
                focused: response.has_focus() || open,
                disabled: !enabled,
                invalid: false,
            };
            let painter = ui.painter_at(rect.expand(4.0));
            if self.appearance {
                paint_field(&painter, rect, &theme, state);
            }
            let (_, _, foreground) = field_look(&theme, state);
            let dim = |c: Color32| {
                if enabled {
                    c
                } else {
                    crate::color::with_opacity(c, 0.5)
                }
            };
            let (label, color) = match &text {
                Some(text) => (text.clone(), dim(foreground)),
                None => (self.placeholder.clone(), dim(theme.muted_foreground)),
            };
            let font = FontId::proportional(field_text_size(self.size));
            let galley = painter.layout(
                label,
                font,
                color,
                (icon_rect.left() - 4.0 - rect.left() - padding).max(0.0),
            );
            let text_rect = Align2::LEFT_CENTER
                .anchor_size(pos2(rect.left() + padding, rect.center().y), galley.size());
            painter
                .with_clip_rect(rect.shrink(1.0))
                .galley(text_rect.min, galley, color);
            if enabled {
                let hovered = clean.as_ref().is_some_and(Response::hovered);
                let icon = if show_clean {
                    Icon::CircleX
                } else {
                    Icon::Calendar
                };
                let icon_color = if hovered {
                    theme.foreground
                } else {
                    theme.muted_foreground
                };
                icon.paint(&painter, icon_rect, icon_color);
            }
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date::new(year, month, day).unwrap()
    }

    #[test]
    fn the_popover_goes_under_the_field_and_flips_when_it_must() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let field = Rect::from_min_size(pos2(100.0, 100.0), vec2(200.0, 32.0));
        let size = vec2(250.0, 300.0);
        assert_eq!(place(field, size, screen), pos2(100.0, 138.0));
        let low = field.translate(vec2(0.0, 400.0));
        assert_eq!(place(low, size, screen), pos2(100.0, 500.0 - 6.0 - 300.0));
        let right = field.translate(vec2(560.0, 0.0));
        assert_eq!(place(right, size, screen).x, 800.0 - 8.0 - 250.0);
    }

    #[test]
    fn the_field_reads_the_value_or_nothing() {
        let day = date(2026, 11, 24);
        assert_eq!(
            display(None, Some(day), default_format).as_deref(),
            Some("2026/11/24")
        );
        let half = DateRange {
            start: Some(day),
            end: None,
        };
        assert_eq!(display(Some(half), None, default_format), None);
        let full = DateRange::new(day, day.add_days(3));
        assert_eq!(
            display(Some(full), None, default_format).as_deref(),
            Some("2026/11/24 - 2026/11/27")
        );
        assert_eq!(display(None, None, default_format), None);
    }

    #[test]
    fn a_picker_is_an_input_tall() {
        let mut heights = Vec::new();
        crate::test_ui(|ui| {
            let mut day = None;
            heights.push(
                ui.add(DatePicker::new(&mut day).size(Size::Small))
                    .rect
                    .height(),
            );
            let mut range = DateRange::default();
            heights.push(ui.add(DatePicker::range(&mut range)).rect.height());
        });
        assert_eq!(heights, vec![24.0, 32.0]);
    }

    #[test]
    fn a_preset_picks_its_dates() {
        let preset = DatePreset::range("Week", date(2026, 11, 30), date(2026, 11, 24));
        assert_eq!(preset.range.start, Some(date(2026, 11, 24)));
        assert_eq!(preset.range.end, Some(date(2026, 11, 30)));
        assert_eq!(
            DatePreset::single("Today", date(2026, 1, 1)).range.end,
            None
        );
    }
}
