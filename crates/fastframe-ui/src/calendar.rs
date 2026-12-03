//! The month calendar a [`DatePicker`](crate::DatePicker) picks on, as
//! gpui-kit's `Calendar` draws it: a month grid with the week starting on
//! Sunday or Monday, today marked, disabled dates, and month and year
//! views for moving far. Its dates and their maths are public; the
//! calendar itself shows through a date picker, in a popover or in place.

mod date;

use std::ops::RangeInclusive;
use std::sync::OnceLock;

use egui::{
    Align2, Color32, CornerRadius, EventFilter, FontId, Id, Key, Painter, Rect, Response, Role,
    Sense, Ui, Vec2, WidgetInfo, pos2, vec2,
};

pub use date::{Date, Weekday, days_in_month, is_leap_year};
pub(crate) use date::{add_months, month_weeks};

use crate::color::with_opacity;
use crate::{Icon, Size, Tokens, paint, tokens};

/// A range of dates, either end still open while it is being picked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DateRange {
    /// The first day, if picked.
    pub start: Option<Date>,
    /// The last day, if picked. Never before `start`.
    pub end: Option<Date>,
}

impl DateRange {
    /// The range from `start` to `end`, both included.
    #[must_use]
    pub fn new(start: Date, end: Date) -> Self {
        let (start, end) = if end < start {
            (end, start)
        } else {
            (start, end)
        };
        Self {
            start: Some(start),
            end: Some(end),
        }
    }

    /// Whether both ends are picked.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.start.is_some() && self.end.is_some()
    }

    /// Whether `date` falls inside a complete range.
    #[must_use]
    pub fn contains(&self, date: Date) -> bool {
        matches!((self.start, self.end), (Some(start), Some(end)) if start <= date && date <= end)
    }
}

/// The month and weekday names a calendar shows. English unless the app
/// gives its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarLabels {
    /// The months' names, January first.
    pub months: [String; 12],
    /// The weekdays' short names for the grid's header, Monday first.
    pub weekdays: [String; 7],
}

impl Default for CalendarLabels {
    fn default() -> Self {
        Self {
            months: [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ]
            .map(String::from),
            weekdays: ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].map(String::from),
        }
    }
}

fn english() -> &'static CalendarLabels {
    static ENGLISH: OnceLock<CalendarLabels> = OnceLock::new();
    ENGLISH.get_or_init(CalendarLabels::default)
}

/// What a calendar is bound to.
pub(crate) enum Value<'a> {
    Single(&'a mut Option<Date>),
    Range(&'a mut DateRange),
}

/// A calendar's value, copied out for the pure selection rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Selection {
    Single(Option<Date>),
    Range(Option<Date>, Option<Date>),
}

impl Selection {
    fn read(value: &Value<'_>) -> Self {
        match value {
            Value::Single(date) => Self::Single(**date),
            Value::Range(range) => Self::Range(range.start, range.end),
        }
    }

    fn write(self, value: &mut Value<'_>) {
        match (self, value) {
            (Self::Single(date), Value::Single(target)) => **target = date,
            (Self::Range(start, end), Value::Range(target)) => {
                target.start = start;
                target.end = end;
            }
            _ => {}
        }
    }

    /// The value after clicking `date`, as gpui-kit's `select_date`: a
    /// range starts on the first click, ends on a later second click, and
    /// starts again on an earlier one or once complete.
    pub(crate) fn select(self, date: Date) -> Self {
        match self {
            Self::Single(_) => Self::Single(Some(date)),
            Self::Range(Some(start), None) if date >= start => Self::Range(Some(start), Some(date)),
            Self::Range(..) => Self::Range(Some(date), None),
        }
    }

    #[cfg(test)]
    pub(crate) fn is_complete(self) -> bool {
        matches!(self, Self::Single(Some(_)) | Self::Range(Some(_), Some(_)))
    }

    fn start(self) -> Option<Date> {
        match self {
            Self::Single(date) | Self::Range(date, _) => date,
        }
    }

    fn is_active(self, date: Date) -> bool {
        match self {
            Self::Single(value) => value == Some(date),
            Self::Range(start, end) => start == Some(date) || end == Some(date),
        }
    }

    /// A range's first and last days, when it has them.
    fn bounds(self) -> (Option<Date>, Option<Date>) {
        match self {
            Self::Single(_) => (None, None),
            Self::Range(start, end) => (start, end),
        }
    }

    fn in_range(self, date: Date) -> bool {
        matches!(self, Self::Range(Some(start), Some(end)) if start <= date && date <= end)
    }
}

/// Which grid the calendar shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum View {
    #[default]
    Day,
    Month,
    Year,
}

/// What a calendar remembers between frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ViewState {
    /// The first month shown.
    pub(crate) year: i32,
    pub(crate) month: u8,
    pub(crate) view: View,
    /// The first year of the year page shown.
    pub(crate) page: i32,
    /// The day the keyboard is on.
    pub(crate) cursor: Date,
}

/// A day cell's state, as gpui-kit's `CalendarItemState`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ItemState {
    pub(crate) active: bool,
    pub(crate) in_range: bool,
    pub(crate) muted: bool,
    pub(crate) disabled: bool,
    pub(crate) today: bool,
    pub(crate) hovered: bool,
}

/// The fill and text colours of a calendar item, in gpui-kit's order: a
/// range's accent, the secondary hover, the primary fill when active, and
/// the accent for today.
pub(crate) fn item_look(theme: &Tokens, state: ItemState) -> (Color32, Color32) {
    let mut background = Color32::TRANSPARENT;
    let mut foreground = theme.foreground;
    if state.muted {
        foreground = theme.muted_foreground;
        if state.disabled {
            foreground = with_opacity(foreground, 0.5);
        }
    }
    if state.in_range {
        background = theme.accent;
        foreground = theme.accent_foreground;
    }
    if state.hovered && !state.active && !state.disabled {
        background = theme.secondary.hover;
        foreground = theme.foreground;
    }
    if state.active {
        background = theme.primary.background;
        foreground = theme.primary.foreground;
    }
    if state.today && !state.active {
        background = theme.accent;
        foreground = theme.accent_foreground;
    }
    (background, foreground)
}

/// Fills a calendar item with its background, when it has one: most days
/// of a month have none, and a transparent fill is a shape made for
/// nothing.
fn fill_item(painter: &Painter, rect: Rect, radius: f32, background: Color32) {
    if background != Color32::TRANSPARENT {
        painter.rect_filled(rect, CornerRadius::from(radius), background);
    }
}

/// How the keyboard moves the cursor day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Nav {
    Days(i64),
    Months(i32),
    WeekStart,
    WeekEnd,
}

/// Where the cursor lands after `nav`.
pub(crate) fn navigate(cursor: Date, nav: Nav, first_day: Weekday) -> Date {
    let into_week =
        i64::from((7 + cursor.weekday().days_from_monday() - first_day.days_from_monday()) % 7);
    match nav {
        Nav::Days(days) => cursor.add_days(days),
        Nav::Months(months) => cursor.add_months(months),
        Nav::WeekStart => cursor.add_days(-into_week),
        Nav::WeekEnd => cursor.add_days(6 - into_week),
    }
}

/// The first month to show so `cursor` is among the `count` months shown,
/// moving as little as it can.
pub(crate) fn reveal(first: (i32, u8), count: usize, cursor: Date) -> (i32, u8) {
    let index = |year: i32, month: u8| i64::from(year) * 12 + i64::from(month) - 1;
    let start = index(first.0, first.1);
    let at = index(cursor.year(), cursor.month());
    let count = count.max(1) as i64;
    if at < start {
        (cursor.year(), cursor.month())
    } else if at >= start + count {
        add_months(cursor.year(), cursor.month(), -(count as i32 - 1))
    } else {
        first
    }
}

/// Years per page of the year view, as gpui-kit.
const YEARS_PER_PAGE: i32 = 20;

/// A day of the month in ASCII digits, as the grid shows it, without
/// formatting a number for every day of every frame.
fn day_number(day: u8) -> &'static str {
    const DAYS: [&str; 32] = [
        "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
        "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31",
    ];
    DAYS[usize::from(day)]
}

/// The first year of the page holding `year`, pages counted from the
/// start of `years`.
pub(crate) fn page_start(years: &RangeInclusive<i32>, year: i32) -> i32 {
    let year = year.clamp(*years.start(), *years.end());
    years.start() + (year - years.start()).div_euclid(YEARS_PER_PAGE) * YEARS_PER_PAGE
}

/// A calendar's sizes: its cells, text and corner radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Metrics {
    pub(crate) cell: f32,
    pub(crate) text: f32,
    pub(crate) radius: f32,
}

/// A calendar's sizes in `theme`: its day cells and their corners from the
/// look's [`calendar`](crate::Metrics::calendar) metrics, the days in the
/// caption size when small and the body size otherwise.
pub(crate) fn metrics(theme: &Tokens, size: Size) -> Metrics {
    let calendar = theme.shape.metrics.calendar;
    let cell = calendar.cells[size];
    let text = match size {
        Size::Small | Size::XSmall => theme.shape.type_scale.caption.size,
        Size::Medium | Size::Large => theme.shape.type_scale.body.size,
    };
    Metrics {
        cell,
        text,
        radius: calendar.radii[size].resolve(theme, cell),
    }
}

/// The padding inside the border, in points (`p_3`).
const PADDING: f32 = 12.0;
/// The space between months side by side, in points.
const MONTH_GAP: f32 = 24.0;
/// The space under the header, in points (`gap_0p5`).
const HEADER_GAP: f32 = 2.0;
/// The space between the month and year view's columns (`gap_x 4`).
const PICKER_GAP: f32 = 4.0;
/// The margin above and below each month or year (`my_1`).
const PICKER_MARGIN: f32 = 4.0;

/// A month grid for picking a date or a range of dates, as gpui-kit's
/// `Calendar`, shown by [`DatePicker`](crate::DatePicker).
///
/// Clicking the month or the year in the header switches to a grid of
/// months or a page of twenty years. The header's buttons are Tab stops,
/// and so is the grid: in it the arrow keys move a day or a week, Page Up
/// and Page Down a month (a year with Shift), Home and End to the ends of
/// the week, and Enter or Space picks the day. Dates of the neighbouring
/// months show muted and can be picked. The response is changed when the
/// value changes.
/// Paints a calendar's frame, given its rect.
pub(crate) type Frame<'a> = dyn Fn(&Ui, Rect) + 'a;

#[must_use = "add it with `ui.add(calendar)`"]
pub(crate) struct Calendar<'a> {
    value: Value<'a>,
    size: Size,
    months: usize,
    first_day: Weekday,
    today: Option<Date>,
    min: Option<Date>,
    max: Option<Date>,
    disabled_weekdays: Vec<Weekday>,
    disabled_dates: Option<Box<dyn Fn(Date) -> bool + 'a>>,
    years: Option<RangeInclusive<i32>>,
    labels: Option<&'a CalendarLabels>,
    id_salt: Option<egui::IdSalt>,
    fixed_id: Option<Id>,
    bare: bool,
    frame: Option<&'a Frame<'a>>,
}

impl<'a> Calendar<'a> {
    /// A calendar picking one date.
    #[cfg(test)]
    pub(crate) fn new(date: &'a mut Option<Date>) -> Self {
        Self::with_value(Value::Single(date))
    }

    /// A calendar picking a range: the first click picks its start and a
    /// later one its end.
    #[cfg(test)]
    pub(crate) fn range(range: &'a mut DateRange) -> Self {
        Self::with_value(Value::Range(range))
    }

    pub(crate) fn with_value(value: Value<'a>) -> Self {
        Self {
            value,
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
            id_salt: None,
            fixed_id: None,
            bare: false,
            frame: None,
        }
    }

    /// The size: [`Size::Small`] has 28-point days, [`Size::Medium`] 32 and
    /// [`Size::Large`] 40.
    pub(crate) fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Shows this many months side by side, one by default.
    pub(crate) fn number_of_months(mut self, months: usize) -> Self {
        self.months = months.clamp(1, 12);
        self
    }

    /// The weekday the grid's rows start on. Sunday by default, as
    /// gpui-kit.
    pub(crate) fn first_day_of_week(mut self, day: Weekday) -> Self {
        self.first_day = day;
        self
    }

    /// The date marked as today. Without it, today in UTC where there is a
    /// clock; `None` marks no day.
    pub(crate) fn today(mut self, today: Option<Date>) -> Self {
        self.today = today;
        self
    }

    /// Disables every date before `min`.
    pub(crate) fn min(mut self, min: Date) -> Self {
        self.min = Some(min);
        self
    }

    /// Disables every date after `max`.
    pub(crate) fn max(mut self, max: Date) -> Self {
        self.max = Some(max);
        self
    }

    /// Disables these weekdays.
    pub(crate) fn disabled_weekdays(mut self, days: Vec<Weekday>) -> Self {
        self.disabled_weekdays = days;
        self
    }

    /// Disables every date for which `disabled` is true.
    pub(crate) fn disabled_dates(mut self, disabled: impl Fn(Date) -> bool + 'a) -> Self {
        self.disabled_dates = Some(Box::new(disabled));
        self
    }

    /// The years the year view pages through. Fifty years either side of
    /// today (or of the shown year) by default.
    pub(crate) fn year_range(mut self, years: RangeInclusive<i32>) -> Self {
        self.years = Some(years);
        self
    }

    /// Month and weekday names in place of the English ones.
    pub(crate) fn labels(mut self, labels: &'a CalendarLabels) -> Self {
        self.labels = Some(labels);
        self
    }

    /// Tells two calendars bound to the same place apart.
    #[cfg(test)]
    pub(crate) fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }

    /// Drops the border and padding, for a calendar inside a popover.
    pub(crate) fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    /// Takes its id from `salt`, as [`Self::id_salt`], when given one.
    pub(crate) fn salted(mut self, salt: Option<egui::IdSalt>) -> Self {
        self.id_salt = salt;
        self
    }

    /// Paints its frame with `frame`, given its rect, before its content.
    pub(crate) fn framed(mut self, frame: &'a Frame<'a>) -> Self {
        self.frame = Some(frame);
        self
    }

    pub(crate) fn uses_id(mut self, id: Id) -> Self {
        self.fixed_id = Some(id);
        self
    }

    fn is_disabled(&self, date: Date) -> bool {
        self.min.is_some_and(|min| date < min)
            || self.max.is_some_and(|max| date > max)
            || self.disabled_weekdays.contains(&date.weekday())
            || self.disabled_dates.as_ref().is_some_and(|f| f(date))
    }
}

/// Where the calendar's parts go.
struct Layout {
    rect: Rect,
    header: Rect,
    body: Rect,
    month_width: f32,
}

impl egui::Widget for Calendar<'_> {
    fn ui(mut self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        let m = metrics(&theme, self.size);
        let labels = self.labels.unwrap_or_else(|| english());
        let id = self.fixed_id.unwrap_or_else(|| match self.id_salt {
            Some(salt) => ui.make_persistent_id(salt),
            None => ui.next_auto_id(),
        });
        let enabled = ui.is_enabled();
        let selection = Selection::read(&self.value);
        let anchor = selection
            .start()
            .or(self.today)
            .unwrap_or_else(|| Date::from_days_since_epoch(10_957));
        let mut state = ui
            .data(|data| data.get_temp::<ViewState>(id))
            .unwrap_or(ViewState {
                year: anchor.year(),
                month: anchor.month(),
                view: View::Day,
                page: anchor.year(),
                cursor: anchor,
            });
        let years = self.years.clone().unwrap_or_else(|| {
            let around = self.today.map_or(state.year, Date::year);
            (around - 50)..=(around + 49)
        });
        if state.view != View::Year {
            state.page = page_start(&years, state.year);
        }

        // Size the calendar for the view it shows.
        let months = if state.view == View::Day {
            self.months
        } else {
            1
        };
        let grid_width = 7.0 * m.cell;
        let content_width =
            self.months as f32 * grid_width + (self.months as f32 - 1.0) * MONTH_GAP;
        let header_height = if self.months > 1 && state.view == View::Day {
            m.cell.max(40.0)
        } else {
            m.cell
        };
        let body_height = match state.view {
            View::Day => {
                let weeks = (0..months)
                    .map(|i| {
                        let (y, mo) = add_months(state.year, state.month, i as i32);
                        month_weeks(y, mo, self.first_day).len()
                    })
                    .max()
                    .unwrap_or(6);
                m.cell * (weeks as f32 + 1.0)
            }
            View::Month => 4.0 * (m.cell + 2.0 * PICKER_MARGIN),
            View::Year => {
                let count = (years.end() - state.page + 1).clamp(0, YEARS_PER_PAGE);
                ((count + 4) / 5) as f32 * (m.cell + 2.0 * PICKER_MARGIN)
            }
        };
        let padding = if self.bare { 0.0 } else { PADDING };
        let size = vec2(
            content_width + 2.0 * padding,
            header_height + HEADER_GAP + body_height + 2.0 * padding,
        );
        let (rect, mut response) = ui.allocate_exact_size(size, Sense::hover());
        let inner = rect.shrink(padding);
        let layout = Layout {
            rect,
            header: Rect::from_min_size(inner.min, vec2(inner.width(), header_height)),
            body: Rect::from_min_max(
                pos2(inner.left(), inner.top() + header_height + HEADER_GAP),
                inner.max,
            ),
            month_width: grid_width,
        };

        let painter = ui.painter_at(rect.expand(4.0));
        if let Some(frame) = self.frame {
            frame(ui, layout.rect);
        }

        // The grid is one Tab stop; the days take clicks without focus.
        let grid_id = id.with("grid");
        let grid = ui.interact(
            layout.body,
            grid_id,
            if enabled {
                Sense::focusable_noninteractive()
            } else {
                Sense::hover()
            },
        );
        let heading = format!(
            "{} {}",
            labels.months[usize::from(state.month - 1)],
            state.year
        );
        let cursor_label = long_date(labels, state.cursor);
        grid.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::Grid, enabled, &heading);
            info.current_text_value = Some(cursor_label.clone());
            info
        });

        let mut new_selection = selection;
        self.header(
            ui, &painter, &theme, m, labels, &layout, &years, id, &mut state,
        );
        match state.view {
            View::Day => self.days(
                ui,
                &painter,
                &theme,
                m,
                labels,
                &layout,
                id,
                &grid,
                &mut state,
                &mut new_selection,
            ),
            View::Month => self.month_picker(
                ui, &painter, &theme, m, labels, &layout, id, &grid, &mut state,
            ),
            View::Year => self.year_picker(
                ui, &painter, &theme, m, &layout, &years, id, &grid, &mut state,
            ),
        }

        if new_selection != selection {
            new_selection.write(&mut self.value);
            response.mark_changed();
        }
        ui.data_mut(|data| data.insert_temp(id, state));
        response
    }
}

/// "Tuesday, 24 November 2026", for assistive technology.
fn long_date(labels: &CalendarLabels, date: Date) -> String {
    format!(
        "{}, {} {} {}",
        date.weekday().name(),
        date.day(),
        labels.months[usize::from(date.month() - 1)],
        date.year()
    )
}

/// A hoverable, clickable header or picker item. Returns its response.
fn item(ui: &mut Ui, rect: Rect, id: Id, focusable: bool, enabled: bool) -> Response {
    let sense = match (enabled, focusable) {
        (false, _) => Sense::hover(),
        (true, true) => Sense::click(),
        (true, false) => Sense::CLICK,
    };
    let response = ui.interact(rect, id, sense);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

impl Calendar<'_> {
    #[allow(
        clippy::too_many_arguments,
        reason = "the calendar's parts, passed down once"
    )]
    fn header(
        &self,
        ui: &mut Ui,
        painter: &Painter,
        theme: &Tokens,
        m: Metrics,
        labels: &CalendarLabels,
        layout: &Layout,
        years: &RangeInclusive<i32>,
        id: Id,
        state: &mut ViewState,
    ) {
        let enabled = ui.is_enabled();
        let header = layout.header;
        let prev_rect = Rect::from_min_size(
            pos2(header.left(), header.center().y - m.cell / 2.0),
            Vec2::splat(m.cell),
        );
        let next_rect = Rect::from_min_size(
            pos2(header.right() - m.cell, header.center().y - m.cell / 2.0),
            Vec2::splat(m.cell),
        );
        let (prev_ok, next_ok) = match state.view {
            View::Day => (true, true),
            View::Month => (false, false),
            View::Year => (
                state.page > *years.start(),
                state.page + YEARS_PER_PAGE <= *years.end(),
            ),
        };
        for (rect, ok, forward, icon, name) in [
            (prev_rect, prev_ok, false, Icon::ChevronLeft, "Previous"),
            (next_rect, next_ok, true, Icon::ChevronRight, "Next"),
        ] {
            let response = item(ui, rect, id.with(name), true, enabled && ok);
            let what = if state.view == View::Year {
                "years"
            } else {
                "month"
            };
            response.widget_info(|| {
                WidgetInfo::labeled(Role::Button, enabled && ok, format!("{name} {what}"))
            });
            let look = ItemState {
                hovered: response.hovered(),
                disabled: !ok,
                ..ItemState::default()
            };
            let (background, foreground) = item_look(theme, look);
            fill_item(painter, rect, m.radius, background);
            let color = if ok {
                foreground
            } else {
                with_opacity(foreground, 0.5)
            };
            icon.paint(
                painter,
                Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
                color,
            );
            if crate::keyboard_focused(&response) {
                paint::focus_ring(painter, rect, m.radius, theme);
            }
            if response.clicked() {
                match state.view {
                    View::Day => {
                        let step = if forward { 1 } else { -1 };
                        (state.year, state.month) = add_months(state.year, state.month, step);
                    }
                    View::Year => {
                        state.page += if forward {
                            YEARS_PER_PAGE
                        } else {
                            -YEARS_PER_PAGE
                        };
                    }
                    View::Month => {}
                }
            }
        }

        let font = crate::TypeStyle {
            weight: crate::Weight::Medium,
            ..theme.shape.type_scale.body
        }
        .font_id(ui.ctx());
        if self.months > 1 && state.view == View::Day {
            // One label per month, centred over its grid.
            for offset in 0..self.months {
                let (year, month) = add_months(state.year, state.month, offset as i32);
                let x = header.left()
                    + offset as f32 * (layout.month_width + MONTH_GAP)
                    + layout.month_width / 2.0;
                let name = &labels.months[usize::from(month - 1)];
                painter.text(
                    pos2(x, header.center().y - 9.0),
                    Align2::CENTER_CENTER,
                    name,
                    font.clone(),
                    theme.foreground,
                );
                painter.text(
                    pos2(x, header.center().y + 9.0),
                    Align2::CENTER_CENTER,
                    year.to_string(),
                    font.clone(),
                    theme.foreground,
                );
            }
            return;
        }

        // The month and year toggles, spread between the arrows.
        let month_text = labels.months[usize::from(state.month - 1)].clone();
        let year_text = state.year.to_string();
        let galley = |text: &str| {
            crate::bidi::reorder(ui.painter().layout_no_wrap(
                text.to_owned(),
                font.clone(),
                theme.foreground,
            ))
        };
        let month_galley = galley(&month_text);
        let year_galley = galley(&year_text);
        let month_width = month_galley.size().x + 16.0;
        let year_width = year_galley.size().x + 16.0;
        let free = header.width() - 2.0 * m.cell - month_width - year_width;
        let gap = (free / 3.0).max(0.0);
        let month_rect = Rect::from_min_size(
            pos2((prev_rect.right() + gap).round(), prev_rect.top()),
            vec2(month_width, m.cell),
        );
        let year_rect = Rect::from_min_size(
            pos2((month_rect.right() + gap).round(), prev_rect.top()),
            vec2(year_width, m.cell),
        );
        for (rect, galley, view, name) in [
            (month_rect, month_galley, View::Month, "Choose month"),
            (year_rect, year_galley, View::Year, "Choose year"),
        ] {
            let response = item(ui, rect, id.with(name), true, enabled);
            let text = galley.text().to_owned();
            response.widget_info(|| {
                let mut info =
                    WidgetInfo::selected(Role::Button, enabled, state.view == view, name);
                info.current_text_value = Some(text.clone());
                info
            });
            let look = ItemState {
                active: state.view == view,
                hovered: response.hovered(),
                ..ItemState::default()
            };
            let (background, foreground) = item_look(theme, look);
            fill_item(painter, rect, m.radius, background);
            painter.galley_with_override_text_color(
                rect.center() - galley.size() / 2.0,
                galley,
                foreground,
            );
            if crate::keyboard_focused(&response) {
                paint::focus_ring(painter, rect, m.radius, theme);
            }
            if response.clicked() {
                state.view = if state.view == view { View::Day } else { view };
                if state.view == View::Year {
                    state.page = page_start(years, state.year);
                }
            }
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "the calendar's parts, passed down once"
    )]
    fn days(
        &self,
        ui: &mut Ui,
        painter: &Painter,
        theme: &Tokens,
        m: Metrics,
        labels: &CalendarLabels,
        layout: &Layout,
        id: Id,
        grid: &Response,
        state: &mut ViewState,
        selection: &mut Selection,
    ) {
        let enabled = ui.is_enabled();
        // The keyboard first, so the grid paints where it lands.
        if grid.has_focus() {
            lock_arrows(ui, grid.id);
            let (navs, pick) = ui.input(|input| {
                let count = |key| input.num_presses(key) as i64;
                let shift = input.modifiers.shift;
                let mut navs = Vec::new();
                let days = count(Key::ArrowRight) - count(Key::ArrowLeft)
                    + 7 * (count(Key::ArrowDown) - count(Key::ArrowUp));
                if days != 0 {
                    navs.push(Nav::Days(days));
                }
                let pages = (count(Key::PageDown) - count(Key::PageUp)) as i32;
                if pages != 0 {
                    navs.push(Nav::Months(if shift { pages * 12 } else { pages }));
                }
                if input.key_pressed(Key::Home) {
                    navs.push(Nav::WeekStart);
                }
                if input.key_pressed(Key::End) {
                    navs.push(Nav::WeekEnd);
                }
                (
                    navs,
                    input.key_pressed(Key::Enter) || input.key_pressed(Key::Space),
                )
            });
            for nav in navs {
                state.cursor = navigate(state.cursor, nav, self.first_day);
                (state.year, state.month) =
                    reveal((state.year, state.month), self.months, state.cursor);
            }
            if pick && !self.is_disabled(state.cursor) {
                *selection = selection.select(state.cursor);
            }
        } else if !(0..self.months).any(|i| {
            add_months(state.year, state.month, i as i32)
                == (state.cursor.year(), state.cursor.month())
        }) {
            // Keep the cursor on the shown month while the pointer pages.
            let day = state
                .cursor
                .day()
                .min(days_in_month(state.year, state.month));
            if let Some(cursor) = Date::new(state.year, state.month, day) {
                state.cursor = cursor;
            }
        }

        let day_font = FontId::proportional(m.text);
        let day_ink = crate::paint::cap_ink(ui.ctx(), &day_font);
        // Days drawn round (a look's pill corners) join a range into a band.
        let joined = m.radius * 2.0 >= m.cell - 0.5;
        let weekday_font = theme.shape.type_scale.caption.font_id(ui.ctx());
        // Measured once for the whole grid, not once a day.
        let weekday_ink = crate::paint::cap_ink(ui.ctx(), &weekday_font);
        for offset in 0..self.months {
            let (year, month) = add_months(state.year, state.month, offset as i32);
            let left = layout.body.left() + offset as f32 * (layout.month_width + MONTH_GAP);
            let top = layout.body.top();
            for column in 0..7 {
                let weekday = Weekday::from_days_from_monday(
                    i64::from(self.first_day.days_from_monday()) + column,
                );
                let center = pos2(left + (column as f32 + 0.5) * m.cell, top + m.cell / 2.0);
                if !painter
                    .clip_rect()
                    .intersects(Rect::from_center_size(center, vec2(2.0 * m.cell, m.cell)))
                {
                    continue;
                }
                crate::paint::text_with_ink(
                    painter,
                    center,
                    Align2::CENTER_CENTER,
                    &labels.weekdays[usize::from(weekday.days_from_monday())],
                    weekday_font.clone(),
                    theme.muted_foreground,
                    weekday_ink,
                );
            }
            for (row, week) in month_weeks(year, month, self.first_day).iter().enumerate() {
                for (column, &date) in week.iter().enumerate() {
                    let cell = Rect::from_min_size(
                        pos2(
                            left + column as f32 * m.cell,
                            top + (row as f32 + 1.0) * m.cell,
                        ),
                        Vec2::splat(m.cell),
                    );
                    let disabled = self.is_disabled(date);
                    let response = item(
                        ui,
                        cell,
                        id.with(("day", offset, date)),
                        false,
                        enabled && !disabled,
                    );
                    let active = selection.is_active(date);
                    // Named only when asked: most frames have no screen
                    // reader, and a month is 42 days.
                    response.widget_info(|| {
                        let label = long_date(labels, date);
                        WidgetInfo::selected(Role::Button, enabled && !disabled, active, &label)
                    });
                    if response.clicked() {
                        *selection = selection.select(date);
                        state.cursor = date;
                        grid.request_focus();
                    }
                    // A day the clip hides (a calendar scrolled out of
                    // view) paints nothing, its focus ring included.
                    if !painter.clip_rect().intersects(cell.expand(m.cell / 2.0)) {
                        continue;
                    }
                    let look = ItemState {
                        active: selection.is_active(date),
                        in_range: selection.in_range(date),
                        muted: date.month() != month || disabled,
                        disabled,
                        today: self.today == Some(date),
                        hovered: response.hovered(),
                    };
                    let (mut background, foreground) = item_look(theme, look);
                    if look.in_range && joined {
                        // Round days join a range into one band, round at
                        // its ends and at the ends of each week.
                        let (start, end) = selection.bounds();
                        let band = Rect::from_x_y_ranges(
                            if start == Some(date) {
                                cell.center().x
                            } else {
                                cell.left()
                            }..=if end == Some(date) {
                                cell.center().x
                            } else {
                                cell.right()
                            },
                            cell.y_range(),
                        );
                        let round = (m.cell / 2.0) as u8;
                        let corners = CornerRadius {
                            nw: if column == 0 { round } else { 0 },
                            sw: if column == 0 { round } else { 0 },
                            ne: if column == 6 { round } else { 0 },
                            se: if column == 6 { round } else { 0 },
                        };
                        painter.rect_filled(band, corners, theme.accent);
                        if background == theme.accent {
                            background = Color32::TRANSPARENT;
                        }
                    }
                    fill_item(painter, cell, m.radius, background);
                    crate::paint::text_with_ink(
                        painter,
                        cell.center(),
                        Align2::CENTER_CENTER,
                        day_number(date.day()),
                        day_font.clone(),
                        foreground,
                        day_ink,
                    );
                    if crate::keyboard_focused(grid)
                        && date == state.cursor
                        && date.month() == month
                    {
                        paint::focus_ring(painter, cell, m.radius, theme);
                    }
                }
            }
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "the calendar's parts, passed down once"
    )]
    fn month_picker(
        &self,
        ui: &mut Ui,
        painter: &Painter,
        theme: &Tokens,
        m: Metrics,
        labels: &CalendarLabels,
        layout: &Layout,
        id: Id,
        grid: &Response,
        state: &mut ViewState,
    ) {
        if grid.has_focus() {
            lock_arrows(ui, grid.id);
            let (moves, pick) = picker_keys(ui, 3);
            if moves != 0 {
                let month = (i32::from(state.month) - 1 + moves).clamp(0, 11);
                state.month = month as u8 + 1;
            }
            if pick {
                state.view = View::Day;
            }
        }
        let items: Vec<(i32, String)> = (1..=12)
            .map(|month| (month, labels.months[month as usize - 1].clone()))
            .collect();
        if let Some(month) = picker_grid(
            ui,
            painter,
            theme,
            m,
            layout.body,
            3,
            &items,
            i32::from(state.month),
            id.with("months"),
            grid.has_focus(),
        ) {
            state.month = month as u8;
            state.view = View::Day;
            grid.request_focus();
        }
        if state.view == View::Day {
            self.settle_cursor(state);
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "the calendar's parts, passed down once"
    )]
    fn year_picker(
        &self,
        ui: &mut Ui,
        painter: &Painter,
        theme: &Tokens,
        m: Metrics,
        layout: &Layout,
        years: &RangeInclusive<i32>,
        id: Id,
        grid: &Response,
        state: &mut ViewState,
    ) {
        if grid.has_focus() {
            lock_arrows(ui, grid.id);
            let (moves, pick) = picker_keys(ui, 5);
            if moves != 0 {
                state.year = (state.year + moves).clamp(*years.start(), *years.end());
                state.page = page_start(years, state.year);
            }
            if pick {
                state.view = View::Day;
            }
        }
        let end = (state.page + YEARS_PER_PAGE - 1).min(*years.end());
        let items: Vec<(i32, String)> = (state.page..=end).map(|y| (y, y.to_string())).collect();
        if let Some(year) = picker_grid(
            ui,
            painter,
            theme,
            m,
            layout.body,
            5,
            &items,
            state.year,
            id.with("years"),
            grid.has_focus(),
        ) {
            state.year = year;
            state.view = View::Day;
            grid.request_focus();
        }
        if state.view == View::Day {
            self.settle_cursor(state);
        }
    }

    /// Moves the cursor into the month just chosen.
    fn settle_cursor(&self, state: &mut ViewState) {
        let day = state
            .cursor
            .day()
            .min(days_in_month(state.year, state.month));
        if let Some(cursor) = Date::new(state.year, state.month, day) {
            state.cursor = cursor;
        }
    }
}

/// Keeps the arrow keys on the focused grid instead of moving focus.
fn lock_arrows(ui: &Ui, id: Id) {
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
}

/// A picker grid's key moves (`columns` per row) and whether Enter or
/// Space was pressed.
fn picker_keys(ui: &Ui, columns: i32) -> (i32, bool) {
    ui.input(|input| {
        let count = |key| input.num_presses(key) as i32;
        (
            count(Key::ArrowRight) - count(Key::ArrowLeft)
                + columns * (count(Key::ArrowDown) - count(Key::ArrowUp)),
            input.key_pressed(Key::Enter) || input.key_pressed(Key::Space),
        )
    })
}

/// The month or year grid: `columns` items a row, the current one
/// filled. Returns the item clicked.
#[allow(clippy::too_many_arguments, reason = "a grid's look and contents")]
fn picker_grid(
    ui: &mut Ui,
    painter: &Painter,
    theme: &Tokens,
    m: Metrics,
    body: Rect,
    columns: usize,
    items: &[(i32, String)],
    current: i32,
    id: Id,
    focused: bool,
) -> Option<i32> {
    let enabled = ui.is_enabled();
    let width = (body.width() - PICKER_GAP * (columns as f32 - 1.0)) / columns as f32;
    let font = theme.shape.type_scale.caption.font_id(ui.ctx());
    let mut clicked = None;
    for (index, (value, text)) in items.iter().enumerate() {
        let (row, column) = (index / columns, index % columns);
        let rect = Rect::from_min_size(
            pos2(
                (body.left() + column as f32 * (width + PICKER_GAP)).round(),
                body.top() + row as f32 * (m.cell + 2.0 * PICKER_MARGIN) + PICKER_MARGIN,
            ),
            vec2(width.floor(), m.cell),
        );
        let response = item(ui, rect, id.with(value), false, enabled);
        let active = *value == current;
        response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, active, text));
        let look = ItemState {
            active,
            hovered: response.hovered(),
            ..ItemState::default()
        };
        let (background, foreground) = item_look(theme, look);
        fill_item(painter, rect, m.radius, background);
        crate::paint::text(
            painter,
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            font.clone(),
            foreground,
        );
        if focused && active && crate::focus::keyboard_active(ui.ctx()) {
            paint::focus_ring(painter, rect, m.radius, theme);
        }
        if response.clicked() {
            clicked = Some(*value);
        }
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date::new(year, month, day).unwrap()
    }

    /// The grid's day numbers are the days' own numbers.
    #[test]
    fn day_numbers_are_the_days_digits() {
        for day in 1..=31_u8 {
            assert_eq!(day_number(day), day.to_string());
        }
    }

    #[test]
    fn a_range_picks_its_start_then_a_later_end() {
        let empty = Selection::Range(None, None);
        let started = empty.select(date(2026, 11, 10));
        assert_eq!(started, Selection::Range(Some(date(2026, 11, 10)), None));
        assert!(!started.is_complete());
        let done = started.select(date(2026, 11, 14));
        assert!(done.is_complete());
        assert!(done.in_range(date(2026, 11, 12)));
        assert!(!done.in_range(date(2026, 11, 15)));
        // An earlier second click starts over, as does a click once done.
        assert_eq!(
            started.select(date(2026, 11, 2)),
            Selection::Range(Some(date(2026, 11, 2)), None)
        );
        assert_eq!(
            done.select(date(2026, 12, 1)),
            Selection::Range(Some(date(2026, 12, 1)), None)
        );
        assert_eq!(
            Selection::Single(None).select(date(2026, 1, 1)),
            Selection::Single(Some(date(2026, 1, 1)))
        );
    }

    #[test]
    fn the_keyboard_walks_days_weeks_and_months() {
        let tuesday = date(2026, 11, 24);
        assert_eq!(
            navigate(tuesday, Nav::Days(7), Weekday::Sunday),
            date(2026, 12, 1)
        );
        assert_eq!(
            navigate(tuesday, Nav::Months(-1), Weekday::Sunday),
            date(2026, 10, 24)
        );
        assert_eq!(
            navigate(tuesday, Nav::WeekStart, Weekday::Sunday),
            date(2026, 11, 22)
        );
        assert_eq!(
            navigate(tuesday, Nav::WeekStart, Weekday::Monday),
            date(2026, 11, 23)
        );
        assert_eq!(
            navigate(tuesday, Nav::WeekEnd, Weekday::Monday),
            date(2026, 11, 29)
        );
        assert_eq!(
            navigate(tuesday, Nav::WeekEnd, Weekday::Sunday),
            date(2026, 11, 28)
        );
    }

    #[test]
    fn the_shown_months_follow_the_cursor() {
        assert_eq!(reveal((2026, 11), 1, date(2026, 12, 1)), (2026, 12));
        assert_eq!(reveal((2026, 11), 2, date(2026, 12, 1)), (2026, 11));
        assert_eq!(reveal((2026, 11), 2, date(2027, 1, 1)), (2026, 12));
        assert_eq!(reveal((2026, 11), 2, date(2026, 10, 31)), (2026, 10));
    }

    #[test]
    fn year_pages_hold_twenty_years() {
        let years = 1976..=2075;
        assert_eq!(page_start(&years, 1976), 1976);
        assert_eq!(page_start(&years, 2026), 2016);
        assert_eq!(page_start(&years, 2100), 2056);
    }

    #[test]
    fn items_take_gpui_kits_colours() {
        let theme = Tokens::light();
        let plain = item_look(&theme, ItemState::default());
        assert_eq!(plain, (Color32::TRANSPARENT, theme.foreground));
        let active = item_look(
            &theme,
            ItemState {
                active: true,
                today: true,
                hovered: true,
                ..ItemState::default()
            },
        );
        assert_eq!(active, (theme.primary.background, theme.primary.foreground));
        let today = item_look(
            &theme,
            ItemState {
                today: true,
                ..ItemState::default()
            },
        );
        assert_eq!(today, (theme.accent, theme.accent_foreground));
        let hovered = item_look(
            &theme,
            ItemState {
                hovered: true,
                ..ItemState::default()
            },
        );
        assert_eq!(hovered.0, theme.secondary.hover);
        let disabled = item_look(
            &theme,
            ItemState {
                muted: true,
                disabled: true,
                hovered: true,
                ..ItemState::default()
            },
        );
        assert_eq!(
            disabled,
            (
                Color32::TRANSPARENT,
                with_opacity(theme.muted_foreground, 0.5)
            )
        );
    }

    #[test]
    fn a_calendar_is_seven_days_wide_plus_padding() {
        let mut sizes = Vec::new();
        crate::test_ui(|ui| {
            let mut day = Some(date(2026, 11, 24));
            sizes.push(ui.add(Calendar::new(&mut day)).rect.size());
            sizes.push(
                ui.add(Calendar::new(&mut day).size(Size::Small).id_salt(1))
                    .rect
                    .size(),
            );
            let mut range = DateRange::default();
            sizes.push(
                ui.add(
                    Calendar::range(&mut range)
                        .today(Some(date(2026, 11, 24)))
                        .number_of_months(2),
                )
                .rect
                .size(),
            );
        });
        // November 2026 is five Sunday-first weeks: header, gap, weekdays
        // and five rows, inside 12 points of padding.
        assert_eq!(
            sizes[0],
            vec2(7.0 * 32.0 + 24.0, 32.0 + 2.0 + 6.0 * 32.0 + 24.0)
        );
        assert_eq!(sizes[1].x, 7.0 * 28.0 + 24.0);
        assert_eq!(sizes[2].x, 2.0 * 7.0 * 32.0 + 24.0 + 24.0);
    }

    /// Days with no background paint no fill, and a selected day still
    /// paints its own.
    #[test]
    fn plain_days_paint_no_fill() {
        let ctx = egui::Context::default();
        let theme = crate::tokens(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let mut day = Some(date(2026, 11, 24));
            ui.add(Calendar::new(&mut day));
        });
        output.textures_delta.clear();
        let fills: Vec<Color32> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) => Some(rect.fill),
                _ => None,
            })
            .collect();
        assert!(!fills.contains(&Color32::TRANSPARENT));
        assert!(fills.contains(&theme.primary.background));
    }

    /// A calendar the clip hides, scrolled out of view, paints none of
    /// its days or weekdays; in view, it paints them.
    #[test]
    fn days_out_of_the_clip_paint_nothing() {
        let texts = |clip: Option<Rect>| {
            let ctx = egui::Context::default();
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                if let Some(clip) = clip {
                    ui.set_clip_rect(clip);
                }
                let mut day = Some(date(2026, 11, 24));
                ui.add(Calendar::new(&mut day));
            });
            output.textures_delta.clear();
            output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let shown = texts(None);
        assert!(shown.iter().any(|text| text == "24"));
        let hidden = texts(Some(Rect::from_min_size(
            pos2(5000.0, 5000.0),
            vec2(10.0, 10.0),
        )));
        assert!(!hidden.iter().any(|text| text == "24" || text == "Mo"));
    }

    #[test]
    fn disabled_dates_combine() {
        let mut day = None;
        let calendar = Calendar::new(&mut day)
            .min(date(2026, 11, 3))
            .disabled_weekdays(vec![Weekday::Sunday])
            .disabled_dates(|d| d.day() == 20);
        assert!(calendar.is_disabled(date(2026, 11, 2)));
        assert!(calendar.is_disabled(date(2026, 11, 8)));
        assert!(calendar.is_disabled(date(2026, 11, 20)));
        assert!(!calendar.is_disabled(date(2026, 11, 24)));
    }
}
