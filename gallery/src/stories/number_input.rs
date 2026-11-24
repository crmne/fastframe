use eframe::egui;
use fastframe_ui::{NumberInput, Size};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Number input",
    slug: "number-input",
    description: "A number field with minus and plus buttons. Up and Down step it, typing sets it, and it stays within its range.",
    show,
};

pub(crate) struct State {
    quantity: u32,
    disabled: u32,
    tempo: f64,
    price: f64,
    plain: i32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            quantity: 1,
            disabled: 3,
            tempo: 120.0,
            price: 9.99,
            plain: 0,
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.number_input;

    section(ui, "Default", |ui| {
        ui.vertical(|ui| {
            ui.set_width(220.0);
            // docs:begin default
            ui.add(NumberInput::new(&mut state.quantity).range(0.0..=99.0));
            // docs:end
            ui.label(format!("Value: {}", state.quantity));
        });
    });

    section(ui, "Disabled", |ui| {
        ui.vertical(|ui| {
            ui.set_width(220.0);
            // docs:begin disabled
            ui.add(NumberInput::new(&mut state.disabled).disabled(true));
            // docs:end
        });
    });

    section(ui, "Suffix", |ui| {
        ui.vertical(|ui| {
            ui.set_width(220.0);
            // docs:begin suffix
            ui.add(
                NumberInput::new(&mut state.tempo)
                    .range(20.0..=300.0)
                    .step(0.5)
                    .suffix_text("BPM")
                    .size(Size::Small),
            );
            // docs:end
        });
    });

    section(ui, "Number format", |ui| {
        ui.vertical(|ui| {
            ui.set_width(220.0);
            // docs:begin format
            ui.add(
                NumberInput::new(&mut state.price)
                    .range(0.0..=1000.0)
                    .step(0.01)
                    .prefix_text("$"),
            );
            // docs:end
        });
    });

    section(ui, "Without steppers", |ui| {
        ui.vertical(|ui| {
            ui.set_width(220.0);
            // docs:begin plain
            // The arrow keys still step it.
            ui.add(
                NumberInput::new(&mut state.plain)
                    .stepper(false)
                    .placeholder("0"),
            );
            // docs:end
        });
    });
}
