use eframe::egui;
use fastframe_ui::{Avatar, Button, Skeleton, tokens};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Skeleton",
    slug: "skeleton",
    description: "A pulsing placeholder for content that is loading. It holds still when the app asks for reduced motion.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    loaded: bool,
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.skeleton;
    let radius = tokens(ui.ctx()).shape.radius;

    section(ui, "Text", |ui| {
        ui.set_max_width(360.0);
        // docs:begin text
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.add(Skeleton::new().circle(48.0));
            ui.vertical(|ui| {
                ui.add_space(6.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                let width = ui.available_width();
                ui.add(Skeleton::new().width(width).rounded(radius));
                ui.add(Skeleton::new().width(width * 2.0 / 3.0).rounded(radius));
            });
        });
        // docs:end
    });

    section(ui, "Card", |ui| {
        ui.set_max_width(360.0);
        // docs:begin card
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add(Skeleton::new().height(180.0).rounded(radius));
            ui.add(Skeleton::new().rounded(radius));
            ui.add(Skeleton::new().width(200.0).rounded(radius));
        });
        // docs:end
    });

    section(ui, "Secondary", |ui| {
        ui.set_max_width(360.0);
        // docs:begin secondary
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add(Skeleton::new().secondary().rounded(radius));
            ui.add(Skeleton::new().secondary().width(200.0).rounded(radius));
        });
        // docs:end
    });

    section(ui, "Still", |ui| {
        ui.set_max_width(360.0);
        // docs:begin still
        // No pulse, and no frames asked for: for a placeholder that sits
        // a long time, such as a list waiting on a slow source.
        ui.add(Skeleton::new().still().rounded(radius));
        // docs:end
    });

    section(ui, "Loading then loaded", |ui| {
        ui.set_max_width(360.0);
        // docs:begin loaded
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            if state.loaded {
                ui.add(Avatar::new().name("Jason Lee"));
                ui.vertical(|ui| {
                    ui.label("Jason Lee");
                    ui.label("Joined in March");
                });
            } else {
                ui.add(Skeleton::new().circle(48.0));
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.add(Skeleton::new().width(160.0).rounded(radius));
                    ui.add(Skeleton::new().width(100.0).rounded(radius));
                });
            }
        });
        // docs:end
        let label = if state.loaded {
            "Show placeholders"
        } else {
            "Load"
        };
        if ui.add(Button::new(label).small()).clicked() {
            state.loaded = !state.loaded;
        }
    });
}
