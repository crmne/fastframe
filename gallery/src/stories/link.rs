use eframe::egui;
use fastframe_ui::Link;

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Link",
    slug: "link",
    description: "Underlined text in the link colour that opens a URL or acts on a click.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    clicks: u32,
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.link;

    section(ui, "Basic", |ui| {
        // docs:begin basic
        ui.add(Link::new("gpui-kit on GitHub").href("https://github.com/longbridge/gpui-kit"));
        if ui
            .add(Link::new(format!("Clicked {} times", state.clicks)))
            .clicked()
        {
            state.clicks += 1;
        }
        ui.add(Link::new("Disabled").disabled(true));
        // docs:end
    });

    section(ui, "In a sentence", |ui| {
        // docs:begin inline
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label("Read the");
        ui.add(Link::new("getting started guide").href("https://github.com/longbridge/gpui-kit"));
        ui.label("before you install.");
        // docs:end
    });

    section(ui, "Truncated", |ui| {
        ui.vertical(|ui| {
            ui.set_width(200.0);
            // docs:begin truncated
            ui.add(Link::new("A very long link that is cut short to fit its room").truncate());
            // docs:end
        });
    });
}
