use eframe::egui;
use fastframe_ui::{Size, Stepper, StepperItem};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Stepper",
    slug: "stepper",
    description: "Shows progress through numbered steps joined by lines; clicking a step makes it current.",
    show,
};

pub(crate) struct State {
    horizontal: usize,
    vertical: usize,
    centred: usize,
    states: usize,
    disabled: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            horizontal: 0,
            vertical: 0,
            centred: 0,
            // Verifying, with the download ticked off.
            states: 1,
            disabled: false,
        }
    }
}

/// Lays an example out 480 points wide.
fn column(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.set_width(480.0_f32.min(ui.available_width()));
        ui.spacing_mut().item_spacing.y = 24.0;
        add(ui);
    });
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.stepper;

    section(ui, "Horizontal", |ui| {
        column(ui, |ui| {
            ui.checkbox(&mut state.disabled, "Disabled");
            // docs:begin horizontal
            ui.add(
                Stepper::new(&mut state.horizontal)
                    .disabled(state.disabled)
                    .items([
                        StepperItem::new("Step 1"),
                        StepperItem::new("Step 2"),
                        StepperItem::new("Step 3"),
                    ]),
            );
            // docs:end
        });
    });

    section(ui, "Vertical", |ui| {
        column(ui, |ui| {
            // docs:begin vertical
            ui.add(
                Stepper::new(&mut state.vertical)
                    .vertical(true)
                    .items((1..=4).map(|step| {
                        StepperItem::new(format!("Step {step}"))
                            .description(format!("Description for step {step}."))
                    })),
            );
            // docs:end
        });
    });

    section(ui, "Text centre", |ui| {
        column(ui, |ui| {
            // docs:begin centre
            ui.add(
                Stepper::new(&mut state.centred)
                    .text_center(true)
                    .items((1..=3).map(|step| {
                        StepperItem::new(format!("Step {step}"))
                            .description(format!("Desc for step {step}."))
                    })),
            );
            // docs:end
        });
    });

    section(ui, "Sizes", |ui| {
        column(ui, |ui| {
            // docs:begin sizes
            for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                let mut current = 1;
                ui.add(Stepper::new(&mut current).size(size).items([
                    StepperItem::new("Account"),
                    StepperItem::new("Shipping"),
                    StepperItem::new("Payment"),
                ]));
            }
            // docs:end
        });
    });

    section(ui, "Progress", |ui| {
        column(ui, |ui| {
            // docs:begin progress
            let current = state.states;
            ui.add(
                Stepper::new(&mut state.states)
                    .completed_checks(true)
                    .item(StepperItem::new("Download"))
                    .item(StepperItem::new("Verify").loading(current == 1))
                    .item(StepperItem::new("Install").failed(current == 2))
                    .item(StepperItem::new("Restart")),
            );
            // docs:end
        });
    });
}
