use eframe::egui;
use fastframe_ui::{Size, Toggle, ToggleGroup};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Toggle",
    slug: "toggle",
    description: "A button that stays pressed while on, alone or in a group that allows several or one.",
    show,
};

pub(crate) struct State {
    preview: bool,
    favourite: bool,
    ghost: [bool; 3],
    outline: [bool; 3],
    formatting: [bool; 3],
    period: Option<usize>,
    density: Option<usize>,
    sizes: [bool; 4],
}

impl Default for State {
    fn default() -> Self {
        Self {
            preview: true,
            favourite: false,
            ghost: [true, false, false],
            outline: [false, true, false],
            formatting: [true, false, true],
            period: Some(1),
            density: Some(0),
            sizes: [true, false, true, false],
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.toggle;

    section(ui, "Default", |ui| {
        // docs:begin default
        ui.add(Toggle::new(&mut state.preview, "Preview"));
        ui.add(Toggle::new(&mut state.favourite, "★"))
            .on_hover_text("Favourite");
        ui.add(Toggle::new(&mut true, "Disabled").disabled(true));
        // docs:end
    });

    section(ui, "Variants", |ui| {
        // docs:begin variants
        ui.vertical(|ui| {
            ui.label("Ghost");
            ui.add(
                ToggleGroup::new(&mut state.ghost)
                    .label("B")
                    .label("I")
                    .label("U"),
            );
            ui.add_space(8.0);
            ui.label("Outline");
            ui.add(
                ToggleGroup::new(&mut state.outline)
                    .outline()
                    .label("B")
                    .label("I")
                    .label("U"),
            );
        });
        // docs:end
    });

    section(ui, "Group", |ui| {
        // docs:begin group
        ui.add(
            ToggleGroup::new(&mut state.formatting)
                .segmented()
                .outline()
                .label("Bold")
                .label("Italic")
                .label("Code"),
        );
        // docs:end
    });

    section(ui, "Single selection", |ui| {
        // docs:begin single
        ui.vertical(|ui| {
            ui.add(
                ToggleGroup::single(&mut state.period)
                    .segmented()
                    .outline()
                    .label("Day")
                    .label("Week")
                    .label("Month"),
            );
            ui.add_space(4.0);
            ui.add(
                ToggleGroup::single(&mut state.density)
                    .label("Compact")
                    .label("Comfortable")
                    .label("Spacious"),
            );
        });
        // docs:end
    });

    section(ui, "Sizes", |ui| {
        // docs:begin sizes
        let sizes = [Size::XSmall, Size::Small, Size::Medium, Size::Large];
        let labels = ["Extra small", "Small", "Medium", "Large"];
        for ((on, size), label) in state.sizes.iter_mut().zip(sizes).zip(labels) {
            ui.add(Toggle::new(on, label).outline().size(size));
        }
        // docs:end
    });
}
