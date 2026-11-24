//! Effects: shadows, gradients, the header wash, eased tints, the
//! listening glyph and colour blending.

use eframe::egui;
use egui::{Align2, Color32, CornerRadius, Rect, Sense, Ui, Vec2, pos2, vec2};
use fastframe_ui::Icon;

use super::kit::{
    self, Palette, RADIUS, art, art_color, blend, bold, medium, paint_cover, paint_shadow, regular,
    vertical_gradient,
};
use crate::stories::{Story, section};

#[derive(Default)]
pub(crate) struct State {
    tint: Option<usize>,
}

// Drop shadow ------------------------------------------------------------

pub(super) const DROP_SHADOW: Story = Story {
    name: "Cover drop shadow",
    slug: "spotifast-drop-shadow",
    description: "A soft 28-point blur under covers and cards, ten points down, drawn only in the dark theme. From Spotifast, ui/widgets.rs:314.",
    show: show_drop_shadow,
};

fn show_drop_shadow(ui: &mut Ui, _: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    section(
        ui,
        "Square, round, and on a placeholder (nothing in the light theme)",
        |ui| {
            ui.spacing_mut().item_spacing.x = 40.0;
            for (index, radius) in [(Some(0), 6.0), (Some(3), 70.0), (None, 6.0)] {
                ui.allocate_ui(Vec2::splat(180.0), |ui| {
                    let (space, _) = ui.allocate_exact_size(Vec2::splat(180.0), Sense::hover());
                    let rect = Rect::from_center_size(
                        space.center() - vec2(0.0, 10.0),
                        Vec2::splat(140.0),
                    );
                    paint_shadow(ui, &palette, rect, radius);
                    let texture = index.map(|index| art(ui.ctx(), index));
                    paint_cover(ui, &palette, texture.as_ref(), rect, radius, Icon::Image);
                });
            }
        },
    );
}

// Vertical gradient ------------------------------------------------------

pub(super) const GRADIENT: Story = Story {
    name: "Vertical gradient",
    slug: "spotifast-gradient",
    description: "A two-colour vertical mesh, also as a shape whose bounds are set after its content is laid out, behind header washes and scroll shadows. From Spotifast, ui/widgets.rs:329.",
    show: show_gradient,
};

fn swatch(ui: &mut Ui, palette: &Palette, label: &str, top: Color32, bottom: Color32) {
    ui.vertical(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(150.0, 110.0), Sense::hover());
        ui.painter().add(vertical_gradient(rect, top, bottom));
        ui.painter().rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0, palette.outline),
            egui::StrokeKind::Outside,
        );
        ui.set_max_width(150.0);
        kit::text(ui, label, regular(12.5), palette.secondary);
    });
}

fn show_gradient(ui: &mut Ui, _: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    section(ui, "As the app uses it", |ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        swatch(
            ui,
            &palette,
            "Cover wash",
            blend(palette.window, art_color(1), 0.85),
            palette.window,
        );
        swatch(
            ui,
            &palette,
            "Overview wash",
            blend(palette.window, art_color(4), 0.45),
            palette.window,
        );
        swatch(
            ui,
            &palette,
            "Scroll shadow",
            Color32::from_black_alpha(if palette.dark { 110 } else { 36 }),
            Color32::TRANSPARENT,
        );
        swatch(
            ui,
            &palette,
            "Accent fading out",
            palette.accent.gamma_multiply(0.6),
            Color32::TRANSPARENT,
        );
    });
    section(ui, "Bounds set after the content", |ui| {
        // The shape is reserved first, then given the height its text took.
        let slot = ui.painter().add(egui::Shape::Noop);
        let response = ui
            .vertical(|ui| {
                ui.add_space(12.0);
                kit::text(ui, "  Wrapped around its words", bold(17.0), palette.text);
                kit::text(
                    ui,
                    "  The wash grows with whatever lies on it.",
                    regular(13.0),
                    palette.secondary,
                );
                ui.add_space(12.0);
            })
            .response;
        ui.painter().set(
            slot,
            vertical_gradient(
                response.rect.expand2(vec2(8.0, 0.0)),
                blend(palette.window, art_color(2), 0.7),
                palette.window,
            ),
        );
    });
}

// Header wash ------------------------------------------------------------

pub(super) const HEADER_WASH: Story = Story {
    name: "Header wash and scroll shadow",
    slug: "spotifast-header-wash",
    description: "A page header's gradient from its cover's colour that scrolls away with the hero, and a shadow under the top edge that deepens over the first 24 points of scroll. From Spotifast, ui/mod.rs:552.",
    show: show_header_wash,
};

fn header_wash(palette: &Palette, overview: bool, art: Color32) -> (Color32, Color32) {
    let strength = if overview { 0.45 } else { 0.85 };
    (blend(palette.window, art, strength), palette.window)
}

fn page(ui: &mut Ui, palette: &Palette, salt: &str, overview: bool, index: usize) {
    let size = vec2(
        ((ui.available_width() - 16.0) / 2.0).clamp(260.0, 480.0),
        340.0,
    );
    let (panel, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(panel));
    let painter = child.painter().with_clip_rect(panel);
    painter.rect_filled(panel, CornerRadius::same(RADIUS), palette.window);
    let wash_slot = painter.add(egui::Shape::Noop);
    let output = egui::ScrollArea::vertical()
        .id_salt(salt)
        .max_height(panel.height())
        .auto_shrink(false)
        .show(&mut child, |ui| {
            ui.add_space(20.0);
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(112.0), Sense::hover());
                paint_shadow(ui, palette, rect, 6.0);
                paint_cover(
                    ui,
                    palette,
                    Some(&art(ui.ctx(), index)),
                    rect,
                    6.0,
                    Icon::Image,
                );
                ui.vertical(|ui| {
                    ui.add_space(30.0);
                    kit::text(ui, "Album", medium(12.5), palette.text);
                    kit::text(ui, kit::SONGS[index].0, bold(28.0), palette.text);
                    kit::text(ui, kit::SONGS[index].1, regular(13.0), palette.secondary);
                });
            });
            ui.add_space(24.0);
            for row in 0..12 {
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
                kit::paint_song(ui, palette, rect.shrink2(vec2(12.0, 0.0)), row);
            }
        });
    let scrolled = output.state.clamped_offset().y;
    let (top, bottom) = header_wash(palette, overview, art_color(index));
    let wash = Rect::from_min_size(
        panel.min - vec2(0.0, scrolled.max(0.0)),
        vec2(panel.width(), 340.0),
    );
    painter.set(wash_slot, vertical_gradient(wash, top, bottom));
    let depth = (scrolled / 24.0).clamp(0.0, 1.0);
    if depth > 0.0 {
        let strength = if palette.dark { 110.0 } else { 36.0 };
        let shadow = Rect::from_min_size(panel.min, vec2(panel.width(), 14.0));
        painter.add(vertical_gradient(
            shadow,
            Color32::from_black_alpha((strength * depth) as u8),
            Color32::TRANSPARENT,
        ));
    }
}

fn show_header_wash(ui: &mut Ui, _: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    section(
        ui,
        "A cover's own page (0.85) and an overview (0.45): scroll either",
        |ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            page(ui, &palette, "spotifast-wash-cover", false, 3);
            page(ui, &palette, "spotifast-wash-overview", true, 6);
        },
    );
}

// Eased tint -------------------------------------------------------------

pub(super) const EASED_TINT: Story = Story {
    name: "Eased colour transition",
    slug: "spotifast-eased-tint",
    description: "A panel's fill easing per channel towards a tint from the playing song's cover over 0.45 seconds, in unmultiplied colour so alpha stays put. From Spotifast, ui/player_bar.rs:395.",
    show: show_eased_tint,
};

const TINT_STRENGTH: f32 = 0.12;
const TINT_FADE_SECONDS: f32 = 0.45;

fn eased_fill(
    ui: &Ui,
    id: egui::Id,
    panel: Color32,
    tint: Option<Color32>,
    strength: f32,
) -> Color32 {
    let target = tint.map_or(panel, |tint| blend(panel, tint, strength));
    let [r, g, b, _] = target.to_srgba_unmultiplied();
    let seconds = if ui.style().animation_time > 0.0 {
        TINT_FADE_SECONDS
    } else {
        0.0
    };
    let ctx = ui.ctx();
    let channel = |axis: &'static str, value: u8| {
        ctx.animate_value_with_time(id.with(axis), f32::from(value), seconds)
            .round() as u8
    };
    let eased = [channel("r", r), channel("g", g), channel("b", b)];
    if eased == [r, g, b] {
        target
    } else {
        Color32::from_rgba_unmultiplied(eased[0], eased[1], eased[2], target.a())
    }
}

fn tinted_bar(ui: &mut Ui, palette: &Palette, salt: &str, tint: Option<usize>, strength: f32) {
    let width = ui.available_width().min(640.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 72.0), Sense::hover());
    let fill = eased_fill(
        ui,
        ui.scope_id().with(salt),
        palette.panel,
        tint.map(art_color),
        strength,
    );
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS), fill);
    let cover = Rect::from_min_size(rect.min + vec2(8.0, 8.0), Vec2::splat(56.0));
    let texture = tint.map(|index| art(ui.ctx(), index));
    paint_cover(ui, palette, texture.as_ref(), cover, 6.0, Icon::Image);
    let (title, artist) = tint.map_or(("Nothing playing", "Pick a song"), |index| {
        kit::SONGS[index]
    });
    let painter = ui.painter();
    painter.text(
        pos2(cover.right() + 12.0, rect.center().y - 1.0),
        Align2::LEFT_BOTTOM,
        title,
        medium(14.0),
        palette.text,
    );
    painter.text(
        pos2(cover.right() + 12.0, rect.center().y + 1.0),
        Align2::LEFT_TOP,
        artist,
        regular(12.0),
        palette.secondary,
    );
}

fn show_eased_tint(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = &mut all.specimens.spotifast.effects;
    if state.tint.is_none() {
        state.tint = Some(0);
    }
    section(ui, "Play another song", |ui| {
        for index in [0, 1, 2, 3, 6] {
            let rect = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
            paint_cover(
                ui,
                &palette,
                Some(&art(ui.ctx(), index)),
                rect.0,
                4.0,
                Icon::Image,
            );
            let response = rect.1.on_hover_text(kit::SONGS[index].0);
            kit::focus_ring(ui, &response);
            if response.clicked() {
                state.tint = Some(index);
            }
        }
    });
    section(ui, "The player bar, at the app's strength (0.12)", |ui| {
        tinted_bar(ui, &palette, "app", state.tint, TINT_STRENGTH);
    });
    section(
        ui,
        "The same easing, stronger (0.45), to see it move",
        |ui| {
            tinted_bar(ui, &palette, "strong", state.tint, 0.45);
        },
    );
}

// Listening bars ---------------------------------------------------------

pub(super) const LISTENING_BARS: Story = Story {
    name: "Listening bars",
    slug: "spotifast-listening-bars",
    description: "Four still bars of uneven height beside someone listening now: deliberately static, so a panel open for hours never redraws. From Spotifast, ui/friends.rs:347.",
    show: show_listening_bars,
};

const LISTENING_DOT: Color32 = Color32::from_rgb(66, 133, 244);

fn listening_bars(ui: &mut Ui, color: Color32) -> egui::Response {
    const LEVELS: [f32; 4] = [0.6, 1.0, 0.45, 0.8];
    const BAR: f32 = 2.5;
    const GAP: f32 = 2.0;
    const HEIGHT: f32 = 13.0;
    let bars = LEVELS.len() as f32;
    let size = vec2(bars * BAR + (bars - 1.0) * GAP, HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    for (bar, level) in LEVELS.iter().enumerate() {
        let x = rect.left() + bar as f32 * (BAR + GAP);
        let bar_rect = Rect::from_min_max(
            pos2(x, rect.bottom() - HEIGHT * level),
            pos2(x + BAR, rect.bottom()),
        );
        ui.painter().rect_filled(bar_rect, BAR / 2.0, color);
    }
    response
}

fn friend(ui: &mut Ui, palette: &Palette, name: &str, song: usize, now: bool) {
    ui.horizontal(|ui| {
        let (avatar, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
        ui.painter().circle_filled(
            avatar.center(),
            20.0,
            blend(palette.surface, art_color(song), 0.5),
        );
        ui.painter().text(
            avatar.center(),
            Align2::CENTER_CENTER,
            &name[..1],
            bold(16.0),
            palette.text,
        );
        if now {
            ui.painter()
                .circle_filled(avatar.right_bottom() - vec2(5.0, 5.0), 5.0, LISTENING_DOT);
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                kit::text(ui, name, medium(13.5), palette.text);
                if now {
                    listening_bars(ui, palette.secondary);
                } else {
                    kit::text(ui, "2 h", regular(12.5), palette.dim);
                }
            });
            let (title, artist) = kit::SONGS[song];
            kit::text(
                ui,
                format!("{title} \u{2022} {artist}"),
                regular(12.5),
                palette.secondary,
            );
        });
    });
}

fn show_listening_bars(ui: &mut Ui, _: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    section(ui, "The glyph", |ui| {
        listening_bars(ui, palette.secondary);
        listening_bars(ui, palette.text);
        listening_bars(ui, palette.accent);
    });
    section(ui, "In the friends panel", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            friend(ui, &palette, "Ines Albarran", 4, true);
            friend(ui, &palette, "Tobias Wren", 9, true);
            friend(ui, &palette, "Priya Calder", 2, false);
        });
    });
}

// Colour blend -----------------------------------------------------------

pub(super) const COLOR_BLEND: Story = Story {
    name: "Colour blend",
    slug: "spotifast-color-blend",
    description: "A linear mix of two colours that always comes out opaque, behind every tint and wash. From Spotifast, ui/mod.rs:694.",
    show: show_color_blend,
};

fn show_color_blend(ui: &mut Ui, _: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    section(
        ui,
        "The window towards a tint, at the amounts the app uses",
        |ui| {
            egui::Grid::new("spotifast-blend")
                .spacing(vec2(10.0, 10.0))
                .show(ui, |ui| {
                    ui.label("");
                    for amount in ["0", "0.12", "0.45", "0.85", "1"] {
                        kit::text(ui, amount, regular(12.5), palette.secondary);
                    }
                    ui.end_row();
                    for (name, tint) in [
                        ("Accent", palette.accent),
                        ("Cover", art_color(0)),
                        ("Cover", art_color(1)),
                        (
                            "Translucent red",
                            Color32::from_rgba_unmultiplied(230, 57, 70, 128),
                        ),
                    ] {
                        kit::text(ui, name, regular(12.5), palette.secondary);
                        for amount in [0.0, 0.12, 0.45, 0.85, 1.0] {
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(64.0, 36.0), Sense::hover());
                            ui.painter().rect_filled(
                                rect,
                                4.0,
                                blend(palette.window, tint, amount),
                            );
                            ui.painter().rect_stroke(
                                rect,
                                4.0,
                                egui::Stroke::new(1.0, palette.outline),
                                egui::StrokeKind::Inside,
                            );
                        }
                        ui.end_row();
                    }
                });
        },
    );
}
