use eframe::egui;
use fastframe_ui::{Date, DatePicker, DatePreset, DateRange, Size, Weekday};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Date picker",
    slug: "date-picker",
    description: "A field that opens a calendar in a popover to pick a date or a range, with presets and disabled dates.",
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
        }
    }
}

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
}
