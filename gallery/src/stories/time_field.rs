use eframe::egui;
use fastframe_ui::{HourCycle, Size, Time, TimeField, TimePrecision};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Time field",
    slug: "time-field",
    description: "A time of day typed into segments, stepped with the arrow keys, on a 24- or 12-hour clock.",
    show,
};

pub(crate) struct State {
    meeting: Time,
    precise: Time,
    alarm: Time,
    sizes: Time,
}

impl Default for State {
    fn default() -> Self {
        let time = |h, m, s| Time::new(h, m, s).unwrap_or(Time::MIDNIGHT);
        Self {
            meeting: time(9, 30, 0),
            precise: time(14, 5, 42),
            alarm: time(18, 45, 0),
            sizes: time(12, 0, 0),
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.time_field;

    section(ui, "Default", |ui| {
        // docs:begin default
        ui.add(TimeField::new(&mut state.meeting).label("Meeting"));
        ui.label(format!("{}", state.meeting));
        // docs:end
    });

    section(ui, "With seconds", |ui| {
        // docs:begin seconds
        ui.add(TimeField::new(&mut state.precise).precision(TimePrecision::Second));
        // docs:end
    });

    section(ui, "12-hour clock", |ui| {
        // docs:begin twelve
        ui.add(TimeField::new(&mut state.alarm).hour_cycle(HourCycle::H12));
        ui.add(
            TimeField::new(&mut state.alarm)
                .hour_cycle(HourCycle::H12)
                .precision(TimePrecision::Second)
                .id_salt("alarm-seconds"),
        );
        // docs:end
    });

    section(ui, "Sizes", |ui| {
        // docs:begin sizes
        for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
            ui.add(TimeField::new(&mut state.sizes).size(size).id_salt(size));
        }
        // docs:end
    });

    section(ui, "Disabled", |ui| {
        // docs:begin disabled
        let mut time = Time::new(8, 0, 0).unwrap_or(Time::MIDNIGHT);
        ui.add(TimeField::new(&mut time).disabled(true));
        // docs:end
    });

    section(ui, "Invalid", |ui| {
        // docs:begin invalid
        let mut time = Time::new(1, 0, 0).unwrap_or(Time::MIDNIGHT);
        ui.add(TimeField::new(&mut time).invalid(true));
        // docs:end
    });
}
