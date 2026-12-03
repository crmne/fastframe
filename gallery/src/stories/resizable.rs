use eframe::egui;
use fastframe_ui::{Button, ResizablePanel, ResizablePanelGroup, tokens};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Resizable",
    slug: "resizable",
    description: "Panels split by handles the person drags, side by side or stacked, each with a least and greatest size. A narrow window takes room back, and a wider one returns it.",
    show,
};

pub(crate) struct State {
    show_left: bool,
    sizes: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            show_left: true,
            sizes: String::new(),
        }
    }
}

/// A panel's label, with 16 points of padding.
fn panel_box(ui: &mut egui::Ui, text: &str) {
    egui::Frame::new().inner_margin(16.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(text);
    });
}

/// A bordered area `height` points tall for a group to fill.
fn area(ui: &mut egui::Ui, height: f32, add: impl FnOnce(&mut egui::Ui)) {
    let border = tokens(ui.ctx()).border;
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, border))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.allocate_ui(egui::vec2(ui.available_width(), height), add);
        });
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.resizable;

    section(ui, "Nested panels", |ui| {
        ui.vertical(|ui| {
            area(ui, 360.0, |ui| {
                // docs:begin nested
                ResizablePanelGroup::vertical("nested")
                    .panel(ResizablePanel::new())
                    .panel(ResizablePanel::new().size(80.0).size_range(80.0..=150.0))
                    .show(ui, |ui, index| {
                        if index == 1 {
                            panel_box(ui, "Bottom (80 .. 150)");
                            return;
                        }
                        ResizablePanelGroup::horizontal("nested-top")
                            .panel(ResizablePanel::new().size(150.0).size_range(120.0..=300.0))
                            .panel(ResizablePanel::new())
                            .panel(ResizablePanel::new().size(200.0))
                            .show(ui, |ui, index| {
                                let text = ["Left (120 .. 300)", "Centre", "Right"][index];
                                panel_box(ui, text);
                            });
                    });
                // docs:end
            });
        });
    });

    section(ui, "Collapsible", |ui| {
        ui.vertical(|ui| {
            area(ui, 160.0, |ui| {
                // docs:begin collapsible
                // Drag the sidebar below half its least size, or double-click
                // its handle, to fold it away.
                let shown = ResizablePanelGroup::horizontal("collapsible")
                    .panel(
                        ResizablePanel::new()
                            .size(200.0)
                            .size_range(140.0..=320.0)
                            .collapsible(),
                    )
                    .panel(ResizablePanel::new())
                    .show(ui, |ui, index| {
                        panel_box(ui, ["Sidebar", "Content"][index]);
                    });
                if shown.changed {
                    state.sizes = format!("{:?}", shown.sizes);
                }
                // docs:end
            });
            if !state.sizes.is_empty() {
                ui.label(format!("Sizes: {}", state.sizes));
            }
        });
    });

    section(ui, "Visibility", |ui| {
        ui.vertical(|ui| {
            if ui
                .add(
                    Button::new("Show left panel")
                        .small()
                        .selected(state.show_left),
                )
                .clicked()
            {
                state.show_left = !state.show_left;
            }
            ui.add_space(8.0);
            area(ui, 160.0, |ui| {
                // docs:begin visibility
                ResizablePanelGroup::horizontal("visibility")
                    .panel(
                        ResizablePanel::new()
                            .size(200.0)
                            .size_range(150.0..=400.0)
                            .visible(state.show_left),
                    )
                    .panel(ResizablePanel::new())
                    .panel(
                        ResizablePanel::new()
                            .size(240.0)
                            .size_range(200.0..=400.0)
                            .fixed(),
                    )
                    .show(ui, |ui, index| {
                        panel_box(ui, ["Left", "Centre (grows)", "Right (fixed)"][index]);
                    });
                // docs:end
            });
        });
    });

    section(ui, "Programmatic resize", |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                // docs:begin programmatic
                for (label, size) in [("Narrow", 120.0), ("Wide", 360.0)] {
                    if ui.add(Button::new(label).small()).clicked() {
                        ResizablePanelGroup::set_size(ui.ctx(), "programmatic", 0, Some(size));
                    }
                }
                // docs:end
            });
            ui.add_space(8.0);
            area(ui, 120.0, |ui| {
                ResizablePanelGroup::horizontal("programmatic")
                    .panel(ResizablePanel::new().size(200.0).size_range(100.0..=400.0))
                    .panel(ResizablePanel::new())
                    .show(ui, |ui, index| {
                        panel_box(ui, ["Resized by the buttons", "Rest"][index]);
                    });
            });
        });
    });
}
