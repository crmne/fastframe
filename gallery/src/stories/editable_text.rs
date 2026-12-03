//! Editable text: a name renamed in place.

use eframe::egui;
use egui::Stroke;
use fastframe_ui::{
    EditableText, EditableTextActivation, EditableTextConfiguration, EditableTextStyle, UiExt,
    editable_text_styles, tokens,
};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Editable text",
    slug: "editable-text",
    description: "A name that turns into a field when clicked, keeps the new name on Enter or a click elsewhere and gives it up on Escape.",
    show,
};

pub(crate) struct State {
    title: String,
    playlists: Vec<String>,
    rename: Option<usize>,
    venue: String,
    date: String,
    author: String,
    own: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            title: "Glass Lead".to_owned(),
            playlists: ["Warm-up, early doors", "Peak time", "Sunday garden"]
                .map(str::to_owned)
                .to_vec(),
            rename: None,
            venue: "The Lantern Room".to_owned(),
            date: "14 March".to_owned(),
            author: String::new(),
            own: "Spring Tour".to_owned(),
        }
    }
}

/// A dotted underline under the pointer and a solid one while renaming.
struct Dotted;

impl EditableTextStyle for Dotted {
    fn paint(&self, ui: &egui::Ui, field: &EditableTextConfiguration) {
        let theme = tokens(ui.ctx());
        let y = field.rect.bottom() - 0.5;
        if field.state.editing {
            field
                .painter()
                .hline(field.rect.x_range(), y, Stroke::new(1.0, theme.ring));
        } else if field.state.hovered {
            let points = [
                egui::pos2(field.rect.left(), y),
                egui::pos2(field.rect.right(), y),
            ];
            field.painter().extend(egui::Shape::dotted_line(
                &points,
                theme.muted_foreground,
                4.0,
                0.75,
            ));
        }
    }

    fn margin(&self) -> egui::Vec2 {
        egui::vec2(0.0, 3.0)
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.editable_text;

    section(ui, "Click the name to rename it", |ui| {
        // docs:begin click
        EditableText::new(&mut state.title)
            .id_salt("title")
            .font(egui::FontId::proportional(22.0))
            .show(ui);
        // docs:end
    });

    section(ui, "Rows: double-click, or right-click for Rename", |ui| {
        // docs:begin rows
        ui.vertical(|ui| {
            ui.set_width(280.0);
            for (index, name) in state.playlists.iter_mut().enumerate() {
                let start = state.rename == Some(index);
                let shown = EditableText::new(name)
                    .id_salt(("playlist", index))
                    .width(280.0)
                    .activation(EditableTextActivation::DoubleClick)
                    .start_editing(start)
                    .show(ui);
                if start {
                    state.rename = None;
                }
                shown.response.context_menu(|ui| {
                    if ui.button("Rename").clicked() {
                        state.rename = Some(index);
                        ui.close();
                    }
                });
            }
        });
        // docs:end
    });

    section(ui, "Underline style, typed in place", |ui| {
        // docs:begin underline
        ui.editable_text_style(editable_text_styles::Underline, |ui| {
            ui.horizontal(|ui| {
                ui.label("At");
                EditableText::new(&mut state.venue)
                    .id_salt("venue")
                    .placeholder("a venue")
                    .show(ui);
                ui.label("on");
                EditableText::new(&mut state.date)
                    .id_salt("date")
                    .placeholder("a date")
                    .show(ui);
                ui.label("by");
                EditableText::new(&mut state.author)
                    .id_salt("author")
                    .placeholder("who made it")
                    .show(ui);
            });
        });
        // docs:end
    });

    section(ui, "Your own style", |ui| {
        // docs:begin your-own
        EditableText::new(&mut state.own)
            .id_salt("own")
            .style(&Dotted)
            .show(ui);
        // docs:end
    });
}
