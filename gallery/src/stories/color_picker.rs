use eframe::egui;
use fastframe_ui::{ColorPicker, Size};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Color picker",
    slug: "color-picker",
    description: "Picks a colour from a palette, a saturation and value square with hue and alpha, or a hex value.",
    show,
};

pub(crate) struct State {
    accent: egui::Color32,
    select: Option<egui::Color32>,
    empty: Option<egui::Color32>,
    sized: egui::Color32,
    open: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            accent: egui::Color32::from_rgb(0x3b, 0x82, 0xf6),
            select: Some(egui::Color32::from_rgb(0x22, 0xc5, 0x5e)),
            empty: None,
            sized: egui::Color32::from_rgb(0xf9, 0x73, 0x16),
            // Open at first, so the gallery shows the popover.
            open: true,
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.color_picker;

    section(ui, "Theme colour", |ui| {
        ui.vertical(|ui| {
            ui.set_width(440.0);
            // docs:begin theme-color
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.strong("Accent colour");
                    ui.weak("Used for primary actions and highlights.");
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(
                        ColorPicker::new(&mut state.accent)
                            .open(&mut state.open)
                            .id_salt("accent"),
                    );
                });
            });
            let (rect, _) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 96.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 8.0, state.accent);
            ui.monospace(format!("{:?}", state.accent));
            // docs:end
        });
    });

    section(ui, "Colour select", |ui| {
        ui.vertical(|ui| {
            ui.set_width(440.0);
            ui.spacing_mut().item_spacing.y = 12.0;
            // docs:begin select
            ui.add(
                ColorPicker::optional(&mut state.select)
                    .field()
                    .id_salt("select"),
            );
            ui.add(
                ColorPicker::optional(&mut state.empty)
                    .field()
                    .placeholder("Pick a colour")
                    .id_salt("empty"),
            );
            // docs:end
        });
    });

    section(ui, "Sizes and labels", |ui| {
        // docs:begin sizes
        for (name, size) in [
            ("Extra small", Size::XSmall),
            ("Small", Size::Small),
            ("Medium", Size::Medium),
            ("Large", Size::Large),
        ] {
            ui.add(
                ColorPicker::new(&mut state.sized)
                    .size(size)
                    .label(name)
                    .id_salt(name),
            );
        }
        // docs:end
    });

    section(ui, "Featured colours", |ui| {
        // docs:begin featured
        let brand = [
            egui::Color32::from_rgb(0x0f, 0x17, 0x2a),
            egui::Color32::from_rgb(0xe1, 0x1d, 0x48),
            egui::Color32::from_rgb(0xf5, 0x9e, 0x0b),
            egui::Color32::from_rgb(0x10, 0xb9, 0x81),
        ];
        ui.add(
            ColorPicker::new(&mut state.accent)
                .featured_colors(brand)
                .no_alpha()
                .label("Brand colour")
                .id_salt("brand"),
        );
        ui.add(
            ColorPicker::new(&mut state.sized)
                .label("Disabled")
                .disabled(true)
                .id_salt("disabled"),
        );
        // docs:end
    });
}
