use eframe::egui;
use fastframe_ui::{Button, Size, Toggle, Toolbar, toggle_styles};

use super::avatar::size_toolbar;
use super::empty::glyph;
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Toolbar",
    slug: "toolbar",
    description: "A row of commands in one size: quiet compact buttons, named groups and separators. Left and Right move focus along it.",
    show,
};

pub(crate) struct State {
    size: Size,
    disabled: bool,
    formats: [bool; 3],
    query: String,
    last: &'static str,
}

impl Default for State {
    fn default() -> Self {
        Self {
            size: Size::Small,
            disabled: false,
            formats: [true, false, false],
            query: String::new(),
            last: "",
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.toolbar;
    ui.horizontal(|ui| {
        size_toolbar(ui, &mut state.size);
        if ui
            .add(Button::new("Disabled").small().selected(state.disabled))
            .clicked()
        {
            state.disabled = !state.disabled;
        }
    });
    let (size, disabled) = (state.size, state.disabled);

    section(ui, "Default", |ui| {
        ui.vertical(|ui| {
            ui.set_max_width(640.0);
            // docs:begin default
            Toolbar::new()
                .size(size)
                .disabled(disabled)
                .bordered(true)
                .label("Editor")
                .show(ui, |bar| {
                    let plus = glyph(bar.ui().ctx(), "plus");
                    bar.group("Document", |bar| {
                        if bar.button(Button::new("New").icon(plus)).clicked() {
                            state.last = "New";
                        }
                        if bar.button(Button::new("Save")).clicked() {
                            state.last = "Save";
                        }
                    });
                    bar.separator();
                    bar.group("History", |bar| {
                        let undo = glyph(bar.ui().ctx(), "refresh");
                        let response = bar.button(Button::icon_only(undo));
                        if response.on_hover_text("Undo").clicked() {
                            state.last = "Undo";
                        }
                    });
                    bar.separator();
                    bar.group("Formatting", |bar| {
                        let [bold, italic, underline] = &mut state.formats;
                        bar.add(Toggle::new(bold, "B").style(&toggle_styles::Button));
                        bar.add(Toggle::new(italic, "I").style(&toggle_styles::Button));
                        bar.add(Toggle::new(underline, "U").style(&toggle_styles::Button));
                    });
                });
            // docs:end
            if !state.last.is_empty() {
                ui.label(format!("Last command: {}", state.last));
            }
        });
    });

    section(ui, "Mixed controls", |ui| {
        ui.vertical(|ui| {
            ui.set_max_width(640.0);
            // docs:begin mixed
            Toolbar::new()
                .size(size)
                .disabled(disabled)
                .bordered(true)
                .show(ui, |bar| {
                    bar.add(
                        egui::TextEdit::singleline(&mut state.query)
                            .hint_text("Search orders")
                            .desired_width(160.0),
                    );
                    bar.right(|bar| {
                        let refresh = glyph(bar.ui().ctx(), "refresh");
                        bar.button(Button::icon_only(refresh))
                            .on_hover_text("Refresh");
                        bar.button(Button::new("Columns"));
                    });
                });
            // docs:end
        });
    });

    section(ui, "Centre slot", |ui| {
        ui.vertical(|ui| {
            ui.set_max_width(640.0);
            // docs:begin centre
            Toolbar::new().size(size).bordered(true).show(ui, |bar| {
                bar.button(Button::new("Back"));
                bar.center(|bar| {
                    bar.button(Button::new("Day"));
                    bar.button(Button::new("Week").selected(true));
                    bar.button(Button::new("Month"));
                });
                bar.right(|bar| {
                    bar.button(Button::primary("Today"));
                });
            });
            // docs:end
        });
    });
}
