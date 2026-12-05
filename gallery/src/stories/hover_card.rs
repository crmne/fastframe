use std::time::Duration;

use eframe::egui;
use fastframe_ui::{Avatar, Button, HoverCard, PopoverPlacement, tokens};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Hover card",
    slug: "hover-card",
    description: "A card of supporting content that opens when the pointer rests on its trigger and stays while the pointer moves into it.",
    show,
};

fn show(ui: &mut egui::Ui, _state: &mut super::State) {
    section(ui, "Default", |ui| {
        // docs:begin default
        let theme = tokens(ui.ctx());
        let trigger = ui.add(
            egui::Label::new(egui::RichText::new("Hover over me").color(theme.primary.background))
                .sense(egui::Sense::hover()),
        );
        HoverCard::new().show(&trigger, |ui| {
            ui.set_width(450.0);
            ui.strong("This is a hover card");
            ui.colored_label(
                theme.muted_foreground,
                "You can display rich content when hovering over a trigger element.",
            );
        });
        // docs:end
    });

    section(ui, "Rich content", |ui| {
        // docs:begin rich
        ui.label("Hover over");
        let trigger = ui.link("@huacnlee");
        HoverCard::new().show(&trigger, |ui| {
            ui.horizontal(|ui| {
                ui.add(Avatar::new().name("Jason Lee"));
                ui.vertical(|ui| {
                    ui.strong("Jason Lee");
                    ui.colored_label(tokens(ui.ctx()).muted_foreground, "@huacnlee");
                    ui.label("Builds Rust apps for the desktop.");
                });
            });
        });
        ui.label("to see their profile");
        // docs:end
    });

    section(ui, "Timing", |ui| {
        // docs:begin timing
        let fast =
            ui.add(Button::new("Fast open (200ms)").style(&fastframe_ui::button_styles::Outline));
        HoverCard::new()
            .open_delay(Duration::from_millis(200))
            .show(&fast, |ui| ui.label("This hover card opens after 200ms"));
        let slow =
            ui.add(Button::new("Slow open (1000ms)").style(&fastframe_ui::button_styles::Outline));
        HoverCard::new()
            .open_delay(Duration::from_millis(1000))
            .close_delay(Duration::from_millis(1000))
            .show(&slow, |ui| ui.label("This hover card opens after 1000ms"));
        // docs:end
    });

    section(ui, "Position", |ui| {
        // docs:begin position
        for placement in [
            PopoverPlacement::TopStart,
            PopoverPlacement::Top,
            PopoverPlacement::TopEnd,
            PopoverPlacement::BottomStart,
            PopoverPlacement::Bottom,
            PopoverPlacement::BottomEnd,
            PopoverPlacement::Left,
            PopoverPlacement::Right,
        ] {
            let trigger = ui.add(
                Button::new(format!("{placement:?}")).style(&fastframe_ui::button_styles::Outline),
            );
            HoverCard::new()
                .placement(placement)
                .show(&trigger, |ui| ui.label(format!("Positioned {placement:?}")));
        }
        // docs:end
    });
}
