use eframe::egui;
use fastframe_ui::{
    Size, Tag, TagColor, TagConfiguration, TagStyle, Tint, UiExt, tag_styles, tokens,
};

use super::avatar::size_toolbar;
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Tag",
    slug: "tag",
    description: "A small label for a status or a category, in the theme's tints or any palette colour, drawn filled, outlined or in a style of your own.",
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
        let outline = &tag_styles::Outline;
        ui.add(Tag::primary("Tag").size(size).style(outline));
        ui.add(Tag::new("Secondary").size(size).style(outline));
        ui.add(Tag::danger("Danger").size(size).style(outline));
        ui.add(Tag::success("Success").size(size).style(outline));
        ui.add(Tag::warning("Warning").size(size).style(outline));
        ui.add(Tag::info("Info").size(size).style(outline));
        ui.add(
            Tag::custom("Custom", indigo, indigo, indigo)
                .size(size)
                .style(outline),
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
    section(ui, "A style for a whole area", |ui| {
        // docs:begin environment
        // Every tag inside takes the style and size, unless it picks its
        // own.
        ui.control_size(Size::Small, |ui| {
            ui.tag_style(tag_styles::Outline, |ui| {
                ui.add(Tag::new("Draft"));
                ui.add(Tag::new("In review").tint(Tint::Info));
                ui.add(Tag::success("Published").style(&tag_styles::Filled));
            });
        });
        // docs:end
    });

    section(ui, "Your own style", |ui| {
        // docs:begin your-own
        ui.tag_style(Dot, |ui| {
            ui.add(Tag::success("Online").size(size));
            ui.add(Tag::warning("Away").size(size));
            ui.add(Tag::new("Offline").size(size));
            ui.add(Tag::color(TagColor::Violet, "Design").size(size));
        });
        // docs:end
    });
}

// docs:begin custom-style
/// A dot in the tag's colour before its text, with no box.
struct Dot;

impl TagStyle for Dot {
    fn paint(&self, ui: &egui::Ui, tag: &TagConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let colors = tag.colors(&theme, true);
        let centre = egui::pos2(tag.rect.left() + 4.0, tag.rect.center().y);
        tag.painter().circle_filled(centre, 3.0, colors.foreground);
        tag.paint_text(theme.foreground);
    }
}
// docs:end
