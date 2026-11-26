use eframe::egui;
use fastframe_ui::{Label, TextRole, TextStyles, UiExt, theme};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Text styles",
    slug: "typography",
    description: "The look's type scale: text says what it is (a title, a headline, body text, a caption) and the theme says how large and heavy that is, for one label or for everything inside an area.",
    show,
};

fn show(ui: &mut egui::Ui, _state: &mut super::State) {
    section(ui, "The scale", |ui| {
        let muted = theme(ui.ctx()).muted_foreground;
        egui::Grid::new("typography-scale")
            .num_columns(3)
            .spacing(egui::vec2(24.0, 10.0))
            .show(ui, |ui| {
                for role in TextRole::ALL {
                    let style = role.style(ui.ctx());
                    let caption = TextRole::Caption.font_id(ui.ctx());
                    ui.label(
                        egui::RichText::new(role.name())
                            .font(caption.clone())
                            .color(muted),
                    );
                    ui.label(
                        egui::RichText::new(format!(
                            "{} on {}, {:?}",
                            style.size, style.line_height, style.weight
                        ))
                        .font(caption)
                        .color(muted),
                    );
                    ui.add(Label::new("Glad to know you").font(role));
                    ui.end_row();
                }
            });
    });

    section(ui, "A label in a role", |ui| {
        ui.vertical(|ui| {
            // docs:begin label
            ui.add(Label::new("Storage").font(TextRole::Title3));
            ui.add(Label::new("Used by your photos and messages").font(TextRole::Subheadline));
            ui.add(Label::new("12.4 GB of 64 GB").font(TextRole::Caption));
            // docs:end
        });
    });

    section(ui, "Everything inside an area", |ui| {
        ui.vertical(|ui| {
            // docs:begin area
            ui.text_style(TextRole::Caption, |ui| {
                ui.add(Label::new("Labels without a role of their own"));
                ui.label("and egui's own labels");
                ui.add(Label::new("unless they pick one").font(TextRole::Headline));
            });
            // docs:end
        });
    });

    section(ui, "egui's own text", |ui| {
        ui.vertical(|ui| {
            // docs:begin egui
            let headline = TextRole::Headline.font_id(ui.ctx());
            ui.label(egui::RichText::new("Recent files").font(headline));
            // docs:end
        });
    });

    section(ui, "A scale from another base size", |ui| {
        ui.vertical(|ui| {
            // docs:begin base
            // Larger text: set the shape's base size and rebuild the scale
            // from it, then hand the tokens to `fastframe_ui::apply`.
            let mut larger = (*theme(ui.ctx())).clone();
            larger.shape.font_size = 16.0;
            larger.shape.text_styles = TextStyles::for_base_size(16.0);
            // docs:end
            for role in [TextRole::Title3, TextRole::Body, TextRole::Caption] {
                let style = larger.shape.text_styles.get(role);
                ui.label(
                    egui::RichText::new(format!("{} at {} points", role.name(), style.size))
                        .font(style.font_id(ui.ctx())),
                );
            }
        });
    });
}
