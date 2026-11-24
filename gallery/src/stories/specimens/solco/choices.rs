//! Solco's picture choices: `choice_tiles` (theme.rs:3300), a row of
//! previews painted by a closure with the name under each and the chosen
//! one ringed, used for the theme previews (look_preview, theme.rs:3386)
//! and the waveform looks (ui/waveform_view.rs:455); and the transfer
//! choice card (ui.rs:28869), a radio card pair of equal height.

use eframe::egui::{self, Color32, Sense, Stroke, Vec2};

use super::super::super::{Story, section};
use super::palette::{Pal, semibold};
use super::track::{self, LOW_WAVEFORM_COLOR, MID_WAVEFORM_COLOR};

pub(crate) const TILES: Story = Story {
    name: "Choice tiles",
    slug: "solco-choice-tiles",
    description: "A row of picture choices drawn by a closure, each as wide as its name needs, the name under it, the chosen one ringed in the accent and a hover ring on the rest; here theme previews and waveform looks. From Solco, theme.rs:3300.",
    show: show_tiles,
};

pub(crate) const CARD: Story = Story {
    name: "Choice card",
    slug: "solco-choice-card",
    description: "A selectable card with a radio, a title and a wrapping detail; a pair shares the taller one's height and stacks when narrow. From Solco, ui.rs:28869.",
    show: show_card,
};

pub(crate) struct State {
    look: usize,
    family: usize,
    waveform: usize,
    everything: bool,
    sync: usize,
    families: Option<Vec<(String, [Pal; 2])>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            look: 0,
            family: 0,
            waveform: 0,
            everything: true,
            sync: 1,
            families: None,
        }
    }
}

/// The row of tiles (theme.rs:3300). Returns the tile clicked, if not the
/// chosen one.
fn choice_tiles(
    ui: &mut egui::Ui,
    pal: &Pal,
    salt: &str,
    labels: &[&str],
    selected: Option<usize>,
    preview_size: Vec2,
    mut paint: impl FnMut(&egui::Ui, usize, egui::Rect),
) -> Option<usize> {
    const GAP: f32 = 12.0;
    const LABEL: f32 = 24.0;
    let label_font = |chosen: bool| {
        if chosen {
            semibold(12.5)
        } else {
            egui::FontId::proportional(12.5)
        }
    };
    let widths = labels
        .iter()
        .enumerate()
        .map(|(index, label)| {
            let name = ui
                .painter()
                .layout_no_wrap(
                    (*label).to_owned(),
                    label_font(selected == Some(index)),
                    pal.text,
                )
                .size()
                .x;
            preview_size.x.max((name + 6.0).ceil())
        })
        .collect::<Vec<_>>();
    let total = widths.iter().sum::<f32>() + GAP * (labels.len().saturating_sub(1)) as f32;
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(total, preview_size.y + LABEL), Sense::hover());
    let mut chosen = None;
    let mut left = rect.left();
    for (index, (label, width)) in labels.iter().zip(&widths).enumerate() {
        let tile = egui::Rect::from_min_size(
            egui::pos2(left, rect.top()),
            Vec2::new(*width, preview_size.y + LABEL),
        );
        left += width + GAP;
        let response = ui.interact(tile, ui.scope_id().with((salt, index)), Sense::click());
        let is_selected = selected == Some(index);
        let preview = egui::Rect::from_min_size(tile.min, Vec2::new(*width, preview_size.y));
        paint(ui, index, preview);
        // The ring sits outside the preview, so both looks keep their edge.
        let ring = if is_selected {
            Some(Stroke::new(2.0, pal.accent))
        } else if response.hovered() {
            Some(Stroke::new(1.0, pal.line_strong))
        } else {
            None
        };
        if let Some(ring) = ring {
            ui.painter().rect_stroke(
                preview.expand(3.0),
                egui::CornerRadius::same(9),
                ring,
                egui::StrokeKind::Inside,
            );
        }
        ui.painter().text(
            egui::pos2(preview.center().x, preview.bottom() + LABEL / 2.0 + 2.0),
            egui::Align2::CENTER_CENTER,
            *label,
            label_font(is_selected),
            if is_selected { pal.text } else { pal.secondary },
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, true, is_selected, *label)
        });
        if response.clicked() && !is_selected {
            chosen = Some(index);
        }
        if !is_selected {
            response.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
    }
    chosen
}

/// A sidebar, a deck and three rows in `look`'s colours, inside `part` of
/// `preview` (theme.rs:3386).
fn look_preview(ui: &egui::Ui, preview: egui::Rect, part: egui::Rect, look: &Pal) {
    let painter = ui.painter().with_clip_rect(part.intersect(ui.clip_rect()));
    let radius = 6;
    painter.rect_filled(preview, egui::CornerRadius::same(radius), look.background);
    let sidebar = preview.with_max_x(preview.left() + (preview.width() * 0.28).round());
    painter.rect_filled(
        sidebar,
        egui::CornerRadius {
            nw: radius,
            sw: radius,
            ne: 0,
            se: 0,
        },
        look.panel,
    );
    for (index, length) in [0.62_f32, 0.45, 0.55].into_iter().enumerate() {
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(
                    sidebar.left() + 6.0,
                    sidebar.top() + 9.0 + index as f32 * 7.0,
                ),
                Vec2::new((sidebar.width() - 12.0) * length / 0.62, 3.0),
            ),
            egui::CornerRadius::same(1),
            if index == 1 { look.accent } else { look.dim },
        );
    }
    let deck = egui::Rect::from_min_max(
        egui::pos2(sidebar.right(), preview.top()),
        egui::pos2(
            preview.right(),
            preview.top() + (preview.height() * 0.45).round(),
        ),
    );
    painter.rect_filled(
        deck,
        egui::CornerRadius {
            nw: 0,
            sw: 0,
            ne: radius,
            se: 0,
        },
        look.surface,
    );
    painter.text(
        deck.left_top() + Vec2::new(7.0, 3.0),
        egui::Align2::LEFT_TOP,
        "Aa",
        semibold(13.0),
        look.text,
    );
    painter.circle_filled(
        egui::pos2(deck.right() - 10.0, deck.top() + 10.0),
        3.5,
        look.accent,
    );
    for index in 0..3 {
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(deck.left() + 7.0, deck.bottom() + 7.0 + index as f32 * 7.0),
                Vec2::new(deck.width() * 0.6, 2.0),
            ),
            egui::CornerRadius::same(1),
            if index == 0 {
                look.secondary
            } else {
                look.faint
            },
        );
    }
    let edge = sidebar.right() - 0.5;
    painter.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(edge, preview.top() + 1.0),
            egui::pos2(edge + 1.0, preview.bottom() - 1.0),
        ),
        0.0,
        look.line_soft,
    );
    painter.rect_stroke(
        preview,
        egui::CornerRadius::same(radius),
        Stroke::new(1.0, look.line),
        egui::StrokeKind::Inside,
    );
}

/// A preview in two halves (the same look twice for a whole one).
fn halves(ui: &egui::Ui, preview: egui::Rect, [first, second]: &[Pal; 2], whole: bool) {
    if whole {
        look_preview(ui, preview, preview, first);
    } else {
        let half = preview.center().x;
        look_preview(ui, preview, preview.with_max_x(half), first);
        look_preview(ui, preview, preview.with_min_x(half), second);
    }
}

/// The waveform looks the deck offers. Three-band is Solco's own; RGB and
/// Blue are stand-ins for the players' views, one colour a column.
const WAVEFORM_LOOKS: [&str; 3] = ["Three-band", "RGB", "Blue"];

/// Four beats of the drop in `look`, mirrored, across `strip`.
fn paint_waveform_look(ui: &egui::Ui, pal: &Pal, look: usize, strip: egui::Rect) {
    let ppp = ui.ctx().pixels_per_point();
    let columns = (strip.width() * ppp).round().max(1.0) as usize;
    let start = 80.0 * 4.0 * track::BEAT;
    let span = 4.0 * track::BEAT / columns as f64;
    let center = strip.center().y;
    let max_half = strip.height() / 2.0;
    let mut mesh = egui::Mesh::default();
    for index in 0..columns {
        let Some(point) = track::column(start + index as f64 * span, span) else {
            continue;
        };
        let base = track::energy(point.rms) * max_half;
        let left = strip.left() + index as f32 / ppp;
        let mut bar = |half: f32, color: Color32| {
            mesh.add_colored_rect(
                egui::Rect::from_min_max(
                    egui::pos2(left, center - half),
                    egui::pos2(left + 1.0 / ppp, center + half),
                ),
                color,
            );
        };
        match look {
            0 => {
                let [low, mid, high] = track::layer_fractions(point);
                bar(base * low, LOW_WAVEFORM_COLOR);
                bar(base * mid, MID_WAVEFORM_COLOR);
                bar(base * high, pal.waveform_high());
            }
            1 => {
                let total = (point.low + point.mid + point.high).max(1e-3);
                let [low, mid, high] = [point.low, point.mid, point.high].map(|band| band / total);
                let mix = |a: f32, b: f32, c: f32| {
                    (low * a + mid * b + high * c).round().clamp(0.0, 255.0) as u8
                };
                bar(
                    base,
                    Color32::from_rgb(
                        mix(232.0, 40.0, 70.0),
                        mix(40.0, 210.0, 90.0),
                        mix(40.0, 60.0, 240.0),
                    ),
                );
            }
            _ => {
                bar(base, Color32::from_rgb(0x1c, 0x6c, 0xe8));
                bar(
                    base * (0.2 + point.high),
                    Color32::from_rgb(0xd8, 0xe8, 0xff),
                );
            }
        }
    }
    ui.painter()
        .with_clip_rect(strip)
        .add(egui::Shape::mesh(mesh));
}

fn show_tiles(ui: &mut egui::Ui, all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    let state = &mut all.specimens.solco.choices;
    let families = state.families.get_or_insert_with(|| {
        fastframe_ui::presets::families()
            .into_iter()
            .take(6)
            .filter_map(|family| {
                let dark = family.for_dark(true)?;
                let light = family.for_dark(false)?;
                Some((
                    family.name.clone(),
                    [Pal::from_theme(dark), Pal::from_theme(light)],
                ))
            })
            .collect()
    });
    let family = state.family.min(families.len().saturating_sub(1));
    section(
        ui,
        "Appearance: Match system is half dark, half light",
        |ui| {
            let Some((_, looks)) = families.get(family) else {
                return;
            };
            let labels = ["Match system", "Dark", "Light"];
            if let Some(index) = choice_tiles(
                ui,
                &pal,
                "look",
                &labels,
                Some(state.look),
                Vec2::new(92.0, 58.0),
                |ui, index, preview| match index {
                    0 => halves(ui, preview, looks, false),
                    1 => halves(ui, preview, &[looks[0], looks[0]], true),
                    _ => halves(ui, preview, &[looks[1], looks[1]], true),
                },
            ) {
                state.look = index;
            }
        },
    );
    section(ui, "Themes: each half its dark, half its light", |ui| {
        let labels = families
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>();
        if let Some(index) = choice_tiles(
            ui,
            &pal,
            "theme",
            &labels,
            Some(family),
            Vec2::new(92.0, 58.0),
            |ui, index, preview| {
                halves(ui, preview, &families[index].1, false);
            },
        ) {
            state.family = index;
        }
    });
    section(ui, "Waveform looks", |ui| {
        if let Some(index) = choice_tiles(
            ui,
            &pal,
            "waveform",
            &WAVEFORM_LOOKS,
            Some(state.waveform),
            Vec2::new(92.0, 44.0),
            |ui, index, preview| {
                let painter = ui
                    .painter()
                    .with_clip_rect(preview.intersect(ui.clip_rect()));
                painter.rect_filled(preview, egui::CornerRadius::same(6), pal.well);
                painter.line_segment(
                    [
                        egui::pos2(preview.left() + 1.0, preview.center().y),
                        egui::pos2(preview.right() - 1.0, preview.center().y),
                    ],
                    Stroke::new(1.0, pal.hover),
                );
                paint_waveform_look(ui, &pal, index, preview.shrink2(egui::vec2(1.0, 3.0)));
                painter.rect_stroke(
                    preview,
                    egui::CornerRadius::same(6),
                    Stroke::new(1.0, pal.line_soft),
                    egui::StrokeKind::Inside,
                );
            },
        ) {
            state.waveform = index;
        }
    });
}

/// The card (ui.rs:28869).
fn choice_card(
    ui: &mut egui::Ui,
    pal: &Pal,
    width: f32,
    height: f32,
    title: &str,
    detail: &str,
    selected: bool,
) -> egui::Response {
    let detail = ui.painter().layout(
        detail.to_owned(),
        egui::FontId::proportional(12.5),
        pal.secondary,
        width - 64.0,
    );
    let height = height.max(44.0 + detail.size().y + 18.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            egui::CornerRadius::same(9),
            if selected {
                pal.accent.gamma_multiply(0.10)
            } else if response.hovered() {
                pal.hover
            } else {
                pal.panel
            },
            Stroke::new(
                if selected { 1.5 } else { 1.0 },
                if selected { pal.accent } else { pal.line_soft },
            ),
            egui::StrokeKind::Inside,
        );
        let radio = egui::pos2(rect.left() + 24.0, rect.top() + 24.0);
        if selected {
            painter.circle_stroke(radio, 6.0, Stroke::new(1.5, pal.accent));
            painter.circle_filled(radio, 3.5, pal.accent);
        } else {
            painter.circle_stroke(radio, 7.0, Stroke::new(1.2, pal.dim));
        }
        painter.text(
            egui::pos2(rect.left() + 44.0, rect.top() + 24.0),
            egui::Align2::LEFT_CENTER,
            title,
            semibold(13.5),
            pal.text,
        );
        painter.galley(
            egui::pos2(rect.left() + 44.0, rect.top() + 36.0),
            detail,
            pal.secondary,
        );
    }
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, title));
    response
}

/// The height a pair shares: the taller one's (ui.rs:28853).
fn shared_height(ui: &egui::Ui, pal: &Pal, width: f32, details: &[&str]) -> f32 {
    details
        .iter()
        .map(|detail| {
            let galley = ui.painter().layout(
                (*detail).to_owned(),
                egui::FontId::proportional(12.5),
                pal.secondary,
                width - 64.0,
            );
            44.0 + galley.size().y + 18.0
        })
        .fold(86.0, f32::max)
}

fn card_pair(
    ui: &mut egui::Ui,
    pal: &Pal,
    total: f32,
    choices: [(&str, &str); 2],
    first: bool,
) -> Option<bool> {
    let stacked = total < 460.0;
    let width = if stacked { total } else { (total - 12.0) / 2.0 };
    let height = if stacked {
        0.0
    } else {
        shared_height(ui, pal, width, &[choices[0].1, choices[1].1])
    };
    let mut picked = None;
    let layout = if stacked {
        egui::Layout::top_down(egui::Align::Min)
    } else {
        egui::Layout::left_to_right(egui::Align::Min)
    };
    ui.allocate_ui_with_layout(egui::vec2(total, 0.0), layout, |ui| {
        ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
        for (index, (title, detail)) in choices.iter().enumerate() {
            let selected = first == (index == 0);
            if choice_card(ui, pal, width, height, title, detail, selected).clicked() {
                picked = Some(index == 0);
            }
        }
    });
    picked
}

fn show_card(ui: &mut egui::Ui, all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    let state = &mut all.specimens.solco.choices;
    section(ui, "A pair shares the taller card's height", |ui| {
        let total = ui.available_width().min(620.0);
        if let Some(first) = card_pair(
            ui,
            &pal,
            total,
            [
                (
                    "Everything",
                    "All 48 playlists, and the 2,316 tracks in them.",
                ),
                (
                    "Chosen playlists",
                    "Only the playlists you tick, and the tracks in them.",
                ),
            ],
            state.everything,
        ) {
            state.everything = first;
        }
    });
    section(ui, "Narrow: stacked", |ui| {
        if let Some(first) = card_pair(
            ui,
            &pal,
            320.0,
            [
                (
                    "Copy new tracks",
                    "Tracks added since the last sync are copied; nothing on the drive is removed.",
                ),
                (
                    "Mirror the library",
                    "The drive ends up matching the library, removed tracks included.",
                ),
            ],
            state.sync == 0,
        ) {
            state.sync = usize::from(!first);
        }
    });
}
