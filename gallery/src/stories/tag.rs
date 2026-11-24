use eframe::egui;
use fastframe_ui::{Size, Tag, TagColor};

use super::avatar::size_toolbar;
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Tag",
    slug: "tag",
    description: "A small label for a status or a category, filled or outlined, in the status colours or any palette colour.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    size: Size,
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.tag;
    size_toolbar(ui, &mut state.size);
    let size = state.size;
    // Tailwind's indigo-500 and indigo-50.
    let indigo = egui::Color32::from_rgb(0x63, 0x66, 0xf1);
    let indigo_pale = egui::Color32::from_rgb(0xee, 0xf2, 0xff);

    section(ui, "Default", |ui| {
        // docs:begin default
        ui.add(Tag::primary("Tag").size(size));
        ui.add(Tag::new("Secondary").size(size));
        ui.add(Tag::danger("Danger").size(size));
        ui.add(Tag::success("Success").size(size));
        ui.add(Tag::warning("Warning").size(size));
        ui.add(Tag::info("Info").size(size));
        ui.add(Tag::custom("Custom", indigo, indigo_pale, indigo).size(size));
        // docs:end
    });

    section(ui, "Outline", |ui| {
        // docs:begin outline
        ui.add(Tag::primary("Tag").size(size).outline());
        ui.add(Tag::new("Secondary").size(size).outline());
        ui.add(Tag::danger("Danger").size(size).outline());
        ui.add(Tag::success("Success").size(size).outline());
        ui.add(Tag::warning("Warning").size(size).outline());
        ui.add(Tag::info("Info").size(size).outline());
        ui.add(
            Tag::custom("Custom", indigo, indigo, indigo)
                .size(size)
                .outline(),
        );
        // docs:end
    });

    section(ui, "Rounded", |ui| {
        // docs:begin rounded
        ui.add(Tag::primary("Tag").size(size).rounded_full());
        ui.add(Tag::new("Secondary").size(size).rounded_full());
        ui.add(Tag::danger("Danger").size(size).rounded_full());
        ui.add(Tag::success("Success").size(size).rounded_full());
        ui.add(Tag::warning("Warning").size(size).rounded_full());
        ui.add(Tag::info("Info").size(size).rounded_full());
        // docs:end
    });

    section(ui, "Square", |ui| {
        // docs:begin square
        ui.add(Tag::primary("Tag").size(size).rounded(0.0));
        ui.add(Tag::new("Secondary").size(size).rounded(0.0));
        ui.add(Tag::danger("Danger").size(size).rounded(0.0));
        ui.add(Tag::success("Success").size(size).rounded(0.0));
        ui.add(Tag::warning("Warning").size(size).rounded(0.0));
        ui.add(Tag::info("Info").size(size).rounded(0.0));
        // docs:end
    });

    section(ui, "Colours", |ui| {
        ui.set_max_width(640.0);
        // docs:begin colors
        for color in TagColor::ALL
            .into_iter()
            .filter(|color| *color != TagColor::Gray)
        {
            ui.add(Tag::color(color, color.name()).size(size));
        }
        // docs:end
    });
}
