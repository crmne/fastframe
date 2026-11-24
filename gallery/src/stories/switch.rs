use eframe::egui;
use fastframe_ui::{Size, Switch, theme};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Switch",
    slug: "switch",
    description: "Turns a setting on or off at once, in three sizes, with a label on either side.",
    show,
};

pub(crate) struct State {
    updates: bool,
    alerts: bool,
    transcribe: bool,
    success: bool,
    danger: bool,
    sizes: [bool; 3],
}

impl Default for State {
    fn default() -> Self {
        Self {
            updates: true,
            alerts: false,
            transcribe: true,
            success: true,
            danger: false,
            sizes: [true; 3],
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.switch;
    let theme = theme(ui.ctx());

    section(ui, "Default", |ui| {
        // docs:begin default
        ui.vertical(|ui| {
            ui.set_max_width(400.0);
            let settings = [
                (
                    "Product updates",
                    "New features and release notes.",
                    &mut state.updates,
                ),
                (
                    "Security alerts",
                    "Important activity on your account.",
                    &mut state.alerts,
                ),
            ];
            for (index, (title, detail, on)) in settings.into_iter().enumerate() {
                if index > 0 {
                    ui.separator();
                }
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(title);
                        ui.label(egui::RichText::new(detail).color(theme.muted_foreground));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(Switch::new(on)).on_hover_text(title);
                    });
                });
            }
        });
        // docs:end
    });

    section(ui, "Long labels", |ui| {
        // docs:begin long-labels
        ui.vertical(|ui| {
            ui.set_max_width(320.0);
            ui.add(
                Switch::new(&mut state.transcribe)
                    .label("Automatically transcribe downloaded episodes"),
            );
            ui.add(
                Switch::new(&mut true)
                    .label("Automatically download new episodes")
                    .disabled(true),
            );
        });
        // docs:end
    });

    section(ui, "Disabled", |ui| {
        // docs:begin disabled
        ui.add(Switch::new(&mut false).disabled(true));
        ui.add(Switch::new(&mut true).label("Airplane mode").disabled(true));
        // docs:end
    });

    section(ui, "Color", |ui| {
        // docs:begin color
        ui.add(
            Switch::new(&mut state.success)
                .label("Success")
                .color(theme.success.background),
        );
        ui.add(
            Switch::new(&mut state.danger)
                .label("Destructive")
                .color(theme.danger.background),
        );
        ui.add(
            Switch::new(&mut true)
                .label("Disabled")
                .color(theme.success.background)
                .disabled(true),
        );
        // docs:end
    });

    section(ui, "Sizes and label side", |ui| {
        // docs:begin sizes
        let [small, medium, large] = &mut state.sizes;
        ui.add(Switch::new(small).size(Size::Small).label("Small"));
        ui.add(Switch::new(medium).label("Medium"));
        ui.add(
            Switch::new(large)
                .size(Size::Large)
                .label("Large, label first")
                .label_first(),
        );
        // docs:end
    });
}
