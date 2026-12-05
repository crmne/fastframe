use eframe::egui;
use fastframe_ui::{Avatar, Badge, BadgeConfiguration, BadgeMark, BadgeStyle, Size, UiExt, tokens};

use super::avatar::{portrait, size_toolbar};
use super::empty::glyph;
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Badge",
    slug: "badge",
    description: "A count, a dot or an icon on the corner of another element, drawn by a style. Counts above 99 read 99+.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    size: Size,
}

/// An icon at the default icon size for `size`, in the theme's foreground.
fn icon(ui: &egui::Ui, name: &'static str, size: Size) -> egui::Image<'static> {
    let side = match size {
        Size::XSmall => 12.0,
        Size::Small => 14.0,
        Size::Medium => 16.0,
        Size::Large => 24.0,
    };
    glyph(ui.ctx(), name)
        .tint(tokens(ui.ctx()).foreground)
        .fit_to_exact_size(egui::vec2(side, side))
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.badge;
    size_toolbar(ui, &mut state.size);
    let size = state.size;
    let hues = tokens(ui.ctx()).hues;

    section(ui, "Icon", |ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        // docs:begin icon
        Badge::new()
            .size(size)
            .count(3)
            .show(ui, |ui| ui.add(icon(ui, "bell", size)));
        Badge::new()
            .size(size)
            .count(103)
            .show(ui, |ui| ui.add(icon(ui, "inbox", size)));
        // docs:end
    });

    section(ui, "Count", |ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        // docs:begin count
        Badge::new().size(size).count(3).show(ui, |ui| {
            ui.add(Avatar::new().image(portrait(ui.ctx(), 0)).size(size))
        });
        Badge::new().size(size).count(103).show(ui, |ui| {
            ui.add(Avatar::new().image(portrait(ui.ctx(), 1)).size(size))
        });
        // docs:end
    });

    section(ui, "Badge icon", |ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        // docs:begin badge-icon
        Badge::new()
            .size(size)
            .icon(glyph(ui.ctx(), "check"))
            .color(hues.cyan)
            .show(ui, |ui| {
                ui.add(Avatar::new().image(portrait(ui.ctx(), 0)).size(size))
            });
        Badge::new()
            .size(size)
            .icon(glyph(ui.ctx(), "star"))
            .color(hues.yellow)
            .show(ui, |ui| {
                ui.add(Avatar::new().image(portrait(ui.ctx(), 2)).size(size))
            });
        // docs:end
    });

    section(ui, "Dot", |ui| {
        // docs:begin dot
        Badge::new().size(size).dot().show(ui, |ui| {
            ui.add(Avatar::new().image(portrait(ui.ctx(), 0)).size(size))
        });
        // docs:end
    });

    section(ui, "Colour", |ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        // docs:begin color
        Badge::new()
            .size(size)
            .count(3)
            .color(hues.blue)
            .show(ui, |ui| {
                ui.add(Avatar::new().image(portrait(ui.ctx(), 0)).size(size))
            });
        Badge::new()
            .size(size)
            .dot()
            .color(hues.green)
            .show(ui, |ui| {
                ui.add(Avatar::new().image(portrait(ui.ctx(), 0)).size(size))
            });
        // docs:end
    });

    section(ui, "Nested", |ui| {
        ui.spacing_mut().item_spacing.x = 32.0;
        // docs:begin nested
        Badge::new().count(212).large().show(ui, |ui| {
            Badge::new()
                .size(size)
                .icon(glyph(ui.ctx(), "check"))
                .color(hues.cyan)
                .show(ui, |ui| {
                    ui.add(Avatar::new().image(portrait(ui.ctx(), 0)).size(size))
                })
        });
        Badge::new()
            .count(2)
            .color(hues.green)
            .large()
            .show(ui, |ui| {
                Badge::new()
                    .size(size)
                    .icon(glyph(ui.ctx(), "star"))
                    .color(hues.yellow)
                    .show(ui, |ui| {
                        ui.add(Avatar::new().image(portrait(ui.ctx(), 2)).large())
                    })
            });
        Badge::new().size(size).dot().show(ui, |ui| {
            Badge::new()
                .size(size)
                .icon(glyph(ui.ctx(), "sun"))
                .color(hues.red)
                .show(ui, |ui| {
                    ui.add(Avatar::new().image(portrait(ui.ctx(), 3)).small())
                })
        });
        // docs:end
    });
    section(ui, "Your own style", |ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        // docs:begin your-own
        ui.badge_style(Ring, |ui| {
            Badge::new()
                .size(size)
                .count(3)
                .show(ui, |ui| ui.add(icon(ui, "bell", size)));
            Badge::new()
                .size(size)
                .dot()
                .color(hues.green)
                .show(ui, |ui| {
                    ui.add(Avatar::new().image(portrait(ui.ctx(), 1)).size(size))
                });
            Badge::new()
                .size(size)
                .icon(glyph(ui.ctx(), "check"))
                .color(hues.cyan)
                .show(ui, |ui| {
                    ui.add(Avatar::new().image(portrait(ui.ctx(), 2)).size(size))
                });
        });
        // docs:end
    });
}

// docs:begin custom-style
/// A ring of the badge's colour around the background, its count or icon
/// in the badge's colour.
struct Ring;

impl BadgeStyle for Ring {
    fn paint(&self, ui: &egui::Ui, badge: &BadgeConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let radius = badge.rect.height() / 2.0;
        badge.painter().rect(
            badge.rect,
            radius,
            theme.background,
            egui::Stroke::new(1.5, badge.color),
            egui::StrokeKind::Inside,
        );
        if badge.mark != BadgeMark::Dot {
            badge.paint_content(ui, badge.color);
        }
    }
}
// docs:end
