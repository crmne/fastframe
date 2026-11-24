//! Scrollable: scroll areas with gpui-kit's overlay scrollbars.
use eframe::egui;
use fastframe_ui::{Scrollable, ScrollbarMode, Tag, theme};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Scrollable",
    slug: "scrollable",
    description: "A scroll area with thin overlay scrollbars that show while scrolling and widen under the pointer.",
    show,
};

fn show(ui: &mut egui::Ui, _state: &mut super::State) {
    section(ui, "Vertical", |ui| {
        // docs:begin vertical
        ui.vertical(|ui| {
            ui.set_width(320.0);
            Scrollable::vertical()
                .id_salt("vertical")
                .max_height(200.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for index in 1..=50 {
                        ui.label(format!("Line {index} of a long page"));
                    }
                });
        });
        // docs:end
    });

    section(ui, "Both directions", |ui| {
        // docs:begin both
        ui.vertical(|ui| {
            ui.set_width(420.0);
            Scrollable::both()
                .id_salt("both")
                .max_height(200.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    egui::Grid::new("cells")
                        .spacing([24.0, 8.0])
                        .show(ui, |ui| {
                            for row in 0..30 {
                                for column in 0..12 {
                                    ui.label(format!("Cell {row}:{column}"));
                                }
                                ui.end_row();
                            }
                        });
                });
        });
        // docs:end
    });

    section(ui, "Modes", |ui| {
        // docs:begin modes
        for (name, mode) in [
            ("Scrolling", ScrollbarMode::Scrolling),
            ("Hover", ScrollbarMode::Hover),
            ("Always", ScrollbarMode::Always),
            ("Hidden", ScrollbarMode::Hidden),
        ] {
            ui.vertical(|ui| {
                ui.set_width(150.0);
                ui.label(name);
                Scrollable::vertical()
                    .id_salt(name)
                    .mode(mode)
                    .max_height(120.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for index in 1..=20 {
                            ui.label(format!("Item {index}"));
                        }
                    });
            });
        }
        // docs:end
    });

    section(ui, "Edge fade", |ui| {
        // docs:begin edge-fade
        ui.vertical(|ui| {
            ui.set_width(360.0);
            ui.label("A chip row that scrolls with the plain wheel and fades where it is cut off.");
            Scrollable::horizontal()
                .id_salt("chips")
                .mode(ScrollbarMode::Hidden)
                .edge_fade(true)
                .wheel_scrolls_only_direction()
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for genre in [
                            "Ambient",
                            "Blues",
                            "Classical",
                            "Disco",
                            "Electro",
                            "Folk",
                            "Funk",
                            "House",
                            "Jazz",
                            "Metal",
                            "Pop",
                            "Reggae",
                            "Soul",
                            "Techno",
                        ] {
                            ui.add(Tag::new(genre));
                        }
                    });
                });
        });
        // docs:end
    });

    section(ui, "Wheel steps", |ui| {
        // docs:begin wheel-steps
        ui.vertical(|ui| {
            ui.set_width(320.0);
            ui.label("Each wheel notch moves exactly one 24-point row.");
            Scrollable::vertical()
                .id_salt("notches")
                .wheel_step(24.0)
                .max_height(24.0 * 6.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for index in 1..=40 {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 24.0),
                            egui::Sense::hover(),
                        );
                        let color = if index % 2 == 0 {
                            theme(ui.ctx()).muted
                        } else {
                            egui::Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(rect, 0.0, color);
                        ui.painter().text(
                            rect.left_center() + egui::vec2(8.0, 0.0),
                            egui::Align2::LEFT_CENTER,
                            format!("Row {index}"),
                            egui::FontId::proportional(14.0),
                            theme(ui.ctx()).foreground,
                        );
                    }
                });
        });
        // docs:end
    });
}
