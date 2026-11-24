//! Text: a section marker, the countdown readout and the font roles.

use std::time::Duration;

use eframe::egui;
use egui::{Color32, CornerRadius, Frame, Margin, Sense, Stroke, Ui, vec2};

use super::kit::{self, Palette, bold, medium, regular, semibold};
use crate::stories::{Story, section};

#[derive(Default)]
pub(crate) struct State {
    countdown_started: Option<f64>,
}

// Section marker ---------------------------------------------------------

pub(super) const SECTION_MARKER: Story = Story {
    name: "Accent section marker",
    slug: "spotifast-section-marker",
    description: "A bold sub-heading with a four-point accent bar beside it, over what belongs to it. From Spotifast, ui/settings.rs:340.",
    show: show_section_marker,
};

fn skin_part(ui: &mut Ui, palette: &Palette, title: &str, add_contents: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let (bar, _) = ui.allocate_exact_size(vec2(4.0, 22.0), Sense::hover());
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), palette.accent);
        kit::text(ui, title, bold(18.0), palette.text);
    });
    ui.add_space(6.0);
    add_contents(ui);
    ui.add_space(14.0);
}

fn show_section_marker(ui: &mut Ui, _: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    section(ui, "Two parts of one section", |ui| {
        ui.vertical(|ui| {
            skin_part(ui, &palette, "Classic skins", |ui| {
                kit::text(
                    ui,
                    "Bitmap skins in the classic two-window layout.",
                    regular(13.0),
                    palette.secondary,
                );
            });
            skin_part(ui, &palette, "Modern skins", |ui| {
                kit::text(
                    ui,
                    "Skins drawn from a description instead of bitmaps.",
                    regular(13.0),
                    palette.secondary,
                );
            });
        });
    });
}

// Countdown --------------------------------------------------------------

pub(super) const COUNTDOWN: Story = Story {
    name: "Countdown",
    slug: "spotifast-countdown",
    description: "Days, hours, minutes and seconds in columns split by hairlines, on a dark translucent plate over the release's artwork wash. From Spotifast, ui/prerelease.rs:517.",
    show: show_countdown,
};

fn countdown(ui: &mut Ui, parts: [i64; 4], color: Color32) {
    let column_width = ((ui.available_width() - 27.0) / 4.0).clamp(36.0, 78.0);
    let values = parts
        .into_iter()
        .zip(["days", "hours", "minutes", "seconds"]);
    Frame::new()
        .fill(Color32::from_black_alpha(105))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(12, 12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (index, (number, label)) in values.enumerate() {
                    if index > 0 {
                        let (rect, _) = ui.allocate_exact_size(vec2(1.0, 24.0), Sense::hover());
                        ui.painter().line_segment(
                            [rect.center_top(), rect.center_bottom()],
                            Stroke::new(1.0, Color32::from_white_alpha(65)),
                        );
                    }
                    ui.allocate_ui_with_layout(
                        vec2(column_width, 48.0),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            kit::text(ui, number.to_string(), bold(24.0), color);
                            kit::text(ui, label, regular(11.0), color.gamma_multiply(0.7));
                        },
                    );
                }
            });
        });
}

fn on_wash(ui: &mut Ui, wash: Color32, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(wash)
        .corner_radius(CornerRadius::same(kit::RADIUS))
        .inner_margin(20.0)
        .show(ui, add);
}

fn show_countdown(ui: &mut Ui, all: &mut crate::stories::State) {
    let state = &mut all.specimens.spotifast.text;
    let now = ui.input(|input| input.time);
    let started = *state.countdown_started.get_or_insert(now);
    // A made-up release three days, four hours and twelve minutes away.
    let remaining = (3.0 * 86_400.0 + 4.0 * 3600.0 + 12.0 * 60.0 + 9.0 - (now - started)).max(0.0);
    let seconds = remaining as i64;
    let parts = [
        seconds / 86_400,
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60,
    ];
    section(ui, "On a wash from the cover", |ui| {
        on_wash(ui, Color32::from_rgb(25, 46, 68), |ui| {
            ui.vertical(|ui| {
                kit::text(ui, "Coming soon", semibold(13.0), Color32::from_gray(210));
                kit::text(ui, "Copper Hours", bold(28.0), Color32::WHITE);
                ui.add_space(10.0);
                ui.set_max_width(360.0);
                countdown(ui, parts, Color32::WHITE);
            });
        });
        on_wash(ui, Color32::from_rgb(92, 36, 54), |ui| {
            ui.set_max_width(260.0);
            countdown(ui, parts, Color32::WHITE);
        });
    });
    section(ui, "Narrow: the columns shrink to 36 points", |ui| {
        on_wash(ui, Color32::from_rgb(40, 52, 30), |ui| {
            ui.set_max_width(150.0);
            countdown(ui, parts, Color32::WHITE);
        });
    });
    let into_second = remaining.fract();
    if remaining > 0.0 {
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(if into_second > 0.0 {
                into_second
            } else {
                1.0
            }));
    }
}

// Font roles -------------------------------------------------------------

pub(super) const FONT_ROLES: Story = Story {
    name: "Font roles",
    slug: "spotifast-font-roles",
    description: "The app's four Inter weights as size-taking font constructors, and the roles it gives them. From Spotifast, theme.rs:273.",
    show: show_font_roles,
};

fn show_font_roles(ui: &mut Ui, _: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    section(ui, "Weights", |ui| {
        ui.vertical(|ui| {
            for (name, font) in [
                ("regular(16): body", regular(16.0)),
                ("medium(16): rows and chips", medium(16.0)),
                ("semibold(16): card titles and buttons", semibold(16.0)),
                ("bold(16): headings", bold(16.0)),
            ] {
                kit::text(ui, name, font, palette.text);
            }
        });
    });
    section(ui, "Roles", |ui| {
        egui::Grid::new("spotifast-font-roles")
            .num_columns(2)
            .spacing(vec2(24.0, 10.0))
            .show(ui, |ui| {
                for (role, sample, font, color) in [
                    (
                        "Page title, bold 32",
                        "Night Ferry",
                        bold(32.0),
                        palette.text,
                    ),
                    (
                        "Section title, bold 17",
                        "Made for you",
                        bold(17.0),
                        palette.text,
                    ),
                    (
                        "Card title, semibold 14",
                        "Lantern Songs",
                        semibold(14.0),
                        palette.text,
                    ),
                    (
                        "Row title, medium 14",
                        "Copper Hours",
                        medium(14.0),
                        palette.text,
                    ),
                    ("Chip, medium 13", "Playlists", medium(13.0), palette.text),
                    (
                        "Subtle, regular 13",
                        "Updated last week",
                        regular(13.0),
                        palette.secondary,
                    ),
                    (
                        "Card subtitle, regular 12.5",
                        "Album, Mara Quill",
                        regular(12.5),
                        palette.secondary,
                    ),
                    (
                        "Countdown figure, bold 24",
                        "03 : 04 : 12",
                        bold(24.0),
                        palette.text,
                    ),
                ] {
                    ui.label(
                        egui::RichText::new(role)
                            .font(regular(12.5))
                            .color(palette.dim),
                    );
                    kit::text(ui, sample, font, color);
                    ui.end_row();
                }
            });
    });
}
