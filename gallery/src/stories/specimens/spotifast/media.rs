//! Covers, cards and the player bar's visualiser.

use std::time::Duration;

use eframe::egui;
use egui::{Align2, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use fastframe_ui::Icon;

use super::kit::{
    self, ART_COUNT, Palette, RADIUS, SONGS, art, bold, circle_button, medium, paint_circle_button,
    paint_cover, paint_shadow, regular, semibold, thumbnail,
};
use crate::stories::{Story, section};

#[derive(Default)]
pub(crate) struct State {
    /// The card whose context plays, if any.
    playing: Option<usize>,
    /// Card clicks, to show they stay apart from the play button's.
    opened: u32,
    skin: Option<usize>,
    lightbox: Option<usize>,
    visualiser_playing: bool,
    /// The song the sticky-cover demo shows, and when it changed.
    song: usize,
    changed_at: f64,
    /// How long the next cover takes to load, in seconds.
    load_seconds: f64,
    /// The last cover shown whole, and when it was last asked for.
    shown: Option<(usize, f64)>,
}

fn state(state: &mut crate::stories::State) -> &mut State {
    &mut state.specimens.spotifast.media
}

// Media card -------------------------------------------------------------

pub(super) const CARD: Story = Story {
    name: "Media card",
    slug: "spotifast-media-card",
    description: "A cover, title and two-line subtitle card whose hover play button clicks apart from the card, at a fixed height so shelves line up. From Spotifast, ui/widgets.rs:2874.",
    show: show_card,
};

const CARD_WIDTH: f32 = 172.0;
const CARD_ART: f32 = CARD_WIDTH - 24.0;
const CARD_GAP: f32 = 14.0;

#[derive(Clone, Copy, Default)]
struct CardCover {
    circular: bool,
    playable: bool,
    playing: bool,
    /// Holds the hover look still, for a preview.
    hovered: bool,
    /// No art yet: the placeholder.
    missing: bool,
}

struct CardResponse {
    clicked: bool,
    play: bool,
}

fn card(
    ui: &mut Ui,
    palette: &Palette,
    index: usize,
    title: &str,
    subtitle: &str,
    cover: CardCover,
) -> CardResponse {
    const PAD: f32 = 12.0;
    const TITLE_GAP: f32 = 10.0;
    const SUBTITLE_GAP: f32 = 2.0;
    const BOTTOM_PAD: f32 = 8.0;
    let title_font = semibold(14.0);
    let subtitle_font = regular(12.5);
    let (title_row, subtitle_row) = ui.fonts_mut(|fonts| {
        (
            fonts.row_height(&title_font),
            fonts.row_height(&subtitle_font),
        )
    });
    let height =
        PAD + CARD_ART + TITLE_GAP + title_row + SUBTITLE_GAP + 2.0 * subtitle_row + BOTTOM_PAD;
    let (rect, response) = ui.allocate_exact_size(vec2(CARD_WIDTH, height), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            ui.is_enabled(),
            format!("{title}, {subtitle}"),
        )
    });
    let mut play = false;
    if ui.is_rect_visible(rect) {
        let hovered = cover.hovered || ui.rect_contains_pointer(rect);
        if hovered {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(RADIUS),
                palette
                    .surface_hover
                    .gamma_multiply(if palette.dark { 0.8 } else { 1.0 }),
            );
        }
        let image_rect = Rect::from_min_size(rect.min + vec2(PAD, PAD), Vec2::splat(CARD_ART));
        let radius = if cover.circular { CARD_ART / 2.0 } else { 6.0 };
        paint_shadow(ui, palette, image_rect, radius);
        let texture = (!cover.missing).then(|| art(ui.ctx(), index));
        paint_cover(
            ui,
            palette,
            texture.as_ref(),
            image_rect,
            radius,
            if cover.circular {
                Icon::User
            } else {
                Icon::Image
            },
        );
        let width = CARD_ART;
        let title_galley =
            ui.painter()
                .layout_job(ellipsised(title, title_font, palette.text, width, 1));
        let title_top = image_rect.bottom() + TITLE_GAP;
        ui.painter().galley(
            pos2(rect.left() + PAD, title_top),
            title_galley,
            palette.text,
        );
        let subtitle_galley = ui.painter().layout_job(ellipsised(
            subtitle,
            subtitle_font,
            palette.secondary,
            width,
            2,
        ));
        ui.painter().galley(
            pos2(rect.left() + PAD, title_top + title_row + SUBTITLE_GAP),
            subtitle_galley,
            palette.secondary,
        );
        if cover.playable && hovered {
            let button_rect = Rect::from_center_size(
                pos2(image_rect.right() - 26.0, image_rect.bottom() - 26.0),
                Vec2::splat(44.0),
            );
            let icon = if cover.playing {
                Icon::Pause
            } else {
                Icon::Play
            };
            if cover.hovered && !ui.rect_contains_pointer(rect) {
                paint_circle_button(ui, palette, icon, button_rect, false);
            } else {
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(button_rect));
                let label = if cover.playing { "Pause" } else { "Play" };
                play = circle_button(&mut child, palette, icon, 44.0, label).clicked();
            }
        }
    }
    kit::focus_ring(ui, &response);
    CardResponse {
        clicked: response.clicked() && !play,
        play,
    }
}

/// Text cut to `rows` rows with an ellipsis (ui/widgets.rs:2798, without
/// the app's right-to-left layout).
fn ellipsised(
    text: &str,
    font: egui::FontId,
    color: Color32,
    width: f32,
    rows: usize,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width);
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = false;
    job.wrap.overflow_character = Some('\u{2026}');
    job
}

const ALBUMS: [(&str, &str); 8] = [
    ("Lantern Songs", "Mara Quill"),
    ("Night Ferry", "The Paper Tides"),
    (
        "Copper Hours (Deluxe Edition with Bonus Tracks)",
        "Ilse Varga",
    ),
    (
        "Slow Orbit",
        "Album, Kestrel Union, Juniper Static and the Northbound Choir",
    ),
    ("Glass Harbour", "Noor & the Fens"),
    ("Paper Moons", "Otto Brannigan"),
    ("Saltwater Radio", "The Low Meridian"),
    ("Hollow Pines", "Wren Okafor"),
];

fn show_card(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    let mut played = None;
    let mut opened = false;
    let mut add = |ui: &mut Ui, index: usize, subtitle: &str, cover: CardCover| {
        let (title, _) = ALBUMS[index % ALBUMS.len()];
        let response = card(ui, &palette, index, title, subtitle, cover);
        if response.play {
            played = Some(index);
        }
        opened |= response.clicked;
    };
    section(ui, "Covers", |ui| {
        ui.spacing_mut().item_spacing.x = CARD_GAP / 2.0;
        add(
            ui,
            0,
            "Album, Mara Quill",
            CardCover {
                playable: true,
                playing: state.playing == Some(0),
                ..CardCover::default()
            },
        );
        add(
            ui,
            3,
            "Artist",
            CardCover {
                circular: true,
                playable: true,
                playing: state.playing == Some(3),
                ..CardCover::default()
            },
        );
        add(
            ui,
            5,
            "Navigates only: no play button",
            CardCover::default(),
        );
        add(
            ui,
            6,
            "Still loading",
            CardCover {
                missing: true,
                ..CardCover::default()
            },
        );
    });
    section(ui, "Hovered, and playing", |ui| {
        ui.spacing_mut().item_spacing.x = CARD_GAP / 2.0;
        add(
            ui,
            1,
            "Hovered: the play button shows",
            CardCover {
                playable: true,
                hovered: true,
                ..CardCover::default()
            },
        );
        add(
            ui,
            4,
            "Its context plays: the button pauses",
            CardCover {
                playable: true,
                playing: true,
                hovered: true,
                ..CardCover::default()
            },
        );
        add(
            ui,
            7,
            "Artist, hovered",
            CardCover {
                circular: true,
                playable: true,
                hovered: true,
                ..CardCover::default()
            },
        );
    });
    section(ui, "Long titles and a shelf", |ui| {
        ui.vertical(|ui| {
            kit::text(ui, "Made for you", bold(17.0), palette.text);
            ui.add_space(4.0);
            egui::ScrollArea::horizontal()
                .id_salt("spotifast-shelf")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = CARD_GAP / 2.0;
                        for (index, (_, subtitle)) in ALBUMS.iter().enumerate() {
                            add(
                                ui,
                                index,
                                subtitle,
                                CardCover {
                                    playable: true,
                                    playing: state.playing == Some(index),
                                    ..CardCover::default()
                                },
                            );
                        }
                    });
                });
            ui.add_space(6.0);
            kit::text(
                ui,
                format!(
                    "Card opened {} times. Playing: {}",
                    state.opened,
                    state
                        .playing
                        .map_or("nothing", |index| ALBUMS[index % ALBUMS.len()].0)
                ),
                regular(13.0),
                palette.secondary,
            );
        });
    });
    if let Some(index) = played {
        state.playing = if state.playing == Some(index) {
            None
        } else {
            Some(index)
        };
    }
    if opened {
        state.opened += 1;
    }
}

// Picture choice cards ---------------------------------------------------

pub(super) const SKIN_CARDS: Story = Story {
    name: "Picture choice cards",
    slug: "spotifast-skin-cards",
    description: "A grid of picture cards with their names, a ring and an inverted name pill on the chosen one, sized by arithmetic so only the cards in view paint. From Spotifast, ui/skin_cards.rs:103.",
    show: show_skin_cards,
};

const MIN_CARD_WIDTH: f32 = 148.0;
const GAP: f32 = 10.0;
const PADDING: f32 = 8.0;
const PICTURE_SHARE: f32 = 0.5;
const LABEL_HEIGHT: f32 = 26.0;
const ROUNDING: u8 = 8;

#[derive(Clone, Copy)]
struct Grid {
    columns: usize,
    card: Vec2,
}

impl Grid {
    fn fit(width: f32) -> Self {
        let columns = (((width + GAP) / (MIN_CARD_WIDTH + GAP)).floor() as usize).max(1);
        let card_width = ((width - GAP * (columns as f32 - 1.0)) / columns as f32).max(1.0);
        let height = card_width * PICTURE_SHARE + LABEL_HEIGHT + 2.0 * PADDING;
        Self {
            columns,
            card: vec2(card_width, height),
        }
    }

    fn height(self, count: usize) -> f32 {
        let rows = count.div_ceil(self.columns) as f32;
        rows * self.card.y + (rows - 1.0).max(0.0) * GAP
    }

    fn card_rect(self, origin: egui::Pos2, index: usize) -> Rect {
        let (row, column) = (index / self.columns, index % self.columns);
        let at = vec2(
            column as f32 * (self.card.x + GAP),
            row as f32 * (self.card.y + GAP),
        );
        Rect::from_min_size(origin + at, self.card)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Thumb {
    Picture,
    Placeholder,
    Failed,
}

const SKINS: [(&str, Thumb); 10] = [
    ("Brushed Steel", Thumb::Picture),
    ("Neon Tape", Thumb::Picture),
    ("Paper Deck", Thumb::Picture),
    ("Midnight Chrome", Thumb::Picture),
    ("Sunset Cassette", Thumb::Picture),
    ("Mint Console", Thumb::Placeholder),
    ("A skin whose name runs far too long", Thumb::Picture),
    ("Broken Picture", Thumb::Failed),
    ("Velvet Rack", Thumb::Picture),
    ("Arcade Glow", Thumb::Picture),
];

fn paint_skin_label(ui: &Ui, palette: &Palette, rect: Rect, label: &str, selected: bool) {
    let color = if selected {
        palette.window
    } else {
        palette.text
    };
    let room = rect.shrink2(vec2(8.0, 0.0));
    let galley = ui
        .painter()
        .layout_job(ellipsised(label, medium(13.0), color, room.width(), 1));
    if selected {
        ui.painter()
            .rect_filled(rect, rect.height() / 2.0, palette.text);
    }
    let pos = pos2(
        room.center().x - galley.size().x / 2.0,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(pos, galley, color);
}

/// A painted stand-in for a skin's screenshot: a little player window.
fn paint_skin_picture(ui: &Ui, rect: Rect, index: usize) {
    let painter = ui.painter();
    let body = Rect::from_center_size(rect.center(), vec2(rect.width() * 0.9, rect.height()));
    let base = kit::art_color(index);
    painter.add(kit::vertical_gradient(
        body,
        base,
        kit::blend(base, Color32::BLACK, 0.55),
    ));
    let bar = Rect::from_min_size(body.min, vec2(body.width(), 7.0));
    painter.rect_filled(bar, 0.0, kit::blend(base, Color32::WHITE, 0.4));
    let display = Rect::from_min_size(
        body.min + vec2(6.0, 12.0),
        vec2(body.width() * 0.45, body.height() - 30.0),
    );
    painter.rect_filled(display, 2.0, Color32::from_black_alpha(200));
    for bar in 0..8 {
        let x = display.left() + 4.0 + bar as f32 * (display.width() - 8.0) / 8.0;
        let level = ((bar * 7 + index * 3) % 10) as f32 / 10.0;
        let top = display.bottom() - 3.0 - level * (display.height() - 8.0);
        painter.rect_filled(
            Rect::from_min_max(pos2(x, top), pos2(x + 3.0, display.bottom() - 3.0)),
            0.0,
            kit::blend(base, Color32::WHITE, 0.6),
        );
    }
    for button in 0..5 {
        let at = pos2(
            body.left() + 10.0 + button as f32 * 12.0,
            body.bottom() - 9.0,
        );
        painter.circle_filled(at, 3.5, kit::blend(base, Color32::WHITE, 0.25));
    }
}

fn skin_grid(ui: &mut Ui, palette: &Palette, current: Option<usize>) -> Option<usize> {
    let grid = Grid::fit(ui.available_width());
    let size = vec2(ui.available_width(), grid.height(SKINS.len()));
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut clicked = None;
    for (index, (label, thumb)) in SKINS.iter().enumerate() {
        let rect = grid.card_rect(area.min, index);
        let selected = current == Some(index);
        let response = ui.interact(
            rect,
            ui.scope_id().with(("skin-card", index)),
            Sense::click(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, *label)
        });
        if response.clicked() {
            clicked = Some(index);
        }
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let fill = if response.hovered() {
            palette.surface_hover
        } else {
            palette.window
        };
        let rounding = CornerRadius::same(ROUNDING);
        ui.painter().rect_filled(rect, rounding, fill);
        let inner = rect.shrink(PADDING);
        let (picture, label_rect) = inner.split_top_bottom_at_y(inner.bottom() - LABEL_HEIGHT);
        match thumb {
            Thumb::Picture => {
                paint_skin_picture(ui, picture, index);
                paint_skin_label(ui, palette, label_rect, label, selected);
            }
            Thumb::Placeholder => {
                ui.painter().rect_filled(
                    picture,
                    CornerRadius::same(ROUNDING / 2),
                    palette.surface_hover,
                );
                paint_skin_label(ui, palette, label_rect, label, selected);
            }
            Thumb::Failed => {
                let middle =
                    Rect::from_center_size(inner.center(), vec2(inner.width(), LABEL_HEIGHT));
                paint_skin_label(ui, palette, middle, label, selected);
            }
        }
        if selected {
            ui.painter().rect_stroke(
                rect,
                rounding,
                Stroke::new(2.0, palette.text),
                StrokeKind::Inside,
            );
        }
        kit::focus_ring(ui, &response);
    }
    clicked
}

fn show_skin_cards(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    if state.skin.is_none() {
        state.skin = Some(1);
    }
    section(
        ui,
        "In their section: a picture, a placeholder, a failed picture",
        |ui| {
            egui::Frame::new()
                .fill(palette.surface)
                .corner_radius(CornerRadius::same(RADIUS))
                .inner_margin(16.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(index) = skin_grid(ui, &palette, state.skin) {
                        state.skin = Some(index);
                    }
                });
        },
    );
    section(ui, "Narrow: fewer columns", |ui| {
        ui.allocate_ui(vec2(340.0, 600.0), |ui| {
            egui::Frame::new()
                .fill(palette.surface)
                .corner_radius(CornerRadius::same(RADIUS))
                .inner_margin(16.0)
                .show(ui, |ui| {
                    ui.set_width(308.0);
                    ui.push_id("narrow", |ui| {
                        if let Some(index) = skin_grid(ui, &palette, state.skin) {
                            state.skin = Some(index);
                        }
                    });
                });
        });
    });
}

// Visualiser -------------------------------------------------------------

pub(super) const VISUALISER: Story = Story {
    name: "Waveform and spectrum",
    slug: "spotifast-visualizer",
    description: "The player bar's visualiser: a neon waveform with glow and a mirrored echo, or spectrum bars with peak caps and a bass pulse, coloured from the cover and kept dim enough for the words over it. From Spotifast, ui/player_bar.rs:342.",
    show: show_visualiser,
};

const SPECTRUM_ALPHA: (f32, f32) = (0.28, 0.08);
const GLOW_ALPHA: f32 = 0.12;
const PEAK_ALPHA: f32 = 0.7;
const PULSE_ALPHA: f32 = 0.35;
const PEAK_HEIGHT: f32 = 2.0;
const PEAK_GAP: f32 = 2.0;
const WAVE_LAYERS: [(f32, f32); 3] = [(9.0, 0.06), (4.0, 0.16), (1.6, 0.85)];
const WAVE_FILL_ALPHA: f32 = 0.14;
const WAVE_ECHO_ALPHA: f32 = 0.18;
const LIGHT_STRENGTH: f32 = 1.5;
const SPECTRUM_GAP: f32 = 2.0;
const DARK_CEILING: f32 = 0.35;
const LIGHT_FLOOR: f32 = 0.2;
const LIGHT_CEILING: f32 = 0.4;

fn within_brightness(colour: Color32, dark: bool) -> Color32 {
    let linear = egui::Rgba::from(colour);
    let luminance = 0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b();
    let ceiling = if dark { DARK_CEILING } else { LIGHT_CEILING };
    let adjusted = if luminance > ceiling {
        linear * (ceiling / luminance)
    } else if !dark && luminance < LIGHT_FLOOR {
        let toward_white = (LIGHT_FLOOR - luminance) / (1.0 - luminance).max(f32::EPSILON);
        egui::Rgba::from_rgb(
            linear.r() + (1.0 - linear.r()) * toward_white,
            linear.g() + (1.0 - linear.g()) * toward_white,
            linear.b() + (1.0 - linear.b()) * toward_white,
        )
    } else {
        linear
    };
    Color32::from(egui::Rgba::from_rgb(
        adjusted.r(),
        adjusted.g(),
        adjusted.b(),
    ))
}

/// Made vivid and kept to the band of brightness the text reads against.
fn keep(colour: Color32, dark: bool) -> Color32 {
    let mut hsva = egui::ecolor::Hsva::from(colour);
    hsva.s = hsva.s.max(0.55);
    hsva.v = 1.0;
    hsva.a = 1.0;
    within_brightness(Color32::from(hsva), dark)
}

/// The theme's accent for the bass, turned a sixth of the wheel for the
/// treble; or a cover's colours in order.
fn vis_colours(cover: Option<usize>, accent: Color32, dark: bool) -> [Color32; 3] {
    if let Some(index) = cover {
        return [0, 3, 6].map(|step| keep(kit::art_color(index + step), dark));
    }
    let low = egui::ecolor::Hsva::from(accent);
    let mut high = low;
    high.h = (high.h + 1.0 / 6.0).fract();
    let (low, high) = (
        keep(Color32::from(low), dark),
        keep(Color32::from(high), dark),
    );
    [low, low.lerp_to_gamma(high, 0.5), high]
}

fn swept(colours: &[Color32], at: f32) -> Color32 {
    let last = colours.len() - 1;
    let place = at.clamp(0.0, 1.0) * last as f32;
    let index = (place as usize).min(last - 1);
    colours[index].lerp_to_gamma(colours[index + 1], place - index as f32)
}

fn shaded(mesh: &mut egui::Mesh, rect: Rect, top: Color32, bottom: Color32) {
    let base = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(base, base + 1, base + 2);
    mesh.add_triangle(base, base + 2, base + 3);
}

fn spectrum(
    painter: &egui::Painter,
    rect: Rect,
    levels: &[f32],
    peaks: &[f32],
    colours: &[Color32],
    strength: f32,
) {
    let bands = levels.len() as f32;
    let width = (rect.width() - SPECTRUM_GAP * (bands - 1.0)) / bands;
    let reach = rect.height() - PEAK_GAP - PEAK_HEIGHT - 1.0;
    let mut mesh = egui::Mesh::default();
    let bass = levels.iter().take(levels.len() / 8).copied().sum::<f32>()
        / (levels.len() / 8).max(1) as f32;
    let pulse = Rect::from_min_max(pos2(rect.left(), rect.center().y), rect.right_bottom());
    shaded(
        &mut mesh,
        pulse,
        Color32::TRANSPARENT,
        swept(colours, 0.0).gamma_multiply(PULSE_ALPHA * strength * bass * bass),
    );
    for (index, (level, peak)) in levels.iter().zip(peaks).enumerate() {
        let left = rect.left() + index as f32 * (width + SPECTRUM_GAP);
        let colour = swept(colours, index as f32 / (bands - 1.0));
        let height = level * reach;
        if height >= 1.0 {
            let bar = Rect::from_min_max(
                pos2(left, rect.bottom() - height),
                pos2(left + width, rect.bottom()),
            );
            shaded(
                &mut mesh,
                bar.expand2(vec2(SPECTRUM_GAP, 3.0)),
                colour.gamma_multiply(GLOW_ALPHA * strength * 0.3),
                colour.gamma_multiply(GLOW_ALPHA * strength),
            );
            let (foot, top) = (SPECTRUM_ALPHA.0 * strength, SPECTRUM_ALPHA.1 * strength);
            shaded(
                &mut mesh,
                bar,
                colour.gamma_multiply(foot + (top - foot) * level),
                colour.gamma_multiply(foot),
            );
        }
        let cap = peak * reach;
        if cap >= 2.0 {
            let y = rect.bottom() - cap - PEAK_GAP;
            shaded(
                &mut mesh,
                Rect::from_min_max(pos2(left, y - PEAK_HEIGHT), pos2(left + width, y)),
                colour.gamma_multiply(PEAK_ALPHA),
                colour.gamma_multiply(PEAK_ALPHA),
            );
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn waveform(
    painter: &egui::Painter,
    rect: Rect,
    trace: &[f32],
    colours: &[Color32],
    strength: f32,
) {
    let reach = rect.height() * 0.46;
    let step = rect.width() / (trace.len() - 1) as f32;
    let midline = rect.center().y;
    let point =
        |index: usize, value: f32| pos2(rect.left() + index as f32 * step, midline - value * reach);
    let colour_at = |index: usize| swept(colours, index as f32 / (trace.len() - 1) as f32);
    let mut mesh = egui::Mesh::default();
    for index in 0..trace.len() - 1 {
        let colour = colour_at(index).gamma_multiply(WAVE_FILL_ALPHA * strength);
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(point(index, trace[index]), colour);
        mesh.colored_vertex(point(index + 1, trace[index + 1]), colour);
        mesh.colored_vertex(pos2(point(index + 1, 0.0).x, midline), Color32::TRANSPARENT);
        mesh.colored_vertex(pos2(point(index, 0.0).x, midline), Color32::TRANSPARENT);
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    painter.add(egui::Shape::mesh(mesh));
    let run = 8;
    let stroke = |mirror: f32, width: f32, alpha: f32| {
        let mut start = 0;
        while start < trace.len() - 1 {
            let end = (start + run).min(trace.len() - 1);
            let points = (start..=end)
                .map(|index| point(index, trace[index] * mirror))
                .collect();
            let colour = colour_at((start + end) / 2).gamma_multiply(alpha);
            painter.add(egui::Shape::line(points, Stroke::new(width, colour)));
            start = end;
        }
    };
    stroke(-0.6, 1.0, WAVE_ECHO_ALPHA);
    for (width, alpha) in WAVE_LAYERS {
        stroke(1.0, width, alpha);
    }
}

/// A made-up scope line at time `t`, `count` points of it.
fn trace(t: f32, out: &mut [f32]) {
    let count = out.len() as f32;
    for (index, value) in out.iter_mut().enumerate() {
        let x = index as f32 / count;
        let envelope = (x * std::f32::consts::PI).sin().powf(0.6);
        *value = envelope
            * (0.55 * (x * 31.0 + t * 5.0).sin()
                + 0.3 * (x * 83.0 - t * 9.0).sin()
                + 0.15 * (x * 197.0 + t * 13.0).sin());
    }
}

/// Made-up band levels and their peaks at time `t`.
fn levels(t: f32, levels: &mut [f32], peaks: &mut [f32]) {
    let count = levels.len() as f32;
    for (index, (level, peak)) in levels.iter_mut().zip(peaks.iter_mut()).enumerate() {
        let x = index as f32 / count;
        let tilt = 1.0 - 0.6 * x;
        let wobble = 0.5 + 0.5 * (index as f32 * 1.7 + t * 4.0).sin() * (t * 1.3 + x * 6.0).cos();
        *level = (tilt * (0.25 + 0.65 * wobble)).clamp(0.0, 1.0);
        *peak = (*level + 0.06 + 0.04 * (index as f32 * 0.9).sin()).min(1.0);
    }
}

/// A made-up player bar with the visualiser behind its words.
fn player_bar(ui: &mut Ui, palette: &Palette, spectrum_mode: bool, cover: Option<usize>, t: f32) {
    let width = ui.available_width().min(720.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 72.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS), palette.panel);
    let colours = vis_colours(cover, palette.accent, palette.dark);
    let strength = if palette.dark { 1.0 } else { LIGHT_STRENGTH };
    let painter = ui.painter().with_clip_rect(rect);
    if spectrum_mode {
        let mut band_levels = [0.0; 48];
        let mut band_peaks = [0.0; 48];
        levels(t, &mut band_levels, &mut band_peaks);
        spectrum(
            &painter,
            rect,
            &band_levels,
            &band_peaks,
            &colours,
            strength,
        );
    } else {
        let mut line = [0.0; 320];
        let count = (rect.width() / 8.0).clamp(75.0, 320.0) as usize;
        trace(t, &mut line[..count]);
        waveform(&painter, rect, &line[..count], &colours, strength);
    }
    let cover_rect = Rect::from_min_size(rect.min + vec2(8.0, 8.0), Vec2::splat(56.0));
    let texture = cover.map(|index| art(ui.ctx(), index));
    paint_cover(ui, palette, texture.as_ref(), cover_rect, 6.0, Icon::Image);
    let (title, artist) = SONGS[cover.unwrap_or(0)];
    let left = cover_rect.right() + 12.0;
    ui.painter().text(
        pos2(left, rect.center().y - 1.0),
        Align2::LEFT_BOTTOM,
        title,
        medium(14.0),
        palette.text,
    );
    ui.painter().text(
        pos2(left, rect.center().y + 1.0),
        Align2::LEFT_TOP,
        artist,
        regular(12.0),
        palette.secondary,
    );
}

fn show_visualiser(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    let now = ui.input(|input| input.time);
    let t = if state.visualiser_playing {
        now as f32
    } else {
        1.7
    };
    section(ui, "Playing", |ui| {
        let label = if state.visualiser_playing {
            "Pause"
        } else {
            "Play"
        };
        if kit::soft_button(
            ui,
            &palette,
            Some(if state.visualiser_playing {
                Icon::Pause
            } else {
                Icon::Play
            }),
            label,
            false,
        )
        .clicked()
        {
            state.visualiser_playing = !state.visualiser_playing;
        }
        kit::text(
            ui,
            "Moves at 30 frames a second while playing, and still otherwise.",
            regular(13.0),
            palette.secondary,
        );
    });
    section(ui, "Waveform", |ui| {
        ui.vertical(|ui| {
            player_bar(ui, &palette, false, None, t);
            ui.add_space(8.0);
            player_bar(ui, &palette, false, Some(2), t);
        });
    });
    section(ui, "Spectrum", |ui| {
        ui.vertical(|ui| {
            player_bar(ui, &palette, true, None, t);
            ui.add_space(8.0);
            player_bar(ui, &palette, true, Some(6), t);
        });
    });
    if state.visualiser_playing {
        let predicted = ui.input(|input| input.predicted_dt);
        ui.ctx()
            .request_repaint_after(Duration::from_millis(33) + Duration::from_secs_f32(predicted));
    }
}

// Lightbox ---------------------------------------------------------------

pub(super) const LIGHTBOX: Story = Story {
    name: "Cover lightbox",
    slug: "spotifast-lightbox",
    description: "A page's cover enlarged as far as the window allows over the dimmed page, closed by a click anywhere or Esc. From Spotifast, ui/dialogs.rs:665.",
    show: show_lightbox,
};

fn cover_art_side(window: Vec2) -> f32 {
    (window.x.min(window.y) - 96.0).clamp(120.0, 640.0)
}

fn backdrop(palette: &Palette) -> Color32 {
    Color32::from_black_alpha(if palette.dark { 190 } else { 150 })
}

fn show_lightbox(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    section(ui, "Click a cover", |ui| {
        for index in [0, 4, 6] {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(120.0), Sense::click());
            paint_shadow(ui, &palette, rect, 6.0);
            paint_cover(
                ui,
                &palette,
                Some(&art(ui.ctx(), index)),
                rect,
                6.0,
                Icon::Image,
            );
            let response = response.on_hover_cursor(egui::CursorIcon::ZoomIn);
            kit::focus_ring(ui, &response);
            if response.clicked() {
                state.lightbox = Some(index);
            }
        }
    });
    section(ui, "Open, in miniature", |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(420.0, 280.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::same(RADIUS), palette.window);
        for row in 0..6 {
            let line = Rect::from_min_size(
                rect.min + vec2(20.0, 20.0 + row as f32 * 40.0),
                vec2(380.0, 28.0),
            );
            kit::paint_song(ui, &palette, line, row);
        }
        ui.painter()
            .rect_filled(rect, CornerRadius::same(RADIUS), backdrop(&palette));
        let side = cover_art_side(rect.size());
        let cover = Rect::from_center_size(rect.center(), Vec2::splat(side));
        ui.painter().add(
            egui::epaint::Shadow {
                offset: [0, 10],
                blur: 40,
                spread: 0,
                color: palette.shadow,
            }
            .as_shape(cover, CornerRadius::same(8)),
        );
        paint_cover(
            ui,
            &palette,
            Some(&art(ui.ctx(), 4)),
            cover,
            8.0,
            Icon::Image,
        );
    });
    if let Some(index) = state.lightbox {
        let ctx = ui.ctx().clone();
        let side = cover_art_side(ctx.content_rect().size());
        let response = egui::Modal::new(egui::Id::unique("spotifast-cover-art"))
            .frame(egui::Frame::new().shadow(egui::epaint::Shadow {
                offset: [0, 10],
                blur: 40,
                spread: 0,
                color: palette.shadow,
            }))
            .backdrop_color(backdrop(&palette))
            .show(&ctx, |ui| {
                let (rect, cover) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
                cover.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Image, true, "Cover art")
                });
                paint_cover(
                    ui,
                    &palette,
                    Some(&art(ui.ctx(), index)),
                    rect,
                    8.0,
                    Icon::Image,
                );
                cover.clicked()
            });
        if response.inner || response.should_close() {
            state.lightbox = None;
        }
    }
}

// Cover fallback ---------------------------------------------------------

pub(super) const COVER_FALLBACK: Story = Story {
    name: "Cover fallback chain",
    slug: "spotifast-cover-fallback",
    description: "Covers that never flash a placeholder: the requested copy, else the previous cover for up to two seconds, else a softened thumbnail, else the placeholder. From Spotifast, ui/widgets.rs:69 and :199, with images.rs:141.",
    show: show_cover_fallback,
};

/// How long the last song's cover may stand in for the next one's.
const PLAYING_COVER_HOLD: f64 = 2.0;

fn labelled(ui: &mut Ui, palette: &Palette, label: &str, paint: impl FnOnce(&Ui, Rect)) {
    ui.vertical(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(112.0), Sense::hover());
        paint(ui, rect);
        ui.add_space(4.0);
        ui.set_max_width(112.0);
        kit::text(ui, label, regular(12.5), palette.secondary);
    });
}

fn show_cover_fallback(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    let ctx = ui.ctx().clone();
    section(ui, "Each step of the chain", |ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        labelled(ui, &palette, "Requested copy", |ui, rect| {
            paint_cover(ui, &palette, Some(&art(&ctx, 2)), rect, 6.0, Icon::Image);
        });
        labelled(ui, &palette, "Soft thumbnail", |ui, rect| {
            paint_cover(
                ui,
                &palette,
                Some(&thumbnail(&ctx, 2)),
                rect,
                6.0,
                Icon::Image,
            );
        });
        labelled(ui, &palette, "Placeholder", |ui, rect| {
            paint_cover(ui, &palette, None, rect, 6.0, Icon::Image);
        });
        labelled(ui, &palette, "Round placeholder", |ui, rect| {
            paint_cover(ui, &palette, None, rect, 56.0, Icon::User);
        });
    });

    let now = ui.input(|input| input.time);
    if state.load_seconds == 0.0 {
        state.load_seconds = 0.8;
        state.song = 1;
        state.changed_at = -10.0;
    }
    let loaded = now - state.changed_at >= state.load_seconds;
    // The cover remembered while its own has a copy, as `playing_cover`
    // does, and the one standing in for a new song's.
    if loaded {
        state.shown = Some((state.song, now));
    }
    let stand_in = state
        .shown
        .filter(|&(song, seen)| song != state.song && now - seen < PLAYING_COVER_HOLD)
        .map(|(song, _)| song);
    section(ui, "A change of song", |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                for (label, seconds) in [
                    ("Next song, loads in 0.8 s", 0.8),
                    ("Next song, loads in 3 s", 3.0),
                ] {
                    if kit::soft_button(ui, &palette, Some(Icon::ChevronsRight), label, false)
                        .clicked()
                    {
                        state.song = (state.song + 1) % ART_COUNT;
                        state.changed_at = now;
                        state.load_seconds = seconds;
                    }
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                let requested = loaded.then(|| art(&ctx, state.song));
                labelled(ui, &palette, "Plain cover", |ui, rect| {
                    paint_cover(ui, &palette, requested.as_ref(), rect, 6.0, Icon::Image);
                });
                let sticky = requested
                    .clone()
                    .or_else(|| stand_in.map(|song| art(&ctx, song)));
                labelled(ui, &palette, "Sticky cover", |ui, rect| {
                    paint_cover(ui, &palette, sticky.as_ref(), rect, 6.0, Icon::Image);
                });
                let softened = requested.or_else(|| Some(thumbnail(&ctx, state.song)));
                labelled(ui, &palette, "With a thumbnail", |ui, rect| {
                    paint_cover(ui, &palette, softened.as_ref(), rect, 6.0, Icon::Image);
                });
            });
            ui.add_space(4.0);
            kit::text(
                ui,
                "A cover that takes longer than two seconds shows the placeholder after all.",
                regular(13.0),
                palette.secondary,
            );
        });
    });
    if !loaded {
        let wait = state.changed_at + state.load_seconds - now;
        let hold = state
            .shown
            .map_or(wait, |(_, seen)| (seen + PLAYING_COVER_HOLD - now).max(0.0));
        let next = if hold > 0.0 { wait.min(hold) } else { wait };
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(next.max(0.01)));
    }
}
