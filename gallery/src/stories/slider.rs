use eframe::egui;
use fastframe_ui::{Slider, tokens};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Slider",
    slug: "slider",
    description: "Picks a value or a range by dragging or with the arrow keys, horizontal or vertical, linear or logarithmic.",
    show,
};

pub(crate) struct State {
    volume: f32,
    saved_volume: f32,
    price: [f32; 2],
    storage: f32,
    months: f32,
    temperature: f32,
    hsla: [f32; 4],
    speed: f32,
    quality: f32,
    position: f32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            volume: 75.0,
            saved_volume: 75.0,
            price: [12.0, 45.0],
            storage: 5.0,
            months: 6.0,
            temperature: 6500.0,
            hsla: [0.6, 0.7, 0.5, 1.0],
            speed: 1.0,
            quality: 128.0,
            position: 84.0,
        }
    }
}

/// A title on the left and the current value on the right.
fn header(ui: &mut egui::Ui, title: &str, value: String) {
    let muted = tokens(ui.ctx()).muted_foreground;
    ui.horizontal(|ui| {
        ui.label(title);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).color(muted));
        });
    });
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.slider;
    let theme = tokens(ui.ctx());

    section(ui, "Default", |ui| {
        // docs:begin default
        ui.vertical(|ui| {
            ui.set_max_width(360.0);
            header(
                ui,
                "Output volume",
                format!("{} (saved {})", state.volume, state.saved_volume),
            );
            let response = ui.add(
                Slider::new(&mut state.volume, -255.0..=255.0)
                    .step(15.0)
                    .label("Output volume"),
            );
            // Save once the drag ends, not on every step of it.
            if Slider::committed(&response) {
                state.saved_volume = state.volume;
            }
        });
        // docs:end
    });

    section(ui, "Range", |ui| {
        // docs:begin range
        ui.vertical(|ui| {
            ui.set_max_width(360.0);
            let [low, high] = state.price;
            header(ui, "Price range", format!("${low} to ${high}"));
            ui.add(
                Slider::range(&mut state.price, 0.0..=100.0)
                    .step(1.0)
                    .label("Price range"),
            );
        });
        // docs:end
    });

    section(ui, "Reverse", |ui| {
        // docs:begin reverse
        ui.vertical(|ui| {
            ui.set_max_width(360.0);
            header(
                ui,
                "Storage remaining",
                format!("{} GB", 10.0 - state.storage),
            );
            ui.add(
                Slider::new(&mut state.storage, 0.0..=10.0)
                    .step(1.0)
                    .reverse(true),
            );
        });
        // docs:end
    });

    section(ui, "Duration", |ui| {
        // docs:begin duration
        ui.vertical(|ui| {
            ui.set_max_width(360.0);
            header(ui, "Duration (months)", format!("{}", state.months));
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.set_max_width(328.0);
                    ui.add(Slider::new(&mut state.months, 0.0..=12.0).step(1.0));
                    // A tick under every month, numbered every other one.
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 28.0),
                        egui::Sense::hover(),
                    );
                    for month in 0..=12 {
                        let x = (rect.left() + rect.width() * month as f32 / 12.0).round() + 0.5;
                        let major = month % 2 == 0;
                        let tick = if major { 6.0 } else { 3.0 };
                        let stroke = egui::Stroke::new(1.0, theme.muted_foreground);
                        ui.painter()
                            .vline(x, rect.top()..=rect.top() + tick, stroke);
                        if major {
                            ui.painter().text(
                                egui::pos2(x, rect.top() + 12.0),
                                egui::Align2::CENTER_TOP,
                                month.to_string(),
                                egui::FontId::proportional(12.0),
                                theme.muted_foreground,
                            );
                        }
                    }
                });
            });
        });
        // docs:end
    });

    section(ui, "Color temperature", |ui| {
        // docs:begin temperature
        ui.vertical(|ui| {
            ui.set_max_width(360.0);
            header(
                ui,
                "Color temperature",
                format!("{:.0} K", state.temperature),
            );
            let (rect, _) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 12.0), egui::Sense::hover());
            let warm = theme.warning.background;
            let cool = theme.info.background;
            let neutral = if theme.dark {
                theme.foreground
            } else {
                theme.background
            };
            let mut mesh = egui::Mesh::default();
            for (x, color) in [
                (rect.left(), warm),
                (rect.center().x, neutral),
                (rect.right(), cool),
            ] {
                mesh.colored_vertex(egui::pos2(x, rect.top()), color);
                mesh.colored_vertex(egui::pos2(x, rect.bottom()), color);
            }
            for quad in 0..2 {
                let i = quad * 2;
                mesh.add_triangle(i, i + 1, i + 2);
                mesh.add_triangle(i + 1, i + 2, i + 3);
            }
            ui.painter().add(mesh);
            ui.add(Slider::new(&mut state.temperature, 2700.0..=10000.0).step(100.0));
        });
        // docs:end
    });

    section(ui, "Color picker", |ui| {
        // docs:begin vertical
        let [h, s, l, a] = state.hsla;
        let color = egui::ecolor::Hsva::from(egui::ecolor::HsvaGamma { h, s, v: l, a });
        let channels = [
            (
                "H",
                egui::Color32::from(egui::ecolor::Hsva::new(h, 1.0, 1.0, 1.0)),
            ),
            ("S", egui::Color32::from(color)),
            ("L", theme.foreground),
            ("A", theme.controls.slider_bar),
        ];
        for (value, (name, bar)) in state.hsla.iter_mut().zip(channels) {
            ui.vertical(|ui| {
                ui.add(
                    Slider::new(value, 0.0..=1.0)
                        .step(0.01)
                        .vertical(true)
                        .bar_color(bar)
                        .label(name),
                );
                ui.label(name);
            });
            ui.add_space(8.0);
        }
        let (swatch, _) = ui.allocate_exact_size(egui::vec2(64.0, 64.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(swatch, theme.shape.radius, egui::Color32::from(color));
        // docs:end
    });

    section(ui, "Playback speed", |ui| {
        // docs:begin logarithmic
        ui.vertical(|ui| {
            ui.set_max_width(360.0);
            header(ui, "Playback speed", format!("{:.2}x", state.speed));
            ui.add(
                Slider::new(&mut state.speed, 0.25..=4.0)
                    .step(0.05)
                    .logarithmic(),
            );
        });
        // docs:end
    });

    section(ui, "Stops", |ui| {
        // docs:begin stops
        ui.vertical(|ui| {
            ui.set_max_width(360.0);
            header(ui, "Streaming quality", format!("{} kbit/s", state.quality));
            ui.add(
                Slider::new(&mut state.quality, 0.0..=320.0)
                    .stops([24.0, 96.0, 128.0, 160.0, 320.0]),
            );
        });
        // docs:end
    });

    section(ui, "Thumb on hover", |ui| {
        // docs:begin thumb-on-hover
        // A song's progress: a bare bar whose thumb shows under the
        // pointer, as media players draw it.
        ui.vertical(|ui| {
            ui.set_max_width(360.0);
            let time = |seconds: f32| format!("{}:{:02}", seconds as u32 / 60, seconds as u32 % 60);
            header(ui, "Low Tide", format!("{} / 3:41", time(state.position)));
            ui.add(
                Slider::new(&mut state.position, 0.0..=221.0)
                    .thumb_on_hover(true)
                    .label("Position"),
            );
        });
        // docs:end
    });

    section(ui, "Disabled", |ui| {
        // docs:begin disabled
        ui.vertical(|ui| {
            ui.set_max_width(360.0);
            ui.add(Slider::new(&mut 40.0, 0.0..=100.0).disabled(true));
        });
        // docs:end
    });
}
