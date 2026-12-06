use eframe::egui;
use fastframe_ui::{Icon, Size};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Icon",
    slug: "icon",
    description: "Lucide icons drawn with the painter: sized, coloured, turned, or painted into any rect.",
    show,
};

fn show(ui: &mut egui::Ui, _state: &mut super::State) {
    section(ui, "Icons", |ui| {
        // docs:begin icons
        for icon in [
            Icon::Info,
            Icon::Calendar,
            Icon::Globe,
            Icon::Heart,
            Icon::Settings,
            Icon::Search,
            Icon::Bell,
            Icon::User,
        ] {
            ui.add(icon);
        }
        // docs:end
    });

    section(ui, "Color", |ui| {
        // docs:begin color
        let theme = fastframe_ui::tokens(ui.ctx());
        ui.add(Icon::Maximize.color(theme.danger.background));
        ui.add(Icon::Minimize.color(theme.success.background));
        ui.add(Icon::Star.color(theme.warning.background));
        ui.add(Icon::Info.color(theme.info.background));
        // docs:end
    });

    section(ui, "Custom size", |ui| {
        // docs:begin sizes
        for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
            let side = fastframe_ui::tokens(ui.ctx()).shape.controls.icon_sizes[size];
            ui.add(Icon::Heart.size(side));
        }
        ui.add(Icon::Heart.size(24.0));
        ui.add(Icon::Heart.size(48.0));
        // docs:end
    });

    section(ui, "Turned", |ui| {
        // docs:begin rotate
        for quarter in 0..4 {
            let angle = quarter as f32 * std::f32::consts::FRAC_PI_2;
            ui.add(Icon::ArrowUp.widget().size(20.0).rotate(angle));
        }
        // docs:end
    });

    section(ui, "Painted into a rect", |ui| {
        // docs:begin paint
        let (rect, _) = ui.allocate_exact_size(egui::vec2(64.0, 64.0), egui::Sense::hover());
        let color = ui.visuals().text_color();
        ui.painter().rect_stroke(
            rect,
            4.0,
            (1.0, ui.visuals().weak_text_color()),
            egui::StrokeKind::Inside,
        );
        Icon::Palette.paint(ui.painter(), rect.shrink(8.0), color);
        // docs:end
    });

    section(ui, "All icons", |ui| {
        ui.vertical(|ui| {
            egui::Grid::new("all-icons")
                .spacing([12.0, 12.0])
                .show(ui, |ui| {
                    for (i, &icon) in Icon::ALL.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add(icon.size(20.0));
                            ui.label(egui::RichText::new(icon.name()).size(12.0));
                        });
                        if i % 6 == 5 {
                            ui.end_row();
                        }
                    }
                });
        });
    });
}
