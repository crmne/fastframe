use eframe::egui;
use fastframe_ui::{Calendar, Date, DateRange, Size, Weekday};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Calendar",
    slug: "calendar",
    description: "Picks a date or a range on a month grid, with month and year views, today marked and disabled dates.",
    show,
};

/// The gallery's fixed "today", so every screenshot shows the same month.
fn today() -> Date {
    Date::new(2026, 11, 24).expect("a real date")
}

pub(crate) struct State {
    day: Option<Date>,
    monday: Option<Date>,
    stay: DateRange,
    weekday: Option<Date>,
    small: Option<Date>,
    large: Option<Date>,
}

impl Default for State {
    fn default() -> Self {
        let today = today();
        Self {
            day: Some(today),
            monday: None,
            stay: DateRange::new(today.add_days(3), today.add_days(10)),
            weekday: None,
            small: None,
            large: None,
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.calendar;
    let day = today();
    let today = Some(day);

    section(ui, "Single month", |ui| {
        // docs:begin single
        ui.add(Calendar::new(&mut state.day).today(today));
        ui.add(
            Calendar::new(&mut state.monday)
                .today(today)
                .first_day_of_week(Weekday::Monday),
        );
        // docs:end
    });

    section(ui, "Multiple months", |ui| {
        // docs:begin range
        ui.add(
            Calendar::range(&mut state.stay)
                .today(today)
                .number_of_months(3),
        );
        // docs:end
    });

    section(ui, "Disabled dates", |ui| {
        // docs:begin disabled
        // Weekends and anything before today are off limits.
        ui.add(
            Calendar::new(&mut state.weekday)
                .today(today)
                .min(day)
                .disabled_weekdays(&[Weekday::Saturday, Weekday::Sunday]),
        );
        // docs:end
    });

    section(ui, "Sizes", |ui| {
        // docs:begin sizes
        ui.add(
            Calendar::new(&mut state.small)
                .today(today)
                .size(Size::Small),
        );
        ui.add(
            Calendar::new(&mut state.large)
                .today(today)
                .size(Size::Large),
        );
        // docs:end
    });
}
