use eframe::egui;
use fastframe_ui::{Button, GroupBox};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "GroupBox",
    slug: "group-box",
    description: "Groups related controls under a muted title, on a plain, filled or outlined surface.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    email: [bool; 3],
    private_profile: bool,
    private_contributions: bool,
    theme: usize,
    compact_private: bool,
}

/// Lays an example out 512 points wide.
fn column(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.set_width(512.0_f32.min(ui.available_width()));
        add(ui);
    });
}

/// A label on the left and a checkbox on the right.
fn setting(ui: &mut egui::Ui, label: &str, checked: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.checkbox(checked, "");
        });
    });
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.group_box;

    section(ui, "Default", |ui| {
        column(ui, |ui| {
            // docs:begin default
            GroupBox::new().title("Email notifications").show(ui, |ui| {
                let labels = ["All activity", "Product updates", "Account activity"];
                for (checked, label) in state.email.iter_mut().zip(labels) {
                    ui.checkbox(checked, label);
                }
                ui.add(Button::primary("Save preferences"));
            });
            // docs:end
        });
    });

    section(ui, "Filled", |ui| {
        column(ui, |ui| {
            // docs:begin filled
            GroupBox::new()
                .fill()
                .title("Contributions & activity")
                .footer("Private contributions never reveal repository names.")
                .show(ui, |ui| {
                    setting(
                        ui,
                        "Make profile private and hide activity",
                        &mut state.private_profile,
                    );
                    setting(
                        ui,
                        "Include private contributions on my profile",
                        &mut state.private_contributions,
                    );
                    ui.add(Button::primary("Save"));
                });
            // docs:end
        });
    });

    section(ui, "Outlined", |ui| {
        column(ui, |ui| {
            // docs:begin outlined
            GroupBox::new()
                .outline()
                .title("Appearance")
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.radio_value(&mut state.theme, 0, "Light");
                        ui.radio_value(&mut state.theme, 1, "Dark");
                        ui.radio_value(&mut state.theme, 2, "System");
                    });
                });
            // docs:end
        });
    });

    section(ui, "Without title", |ui| {
        column(ui, |ui| {
            // docs:begin untitled
            GroupBox::new().outline().show(ui, |ui| {
                setting(
                    ui,
                    "Make profile private and hide activity",
                    &mut state.compact_private,
                );
            });
            // docs:end
        });
    });
}
