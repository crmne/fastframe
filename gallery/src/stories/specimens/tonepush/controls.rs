//! Knob, LED, Mood and click-to-rename text, from TonePush.

use eframe::egui::{
    self, Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use fastframe_ui::Icon;

use super::kit::{self, Tokens, alpha};
use super::paint;
use crate::stories::{Story, section};

pub(crate) const KNOB: Story = Story {
    name: "Knob",
    slug: "tonepush-knob",
    description: "A rotary dial: 270 degree track, value arc, default tick and a shaded face; drag up or down to turn, Shift for fine, double-click for the default. From TonePush, theme/widgets.rs:2120.",
    show: show_knob,
};

pub(crate) const LED: Story = Story {
    name: "LED",
    slug: "tonepush-led",
    description: "A lit dot with a two-step glow, or a dark ring when off. From TonePush, theme/widgets.rs:1205.",
    show: show_led,
};

pub(crate) const MOOD: Story = Story {
    name: "Mood",
    slug: "tonepush-mood",
    description: "Semantic roles (neutral, ok, hot, accent, info, danger, ghost) with an ink and a soft well, shared by chips, banners and progress. From TonePush, theme/widgets.rs:786.",
    show: show_mood,
};

pub(crate) const EDITABLE_TEXT: Story = Story {
    name: "Click-to-rename text",
    slug: "tonepush-editable-text",
    description: "A title that becomes a focused field on click (Enter keeps, focus loss cancels), and values typed in place that show an underline only on hover or focus. From TonePush, shell.rs:965 and library_view.rs:201.",
    show: show_editable,
};

/// What the knobs, LEDs and fields hold between frames.
pub(crate) struct State {
    gain: f32,
    bass: f32,
    mix: f32,
    rate: f32,
    leds: [bool; 4],
    name: String,
    renaming: Option<String>,
    still: String,
    venue: String,
    date: String,
    setlist: String,
    rename_setlist: bool,
    author: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            gain: 6.2,
            bass: 5.0,
            mix: 35.0,
            rate: 4.0,
            leds: [true, false, true, false],
            name: "Glass Lead".to_owned(),
            renaming: None,
            still: "Glass Lead".to_owned(),
            venue: "The Lantern Room".to_owned(),
            date: "14 March".to_owned(),
            setlist: "Spring Tour".to_owned(),
            rename_setlist: false,
            author: String::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Knob

/// How a knob responds to a vertical drag: 200 points sweeps the range, and
/// Shift makes it ten times finer (theme/widgets.rs:2111).
fn knob_drag_delta(delta_y: f32, span: f32, fine: bool) -> f32 {
    let scale = if fine { 0.1 } else { 1.0 };
    -delta_y / 200.0 * span * scale
}

/// TonePush's `dial`: dragging vertically turns it, and the unrounded value
/// is kept between frames so a stepped value still moves in fine steps.
fn dial(
    ui: &mut Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    diameter: f32,
    colour: Color32,
    default: Option<f32>,
) -> Response {
    let (rect, mut response) =
        ui.allocate_exact_size(Vec2::splat(diameter), Sense::click_and_drag());
    let (min, max) = (*range.start(), *range.end());
    let span = max - min;
    let continuous = response.id.with("continuous knob value");
    if response.drag_started() {
        ui.data_mut(|data| data.insert_temp(continuous, *value));
    }
    if response.dragged() && span.abs() > f32::EPSILON {
        let fine = ui.input(|input| input.modifiers.shift);
        let delta = knob_drag_delta(response.drag_delta().y, span, fine);
        let before = *value;
        let next = ui.data_mut(|data| {
            let held = data.get_temp::<f32>(continuous).unwrap_or(*value);
            let next = (held + delta).clamp(min.min(max), max.max(min));
            data.insert_temp(continuous, next);
            next
        });
        *value = next;
        if (*value - before).abs() > f32::EPSILON {
            response.mark_changed();
        }
    }
    if response.drag_stopped() {
        ui.data_mut(|data| data.remove_temp::<f32>(continuous));
    }
    if ui.is_rect_visible(rect) {
        let fraction = |v: f32| {
            if span.abs() > f32::EPSILON {
                ((v - min) / span).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        paint_dial(
            ui,
            rect,
            fraction(*value),
            default.map(fraction),
            colour,
            response.hovered() || response.dragged(),
        );
    }
    response
}

/// Paint a knob's face into `rect` at `fraction` of its travel
/// (theme/widgets.rs:2177).
fn paint_dial(
    ui: &Ui,
    rect: Rect,
    fraction: f32,
    default: Option<f32>,
    colour: Color32,
    lit: bool,
) {
    const START: f32 = std::f32::consts::PI * 0.75;
    const SWEEP: f32 = std::f32::consts::PI * 1.5;
    let t = Tokens::of(ui);
    let painter = ui.painter();
    let size = rect.width().min(rect.height());
    let centre = rect.center();
    let radius = size / 2.0 - 2.5;
    let track = Stroke::new(if size < 30.0 { 2.0 } else { 3.0 }, t.line_strong);
    paint::arc(painter, centre, radius, START, SWEEP, track);
    if fraction > 0.002 {
        paint::arc(
            painter,
            centre,
            radius,
            START,
            SWEEP * fraction,
            Stroke::new(track.width, colour),
        );
    }
    if let Some(default) = default {
        let direction = Vec2::angled(START + SWEEP * default);
        paint::rounded_line(
            painter,
            centre + direction * (radius + 3.0),
            centre + direction * (radius + 6.0),
            Stroke::new(1.4, t.faint),
        );
    }
    let face = (radius - if size < 30.0 { 5.0 } else { 7.5 }).max(4.0);
    painter.circle_filled(centre + Vec2::new(0.0, 1.5), face + 0.5, t.knob_shadow);
    paint::gradient_circle(painter, centre, face, t.knob_top, t.knob_bottom);
    painter.circle_stroke(
        centre,
        face,
        Stroke::new(
            1.0,
            if lit {
                t.line_strong.lerp_to_gamma(t.text, 0.25)
            } else {
                t.knob_edge
            },
        ),
    );
    let direction = Vec2::angled(START + SWEEP * fraction);
    paint::rounded_line(
        painter,
        centre + direction * (face * 0.22),
        centre + direction * (face * 0.8),
        Stroke::new(if size < 30.0 { 1.6 } else { 2.2 }, t.text),
    );
}

/// A knob's cell as a block's pane lays one out: the caption above, the
/// dial, and the reading under it (pane.rs:781).
fn knob_cell(
    ui: &mut Ui,
    name: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default: f32,
    colour: Color32,
    reading: impl Fn(f32) -> String,
) {
    let t = Tokens::of(ui);
    ui.allocate_ui_with_layout(
        Vec2::new(72.0, 96.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            kit::caption(ui, name);
            let mut turned = *value;
            let hit = dial(ui, &mut turned, range, 44.0, colour, Some(default));
            if hit.double_clicked() {
                *value = default;
            } else if hit.changed() {
                *value = turned;
            }
            hit.on_hover_text(
                "Drag to turn, Shift-drag for fine moves. Double-click for the default",
            );
            kit::label(ui, &reading(*value), kit::medium(kit::BODY), t.text);
        },
    );
}

fn still_knob(ui: &mut Ui, diameter: f32, fraction: f32, default: Option<f32>, colour: Color32) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
    paint_dial(ui, rect, fraction, default, colour, response.hovered());
}

fn show_knob(ui: &mut Ui, state: &mut crate::stories::State) {
    let state = &mut state.specimens.tonepush.controls;
    let t = Tokens::of(ui);
    let [red, yellow, green, blue, _, _] = t.categories;

    section(ui, "Turn it", |ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        knob_cell(ui, "Gain", &mut state.gain, 0.0..=10.0, 5.0, red, |v| {
            format!("{v:.1}")
        });
        knob_cell(ui, "Bass", &mut state.bass, 0.0..=10.0, 5.0, yellow, |v| {
            format!("{v:.1}")
        });
        knob_cell(ui, "Mix", &mut state.mix, 0.0..=100.0, 50.0, green, |v| {
            format!("{v:.0}%")
        });
        // Stepped: the reading rounds, the dial keeps the unrounded value
        // while dragging so Shift still moves it in fine steps.
        let mut rate = state.rate;
        knob_cell(ui, "Rate", &mut rate, 1.0..=16.0, 4.0, blue, |v| {
            format!("1/{}", v.round())
        });
        state.rate = rate;
    });

    section(ui, "Sizes", |ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        for diameter in [28.0, 36.0, 44.0, 56.0, 72.0] {
            still_knob(ui, diameter, 0.62, Some(0.5), red);
        }
    });

    section(ui, "Positions", |ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        still_knob(ui, 44.0, 0.0, Some(0.5), blue);
        still_knob(ui, 44.0, 0.25, Some(0.5), blue);
        still_knob(ui, 44.0, 0.5, Some(0.5), blue);
        still_knob(ui, 44.0, 1.0, Some(0.5), blue);
        still_knob(ui, 44.0, 0.4, None, blue);
        still_knob(ui, 44.0, 0.4, Some(0.0), green);
    });

    section(ui, "Category colours", |ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        for (i, colour) in t.categories.into_iter().enumerate() {
            still_knob(ui, 44.0, 0.3 + i as f32 * 0.1, Some(0.5), colour);
        }
    });
}

// ---------------------------------------------------------------------------
// LED

/// A footswitch LED: lit in its colour with a glow, or a dark ring.
fn paint_led(ui: &Ui, centre: Pos2, radius: f32, colour: Option<Color32>) {
    let painter = ui.painter();
    match colour {
        Some(colour) => {
            painter.circle_filled(centre, radius + 4.0, alpha(colour, 0.12));
            painter.circle_filled(centre, radius + 2.0, alpha(colour, 0.22));
            painter.circle_filled(centre, radius, colour);
        }
        None => {
            painter.circle_stroke(centre, radius - 0.5, Stroke::new(1.5, Tokens::of(ui).faint));
        }
    }
}

fn led(ui: &mut Ui, radius: f32, colour: Option<Color32>) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::splat((radius + 5.0) * 2.0), Sense::click());
    paint_led(ui, rect.center(), radius, colour);
    response
}

fn show_led(ui: &mut Ui, state: &mut crate::stories::State) {
    let state = &mut state.specimens.tonepush.controls;
    let t = Tokens::of(ui);

    section(ui, "Lit", |ui| {
        for colour in t.categories {
            led(ui, 4.0, Some(colour));
        }
        led(ui, 4.0, Some(t.text));
    });

    section(ui, "Off", |ui| {
        for _ in 0..4 {
            led(ui, 4.0, None);
        }
    });

    section(ui, "Sizes", |ui| {
        for radius in [3.0, 4.0, 5.0, 7.0] {
            led(ui, radius, Some(t.categories[2]));
            led(ui, radius, None);
        }
    });

    section(ui, "Footswitches (click one)", |ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        for (i, on) in state.leds.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let colour = t.categories[i];
                if led(ui, 4.0, on.then_some(colour)).clicked() {
                    *on = !*on;
                }
                kit::label(
                    ui,
                    ["FS1", "FS2", "FS3", "FS4"][i],
                    kit::semibold(kit::LABEL),
                    if *on { t.text_soft } else { t.muted },
                );
            });
        }
    });
}

// ---------------------------------------------------------------------------
// Mood

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mood {
    Neutral,
    Ok,
    Hot,
    Accent,
    Info,
    Danger,
    Ghost,
}

impl Mood {
    const ALL: [(Mood, &'static str, Icon); 7] = [
        (Mood::Neutral, "Neutral", Icon::Circle),
        (Mood::Ok, "Matches the pedal", Icon::CircleCheck),
        (Mood::Hot, "Edited", Icon::Pencil),
        (Mood::Accent, "Next", Icon::ArrowRight),
        (Mood::Info, "Note", Icon::Info),
        (Mood::Danger, "Failed", Icon::CircleAlert),
        (Mood::Ghost, "Ghost", Icon::Circle),
    ];

    /// Ink, fill and outline.
    fn colours(self, t: &Tokens) -> (Color32, Color32, Option<Color32>) {
        match self {
            Mood::Neutral => (t.text_soft, t.raised, Some(t.line)),
            Mood::Ghost => (t.text_soft, Color32::TRANSPARENT, Some(t.line)),
            Mood::Ok => (t.ok, t.ok_soft, None),
            Mood::Hot => (t.hot, t.hot_soft, None),
            Mood::Accent => (t.accent, t.accent_soft, None),
            Mood::Info => (t.info, t.info_soft, None),
            Mood::Danger => (t.danger, t.danger_soft, None),
        }
    }

    fn ink(self, t: &Tokens) -> Color32 {
        self.colours(t).0
    }

    /// The tinted well behind the mood's icon.
    fn soft(self, t: &Tokens) -> Color32 {
        match self {
            Mood::Neutral | Mood::Ghost => t.raised,
            other => other.colours(t).1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lead {
    None,
    Dot,
    Icon(Icon),
    Spinner,
}

/// TonePush's `Chip` (theme/widgets.rs:828): a small label in a mood.
fn chip(ui: &mut Ui, text: &str, mood: Mood, lead: Lead) -> Response {
    let t = Tokens::of(ui);
    let (ink, fill, stroke) = mood.colours(&t);
    let galley = kit::galley(ui, text, kit::semibold(11.0), ink);
    let mut width = 14.0 + galley.size().x;
    match lead {
        Lead::Icon(_) | Lead::Spinner => width += 12.0 + 5.0,
        Lead::Dot => width += 6.0 + 5.0,
        Lead::None => {}
    }
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(5),
            fill,
            stroke.map_or(Stroke::NONE, |colour| Stroke::new(1.0, colour)),
            StrokeKind::Inside,
        );
        let mut x = rect.left() + 7.0;
        let y = rect.center().y;
        match lead {
            Lead::Dot => {
                painter.circle_filled(Pos2::new(x + 3.0, y), 3.0, ink);
                x += 11.0;
            }
            Lead::Spinner => {
                // Paced at 30 frames a second, never every frame.
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(33));
                let turn = std::f32::consts::TAU;
                let start = (ui.input(|input| input.time) as f32 * turn) % turn;
                let centre = Pos2::new(x + 6.0, y);
                painter.circle_stroke(centre, 4.5, Stroke::new(1.5, alpha(ink, 0.25)));
                paint::arc(
                    painter,
                    centre,
                    4.5,
                    start,
                    std::f32::consts::PI * 1.2,
                    Stroke::new(1.5, ink),
                );
                x += 17.0;
            }
            Lead::Icon(icon) => {
                kit::paint_icon(ui, icon, Pos2::new(x + 6.0, y), 12.0, ink);
                x += 17.0;
            }
            Lead::None => {}
        }
        kit::paint_line(ui, galley, x, y);
    }
    response
}

fn show_mood(ui: &mut Ui, _state: &mut crate::stories::State) {
    let t = Tokens::of(ui);

    section(ui, "Wells and ink", |ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        for (mood, _, icon) in Mood::ALL {
            // The well with the icon in the mood's ink, and the ink alone
            // under it.
            let (cell, _) = ui.allocate_exact_size(Vec2::new(36.0, 46.0), Sense::hover());
            let well = Rect::from_min_size(cell.min, Vec2::splat(36.0));
            ui.painter()
                .rect_filled(well, CornerRadius::same(10), mood.soft(&t));
            kit::paint_icon(ui, icon, well.center(), 18.0, mood.ink(&t));
            let swatch = Rect::from_min_size(cell.min + Vec2::new(0.0, 42.0), Vec2::new(36.0, 4.0));
            ui.painter()
                .rect_filled(swatch, CornerRadius::same(2), mood.ink(&t));
        }
    });

    section(ui, "Chips", |ui| {
        for (mood, text, _) in Mood::ALL {
            chip(ui, text, mood, Lead::None);
        }
    });

    section(ui, "Chips with a dot, an icon or a spinner", |ui| {
        chip(ui, "Unsaved", Mood::Hot, Lead::Dot);
        chip(ui, "Connected", Mood::Ok, Lead::Dot);
        chip(
            ui,
            "6 slots differ",
            Mood::Hot,
            Lead::Icon(Icon::TriangleAlert),
        );
        chip(ui, "Verified", Mood::Ok, Lead::Icon(Icon::CircleCheck));
        chip(ui, "Reading the pedal", Mood::Info, Lead::Spinner);
        chip(ui, "Sending", Mood::Accent, Lead::Spinner);
        chip(
            ui,
            "Could not write",
            Mood::Danger,
            Lead::Icon(Icon::CircleX),
        );
        chip(ui, "Offline", Mood::Ghost, Lead::Dot);
    });

    section(ui, "Banner well", |ui| {
        kit::column(ui, 560.0, |ui| {
            for (mood, title, icon) in [
                (Mood::Hot, "Edited, not saved", Icon::Pencil),
                (
                    Mood::Danger,
                    "The pedal stopped answering",
                    Icon::CircleAlert,
                ),
            ] {
                egui::Frame::new()
                    .fill(t.panel)
                    .stroke(Stroke::new(1.0, t.line))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(egui::Margin::symmetric(18, 16))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            let (well, _) =
                                ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                            ui.painter()
                                .rect_filled(well, CornerRadius::same(10), mood.soft(&t));
                            kit::paint_icon(ui, icon, well.center(), 18.0, mood.ink(&t));
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                kit::label(ui, title, kit::semibold(14.5), t.text);
                                kit::wrapped(
                                    ui,
                                    "The mood picks the well's tint and the icon's ink; the card stays neutral.",
                                    kit::regular(12.5),
                                    t.text_soft,
                                );
                            });
                        });
                    });
                ui.add_space(8.0);
            }
        });
    });
}

// ---------------------------------------------------------------------------
// Click-to-rename text

/// The deck's title: the name, click to rename (shell.rs:965). Returns a
/// new name when one was typed and confirmed.
fn deck_title(
    ui: &mut Ui,
    name: &str,
    size: f32,
    width: f32,
    renaming: &mut Option<String>,
    can_rename: bool,
    rename_refused: &str,
) -> Option<String> {
    let t = Tokens::of(ui);
    if let Some(draft) = renaming.as_mut() {
        let field = ui.add(
            egui::TextEdit::singleline(draft)
                .desired_width(width.min(320.0))
                .font(kit::semibold(size - 3.0)),
        );
        if !field.has_focus() && !field.lost_focus() {
            field.request_focus();
        }
        if field.lost_focus() {
            let commit = ui.input(|input| input.key_pressed(egui::Key::Enter));
            let typed = draft.trim().to_owned();
            *renaming = None;
            if commit && !typed.is_empty() {
                return Some(typed);
            }
        }
        return None;
    }
    let title = kit::title_galley(ui, name, size, t.text, width);
    let sense = if can_rename {
        Sense::click_and_drag()
    } else {
        Sense::drag()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(title.size().x, size + 4.0), sense);
    kit::paint_line(ui, title, rect.left(), rect.center().y);
    let response = if can_rename {
        response.on_hover_text("Click the name to rename the preset")
    } else if rename_refused.is_empty() {
        response
    } else {
        response.on_hover_text(rename_refused)
    };
    if can_rename && response.clicked() {
        *renaming = Some(name.to_owned());
    }
    None
}

/// A value typed in place: plain text until hovered or focused, then an
/// underline (library_view.rs:201).
fn field(ui: &mut Ui, id: &str, value: &mut String, hint: &str, font: egui::FontId) -> Response {
    let t = Tokens::of(ui);
    let width = ui.available_width();
    let response = ui.add(
        egui::TextEdit::singleline(value)
            .id_salt(id)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(0, 3))
            .desired_width(width)
            .font(font)
            .text_color(t.text)
            .hint_text(
                egui::RichText::new(hint)
                    .color(t.faint)
                    .font(kit::regular(kit::SECONDARY)),
            ),
    );
    let rect = response.rect;
    if response.has_focus() {
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(1.0, t.accent_line),
        );
    } else if response.hovered() {
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(1.0, t.line_strong),
        );
    }
    response
}

/// A value typed in place, as wide as what it holds (library_view.rs:236).
fn fitted_field(
    ui: &mut Ui,
    id: &str,
    value: &mut String,
    hint: &str,
    font: egui::FontId,
) -> Response {
    let t = Tokens::of(ui);
    let shown = if value.is_empty() {
        hint
    } else {
        value.as_str()
    };
    let width = kit::galley(ui, shown, font.clone(), t.text).size().x + 4.0;
    ui.allocate_ui(Vec2::new(width.max(40.0), 22.0), |ui| {
        field(ui, id, value, hint, font)
    })
    .inner
}

/// Give a field the keyboard with all it holds selected, so typing replaces
/// it: a rename (library_view.rs:260).
fn select_all(ctx: &egui::Context, field: &Response, value: &str) {
    field.request_focus();
    let mut state = egui::TextEdit::load_state(ctx, field.id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(value.chars().count()),
        )));
    state.store(ctx, field.id);
}

fn show_editable(ui: &mut Ui, state: &mut crate::stories::State) {
    let state = &mut state.specimens.tonepush.controls;
    let t = Tokens::of(ui);

    section(ui, "Title (click the name)", |ui| {
        kit::column(ui, 420.0, |ui| {
            if let Some(name) = deck_title(
                ui,
                &state.name,
                kit::PRESET_NAME,
                400.0,
                &mut state.renaming,
                true,
                "",
            ) {
                state.name = name;
            }
            kit::label(
                ui,
                "Enter keeps the new name; clicking elsewhere or Escape cancels.",
                kit::regular(12.0),
                t.muted,
            );
        });
    });

    section(ui, "Title that cannot be renamed (hover it)", |ui| {
        let mut none = None;
        deck_title(
            ui,
            "Factory Clean",
            kit::PRESET_NAME,
            400.0,
            &mut none,
            false,
            "Factory presets keep their names. Copy it to rename the copy.",
        );
    });

    section(ui, "Long title, elided", |ui| {
        let mut none = None;
        deck_title(
            ui,
            "Midnight Chorus Wash With The Long Tail Delay",
            kit::PRESET_NAME,
            260.0,
            &mut none,
            true,
            "",
        );
    });

    section(
        ui,
        "States, drawn still: renaming, at rest, hovered, focused",
        |ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            // The title while renaming is egui's own field at the title's size.
            ui.add(
                egui::TextEdit::singleline(&mut state.still)
                    .id_salt("tonepush-rename-still")
                    .desired_width(180.0)
                    .font(kit::semibold(kit::PRESET_NAME - 3.0)),
            );
            for underline in [None, Some(t.line_strong), Some(t.accent_line)] {
                let galley = kit::galley(ui, "The Lantern Room", kit::regular(kit::BODY), t.text);
                let (rect, _) =
                    ui.allocate_exact_size(galley.size() + Vec2::new(0.0, 6.0), Sense::hover());
                ui.painter()
                    .galley(rect.min + Vec2::new(0.0, 3.0), galley, Color32::PLACEHOLDER);
                if let Some(colour) = underline {
                    ui.painter()
                        .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, colour));
                }
            }
        },
    );

    section(ui, "Words typed in place", |ui| {
        kit::column(ui, 560.0, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let named = fitted_field(
                    ui,
                    "tonepush-setlist-name",
                    &mut state.setlist,
                    "Name this setlist",
                    kit::semibold(kit::PRESET_NAME),
                );
                if std::mem::take(&mut state.rename_setlist) {
                    select_all(ui.ctx(), &named, &state.setlist);
                }
                if ui
                    .add(fastframe_ui::Button::ghost("Rename").small())
                    .clicked()
                {
                    state.rename_setlist = true;
                }
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                kit::label(ui, "At", kit::regular(kit::SECONDARY), t.muted);
                fitted_field(
                    ui,
                    "tonepush-venue",
                    &mut state.venue,
                    "a venue",
                    kit::regular(kit::SECONDARY),
                );
                kit::label(ui, "on", kit::regular(kit::SECONDARY), t.muted);
                fitted_field(
                    ui,
                    "tonepush-date",
                    &mut state.date,
                    "a date",
                    kit::regular(kit::SECONDARY),
                );
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (place, _) = ui.allocate_exact_size(Vec2::new(100.0, 24.0), Sense::hover());
                let key = kit::galley(ui, "Author", kit::regular(kit::SECONDARY), t.muted);
                kit::paint_line(ui, key, place.left(), place.center().y);
                field(
                    ui,
                    "tonepush-author",
                    &mut state.author,
                    "Who made it",
                    kit::regular(kit::BODY),
                );
            });
        });
    });
}
