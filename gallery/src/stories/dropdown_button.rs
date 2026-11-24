use eframe::egui;
use fastframe_ui::{Button, DropdownButton, Menu, PopoverPlacement, theme};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Dropdown button",
    slug: "dropdown-button",
    description: "A button with a menu of more options: whole, or split into a main action and a caret that stays live while the action is disabled.",
    show,
};

pub(crate) struct State {
    disabled: bool,
    main_disabled: bool,
    loading: bool,
    compact: bool,
    last_action: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            disabled: false,
            main_disabled: false,
            loading: false,
            compact: false,
            last_action: "Nothing yet".to_owned(),
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.dropdown_button;

    section(ui, "Options", |ui| {
        ui.vertical(|ui| {
            // docs:begin options
            DropdownButton::new(Button::new("Options")).show(ui, |menu| {
                menu.checkbox("Disabled", &mut state.disabled);
                menu.checkbox("Main action disabled", &mut state.main_disabled);
                menu.checkbox("Loading", &mut state.loading);
                menu.checkbox("Compact", &mut state.compact);
            });
            // docs:end
            ui.label(
                egui::RichText::new(format!("Last action: {}", state.last_action))
                    .color(theme(ui.ctx()).muted_foreground),
            );
        });
    });

    section(ui, "Basic split", |ui| {
        // docs:begin basic-split
        let mut export = Button::primary("Export").disabled(state.main_disabled);
        if state.compact {
            export = export.compact();
        }
        let shown = DropdownButton::split(export)
            .disabled(state.disabled)
            .menu(
                Menu::new()
                    .placement(PopoverPlacement::BottomEnd)
                    .default_open(true),
            )
            .show(ui, |menu| {
                if menu.item("Export all rows (.csv)").clicked() {
                    state.last_action = "Exported as CSV".to_owned();
                }
                if menu.item("Download report (.pdf)").clicked() {
                    state.last_action = "Exported as PDF".to_owned();
                }
            });
        if shown.clicked() {
            state.last_action = "Exported current view".to_owned();
        }
        // docs:end
    });

    section(ui, "Inner button options", |ui| {
        // docs:begin inner-button
        let save = Button::new("Save")
            .outline()
            .loading(state.loading)
            .disabled(state.main_disabled);
        let shown = DropdownButton::split(save)
            .disabled(state.disabled)
            .show(ui, |menu| {
                if menu.item("Save as new file\u{2026}").clicked() {
                    state.last_action = "Saved as a new file".to_owned();
                }
                if menu.item("Save as template\u{2026}").clicked() {
                    state.last_action = "Saved as a template".to_owned();
                }
            });
        if shown.clicked() {
            state.last_action = "Saved document".to_owned();
        }
        // docs:end
    });

    section(ui, "Inherited styling", |ui| {
        // docs:begin inherited
        let shown = DropdownButton::split(Button::ghost("Open latest").small())
            .disabled(state.disabled)
            .show(ui, |menu| {
                for file in ["Quarterly Report.gpui", "Watchlist Layout.gpui"] {
                    if menu.item(file).clicked() {
                        state.last_action = format!("Opened {file}");
                    }
                }
            });
        if shown.clicked() {
            state.last_action = "Opened latest file".to_owned();
        }
        let shown = DropdownButton::split(
            Button::new("Danger").variant(fastframe_ui::ButtonVariant::Danger),
        )
        .show(ui, |menu| {
            menu.item("Delete everything");
        });
        if shown.clicked() {
            state.last_action = "Danger".to_owned();
        }
        // docs:end
    });
}
