use eframe::egui;
use fastframe_ui::{Marker, MarkerAlignment, MarkerChip, MarkerLoadingStyle, MarkerVariant};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Marker",
    slug: "marker",
    description: "A status line in a transcript: plain, between rules or over a border, with an icon, loading, or actions.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    undone: bool,
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.marker;

    section(ui, "Variants", |ui| {
        ui.vertical(|ui| {
            // docs:begin variants
            ui.add(Marker::new("Plain status update"));
            ui.add(Marker::new("Today").variant(MarkerVariant::Separator));
            ui.add(Marker::new("Conversation summary").variant(MarkerVariant::Border));
            // docs:end
        });
    });

    section(ui, "Alignment", |ui| {
        ui.vertical(|ui| {
            // docs:begin alignment
            ui.add(Marker::new("Leading by default"));
            ui.add(Marker::new("Centred").alignment(MarkerAlignment::Center));
            ui.add(Marker::new("Trailing").alignment(MarkerAlignment::End));
            ui.add(
                Marker::new("Separator at the start")
                    .variant(MarkerVariant::Separator)
                    .alignment(MarkerAlignment::Start),
            );
            ui.add(
                Marker::new("Separator at the end")
                    .variant(MarkerVariant::Separator)
                    .alignment(MarkerAlignment::End),
            );
            // docs:end
        });
    });

    section(ui, "Loading styles", |ui| {
        ui.vertical(|ui| {
            // docs:begin loading
            ui.add(Marker::new("Thinking").loading(true));
            ui.add(
                Marker::new("Searching the workspace")
                    .loading(true)
                    .loading_style(MarkerLoadingStyle::Shimmer),
            );
            ui.add(
                Marker::new("Reading 12 files")
                    .variant(MarkerVariant::Separator)
                    .loading(true)
                    .loading_style(MarkerLoadingStyle::Shimmer),
            );
            // docs:end
        });
    });

    section(ui, "Links and buttons", |ui| {
        ui.vertical(|ui| {
            // docs:begin actions
            let text = if state.undone {
                "Alice is back in the chat."
            } else {
                "Alice left the chat."
            };
            let undo =
                Marker::new(text).show(ui, |ui| (!state.undone).then(|| ui.link("Undo").clicked()));
            if undo.inner == Some(true) {
                state.undone = true;
            }
            Marker::new("Archived conversation")
                .variant(MarkerVariant::Separator)
                .show(ui, |ui| {
                    ui.hyperlink_to("Learn more", "https://github.com/crmne/fastframe")
                });
            // docs:end
        });
    });

    section(ui, "Two-part chip", |ui| {
        // docs:begin chip
        ui.add(MarkerChip::new("HX", "Stomp"));
        ui.add(MarkerChip::new("HX", "Effects"));
        ui.add(MarkerChip::new("PRO", "2.x").solid(false));
        ui.add(MarkerChip::new("HX", ""));
        // docs:end
    });
}
