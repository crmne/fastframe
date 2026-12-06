use eframe::egui;
use fastframe_ui::{Rating, Size, tokens};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Rating",
    slug: "rating",
    description: "A row of stars to rate with. Clicking the current rating clears it.",
    show,
};

pub(crate) struct State {
    value: usize,
}

impl Default for State {
    fn default() -> Self {
        Self { value: 3 }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.rating;
    let theme = tokens(ui.ctx());

    section(ui, "Default", |ui| {
        // docs:begin default
        ui.add(Rating::new(&mut state.value).label("Rating"));
        ui.label(format!("{} of 5", state.value));
        // docs:end
    });

    section(ui, "Disabled", |ui| {
        // docs:begin disabled
        ui.add(Rating::new(&mut 2).color(theme.hues.green).disabled(true));
        // docs:end
    });

    section(ui, "Color", |ui| {
        // docs:begin color
        ui.add(Rating::new(&mut state.value).color(theme.hues.green));
        // docs:end
    });

    section(ui, "Sizes", |ui| {
        // docs:begin sizes
        ui.vertical(|ui| {
            for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                ui.add(Rating::new(&mut state.value).size(size));
            }
        });
        // docs:end
    });
}
