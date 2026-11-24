//! Solco's waveforms and the timeline drawn over them: the zoomed
//! three-band view (ui/waveform_view.rs, ui.rs:23347), the overview with its
//! visible window (ui.rs:31468, :33275), the table row preview
//! (ui.rs:35707) and the deck's overlays (ui.rs:32670-33350).

use eframe::egui::{self, Color32, Stroke};

use super::super::super::{Story, section};
use super::palette::{Pal, physical_pixel, semibold};
use super::track::{
    self, BARS, BEAT, CUE_INK, CUES, Cue, CueKind, DURATION, LOW_WAVEFORM_COLOR, MID_WAVEFORM_COLOR,
};

pub(crate) const WAVEFORM: Story = Story {
    name: "Waveform",
    slug: "solco-waveform",
    description: "A mirrored three-band waveform in a rounded well, one column per device pixel: lows blue, mids orange, highs cream; drag to scroll, scroll to zoom. From Solco, ui/waveform_view.rs:26 and ui.rs:23347.",
    show: show_waveform,
};

pub(crate) const OVERVIEW: Story = Story {
    name: "Overview waveform",
    slug: "solco-overview-waveform",
    description: "The whole track one-sided, with the zoomed view's window boxed and the rest dimmed, cues and the playhead over it; drag to move the window. From Solco, ui.rs:31468 and :33275.",
    show: show_overview,
};

pub(crate) const ROW_PREVIEW: Story = Story {
    name: "Row waveform preview",
    slug: "solco-row-waveform",
    description: "A mini waveform in a table row with lettered cue tags and loop washes, hover a tag for its cue, and its loading, not analysed and failed states. From Solco, ui.rs:35707.",
    show: show_row_preview,
};

pub(crate) const TIMELINE: Story = Story {
    name: "Timeline overlays",
    slug: "solco-timeline",
    description: "A bar ruler whose numbers never crowd, a beat grid that fades as it densifies, cue flags and tags, loops, a loop-in mark and the playhead, on fractional pixels while moving; drag, scroll, click. From Solco, ui.rs:32670-33350.",
    show: show_timeline,
};

/// What the waveform specimens keep between frames.
pub(crate) struct State {
    zoomed: View,
    timeline: View,
    overview_window: (f64, f64),
    overview_playhead: f64,
}

impl Default for State {
    fn default() -> Self {
        let mut timeline = View::new(track::BEAT * 4.0 * 30.5, 22.0);
        timeline.deck_loop = Some((track::BEAT * 4.0 * 38.0, track::BEAT * 4.0 * 39.0));
        Self {
            zoomed: View::new(track::BEAT * 4.0 * 31.0, 16.0),
            timeline,
            overview_window: (0.17, 0.27),
            overview_playhead: 0.2,
        }
    }
}

/// A zoomed view: where it starts and how many seconds it spans.
struct View {
    start: f64,
    span: f64,
    playhead: f64,
    deck_loop: Option<(f64, f64)>,
}

impl View {
    fn new(start: f64, span: f64) -> Self {
        Self {
            start,
            span,
            playhead: start + span * 0.4,
            deck_loop: None,
        }
    }

    /// Drag scrolls, scroll and pinch zoom about the pointer, a click puts
    /// the playhead there. Returns whether the view is moving.
    fn interact(&mut self, ui: &egui::Ui, rect: egui::Rect, response: &egui::Response) -> bool {
        let mut moving = false;
        if response.dragged() {
            self.start -= f64::from(response.drag_delta().x / rect.width()) * self.span;
            moving = true;
        }
        if response.hovered() {
            let (scroll, zoom) =
                ui.input(|input| (input.smooth_scroll_delta.y, input.zoom_delta()));
            let factor = f64::from(zoom.recip()) * (-f64::from(scroll) / 300.0).exp();
            if (factor - 1.0).abs() > 1e-4 {
                let pointer = response
                    .hover_pos()
                    .map_or(0.5, |pos| f64::from((pos.x - rect.left()) / rect.width()));
                let anchor = self.start + pointer * self.span;
                self.span = (self.span * factor).clamp(2.0, 120.0);
                self.start = anchor - pointer * self.span;
                moving = true;
            }
        }
        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.playhead =
                self.start + f64::from((pos.x - rect.left()) / rect.width()) * self.span;
        }
        self.start = self
            .start
            .clamp(-self.span / 2.0, DURATION - self.span / 2.0);
        moving
    }

    /// The view as fractions of the track.
    fn fractions(&self) -> (f64, f64) {
        (self.start / DURATION, (self.start + self.span) / DURATION)
    }
}

fn state(state: &mut super::super::super::State) -> &mut State {
    &mut state.specimens.solco.waveform
}

/// The well a waveform is drawn in, with its zero line (ui.rs:23347):
/// mid-height for a mirrored waveform, at the foot for a one-sided one.
fn allocate_well(
    ui: &mut egui::Ui,
    pal: &Pal,
    height: f32,
    mirrored: bool,
) -> (egui::Rect, egui::Response) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::click_and_drag(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, pal.well);
    let y = if mirrored {
        rect.center().y
    } else {
        rect.bottom() - 0.5
    };
    painter.line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        Stroke::new(1.0, pal.hover),
    );
    (rect, response)
}

/// The three layers of a column, lows widest, in their fixed order so no
/// layer flickers between columns (ui.rs:32550).
fn layers(pal: &Pal, point: track::Point, base: f32) -> [(f32, Color32); 3] {
    let [low, mid, high] = track::layer_fractions(point);
    [
        (base * low, LOW_WAVEFORM_COLOR),
        (base * mid, MID_WAVEFORM_COLOR),
        (base * high, pal.waveform_high()),
    ]
}

/// The mirrored waveform of `start..start + span` seconds across `rect`,
/// one column per device pixel on a grid fixed to the track, so columns
/// keep their pixels as the view scrolls (waveform_view.rs:26).
fn paint_mirrored(ui: &egui::Ui, pal: &Pal, rect: egui::Rect, start: f64, span: f64) {
    let ppp = ui.ctx().pixels_per_point();
    let columns = (rect.width() * ppp).round().max(1.0) as usize;
    let seconds_per_column = span / columns as f64;
    let first = (start / seconds_per_column).floor() as i64;
    let offset = ((start / seconds_per_column) - first as f64) as f32 / ppp;
    let center = rect.center().y;
    let max_half = (rect.height() / 2.0 - 3.0).max(1.0);
    let mut mesh = egui::Mesh::default();
    for index in 0..=columns as i64 {
        let column = first + index;
        let Some(point) = track::column(column as f64 * seconds_per_column, seconds_per_column)
        else {
            continue;
        };
        let base = track::energy(point.rms) * max_half;
        if base < 0.25 {
            continue;
        }
        let left = rect.left() + index as f32 / ppp - offset;
        let right = left + 1.0 / ppp;
        for (half, color) in layers(pal, point, base) {
            mesh.add_colored_rect(
                egui::Rect::from_min_max(
                    egui::pos2(left, center - half),
                    egui::pos2(right, center + half),
                ),
                color,
            );
        }
    }
    ui.painter_at(rect).add(egui::Shape::mesh(mesh));
}

/// The one-sided waveform of `start..start + span` across `rect`, from its
/// foot up (ui.rs:31702).
fn paint_compact(ui: &egui::Ui, pal: &Pal, rect: egui::Rect, start: f64, span: f64) {
    let ppp = ui.ctx().pixels_per_point();
    let columns = (rect.width() * ppp).round().max(1.0) as usize;
    let seconds_per_column = span / columns as f64;
    let baseline = rect.bottom() - 1.0;
    let available = rect.height() - 2.0;
    let mut mesh = egui::Mesh::default();
    for index in 0..columns {
        let seconds = start + index as f64 * seconds_per_column;
        let Some(point) = track::column(seconds.rem_euclid(DURATION), seconds_per_column) else {
            continue;
        };
        let height = (track::energy(point.rms) * 1.65 * available).clamp(0.0, available);
        let left = rect.left() + index as f32 / ppp;
        for (layer, color) in layers(pal, point, height) {
            if layer >= 0.5 {
                mesh.add_colored_rect(
                    egui::Rect::from_min_max(
                        egui::pos2(left, baseline - layer),
                        egui::pos2(left + 1.0 / ppp, baseline),
                    ),
                    color,
                );
            }
        }
    }
    ui.painter_at(rect).add(egui::Shape::mesh(mesh));
}

/// A rectangle where it falls, not rounded to whole pixels, so it can move
/// smoothly (waveform_view.rs:804).
fn subpixel_rect(painter: &egui::Painter, rect: egui::Rect, color: Color32) {
    painter.add(egui::epaint::RectShape::filled(rect, 0.0, color).with_round_to_pixels(false));
}

/// A vertical line `width` wide centred on `x`, where it falls.
fn subpixel_vline(
    painter: &egui::Painter,
    x: f32,
    top: f32,
    bottom: f32,
    width: f32,
    color: Color32,
) {
    subpixel_rect(
        painter,
        egui::Rect::from_min_max(
            egui::pos2(x - width / 2.0, top),
            egui::pos2(x + width / 2.0, bottom),
        ),
        color,
    );
}

/// Where track fraction `fraction` falls across `rect` for a view of
/// `start..end`, unrounded.
fn waveform_x(rect: egui::Rect, start: f64, end: f64, fraction: f64) -> f32 {
    rect.left() + ((fraction - start) / (end - start)) as f32 * rect.width()
}

const BAR_RULER_HEIGHT: f32 = 16.0;

/// Every cue's loop wash, line and head over a waveform (ui.rs:32670).
fn paint_cues(
    pal: &Pal,
    painter: &egui::Painter,
    rect: egui::Rect,
    start: f64,
    end: f64,
    detailed: bool,
) {
    let visible_start = DURATION * start;
    let visible_end = DURATION * end;
    let visible = visible_end - visible_start;
    let x_of =
        |seconds: f64| rect.left() + ((seconds - visible_start) / visible) as f32 * rect.width();
    for cue in &CUES {
        let color = track::cue_color(cue);
        if let Some(loop_end) = cue.loop_end {
            let clipped_start = cue.seconds.max(visible_start);
            let clipped_end = loop_end.min(visible_end);
            if clipped_end > clipped_start {
                let (left, right) = (x_of(clipped_start), x_of(clipped_end));
                subpixel_rect(
                    painter,
                    egui::Rect::from_min_max(
                        egui::pos2(left, rect.top()),
                        egui::pos2(right, rect.bottom()),
                    ),
                    color.gamma_multiply(if detailed { 0.14 } else { 0.1 }),
                );
                subpixel_vline(
                    painter,
                    right,
                    rect.top(),
                    rect.bottom(),
                    1.0,
                    color.gamma_multiply(0.7),
                );
            }
        }
        if !(visible_start..=visible_end).contains(&cue.seconds) {
            continue;
        }
        let x = x_of(cue.seconds);
        let head = paint_cue_head(pal, painter, rect, x, cue, color, detailed);
        subpixel_vline(
            painter,
            x,
            rect.top() + head,
            rect.bottom(),
            if detailed { 1.6 } else { 1.0 },
            color,
        );
    }
}

/// A cue's head, and how far down it reaches (ui.rs:32734): a named hot cue
/// is a flag in the ruler when zoomed, any other hot cue a lettered tag, a
/// memory cue a small triangle.
fn paint_cue_head(
    _pal: &Pal,
    painter: &egui::Painter,
    rect: egui::Rect,
    x: f32,
    cue: &Cue,
    color: Color32,
    detailed: bool,
) -> f32 {
    match cue.kind {
        CueKind::Hot if detailed && !cue.label.is_empty() => {
            let text = format!("{} {}", track::slot_letter(cue.slot), cue.label);
            let galley = painter.layout_no_wrap(text, semibold(10.5), CUE_INK);
            let width = galley.size().x + 10.0;
            let left = x.clamp(rect.left(), (rect.right() - width).max(rect.left()));
            let flag = egui::Rect::from_min_size(
                egui::pos2(left, rect.top()),
                egui::vec2(width, BAR_RULER_HEIGHT),
            );
            painter.add(
                egui::epaint::RectShape::filled(
                    flag,
                    egui::CornerRadius {
                        nw: 0,
                        ne: 3,
                        sw: 0,
                        se: 3,
                    },
                    color,
                )
                .with_round_to_pixels(false),
            );
            painter.galley(
                egui::pos2(flag.left() + 5.0, flag.center().y - galley.size().y / 2.0),
                galley,
                CUE_INK,
            );
            BAR_RULER_HEIGHT
        }
        CueKind::Hot => {
            let edge = if detailed { 15.0 } else { 12.0 };
            let center_x = x.clamp(rect.left() + edge / 2.0, rect.right() - edge / 2.0);
            let marker = egui::Rect::from_center_size(
                egui::pos2(center_x, rect.top() + edge / 2.0),
                egui::Vec2::splat(edge),
            );
            painter.add(
                egui::epaint::RectShape::filled(marker, 2.0, color).with_round_to_pixels(false),
            );
            painter.text(
                marker.center(),
                egui::Align2::CENTER_CENTER,
                track::slot_letter(cue.slot),
                semibold(if detailed { 9.5 } else { 8.0 }),
                CUE_INK,
            );
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(x - 3.5, marker.bottom()),
                    egui::pos2(x + 3.5, marker.bottom()),
                    egui::pos2(x, marker.bottom() + 5.0),
                ],
                color,
                Stroke::NONE,
            ));
            edge
        }
        CueKind::Memory => {
            let height = if detailed { 9.0 } else { 7.0 };
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(x - height / 2.0, rect.top()),
                    egui::pos2(x + height / 2.0, rect.top()),
                    egui::pos2(x, rect.top() + height),
                ],
                color.gamma_multiply(0.85),
                Stroke::NONE,
            ));
            height
        }
    }
}

/// The active loop: an accent wash between its ends (ui.rs:32867).
fn paint_deck_loop(
    pal: &Pal,
    painter: &egui::Painter,
    rect: egui::Rect,
    (from, to): (f64, f64),
    start: f64,
    end: f64,
) {
    let x = |seconds: f64| waveform_x(rect, start, end, seconds / DURATION);
    let span = egui::Rect::from_min_max(
        egui::pos2(x(from).max(rect.left()), rect.top()),
        egui::pos2(x(to).min(rect.right()), rect.bottom()),
    );
    if span.width() <= 0.0 {
        return;
    }
    subpixel_rect(painter, span, pal.accent.gamma_multiply(0.14));
    for edge in [x(from), x(to)] {
        if (rect.left()..=rect.right()).contains(&edge) {
            subpixel_vline(painter, edge, rect.top(), rect.bottom(), 1.5, pal.accent);
        }
    }
}

/// A loop's start waiting for its end (ui.rs:32906).
fn paint_loop_in(painter: &egui::Painter, rect: egui::Rect, seconds: f64, start: f64, end: f64) {
    let fraction = seconds / DURATION;
    if !(start..=end).contains(&fraction) {
        return;
    }
    let x = waveform_x(rect, start, end, fraction);
    let color = Color32::from_rgb(0xd8, 0x8c, 0xff);
    subpixel_vline(painter, x, rect.top(), rect.bottom(), 1.5, color);
    painter.text(
        egui::pos2(x + 5.0, rect.bottom() - 3.0),
        egui::Align2::LEFT_BOTTOM,
        "LOOP IN",
        semibold(9.0),
        color,
    );
}

/// The bar ruler: a band with bar numbers at downbeats, every 1, 2, 4...
/// bars so they never come closer than 30 points (ui.rs:32940). `moving`
/// draws ticks where they fall; still, on whole pixels.
fn paint_bar_ruler(ui: &egui::Ui, pal: &Pal, rect: egui::Rect, start: f64, end: f64, moving: bool) {
    let band = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), BAR_RULER_HEIGHT));
    let painter = ui.painter_at(band);
    painter.rect_filled(band, 0.0, pal.ruler_band());
    let bar_seconds = 4.0 * BEAT;
    let (start_seconds, end_seconds) = (DURATION * start, DURATION * end);
    let first = (start_seconds / bar_seconds).ceil().max(0.0) as usize;
    let last = ((end_seconds / bar_seconds).floor() as usize + 1).min(BARS);
    let visible = last.saturating_sub(first).max(1);
    let per_bar = rect.width() / visible as f32;
    let step = [1_usize, 2, 4, 8, 16, 32]
        .into_iter()
        .find(|step| per_bar * *step as f32 >= 30.0)
        .unwrap_or(64);
    for index in first..last {
        let bar = index + 1;
        if (bar - 1) % step != 0 {
            continue;
        }
        let time = index as f64 * bar_seconds;
        let x = rect.left()
            + ((time - start_seconds) / (end_seconds - start_seconds)) as f32 * rect.width();
        if moving {
            subpixel_vline(
                &painter,
                x,
                band.top(),
                band.bottom(),
                physical_pixel(ui.ctx()),
                pal.line_strong,
            );
        } else {
            painter.line_segment(
                [egui::pos2(x, band.top()), egui::pos2(x, band.bottom())],
                Stroke::new(1.0, pal.line_strong),
            );
        }
        painter.text(
            egui::pos2(x + 4.0, band.center().y),
            egui::Align2::LEFT_CENTER,
            bar.to_string(),
            egui::FontId::proportional(10.5),
            pal.dim,
        );
    }
}

/// The red of a downbeat (ui.rs:33090).
const DOWNBEAT_MARK_COLOR: Color32 = Color32::from_rgb(238, 55, 73);

/// The beat grid: hairlines, downbeats red; lines closer than two or three
/// device pixels fade out together so none flickers (ui.rs:33003).
fn paint_beat_grid(ui: &egui::Ui, pal: &Pal, rect: egui::Rect, start: f64, end: f64, moving: bool) {
    let (start_seconds, end_seconds) = (DURATION * start, DURATION * end);
    let first = (start_seconds / BEAT).ceil().max(0.0) as usize;
    let last = ((end_seconds / BEAT).floor() as usize + 1).min(BARS * 4);
    let visible = last.saturating_sub(first);
    if visible == 0 {
        return;
    }
    let ppp = ui.ctx().pixels_per_point();
    let pixels_per_beat = rect.width() / visible as f32;
    let dense = pixels_per_beat < 3.5;
    let fade = |device: f32| (device - 2.0).clamp(0.0, 1.0);
    let beat_fade = fade(pixels_per_beat * ppp);
    let bar_fade = fade(pixels_per_beat * ppp * 4.0);
    let wide = end_seconds - start_seconds > 30.5;
    let hairline = 1.0 / ppp.max(1.0);
    let painter = ui.painter_at(rect);
    for beat in first..last {
        let x = waveform_x(rect, start, end, beat as f64 * BEAT / DURATION);
        let x = if moving {
            x
        } else {
            ((x * ppp).floor() + 0.5) / ppp
        };
        let downbeat = beat % 4 == 0;
        let shown = if downbeat { bar_fade } else { beat_fade };
        if shown <= 0.0 {
            continue;
        }
        let color = if downbeat {
            DOWNBEAT_MARK_COLOR.gamma_multiply(if dense {
                0.28
            } else if wide {
                0.54
            } else {
                0.68
            })
        } else {
            pal.secondary.gamma_multiply(if dense {
                0.12
            } else if wide {
                0.20
            } else {
                0.28
            })
        }
        .gamma_multiply(shown);
        if moving {
            subpixel_vline(&painter, x, rect.top(), rect.bottom(), hairline, color);
        } else {
            painter.line_segment(
                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                Stroke::new(hairline, color),
            );
        }
    }
}

/// The playhead: a green line with a dot at its top (ui.rs:33320).
fn paint_playhead(
    pal: &Pal,
    painter: &egui::Painter,
    rect: egui::Rect,
    seconds: f64,
    start: f64,
    end: f64,
) {
    let fraction = (seconds / DURATION).clamp(0.0, 1.0);
    if !(start..=end).contains(&fraction) {
        return;
    }
    let x = waveform_x(rect, start, end, fraction);
    subpixel_vline(painter, x, rect.top(), rect.bottom(), 2.0, pal.success);
    painter.circle_filled(egui::pos2(x, rect.top() + 5.0), 3.5, pal.success);
}

/// The zoomed view's window over the overview: outside dimmed, inside
/// washed and outlined, edges unrounded so it glides (ui.rs:33275).
fn paint_overview_window(
    pal: &Pal,
    painter: &egui::Painter,
    rect: egui::Rect,
    start: f64,
    end: f64,
) {
    let start = start.clamp(0.0, 1.0);
    let end = end.clamp(start, 1.0);
    let left = waveform_x(rect, 0.0, 1.0, start);
    let right = waveform_x(rect, 0.0, 1.0, end);
    let shade = pal.outside_window();
    if left > rect.left() {
        subpixel_rect(
            painter,
            egui::Rect::from_min_max(rect.min, egui::pos2(left, rect.bottom())),
            shade,
        );
    }
    if right < rect.right() {
        subpixel_rect(
            painter,
            egui::Rect::from_min_max(egui::pos2(right, rect.top()), rect.max),
            shade,
        );
    }
    let window = egui::Rect::from_min_max(
        egui::pos2(left, rect.top() + 1.0),
        egui::pos2(right, rect.bottom() - 1.0),
    );
    painter.add(
        egui::epaint::RectShape::filled(window, egui::CornerRadius::same(2), pal.wash())
            .with_round_to_pixels(false),
    );
    painter.add(
        egui::epaint::RectShape::stroke(
            window,
            egui::CornerRadius::same(2),
            Stroke::new(1.25, pal.text),
            egui::StrokeKind::Inside,
        )
        .with_round_to_pixels(false),
    );
}

fn show_waveform(ui: &mut egui::Ui, all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    let state = state(all);
    section(
        ui,
        "Zoomed: drag to scroll, scroll or pinch to zoom",
        |ui| {
            ui.vertical(|ui| {
                let (rect, response) = allocate_well(ui, &pal, 150.0, true);
                state.zoomed.interact(ui, rect, &response);
                paint_mirrored(ui, &pal, rect, state.zoomed.start, state.zoomed.span);
                ui.label(
                    egui::RichText::new(format!("{:.1} s visible", state.zoomed.span))
                        .font(super::palette::mono(11.0))
                        .color(pal.dim),
                );
            });
        },
    );
    section(ui, "Zoom levels: 4 s, 16 s, 64 s of the drop", |ui| {
        ui.vertical(|ui| {
            let drop = 80.0 * 4.0 * BEAT;
            for span in [4.0, 16.0, 64.0] {
                let (rect, _) = allocate_well(ui, &pal, 72.0, true);
                paint_mirrored(ui, &pal, rect, drop, span);
                ui.add_space(4.0);
            }
        });
    });
    section(ui, "Sections: intro, breakdown with riser, drop", |ui| {
        for (label, bar) in [("Intro", 1.0), ("Breakdown", 73.0), ("Drop", 81.0)] {
            ui.vertical(|ui| {
                ui.set_width(220.0);
                ui.label(egui::RichText::new(label).size(11.5).color(pal.dim));
                let (rect, _) = allocate_well(ui, &pal, 64.0, true);
                paint_mirrored(ui, &pal, rect, (bar - 1.0) * 4.0 * BEAT, 16.0);
            });
        }
    });
    section(ui, "Empty well", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            let (rect, _) = allocate_well(ui, &pal, 64.0, true);
            ui.painter().text(
                rect.center() - egui::vec2(0.0, 12.0),
                egui::Align2::CENTER_CENTER,
                "Not analysed yet",
                egui::FontId::proportional(12.0),
                pal.dim,
            );
        });
    });
}

fn show_overview(ui: &mut egui::Ui, all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    let state = state(all);
    section(ui, "Overview with the zoomed window", |ui| {
        ui.vertical(|ui| {
            let (rect, response) = allocate_well(ui, &pal, 64.0, false);
            if let Some(pos) = response.interact_pointer_pos()
                && (response.dragged() || response.clicked())
            {
                let width = state.overview_window.1 - state.overview_window.0;
                let center = f64::from((pos.x - rect.left()) / rect.width());
                let left = (center - width / 2.0).clamp(0.0, 1.0 - width);
                state.overview_window = (left, left + width);
            }
            paint_compact(ui, &pal, rect, 0.0, DURATION);
            let painter = ui.painter_at(rect);
            paint_cues(&pal, &painter, rect, 0.0, 1.0, false);
            let (start, end) = state.overview_window;
            paint_overview_window(&pal, &painter, rect, start, end);
            paint_playhead(
                &pal,
                &painter,
                rect,
                state.overview_playhead * DURATION,
                0.0,
                1.0,
            );
        });
    });
    section(ui, "Narrow", |ui| {
        ui.vertical(|ui| {
            ui.set_width(260.0);
            let (rect, _) = allocate_well(ui, &pal, 48.0, false);
            paint_compact(ui, &pal, rect, 0.0, DURATION);
            let painter = ui.painter_at(rect);
            paint_cues(&pal, &painter, rect, 0.0, 1.0, false);
            let (start, end) = state.overview_window;
            paint_overview_window(&pal, &painter, rect, start, end);
        });
    });
}

/// A row preview's state, as the table knows it.
#[derive(Clone, Copy)]
enum Preview {
    /// Analysed: the track, read from `offset` at `stretch` times its speed,
    /// so each row looks like a different track.
    Ready {
        offset: f64,
        stretch: f64,
        cues: bool,
    },
    Loading,
    NotAnalysed,
    Failed,
}

const ROW_HEIGHT: f32 = 34.0;

/// The table row preview (ui.rs:35707).
fn row_preview(ui: &mut egui::Ui, pal: &Pal, rect: egui::Rect, preview: Preview) -> egui::Response {
    let response = ui.allocate_rect(rect, egui::Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, pal.well);
    match preview {
        Preview::Ready {
            offset,
            stretch,
            cues,
        } => {
            let baseline = rect.bottom() - 1.0;
            paint_compact(ui, pal, rect, offset, DURATION * stretch);
            painter.line_segment(
                [
                    egui::pos2(rect.left(), baseline),
                    egui::pos2(rect.right(), baseline),
                ],
                Stroke::new(1.0, pal.line),
            );
            if !cues {
                return response;
            }
            let mut tooltip = None;
            for cue in &CUES {
                let fraction = (cue.seconds / DURATION) as f32;
                let x = rect.left() + fraction * rect.width();
                let color = track::cue_color(cue);
                if let Some(end) = cue.loop_end {
                    let end_x = rect.left() + (end / DURATION) as f32 * rect.width();
                    painter.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(x, rect.top() + 9.0),
                            egui::pos2(end_x, baseline),
                        ),
                        0.0,
                        color.gamma_multiply(0.13),
                    );
                    painter.line_segment(
                        [
                            egui::pos2(end_x, rect.top() + 9.0),
                            egui::pos2(end_x, baseline),
                        ],
                        Stroke::new(1.0, color.gamma_multiply(0.72)),
                    );
                }
                painter.line_segment(
                    [
                        egui::pos2(x, rect.top() + 9.0),
                        egui::pos2(x, rect.bottom()),
                    ],
                    Stroke::new(1.0, color.gamma_multiply(0.72)),
                );
                match cue.kind {
                    CueKind::Hot => {
                        let marker = egui::Rect::from_center_size(
                            egui::pos2(x, rect.top() + 5.0),
                            egui::vec2(9.0, 9.0),
                        );
                        painter.rect_filled(marker, 1.0, color);
                        painter.text(
                            marker.center(),
                            egui::Align2::CENTER_CENTER,
                            track::slot_letter(cue.slot),
                            semibold(6.5),
                            pal.well,
                        );
                    }
                    CueKind::Memory => {
                        painter.add(egui::Shape::convex_polygon(
                            vec![
                                egui::pos2(x - 3.5, rect.top() + 1.0),
                                egui::pos2(x + 3.5, rect.top() + 1.0),
                                egui::pos2(x, rect.top() + 8.0),
                            ],
                            color,
                            Stroke::NONE,
                        ));
                    }
                }
                if response
                    .hover_pos()
                    .is_some_and(|pointer| (pointer.x - x).abs() <= 7.0)
                {
                    tooltip = Some(cue);
                }
            }
            if let Some(cue) = tooltip {
                return response.on_hover_ui(|ui| {
                    let name = match cue.kind {
                        CueKind::Hot => format!("Hot cue {}", track::slot_letter(cue.slot)),
                        CueKind::Memory => "Memory cue".to_owned(),
                    };
                    ui.label(egui::RichText::new(name).strong());
                    let seconds = cue.seconds as u32;
                    ui.monospace(format!("{}:{:02}", seconds / 60, seconds % 60));
                    if !cue.label.is_empty() {
                        ui.label(cue.label);
                    }
                });
            }
        }
        Preview::Loading => {
            painter.line_segment(
                [rect.left_center(), rect.right_center()],
                Stroke::new(1.0, pal.line),
            );
        }
        Preview::NotAnalysed => {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Not analysed",
                egui::FontId::proportional(9.5),
                pal.dim,
            );
        }
        Preview::Failed => {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Preview unavailable",
                egui::FontId::proportional(9.5),
                pal.danger,
            );
        }
    }
    response
}

fn show_row_preview(ui: &mut egui::Ui, _all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    const ROWS: [(&str, &str, Preview); 6] = [
        (
            "Lantern Season",
            "Ivo Marchetti",
            Preview::Ready {
                offset: 0.0,
                stretch: 1.0,
                cues: true,
            },
        ),
        (
            "Paper Harbour",
            "Noor & the Tides",
            Preview::Ready {
                offset: 40.0,
                stretch: 0.8,
                cues: false,
            },
        ),
        (
            "Slow Engine",
            "Delphine Arcos",
            Preview::Ready {
                offset: 120.0,
                stretch: 0.55,
                cues: false,
            },
        ),
        ("Glass Orchard", "Kofi Brandt", Preview::Loading),
        ("Night Ferry", "Mila Sorensen", Preview::NotAnalysed),
        ("Static Bloom", "Theo Vance", Preview::Failed),
    ];
    section(ui, "In table rows: hover a cue tag", |ui| {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width().min(620.0));
            for (index, (title, artist, preview)) in ROWS.iter().enumerate() {
                let (row, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), ROW_HEIGHT),
                    egui::Sense::hover(),
                );
                let fill = if response.hovered() {
                    Some(pal.hover)
                } else if index % 2 == 1 {
                    Some(pal.stripe())
                } else {
                    None
                };
                if let Some(fill) = fill {
                    ui.painter().rect_filled(row, 0.0, fill);
                }
                ui.painter().text(
                    egui::pos2(row.left() + 8.0, row.center().y),
                    egui::Align2::LEFT_CENTER,
                    *title,
                    egui::FontId::proportional(13.0),
                    pal.text,
                );
                ui.painter().text(
                    egui::pos2(row.left() + 150.0, row.center().y),
                    egui::Align2::LEFT_CENTER,
                    *artist,
                    egui::FontId::proportional(13.0),
                    pal.secondary,
                );
                let cell = egui::Rect::from_min_max(
                    egui::pos2(row.right() - 200.0, row.top() + 4.0),
                    egui::pos2(row.right() - 8.0, row.bottom() - 4.0),
                );
                row_preview(ui, &pal, cell, *preview);
            }
        });
    });
}

fn show_timeline(ui: &mut egui::Ui, all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    let state = state(all);
    section(
        ui,
        "The deck's zoomed view: drag, scroll to zoom, click to place the playhead",
        |ui| {
            ui.vertical(|ui| {
                let view = &mut state.timeline;
                let (rect, response) = allocate_well(ui, &pal, 170.0, true);
                let moving = view.interact(ui, rect, &response);
                if response.secondary_clicked() {
                    view.deck_loop = match view.deck_loop {
                        Some(_) => None,
                        None => Some((view.playhead, view.playhead + 4.0 * BEAT)),
                    };
                }
                let (start, end) = view.fractions();
                paint_mirrored(ui, &pal, rect, view.start, view.span);
                paint_beat_grid(ui, &pal, rect, start, end, moving);
                paint_bar_ruler(ui, &pal, rect, start, end, moving);
                let painter = ui.painter_at(rect);
                paint_cues(&pal, &painter, rect, start, end, true);
                if let Some(deck_loop) = view.deck_loop {
                    paint_deck_loop(&pal, &painter, rect, deck_loop, start, end);
                }
                paint_loop_in(&painter, rect, 41.0 * 4.0 * BEAT, start, end);
                paint_playhead(&pal, &painter, rect, view.playhead, start, end);
                ui.label(
                    egui::RichText::new(
                        "Right-click sets or clears a four-beat loop at the playhead.",
                    )
                    .size(11.5)
                    .color(pal.dim),
                );
            });
        },
    );
    section(ui, "Wide: the grid fades, bar numbers thin out", |ui| {
        ui.vertical(|ui| {
            let (rect, _) = allocate_well(ui, &pal, 90.0, true);
            let (start, end) = (0.0, 120.0 / DURATION);
            paint_mirrored(ui, &pal, rect, 0.0, 120.0);
            paint_beat_grid(ui, &pal, rect, start, end, false);
            paint_bar_ruler(ui, &pal, rect, start, end, false);
            paint_cues(&pal, &ui.painter_at(rect), rect, start, end, true);
        });
    });
}
