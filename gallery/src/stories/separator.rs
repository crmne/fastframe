use eframe::egui;
use fastframe_ui::{Separator, tokens};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Separator",
    slug: "separator",
    description: "A thin rule between pieces of content: horizontal or vertical, solid or dashed, with an optional label.",
    show,
};

pub(crate) struct State {
    label: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            label: "Or continue with".to_owned(),
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.separator;
    section(ui, "Horizontal", |ui| {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width().min(520.0));
            ui.spacing_mut().item_spacing.y = 16.0;
            // docs:begin horizontal
            ui.add(Separator::horizontal());
            ui.add(Separator::horizontal().label("With Label"));
            ui.add(Separator::horizontal().dashed());
            ui.add(Separator::horizontal().dashed().label("Dashed With Label"));
            // docs:end
        });
    });

    section(ui, "Vertical", |ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        // docs:begin vertical
        ui.add(Separator::vertical().length(100.0));
        ui.add(Separator::vertical().length(100.0).label("Solid"));
        ui.add(Separator::vertical().length(100.0).dashed());
        ui.add(Separator::vertical().length(100.0).dashed().label("Dashed"));
        // docs:end
    });

    section(ui, "In context", |ui| {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width().min(520.0));
            ui.spacing_mut().item_spacing.y = 16.0;
            // docs:begin context
            let muted = tokens(ui.ctx()).muted_foreground;
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.label("Hello fastframe");
                ui.label(
                    egui::RichText::new("Themed egui components modelled on gpui-kit.")
                        .color(muted),
                );
            });
            ui.add(Separator::horizontal());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.label("Docs");
                ui.add(Separator::vertical().dashed().length(16.0));
                ui.label("GitHub");
                ui.add(Separator::vertical().dashed().length(16.0));
                ui.label("Source");
            });
            // docs:end
        });
    });

    section(ui, "Your label", |ui| {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width().min(520.0));
            ui.spacing_mut().item_spacing.y = 16.0;
            // docs:begin label
            ui.text_edit_singleline(&mut state.label);
            ui.add(Separator::horizontal().label(state.label.as_str()));
            // docs:end
        });
    });
}
