use eframe::egui;
use fastframe_ui::{Clipboard, Input};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Clipboard",
    slug: "clipboard",
    description: "A button that copies a value and shows a check for two seconds after.",
    show,
};

pub(crate) struct State {
    link: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            link: "https://github.com/crmne/fastframe".to_owned(),
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.clipboard;

    section(ui, "Default", |ui| {
        // docs:begin default
        let command = "cargo add fastframe-ui";
        ui.monospace(command);
        ui.add(Clipboard::new(command).tooltip("Copy command"));
        ui.add(Clipboard::new(command).label("Copy"));
        // docs:end
    });

    section(ui, "With input", |ui| {
        ui.vertical(|ui| {
            ui.set_width(360.0);
            // docs:begin with-input
            let value = state.link.clone();
            ui.add(Input::new(&mut state.link).suffix(move |ui| {
                ui.add(Clipboard::new(value).tooltip("Copy link"));
            }));
            // docs:end
        });
    });
}
