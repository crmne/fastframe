use eframe::egui;
use fastframe_ui::{Checkbox, Size};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Checkbox",
    slug: "checkbox",
    description: "Turns an option on or off, with an optional description and a mixed state for groups.",
    show,
};

pub(crate) struct State {
    updates: bool,
    remember: bool,
    unlabelled: bool,
    files: [bool; 3],
    automatic: bool,
    notify: bool,
    sizes: [bool; 4],
}

impl Default for State {
    fn default() -> Self {
        Self {
            updates: true,
            remember: false,
            unlabelled: true,
            files: [true, false, true],
            automatic: true,
            notify: false,
            sizes: [true; 4],
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.checkbox;

    section(ui, "Default", |ui| {
        // docs:begin default
        ui.add(Checkbox::new(&mut state.updates, "Product updates"));
        ui.add(Checkbox::new(&mut state.remember, "Remember this device"));
        // docs:end
    });

    section(ui, "Without label", |ui| {
        // docs:begin without-label
        ui.add(Checkbox::without_label(&mut state.unlabelled))
            .on_hover_text("Select row");
        // docs:end
    });

    section(ui, "Indeterminate", |ui| {
        // docs:begin indeterminate
        ui.vertical(|ui| {
            let all = state.files.iter().all(|checked| *checked);
            let some = state.files.iter().any(|checked| *checked);
            let mut group = all;
            if ui
                .add(Checkbox::new(&mut group, "All files").indeterminate(some && !all))
                .changed()
            {
                state.files = [group; 3];
            }
            for (checked, name) in
                state
                    .files
                    .iter_mut()
                    .zip(["README.md", "Cargo.toml", "main.rs"])
            {
                ui.horizontal(|ui| {
                    ui.add_space(24.0);
                    ui.add(Checkbox::new(checked, name));
                });
            }
        });
        // docs:end
    });

    section(ui, "Disabled", |ui| {
        // docs:begin disabled
        ui.add(Checkbox::new(&mut true, "Checked").disabled(true));
        ui.add_space(16.0);
        ui.add(Checkbox::new(&mut false, "Unchecked").disabled(true));
        // docs:end
    });

    section(ui, "Labels", |ui| {
        // docs:begin labels
        ui.vertical(|ui| {
            ui.set_max_width(320.0);
            ui.spacing_mut().item_spacing.y = 20.0;
            ui.add(
                Checkbox::new(&mut state.automatic, "Automatic updates")
                    .description("Download updates when the application is idle."),
            );
            ui.add(Checkbox::new(
                &mut state.notify,
                "Notify me when a new device signs in to my account",
            ));
        });
        // docs:end
    });

    section(ui, "Sizes", |ui| {
        // docs:begin sizes
        let sizes = [Size::XSmall, Size::Small, Size::Medium, Size::Large];
        let labels = ["Extra small", "Small", "Medium", "Large"];
        for ((checked, size), label) in state.sizes.iter_mut().zip(sizes).zip(labels) {
            ui.add(Checkbox::new(checked, label).size(size));
        }
        // docs:end
    });
}
