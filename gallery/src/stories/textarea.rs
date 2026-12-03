use eframe::egui;
use fastframe_ui::{Textarea, tokens};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Textarea",
    slug: "textarea",
    description: "A multi-line text field: a fixed number of rows, or growing with its text between a minimum and a maximum, with a character counter and Enter to submit.",
    show,
};

pub(crate) struct State {
    text: String,
    auto_grow: String,
    bio: String,
    disabled: String,
    message: String,
    messages: Vec<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            text: "Hello 世界, this is a text area.\n\nIt keeps six rows and scrolls past them."
                .to_owned(),
            auto_grow: String::new(),
            bio: "I make music in my bedroom.".to_owned(),
            disabled: "This text area is disabled.".to_owned(),
            message: String::new(),
            messages: vec!["Hello!".to_owned()],
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.textarea;

    section(ui, "Textarea", |ui| {
        ui.vertical(|ui| {
            ui.set_width(460.0);
            // docs:begin default
            ui.add(Textarea::new(&mut state.text).rows(6));
            // docs:end
        });
    });

    section(ui, "Auto grow", |ui| {
        ui.vertical(|ui| {
            ui.set_width(460.0);
            // docs:begin auto-grow
            ui.add(
                Textarea::new(&mut state.auto_grow)
                    .auto_grow(1, 5)
                    .placeholder("Grows from one row to five as you type"),
            );
            // docs:end
        });
    });

    section(ui, "Character counter", |ui| {
        ui.vertical(|ui| {
            ui.set_width(460.0);
            // docs:begin counter
            ui.add(
                Textarea::new(&mut state.bio)
                    .rows(3)
                    .char_limit(100)
                    .counter(true),
            );
            // docs:end
        });
    });

    section(ui, "Disabled", |ui| {
        ui.vertical(|ui| {
            ui.set_width(460.0);
            // docs:begin disabled
            ui.add(Textarea::new(&mut state.disabled).rows(2).disabled(true));
            // docs:end
        });
    });

    section(ui, "Submit on Enter (chat)", |ui| {
        ui.vertical(|ui| {
            ui.set_width(460.0);
            let theme = tokens(ui.ctx());
            for message in &state.messages {
                egui::Frame::new()
                    .fill(theme.muted)
                    .corner_radius(theme.shape.radius)
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| ui.label(message));
            }
            // docs:begin chat
            let composer = Textarea::new(&mut state.message)
                .auto_grow(1, 5)
                .submit_on_enter(true)
                .placeholder("Message (Shift+Enter for a new line)")
                .show(ui);
            if composer.submitted && !state.message.trim().is_empty() {
                state.messages.push(std::mem::take(&mut state.message));
            }
            // docs:end
        });
    });
}
