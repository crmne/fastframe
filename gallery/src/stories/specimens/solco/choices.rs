//! The pictures Solco's choice tiles show (theme.rs:3386 and
//! ui/waveform_view.rs:455), which the Picker story paints with
//! `picker_styles::Tiles`: theme previews and waveform looks. The tiles
//! and the transfer choice card themselves are fastframe-ui's
//! `picker_styles::Tiles` and `picker_styles::Cards` now.

use eframe::egui::{self, Color32, Stroke, Vec2};

use super::palette::Pal;
use super::palette::semibold;
use super::track::{self, LOW_WAVEFORM_COLOR, MID_WAVEFORM_COLOR};

/// The first six theme families, each with its dark and light palette.
pub(crate) fn families() -> Vec<(String, [Pal; 2])> {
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
pub(crate) fn halves(ui: &egui::Ui, preview: egui::Rect, [first, second]: &[Pal; 2], whole: bool) {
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
pub(crate) const WAVEFORM_LOOKS: [&str; 3] = ["Three-band", "RGB", "Blue"];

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

/// A waveform look's preview filling `preview`: the drop in that look on
/// Solco's waveform well.
pub(crate) fn waveform_preview(ui: &egui::Ui, look: usize, preview: egui::Rect) {
    let pal = Pal::of(ui);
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
    paint_waveform_look(ui, &pal, look, preview.shrink2(egui::vec2(1.0, 3.0)));
    painter.rect_stroke(
        preview,
        egui::CornerRadius::same(6),
        Stroke::new(1.0, pal.line_soft),
        egui::StrokeKind::Inside,
    );
}
