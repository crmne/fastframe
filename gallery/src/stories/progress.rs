use eframe::egui;
use fastframe_ui::{
    Button, Progress, ProgressConfiguration, ProgressStyle, Size, Tint, UiExt, progress_styles,
    tokens,
};

use super::avatar::size_toolbar;
use super::empty::glyph;
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Progress",
    slug: "progress",
    description: "How far along some work is, or that it is under way: a bar, a ring, a spinner or one of the apps' activity marks, sliding smoothly between values, looping at 30 frames a second while nobody knows how far, and still when the app asks for reduced motion.",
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

// docs:begin custom-style
/// Ten blocks lit as far as the work has gone, and one block running
/// along them while nobody knows how far, written in a few lines: the
/// indicator still eases, paces its frames and speaks to screen readers
/// as every other one does.
struct Blocks;

impl ProgressStyle for Blocks {
    fn paint(&self, ui: &egui::Ui, progress: &ProgressConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let color = progress.color_or(theme.controls.progress_bar);
        let lit = |block: usize| match progress.fraction {
            Some(fraction) => (block as f32) < (fraction * 10.0).round(),
            None => block == (progress.phase(1.0) * 10.0) as usize,
        };
        let width = progress.rect.width() / 10.0;
        for block in 0..10 {
            let rect = egui::Rect::from_min_size(
                progress.rect.min + egui::vec2(block as f32 * width, 0.0),
                egui::vec2(width - 2.0, progress.rect.height()),
            );
            let fill = if lit(block) { color } else { theme.muted };
            progress.painter().rect_filled(rect, 1.0, fill);
        }
    }

    fn size(&self, size: Size, _determinate: bool, width: Option<f32>) -> egui::Vec2 {
        let height = if size == Size::XSmall { 6.0 } else { 8.0 };
        egui::vec2(width.unwrap_or(120.0), height)
    }
}
// docs:end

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
    let size = state.size;
    let theme = tokens(ui.ctx());
    let muted = theme.muted_foreground;
    let hues = theme.hues;
    // No value while loading: the indicator loops.
    let value = (!state.loading).then_some(state.value);

    section(ui, "Upload", |ui| {
        // docs:begin upload
        egui::Frame::new()
            .stroke(egui::Stroke::new(1.0, theme.border))
            .corner_radius(theme.shape.radius_lg)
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
                            .value(value)
                            .style(&progress_styles::Linear)
                            .size(size)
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
            .corner_radius(theme.shape.radius_lg)
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(368.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 20.0;
                        let mut ring = Progress::new()
                            .value(value)
                            .style(&progress_styles::Ring)
                            .width(80.0)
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
            ui.add(
                Progress::new()
                    .value(state.value)
                    .style(&progress_styles::Circular)
                    .size(size),
            );
        }
        ui.add(Progress::new().value(state.value).size(size).width(200.0));
        // docs:end
    });

    section(ui, "Spinner", |ui| {
        // docs:begin spinner
        // Without a value, a spinner.
        ui.add(Progress::new().size(size));
        // docs:end
    });

    section(ui, "Colour", |ui| {
        // docs:begin color
        ui.add(Progress::new().size(size).color(hues.blue));
        ui.add(Progress::new().size(size).color(hues.green));
        // docs:end
    });

    section(ui, "Custom size", |ui| {
        // docs:begin custom-size
        ui.add(Progress::new().width(64.0));
        // docs:end
    });

    section(ui, "Icon", |ui| {
        // docs:begin icon
        ui.add(
            Progress::new()
                .size(size)
                .icon(glyph(ui.ctx(), "loader-circle")),
        );
        ui.add(
            Progress::new()
                .size(size)
                .icon(glyph(ui.ctx(), "loader-circle"))
                .color(hues.cyan),
        );
        // docs:end
    });

    section(ui, "Easing", |ui| {
        // docs:begin easing
        // Linear, bounced (out and back) and ease-out-quint turns.
        ui.add(Progress::new().size(size).ease(|t| t));
        ui.add(Progress::new().size(size).ease(|t| {
            let t = if t < 0.5 { t * 2.0 } else { 2.0 - t * 2.0 };
            if t < 0.5 {
                2.0 * t * t
            } else {
                1.0 - (2.0 - 2.0 * t).powi(2) / 2.0
            }
        }));
        ui.add(Progress::new().size(size).ease(|t| 1.0 - (1.0 - t).powi(5)));
        // docs:end
    });

    section(ui, "Styles", |ui| {
        // docs:begin styles
        // Each style without a value, then with the value picked above.
        let styles: [(&str, &dyn ProgressStyle); 7] = [
            ("Automatic", &progress_styles::Automatic),
            ("Linear", &progress_styles::Linear),
            ("Circular", &progress_styles::Circular),
            ("Ring", &progress_styles::Ring),
            ("Orbit", &progress_styles::Orbit),
            ("Dots", &progress_styles::Dots),
            ("Bars", &progress_styles::Bars),
        ];
        egui::Grid::new("progress-styles")
            .num_columns(3)
            .spacing(egui::vec2(24.0, 14.0))
            .show(ui, |ui| {
                for (name, style) in styles {
                    ui.label(egui::RichText::new(name).color(muted));
                    // A bar fills its cell.
                    let cell = egui::vec2(160.0, 24.0);
                    ui.allocate_ui(cell, |ui| ui.add(Progress::new().style(style).size(size)));
                    ui.allocate_ui(cell, |ui| {
                        ui.add(Progress::new().value(state.value).style(style).size(size))
                    });
                    ui.end_row();
                }
            });
        // docs:end
    });

    section(ui, "Tints", |ui| {
        // docs:begin tints
        ui.add(
            Progress::new()
                .style(&progress_styles::Orbit)
                .tint(Tint::Success),
        );
        ui.add(
            Progress::new()
                .style(&progress_styles::Dots)
                .tint(Tint::Info),
        );
        ui.add(
            Progress::new()
                .style(&progress_styles::Bars)
                .tint(Tint::Warning),
        );
        ui.add(
            Progress::new()
                .value(state.value)
                .style(&progress_styles::Circular)
                .tint(Tint::Danger),
        );
        // docs:end
    });

    section(ui, "A style for a whole area", |ui| {
        // docs:begin environment
        // Every indicator inside takes the style and size, unless it picks
        // its own.
        ui.control_size(Size::Large, |ui| {
            ui.progress_style(progress_styles::Dots, |ui| {
                ui.add(Progress::new().label("Mara is typing"));
                ui.add(Progress::new().label("Theo is typing"));
                ui.add(Progress::new().style(&progress_styles::Bars));
            });
        });
        // docs:end
    });

    section(ui, "Your own style", |ui| {
        // docs:begin your-own
        ui.progress_style(Blocks, |ui| {
            ui.add(Progress::new().value(state.value).label("Export"));
            ui.add(Progress::new().label("Searching"));
            ui.add(
                Progress::new()
                    .value(state.value)
                    .tint(Tint::Success)
                    .width(200.0),
            );
        });
        // docs:end
    });
}
