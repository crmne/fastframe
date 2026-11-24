use eframe::egui;
use fastframe_ui::{Radio, RadioGroup, Size};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Radio",
    slug: "radio",
    description: "Chooses one option from a set. The arrow keys move the choice within a group.",
    show,
};

#[derive(Clone, Copy, PartialEq)]
enum Delivery {
    Standard,
    Express,
    Pickup,
}

#[derive(Clone, Copy, PartialEq)]
enum Billing {
    Monthly,
    Yearly,
    Lifetime,
}

pub(crate) struct State {
    delivery: Delivery,
    billing: Billing,
    size: usize,
    dark: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            delivery: Delivery::Standard,
            billing: Billing::Yearly,
            size: 2,
            dark: false,
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.radio;

    section(ui, "Delivery", |ui| {
        // docs:begin delivery
        ui.vertical(|ui| {
            ui.set_max_width(320.0);
            ui.add(
                RadioGroup::new(&mut state.delivery)
                    .option(
                        Delivery::Standard,
                        Radio::from("Standard delivery")
                            .description("Arrives in 3 to 5 business days."),
                    )
                    .option(
                        Delivery::Express,
                        Radio::from("Express delivery")
                            .description("Arrives the next business day."),
                    )
                    .option(
                        Delivery::Pickup,
                        Radio::from("Store pickup")
                            .description("Unavailable for this order.")
                            .disabled(true),
                    ),
            );
        });
        // docs:end
    });

    section(ui, "Billing cycle", |ui| {
        // docs:begin horizontal
        ui.add(
            RadioGroup::new(&mut state.billing)
                .horizontal()
                .option(Billing::Monthly, "Monthly")
                .option(Billing::Yearly, "Yearly")
                .option(Billing::Lifetime, "Lifetime"),
        );
        // docs:end
    });

    section(ui, "Sizes", |ui| {
        // docs:begin sizes
        let sizes = [Size::XSmall, Size::Small, Size::Medium, Size::Large];
        let labels = ["Extra small", "Small", "Medium", "Large"];
        let mut group = RadioGroup::new(&mut state.size).horizontal();
        for (index, (size, label)) in sizes.into_iter().zip(labels).enumerate() {
            group = group.option(index, Radio::from(label).size(size));
        }
        ui.add(group);
        // docs:end
    });

    section(ui, "Standalone", |ui| {
        // docs:begin standalone
        if ui.add(Radio::new(!state.dark, "Light")).clicked() {
            state.dark = false;
        }
        if ui.add(Radio::new(state.dark, "Dark")).clicked() {
            state.dark = true;
        }
        ui.add(Radio::new(true, "Disabled").disabled(true));
        // docs:end
    });
}
