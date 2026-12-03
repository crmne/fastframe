use eframe::egui;
use fastframe_ui::{Button, Progress, Separator, StatusBar, progress_styles, tokens};

use super::empty::glyph;
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Status bar",
    slug: "status-bar",
    description: "A one-line bar along the bottom of a window, with left, centre and right slots in muted 12-point text.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    clicks: Vec<&'static str>,
    skipped: bool,
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.status_bar;

    section(ui, "Editor", |ui| {
        ui.vertical(|ui| {
            // docs:begin editor
            StatusBar::new().label("Editor status").show(ui, |bar| {
                bar.left(|ui| {
                    if ui.add(Button::ghost("main").xsmall()).clicked() {
                        state.clicks.push("Switch branch");
                    }
                    ui.add(Separator::vertical().length(12.0));
                    let hues = tokens(ui.ctx()).hues;
                    ui.add(
                        glyph(ui.ctx(), "check")
                            .tint(hues.green)
                            .fit_to_exact_size(egui::vec2(12.0, 12.0)),
                    );
                    ui.label("0");
                    ui.add(
                        glyph(ui.ctx(), "bell")
                            .tint(hues.blue)
                            .fit_to_exact_size(egui::vec2(12.0, 12.0)),
                    );
                    ui.label("2");
                });
                bar.right(|ui| {
                    if ui.add(Button::ghost("Ln 12, Col 34").xsmall()).clicked() {
                        state.clicks.push("Go to line");
                    }
                    ui.add(Separator::vertical().length(12.0));
                    ui.add(Button::ghost("UTF-8").xsmall());
                    ui.add(Button::ghost("Rust").xsmall());
                });
            });
            // docs:end
            if let Some(last) = state.clicks.last() {
                ui.label(format!("Clicked: {last}"));
            }
        });
    });

    section(ui, "Application", |ui| {
        ui.vertical(|ui| {
            // docs:begin application
            StatusBar::new().show(ui, |bar| {
                bar.left(|ui| {
                    ui.label("Connected");
                });
                bar.center(|ui| {
                    ui.add(
                        Progress::new()
                            .value(45.0)
                            .style(&progress_styles::Circular)
                            .width(12.0),
                    );
                    ui.label("Syncing…");
                });
                bar.right(|ui| {
                    ui.label("All changes saved");
                    ui.add(Button::ghost("3").xsmall());
                });
            });
            // docs:end
        });
    });

    section(ui, "Inline action", |ui| {
        ui.vertical(|ui| {
            // docs:begin inline-action
            // TonePush's state line: parts a dot apart, and an action link.
            StatusBar::new().show(ui, |bar| {
                bar.left(|ui| {
                    ui.label("Pedal connected");
                    ui.label("·");
                    if state.skipped {
                        ui.label("Backup skipped");
                    } else {
                        ui.label("Backing up the pedal");
                        let skip = Button::new("Skip")
                            .style(&fastframe_ui::button_styles::Link)
                            .xsmall();
                        if ui.add(skip).clicked() {
                            state.skipped = true;
                        }
                    }
                });
            });
            // docs:end
            if state.skipped && ui.add(Button::new("Reset").small()).clicked() {
                state.skipped = false;
            }
        });
    });

    section(ui, "Alignment", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 16.0;
            // docs:begin alignment
            StatusBar::new().id_salt(1).show(ui, |bar| {
                bar.center(|ui| ui.label("Centre only: at the start"));
            });
            StatusBar::new().id_salt(2).show(ui, |bar| {
                bar.left(|ui| ui.label("Left"));
                bar.center(|ui| ui.label("Centre: against the left slot's end"));
            });
            StatusBar::new().id_salt(3).show(ui, |bar| {
                bar.center(|ui| ui.label("Centre: at the start"));
                bar.right(|ui| ui.label("Right"));
            });
            StatusBar::new().id_salt(4).show(ui, |bar| {
                bar.left(|ui| ui.label("Left"));
                bar.center(|ui| ui.label("Centred between both"));
                bar.right(|ui| ui.label("Right"));
            });
            // docs:end
        });
    });
}
