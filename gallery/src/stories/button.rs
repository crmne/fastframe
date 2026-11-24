use eframe::egui;
use fastframe_ui::{Button, ButtonVariant, Rounded, Size};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Button",
    slug: "button",
    description: "Triggers an action. Ten variants in four sizes, outlined, selected, disabled or loading.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    clicks: u32,
    bold: bool,
    loading: bool,
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.button;

    section(ui, "Variants", |ui| {
        // docs:begin variants
        ui.add(Button::new("Default"));
        ui.add(Button::primary("Primary"));
        ui.add(Button::new("Secondary").variant(ButtonVariant::Secondary));
        ui.add(Button::new("Danger").variant(ButtonVariant::Danger));
        ui.add(Button::new("Warning").variant(ButtonVariant::Warning));
        ui.add(Button::new("Success").variant(ButtonVariant::Success));
        ui.add(Button::new("Info").variant(ButtonVariant::Info));
        ui.add(Button::ghost("Ghost"));
        ui.add(Button::new("Link").variant(ButtonVariant::Link));
        ui.add(Button::new("Text").variant(ButtonVariant::Text));
        // docs:end
    });

    section(ui, "Outline", |ui| {
        // docs:begin outline
        for (label, variant) in [
            ("Primary", ButtonVariant::Primary),
            ("Secondary", ButtonVariant::Secondary),
            ("Danger", ButtonVariant::Danger),
            ("Warning", ButtonVariant::Warning),
            ("Success", ButtonVariant::Success),
            ("Info", ButtonVariant::Info),
        ] {
            ui.add(Button::new(label).variant(variant).outline());
        }
        // docs:end
    });

    section(ui, "Sizes", |ui| {
        // docs:begin sizes
        ui.add(Button::primary("Extra small").xsmall());
        ui.add(Button::primary("Small").small());
        ui.add(Button::primary("Medium"));
        ui.add(Button::primary("Large").large());
        // docs:end
    });

    section(ui, "Rounded", |ui| {
        // docs:begin rounded
        ui.add(Button::new("None").rounded(Rounded::None));
        ui.add(Button::new("Small").rounded(Rounded::Small));
        ui.add(Button::new("Medium").rounded(Rounded::Medium));
        ui.add(Button::new("Large").rounded(Rounded::Large));
        ui.add(Button::new("Full").rounded(Rounded::Full));
        // docs:end
    });

    section(ui, "States", |ui| {
        // docs:begin states
        if ui
            .add(Button::primary(format!("Clicked {} times", state.clicks)))
            .clicked()
        {
            state.clicks += 1;
        }
        if ui.add(Button::new("Bold").selected(state.bold)).clicked() {
            state.bold = !state.bold;
        }
        ui.add(Button::primary("Disabled").disabled(true));
        ui.add(Button::new("Disabled").disabled(true));
        if ui.add(Button::new("Save").loading(state.loading)).clicked() {
            state.loading = true;
        }
        if state.loading && ui.add(Button::ghost("Stop").small()).clicked() {
            state.loading = false;
        }
        // docs:end
    });

    section(ui, "Compact and wide", |ui| {
        // docs:begin width
        ui.add(Button::new("Compact").compact());
        ui.add(Button::primary("At least 160 wide").min_width(160.0));
        ui.add(
            Button::new("Small, outlined danger")
                .variant(ButtonVariant::Danger)
                .outline()
                .size(Size::Small),
        );
        // docs:end
    });
}
