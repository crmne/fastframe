use eframe::egui;
use egui::{Key, KeyboardShortcut, Modifiers};
use fastframe_ui::Kbd;

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Kbd",
    slug: "kbd",
    description: "A keycap for a key or a shortcut, written the way the platform writes it.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    pressed: Option<KeyboardShortcut>,
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.kbd;
    let shortcut = KeyboardShortcut::new;
    let command_shift = Modifiers::COMMAND | Modifiers::SHIFT;
    let command_ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::COMMAND
    };

    section(ui, "Default", |ui| {
        // docs:begin default
        ui.add(Kbd::shortcut(shortcut(command_shift, Key::P)));
        ui.add(Kbd::shortcut(shortcut(command_ctrl, Key::T)));
        ui.add(Kbd::shortcut(shortcut(Modifiers::COMMAND, Key::Minus)));
        ui.add(Kbd::shortcut(shortcut(Modifiers::COMMAND, Key::Plus)));
        ui.add(Kbd::shortcut(shortcut(Modifiers::NONE, Key::Escape)));
        ui.add(Kbd::shortcut(shortcut(Modifiers::NONE, Key::Backspace)));
        ui.add(Kbd::shortcut(shortcut(Modifiers::NONE, Key::Slash)));
        ui.add(Kbd::shortcut(shortcut(Modifiers::NONE, Key::Enter)));
        // docs:end
    });

    section(ui, "Outlined", |ui| {
        // docs:begin outlined
        ui.add(Kbd::shortcut(shortcut(command_shift, Key::P)).outline());
        ui.add(Kbd::shortcut(shortcut(command_ctrl, Key::T)).outline());
        ui.add(Kbd::shortcut(shortcut(Modifiers::NONE, Key::Enter)).outline());
        // docs:end
    });

    section(ui, "Text and plain", |ui| {
        // docs:begin text
        ui.add(Kbd::new("Space"));
        ui.add(Kbd::new("⌘K"));
        ui.label("Search");
        ui.add(Kbd::shortcut(shortcut(Modifiers::COMMAND, Key::K)).plain());
        // docs:end
    });

    section(ui, "Pressed", |ui| {
        // docs:begin pressed
        let pressed = ui.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => Some(KeyboardShortcut::new(*modifiers, *key)),
                _ => None,
            })
        });
        if pressed.is_some() {
            state.pressed = pressed;
        }
        match state.pressed {
            Some(shortcut) => ui.add(Kbd::shortcut(shortcut).outline()),
            None => ui.label("Press a key"),
        };
        // docs:end
    });
}
