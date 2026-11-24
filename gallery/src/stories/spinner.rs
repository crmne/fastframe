use eframe::egui;
use fastframe_ui::{Size, Spinner, theme};

use super::avatar::size_toolbar;
use super::empty::glyph;
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Spinner",
    slug: "spinner",
    description: "A turning loading indicator, paced at 30 frames a second and still when the app asks for reduced motion.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    size: Size,
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.spinner;
    size_toolbar(ui, &mut state.size);
    let size = state.size;
    let hues = theme(ui.ctx()).hues;

    section(ui, "Default", |ui| {
        // docs:begin default
        ui.add(Spinner::new().size(size));
        // docs:end
    });

    section(ui, "Colour", |ui| {
        // docs:begin color
        ui.add(Spinner::new().size(size).color(hues.blue));
        ui.add(Spinner::new().size(size).color(hues.green));
        // docs:end
    });

    section(ui, "Custom size", |ui| {
        // docs:begin custom-size
        ui.add(Spinner::new().diameter(64.0));
        // docs:end
    });

    section(ui, "Icon", |ui| {
        // docs:begin icon
        ui.add(
            Spinner::new()
                .size(size)
                .icon(glyph(ui.ctx(), "loader-circle")),
        );
        ui.add(
            Spinner::new()
                .size(size)
                .icon(glyph(ui.ctx(), "loader-circle"))
                .color(hues.cyan),
        );
        // docs:end
    });

    section(ui, "Easing", |ui| {
        // docs:begin easing
        // Linear, bounced (out and back) and ease-out-quint turns.
        ui.add(Spinner::new().size(size).ease(|t| t));
        ui.add(Spinner::new().size(size).ease(|t| {
            let t = if t < 0.5 { t * 2.0 } else { 2.0 - t * 2.0 };
            if t < 0.5 {
                2.0 * t * t
            } else {
                1.0 - (2.0 - 2.0 * t).powi(2) / 2.0
            }
        }));
        ui.add(Spinner::new().size(size).ease(|t| 1.0 - (1.0 - t).powi(5)));
        // docs:end
    });
}
