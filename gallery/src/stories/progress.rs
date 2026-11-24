use eframe::egui;
use fastframe_ui::{Button, Progress, ProgressCircle, Size, theme};

use super::avatar::size_toolbar;
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Progress",
    slug: "progress",
    description: "A bar or a ring filling to a percentage, sliding smoothly between values, with a looping state for work of unknown length.",
    show,
};

pub(crate) struct State {
    size: Size,
    value: f32,
    loading: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            size: Size::Medium,
            value: 25.0,
            loading: false,
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.progress;
    size_toolbar(ui, &mut state.size);
    ui.horizontal(|ui| {
        for preset in [0.0, 25.0, 75.0, 100.0] {
            if ui
                .add(
                    Button::new(format!("{preset}%"))
                        .small()
                        .selected(state.value == preset),
                )
                .clicked()
            {
                state.value = preset;
            }
        }
        if ui
            .add(Button::new("Loading").small().selected(state.loading))
            .clicked()
        {
            state.loading = !state.loading;
        }
    });
    let theme = theme(ui.ctx());
    let muted = theme.muted_foreground;

    section(ui, "Upload", |ui| {
        // docs:begin upload
        egui::Frame::new()
            .stroke(egui::Stroke::new(1.0, theme.border))
            .corner_radius(theme.radius_lg)
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(368.0);
                    ui.spacing_mut().item_spacing.y = 12.0;
                    ui.horizontal(|ui| {
                        ui.label("Uploading design-assets.zip");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(format!("{}%", state.value)).color(muted));
                        });
                    });
                    ui.add(
                        Progress::new()
                            .value(state.value)
                            .loading(state.loading)
                            .size(state.size)
                            .label("Upload progress"),
                    );
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("24.8 MB of 96 MB").small().color(muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let left = if state.loading {
                                "Calculating…"
                            } else {
                                "About 1 min left"
                            };
                            ui.label(egui::RichText::new(left).small().color(muted));
                        });
                    });
                });
            });
        // docs:end
    });

    section(ui, "Circular", |ui| {
        // docs:begin circular
        egui::Frame::new()
            .fill(theme.muted.gamma_multiply(0.4))
            .corner_radius(theme.radius_lg)
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(368.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 20.0;
                        let mut ring = ProgressCircle::new()
                            .value(state.value)
                            .loading(state.loading)
                            .diameter(80.0)
                            .label("Analysis progress");
                        if !state.loading {
                            ring = ring
                                .text(egui::RichText::new(format!("{}%", state.value)).strong());
                        }
                        ui.add(ring);
                        ui.vertical(|ui| {
                            ui.label("Analysing project");
                            let detail = if state.loading {
                                "Preparing analysis…"
                            } else {
                                "Scanning components and dependencies."
                            };
                            ui.label(egui::RichText::new(detail).color(muted));
                        });
                    });
                });
            });
        // docs:end
    });

    section(ui, "Sizes", |ui| {
        // docs:begin sizes
        for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
            ui.add(ProgressCircle::new().value(state.value).size(size));
        }
        ui.add(
            Progress::new()
                .value(state.value)
                .size(state.size)
                .width(200.0),
        );
        // docs:end
    });
}
