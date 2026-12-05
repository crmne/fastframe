use eframe::egui;
use fastframe_ui::{Button, ButtonGroup, Size, Tint, button_styles};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Button group",
    slug: "button-group",
    description: "Buttons joined into one strip, sharing their outline, as actions or a toggle group.",
    show,
};

pub(crate) struct State {
    options: Vec<usize>,
    align: Vec<usize>,
    clicks: u32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            options: vec![2],
            align: vec![0],
            clicks: 0,
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.button_group;
    let disabled = state.options.contains(&0);
    let compact = state.options.contains(&3);

    section(ui, "Horizontal group", |ui| {
        // docs:begin horizontal
        let mut group = ButtonGroup::new()
            .style(&button_styles::Outline)
            .disabled(disabled)
            .buttons(["One", "Two", "Three"].map(Button::new));
        if compact {
            group = group.compact();
        }
        if group.show(ui).clicked.is_some() {
            state.clicks += 1;
        }
        ui.label(format!("Clicked {} times", state.clicks));
        // docs:end
    });

    section(ui, "Vertical group", |ui| {
        // docs:begin vertical
        ui.add(
            ButtonGroup::new()
                .style(&button_styles::Outline)
                .vertical(true)
                .disabled(disabled)
                .buttons(["One", "Two", "A longer third"].map(Button::new)),
        );
        // docs:end
    });

    section(ui, "Selection group", |ui| {
        // docs:begin selection
        ui.add(
            ButtonGroup::new()
                .style(&button_styles::Outline)
                .compact()
                .multiple(true)
                .buttons(["Disabled", "Loading", "Selected", "Compact"].map(Button::new))
                .selection(&mut state.options),
        );
        // docs:end
    });

    section(ui, "Single choice", |ui| {
        // docs:begin single
        ui.add(
            ButtonGroup::new()
                .buttons(["Left", "Centre", "Right"].map(Button::new))
                .selection(&mut state.align),
        );
        ui.add(
            ButtonGroup::new()
                .tint(Tint::Primary)
                .size(Size::Small)
                .buttons(["Day", "Week", "Month"].map(Button::new)),
        );
        // docs:end
    });
}
