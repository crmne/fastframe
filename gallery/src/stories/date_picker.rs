use eframe::egui;
use fastframe_ui::{
    Date, DatePicker, DatePickerConfiguration, DatePickerStyle, DatePreset, DateRange, Size, UiExt,
    Weekday, date_picker_styles, tokens,
};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Date picker",
    slug: "date-picker",
    description: "Picks a date or a range on a month calendar, with month and year views, today marked, presets and disabled dates: a field that opens the calendar in a popover, or the calendar shown in place.",
    show,
};

/// The gallery's fixed "today", so every screenshot shows the same month.
fn today() -> Date {
    Date::new(2026, 11, 24).expect("a real date")
}

pub(crate) struct State {
    due: Option<Date>,
    weekday: Option<Date>,
    future: Option<Date>,
    trip: DateRange,
    empty: DateRange,
    birthday: Option<Date>,
    plain: Option<Date>,
    small: Option<Date>,
    day: Option<Date>,
    monday: Option<Date>,
    stay: DateRange,
    workday: Option<Date>,
    small_calendar: Option<Date>,
    large_calendar: Option<Date>,
    inline_due: Option<Date>,
    area_start: Option<Date>,
    area_end: Option<Date>,
    own: Option<Date>,
}

impl Default for State {
    fn default() -> Self {
        let today = today();
        Self {
            due: Some(today),
            weekday: None,
            future: None,
            trip: DateRange::new(today.add_days(-7), today),
            empty: DateRange::default(),
            birthday: None,
            plain: None,
            small: None,
            day: Some(today),
            monday: None,
            stay: DateRange::new(today.add_days(3), today.add_days(10)),
            workday: None,
            small_calendar: None,
            large_calendar: None,
            inline_due: Some(today),
            area_start: None,
            area_end: None,
            own: Some(today),
        }
    }
}

// docs:begin custom-style
/// The value over a line that lights up while the picker has focus, with
/// no box: the picker still opens its popover, takes the keyboard and
/// speaks to screen readers as every other one does.
struct Underlined;

impl DatePickerStyle for Underlined {
    fn paint(&self, ui: &egui::Ui, picker: &DatePickerConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let line = if picker.state.focused {
            theme.ring
        } else {
            theme.border
        };
        let bottom = picker.rect.bottom() - 0.5;
        picker
            .painter()
            .hline(picker.rect.x_range(), bottom, egui::Stroke::new(1.0, line));
        picker.paint_value(ui, &theme);
        picker.paint_icon(&theme);
    }
}
// docs:end

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.date_picker;
    let today = today();

    section(ui, "Default", |ui| {
        // docs:begin default
        let presets = vec![
            DatePreset::single("Yesterday", today.add_days(-1)),
            DatePreset::single("Today", today),
            DatePreset::single("A week from now", today.add_days(7)),
        ];
        ui.add(
            DatePicker::new(&mut state.due)
                .today(Some(today))
                .cleanable(true)
                .presets(presets)
                .default_open(true)
                .width(260.0),
        );
        // docs:end
    });

    section(ui, "Disabled dates", |ui| {
        // docs:begin disabled
        ui.add(
            DatePicker::new(&mut state.weekday)
                .today(Some(today))
                .placeholder("A weekday")
                .disabled_weekdays(&[Weekday::Saturday, Weekday::Sunday])
                .width(200.0),
        );
        ui.add(
            DatePicker::new(&mut state.future)
                .today(Some(today))
                .placeholder("From today on")
                .min(today)
                .first_day_of_week(Weekday::Monday)
                .width(200.0),
        );
        // docs:end
    });

    section(ui, "Date range", |ui| {
        // docs:begin range
        let presets = vec![
            DatePreset::range("Last 7 days", today.add_days(-7), today),
            DatePreset::range("Last 30 days", today.add_days(-30), today),
            DatePreset::range("Next 7 days", today, today.add_days(7)),
        ];
        ui.add(
            DatePicker::range(&mut state.trip)
                .today(Some(today))
                .number_of_months(2)
                .cleanable(true)
                .presets(presets.clone())
                .width(260.0),
        );
        ui.add(
            DatePicker::range(&mut state.empty)
                .today(Some(today))
                .placeholder("Range mode picker")
                .cleanable(true)
                .presets(presets)
                .width(260.0),
        );
        // docs:end
    });

    section(ui, "Year range", |ui| {
        // docs:begin years
        ui.add(
            DatePicker::new(&mut state.birthday)
                .today(Some(today))
                .year_range(1900..=2026)
                .max(today)
                .placeholder("Select birthday")
                .cleanable(true)
                .width(260.0),
        );
        // docs:end
    });

    section(ui, "Sizes and states", |ui| {
        // docs:begin states
        ui.add(
            DatePicker::new(&mut state.small)
                .today(Some(today))
                .size(Size::Small)
                .width(200.0),
        );
        ui.add(
            DatePicker::new(&mut state.plain)
                .today(Some(today))
                .placeholder("Without appearance")
                .appearance(false)
                .width(200.0),
        );
        let mut none = None;
        ui.add(DatePicker::new(&mut none).disabled(true).width(200.0));
        // docs:end
    });

    section(ui, "Graphical", |ui| {
        // docs:begin graphical
        // The calendar shown in place.
        ui.add(
            DatePicker::new(&mut state.day)
                .style(&date_picker_styles::Graphical)
                .today(Some(today)),
        );
        ui.add(
            DatePicker::new(&mut state.monday)
                .style(&date_picker_styles::Graphical)
                .today(Some(today))
                .first_day_of_week(Weekday::Monday),
        );
        // docs:end
    });

    section(ui, "Graphical, several months", |ui| {
        // docs:begin graphical-range
        ui.add(
            DatePicker::range(&mut state.stay)
                .style(&date_picker_styles::Graphical)
                .today(Some(today))
                .number_of_months(3),
        );
        // docs:end
    });

    section(ui, "Graphical, disabled dates", |ui| {
        // docs:begin graphical-disabled
        // Weekends and anything before today are off limits.
        ui.add(
            DatePicker::new(&mut state.workday)
                .style(&date_picker_styles::Graphical)
                .today(Some(today))
                .min(today)
                .disabled_weekdays(&[Weekday::Saturday, Weekday::Sunday]),
        );
        // docs:end
    });

    section(ui, "Graphical sizes", |ui| {
        // docs:begin graphical-sizes
        ui.add(
            DatePicker::new(&mut state.small_calendar)
                .style(&date_picker_styles::Graphical)
                .today(Some(today))
                .size(Size::Small),
        );
        ui.add(
            DatePicker::new(&mut state.large_calendar)
                .style(&date_picker_styles::Graphical)
                .today(Some(today))
                .size(Size::Large),
        );
        // docs:end
    });

    section(ui, "A style for a whole area", |ui| {
        // docs:begin environment
        // Every picker inside takes the style and size, unless it picks
        // its own.
        ui.control_size(Size::Small, |ui| {
            ui.date_picker_style(date_picker_styles::Graphical, |ui| {
                ui.add(DatePicker::new(&mut state.area_start).today(Some(today)));
                ui.add(
                    DatePicker::new(&mut state.area_end)
                        .style(&date_picker_styles::Field)
                        .today(Some(today))
                        .placeholder("Ends")
                        .width(200.0),
                );
            });
        });
        // docs:end
    });

    section(ui, "Your own style", |ui| {
        // docs:begin your-own
        ui.date_picker_style(Underlined, |ui| {
            ui.add(
                DatePicker::new(&mut state.own)
                    .today(Some(today))
                    .cleanable(true)
                    .width(200.0),
            );
            ui.add(
                DatePicker::new(&mut state.inline_due)
                    .today(Some(today))
                    .placeholder("Due")
                    .width(200.0),
            );
        });
        // docs:end
    });
}
