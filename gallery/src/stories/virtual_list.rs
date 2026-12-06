//! Virtual list: rows laid out only while in view.
use eframe::egui;
use fastframe_ui::{Button, VirtualList, tokens};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Virtual list",
    slug: "virtual-list",
    description: "A list that lays out only the rows in view, for a hundred thousand rows, with stable row ids.",
    show,
};

pub(crate) struct State {
    scroll_to: Option<(usize, Option<egui::Align>)>,
    order: Vec<u32>,
    notes: Vec<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            scroll_to: None,
            order: (0..8).collect(),
            notes: (0..8).map(|n| format!("Note {n}")).collect(),
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.virtual_list;

    section(ui, "100,000 rows", |ui| {
        // docs:begin rows
        ui.vertical(|ui| {
            ui.set_width(360.0);
            ui.horizontal(|ui| {
                if ui.add(Button::new("Top").small()).clicked() {
                    state.scroll_to = Some((0, Some(egui::Align::Min)));
                }
                if ui.add(Button::new("Row 50").small()).clicked() {
                    state.scroll_to = Some((50, Some(egui::Align::Min)));
                }
                if ui.add(Button::new("Centre 25,000").small()).clicked() {
                    state.scroll_to = Some((25_000, Some(egui::Align::Center)));
                }
                if ui.add(Button::new("Bottom").small()).clicked() {
                    state.scroll_to = Some((99_999, Some(egui::Align::Max)));
                }
            });
            let mut list = VirtualList::new(100_000)
                .id_salt("rows")
                .row_height(28.0)
                .max_height(240.0);
            if let Some((index, align)) = state.scroll_to.take() {
                list = list.scroll_to(index, align);
            }
            let shown = list.show(ui, |ui, index| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(8.0);
                    ui.label(format!("Row {}", index + 1));
                });
            });
            ui.label(format!(
                "Showing rows {} to {}",
                shown.visible.start + 1,
                shown.visible.end
            ));
        });
        // docs:end
    });

    section(ui, "Measured rows", |ui| {
        // docs:begin measured
        ui.vertical(|ui| {
            ui.set_width(360.0);
            VirtualList::new(10_000)
                .id_salt("measured")
                .measured(40.0)
                .max_height(240.0)
                .show(ui, |ui, index| {
                    egui::Frame::new().inner_margin(8).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.strong(format!("Message {}", index + 1));
                        let lines = 1 + index % 3;
                        ui.label("A line of text. ".repeat(lines * 4));
                    });
                    ui.separator();
                });
        });
        // docs:end
    });

    section(ui, "Stable row ids", |ui| {
        // docs:begin stable-ids
        ui.vertical(|ui| {
            ui.set_width(360.0);
            ui.label("Type in a field, then reverse: each field follows its row.");
            if ui.add(Button::new("Reverse").small()).clicked() {
                state.order.reverse();
            }
            let order = &state.order;
            let notes = &mut state.notes;
            VirtualList::new(order.len())
                .id_salt("stable")
                .row_height(32.0)
                .row_id(|index| order[index])
                .show(ui, |ui, index| {
                    let item = order[index] as usize;
                    ui.horizontal_centered(|ui| {
                        ui.label(format!("Item {item}"));
                        ui.text_edit_singleline(&mut notes[item]);
                    });
                });
        });
        // docs:end
    });

    section(ui, "Grid", |ui| {
        // docs:begin grid
        ui.vertical(|ui| {
            ui.set_width(520.0);
            let theme = tokens(ui.ctx());
            VirtualList::grid(5_000, egui::vec2(96.0, 72.0), 8.0)
                .id_salt("grid")
                .max_height(240.0)
                .show(ui, |ui, index| {
                    let rect = ui.max_rect();
                    ui.painter()
                        .rect_filled(rect, theme.shape.radius, theme.muted);
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("Card {}", index + 1),
                        egui::FontId::proportional(13.0),
                        theme.foreground,
                    );
                });
        });
        // docs:end
    });
}
