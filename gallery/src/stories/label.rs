use eframe::egui;
use fastframe_ui::{Input, Label, Switch};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Label",
    slug: "label",
    description: "Text with muted secondary text, a required marker, highlighted matches and masking.",
    show,
};

pub(crate) struct State {
    query: String,
    masked: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            query: "an".to_owned(),
            masked: true,
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.label;

    section(ui, "Default", |ui| {
        ui.vertical(|ui| {
            // docs:begin default
            ui.add(Label::new("Company Address"));
            ui.add(Label::new("Company Name").secondary("(optional)"));
            ui.add(Label::new("Email").required(true));
            // docs:end
        });
    });

    section(ui, "Highlighting", |ui| {
        ui.vertical(|ui| {
            ui.set_width(360.0);
            ui.add(Input::search(&mut state.query).placeholder("Highlight"));
            // docs:begin highlighting
            ui.add(Label::new("Banana and mango").highlights(state.query.as_str()));
            ui.add(
                Label::new("Analysis")
                    .secondary("of an answer")
                    .highlights(state.query.as_str()),
            );
            ui.add(Label::new("这是一个中文标签").highlights("中文"));
            ui.add(Label::new("Antenna").highlights_prefix(state.query.as_str()));
            // docs:end
        });
    });

    section(ui, "Layout", |ui| {
        ui.vertical(|ui| {
            ui.set_width(360.0);
            // docs:begin layout
            ui.add(Label::new("Centred").align(egui::Align::Center));
            ui.add(Label::new("Aligned to the end").align(egui::Align::RIGHT));
            ui.add(Label::new("שלום, תווית מימין לשמאל"));
            ui.add(Label::new(
                "A long label wraps naturally at the width it is given, as text does anywhere else.",
            ));
            // docs:end
        });
    });

    section(ui, "Masked", |ui| {
        ui.vertical(|ui| {
            // docs:begin masked
            ui.add(Label::new("sk-live-12345").masked(state.masked));
            ui.add(Switch::new(&mut state.masked).label("Masked"));
            // docs:end
        });
    });
}
