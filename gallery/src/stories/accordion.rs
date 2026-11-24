use eframe::egui;
use fastframe_ui::{Accordion, AccordionItem, Size};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Accordion",
    slug: "accordion",
    description: "A stack of headers that each slide open their content, one at a time or several.",
    show,
};

pub(crate) struct State {
    open: Vec<usize>,
    multiple: bool,
    bordered: bool,
    disabled: bool,
    checked: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: vec![0],
            multiple: false,
            bordered: true,
            disabled: false,
            checked: false,
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.accordion;

    section(ui, "Default", |ui| {
        ui.vertical(|ui| {
            ui.set_width(480.0_f32.min(ui.available_width()));
            ui.horizontal(|ui| {
                ui.checkbox(&mut state.multiple, "Multiple");
                ui.checkbox(&mut state.bordered, "Bordered");
                ui.checkbox(&mut state.disabled, "Disabled");
            });
            ui.add_space(8.0);
            // docs:begin default
            Accordion::new("faq")
                .open(&mut state.open)
                .multiple(state.multiple)
                .bordered(state.bordered)
                .disabled(state.disabled)
                .show(ui, |accordion| {
                    accordion.item("Is it accessible?", |ui| {
                        ui.label(
                            "Yes. Each header is a button that reports whether it is expanded, \
                             and every header can be reached with the keyboard.",
                        );
                    });
                    accordion.item("Can it hold any content?", |ui| {
                        ui.label("An item takes any widgets as its content, not just text.");
                        ui.horizontal(|ui| {
                            let _ = ui.button("A button");
                            ui.checkbox(&mut state.checked, "Or a checkbox");
                        });
                    });
                    accordion.item("Is it animated?", |ui| {
                        ui.label(
                            "Yes. Opening and closing slides the content, and the chevron turns to follow. \
                             Items below move along with it.",
                        );
                    });
                    accordion.item(AccordionItem::new("Disabled item").disabled(true), |ui| {
                        ui.label("This item cannot be opened.");
                    });
                });
            // docs:end
        });
    });

    section(ui, "Sizes", |ui| {
        ui.vertical(|ui| {
            ui.set_width(480.0_f32.min(ui.available_width()));
            ui.spacing_mut().item_spacing.y = 16.0;
            // docs:begin sizes
            for (name, size) in [
                ("Extra small", Size::XSmall),
                ("Small", Size::Small),
                ("Large", Size::Large),
            ] {
                Accordion::new(name).size(size).show(ui, |accordion| {
                    accordion.item(format!("{name} item"), |ui| {
                        ui.label("Padding and text size follow the size.");
                    });
                    accordion.item("Another item", |ui| {
                        ui.label("Closed by default.");
                    });
                });
            }
            // docs:end
        });
    });
}
