use eframe::egui;
use fastframe_ui::{OtpInput, Size, Switch};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "OTP input",
    slug: "otp-input",
    description: "A one-time code, one box per digit. Typing fills the next box, Backspace empties the last, and pasting fills them all.",
    show,
};

pub(crate) struct State {
    code: String,
    masked: bool,
    grouped: String,
    four: String,
    large: String,
    disabled: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            code: "12".to_owned(),
            masked: false,
            grouped: String::new(),
            four: String::new(),
            large: String::new(),
            disabled: "4321".to_owned(),
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.otp_input;

    section(ui, "Default", |ui| {
        ui.vertical(|ui| {
            // docs:begin default
            ui.add(OtpInput::new(&mut state.code, 6).masked(state.masked));
            ui.add(Switch::new(&mut state.masked).label("Masked"));
            // docs:end
            ui.label(format!("Value: {}", state.code));
        });
    });

    section(ui, "Grouping", |ui| {
        ui.vertical(|ui| {
            // docs:begin grouping
            ui.add(OtpInput::new(&mut state.grouped, 6).groups(2));
            ui.add(
                OtpInput::new(&mut state.four, 4)
                    .groups(4)
                    .size(Size::Small),
            );
            // docs:end
        });
    });

    section(ui, "Large", |ui| {
        // docs:begin large
        ui.add(
            OtpInput::new(&mut state.large, 6)
                .groups(3)
                .size(Size::Large),
        );
        // docs:end
    });

    section(ui, "Disabled", |ui| {
        // docs:begin disabled
        ui.add(OtpInput::new(&mut state.disabled, 4).disabled(true));
        // docs:end
    });
}
