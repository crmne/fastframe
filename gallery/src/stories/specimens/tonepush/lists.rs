//! Row selection, the column chooser and the fading preset list, from
//! TonePush.

use eframe::egui::{self, CornerRadius, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};
use fastframe_ui::Icon;

use super::kit::{self, Tokens, alpha};
use super::paint;
use crate::stories::{Story, section};

pub(crate) const SELECTION: Story = Story {
    name: "Row selection",
    slug: "tonepush-selection",
    description: "Table rows picked with a click, Ctrl or Cmd-click to add or remove, Shift-click for the range from the anchor, Escape to clear; the playing row in the accent; whole header cells sort. From TonePush, table.rs:289 and lib.rs:5635.",
    show: show_selection,
};

pub(crate) const COLUMN_CHOOSER: Story = Story {
    name: "Column chooser",
    slug: "tonepush-column-chooser",
    description: "Right-click any column header for a menu of checked rows that shows or hides optional columns. From TonePush, table.rs:534.",
    show: show_chooser,
};

pub(crate) const EDGE_FADE: Story = Story {
    name: "Fading list",
    slug: "tonepush-edge-fade",
    description: "A scrolled list whose last rows fade into the background only while more lies below, with gaps between banks and a sentence when empty. From TonePush, shell.rs:304.",
    show: show_fade,
};

/// Synthetic tones: name, pedal family, model, author, days since saved,
/// slot.
const TONES: [(&str, &str, &str, &str, u32, &str); 9] = [
    ("Glass Lead", "HX", "Stomp", "Ana Ruiz", 2, "01A"),
    ("Amber Crunch", "HX", "Stomp", "Ben Ito", 9, "01B"),
    ("Clean Room", "PRO", "Floor", "Ana Ruiz", 1, "01C"),
    ("Desert Fuzz", "HX", "Effects", "Cleo Marsh", 30, "02A"),
    ("Late Night Wash", "PRO", "Floor", "Ben Ito", 4, "02B"),
    ("Octave Bloom", "HX", "Stomp", "Dev Patel", 12, "02C"),
    ("Paper Tiger", "PRO", "Rack", "Cleo Marsh", 60, "03A"),
    ("Slow Swell", "HX", "Effects", "Dev Patel", 7, "03B"),
    ("Tin Roof", "PRO", "Floor", "Ana Ruiz", 21, "03C"),
];

/// The table's columns: title, width (zero fills), and whether the column
/// chooser may hide it.
const COLUMNS: [(&str, f32, bool); 5] = [
    ("Name", 0.0, false),
    ("Pedal", 110.0, true),
    ("Author", 110.0, true),
    ("Saved", 100.0, true),
    ("Slot", 56.0, true),
];

const ROW_HEIGHT: f32 = 36.0;
const HEADER_HEIGHT: f32 = 32.0;
const PADDING: f32 = 8.0;

/// What the table and list hold between frames.
pub(crate) struct State {
    order: Vec<usize>,
    chosen: [bool; TONES.len()],
    selected: Option<usize>,
    anchor: Option<usize>,
    sort: (usize, bool),
    shown: [bool; COLUMNS.len()],
    preset: usize,
}

impl Default for State {
    fn default() -> Self {
        let mut chosen = [false; TONES.len()];
        chosen[1] = true;
        chosen[2] = true;
        Self {
            order: (0..TONES.len()).collect(),
            chosen,
            selected: Some(2),
            anchor: Some(1),
            sort: (0, true),
            shown: [true, true, false, true, true],
            preset: 2,
        }
    }
}

impl State {
    /// Plain click picks one, Cmd or Ctrl-click adds or removes one,
    /// Shift-click takes everything between here and the last plain click
    /// (TonePush's `pick_lib_row`).
    fn pick(&mut self, row: usize, ctrl: bool, shift: bool) {
        match (ctrl, shift) {
            (true, _) => {
                self.chosen[row] = !self.chosen[row];
                self.anchor = Some(row);
            }
            (false, true) => {
                let anchor = self.anchor.unwrap_or(row);
                let place = |r: usize| self.order.iter().position(|&o| o == r).unwrap_or(0);
                let (from, to) = (place(anchor), place(row));
                let span = if from <= to { from..=to } else { to..=from };
                self.chosen = [false; TONES.len()];
                for k in span {
                    self.chosen[self.order[k]] = true;
                }
            }
            _ => {
                self.chosen = [false; TONES.len()];
                self.chosen[row] = true;
                self.anchor = Some(row);
            }
        }
        self.selected = Some(row);
    }

    fn sort_by(&mut self, column: usize) {
        let ascending = if self.sort.0 == column {
            !self.sort.1
        } else {
            true
        };
        self.sort = (column, ascending);
        self.order.sort_by(|&a, &b| {
            let (x, y) = (TONES[a], TONES[b]);
            let order = match column {
                1 => (x.1, x.2).cmp(&(y.1, y.2)),
                2 => x.3.cmp(y.3),
                3 => x.4.cmp(&y.4),
                4 => x.5.cmp(y.5),
                _ => x.0.cmp(y.0),
            };
            // Ties keep the slot order, so a refresh never reshuffles.
            let order = order.then(x.5.cmp(y.5));
            if ascending { order } else { order.reverse() }
        });
    }
}

/// A header's title, with the sort arrow after it when it orders the rows
/// (table.rs:437).
fn paint_header(ui: &Ui, rect: Rect, title: &str, sorting: Option<bool>, hovered: bool) {
    let t = Tokens::of(ui);
    if hovered {
        ui.painter().rect_filled(
            rect.shrink2(Vec2::new(2.0, 4.0)),
            CornerRadius::same(6),
            alpha(t.hover, 0.6),
        );
    }
    let galley = kit::galley(
        ui,
        title,
        kit::semibold(12.0),
        if sorting.is_some() {
            t.text_soft
        } else {
            t.muted
        },
    );
    let width = galley.size().x;
    let x = rect.left() + PADDING;
    kit::paint_line(ui, galley, x, rect.center().y);
    if let Some(ascending) = sorting {
        kit::paint_icon(
            ui,
            if ascending {
                Icon::ChevronUp
            } else {
                Icon::ChevronDown
            },
            Pos2::new(x + width + 9.0, rect.center().y),
            12.0,
            t.text_soft,
        );
    }
}

/// Splits `rect` into the shown columns' cells, the first filling what the
/// others leave.
fn cells(rect: Rect, shown: &[bool; COLUMNS.len()]) -> [Option<Rect>; COLUMNS.len()] {
    let fixed: f32 = COLUMNS
        .iter()
        .zip(shown)
        .filter(|(c, s)| **s && c.1 > 0.0)
        .map(|(c, _)| c.1 + PADDING)
        .sum();
    let mut x = rect.left();
    let mut out = [None; COLUMNS.len()];
    for (i, (column, on)) in COLUMNS.iter().zip(shown).enumerate() {
        if !on {
            continue;
        }
        let width = if column.1 > 0.0 {
            column.1 + PADDING
        } else {
            (rect.width() - fixed).max(80.0)
        };
        out[i] = Some(Rect::from_min_size(
            Pos2::new(x, rect.top()),
            Vec2::new(width, rect.height()),
        ));
        x += width;
    }
    out
}

/// The column menu: which columns to show, as checked rows (table.rs:534).
/// Returns a column and its new visibility.
fn column_menu(ui: &mut Ui, shown: &[bool; COLUMNS.len()], closes: bool) -> Option<(usize, bool)> {
    let t = Tokens::of(ui);
    ui.set_min_width(200.0);
    ui.set_max_width(200.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        ui.add_space(10.0);
        kit::label_truncated(ui, "Columns", kit::semibold(12.5), t.text);
    });
    let (rule, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 13.0), Sense::hover());
    ui.painter().hline(
        (rule.left() + 4.0)..=(rule.right() - 4.0),
        rule.center().y,
        Stroke::new(1.0, t.line),
    );
    let mut changed = None;
    for (i, (column, on)) in COLUMNS.iter().zip(shown).enumerate() {
        if !column.2 {
            continue;
        }
        if menu_item(ui, on.then_some(Icon::Check), column.0, closes).clicked() {
            changed = Some((i, !on));
        }
    }
    changed
}

/// One 28-point menu row: an icon column, then the label
/// (theme/widgets.rs:1639).
fn menu_item(ui: &mut Ui, icon: Option<Icon>, text: &str, closes: bool) -> Response {
    let t = Tokens::of(ui);
    let width = ui.available_width().max(160.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        if response.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), t.hover);
        }
        let x = rect.left() + 10.0;
        if let Some(icon) = icon {
            kit::paint_icon(
                ui,
                icon,
                Pos2::new(x + 7.5, rect.center().y),
                15.0,
                t.text_soft,
            );
        }
        let galley = kit::galley(ui, text, kit::regular(kit::BODY), t.text);
        kit::paint_line(ui, galley, x + 25.0, rect.center().y);
    }
    if closes && response.clicked() {
        ui.close();
    }
    response
}

/// The tones as TonePush's library table draws them.
fn table(ui: &mut Ui, state: &mut State, width: f32) {
    let t = Tokens::of(ui);
    let (ctrl, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
    let shown = state.shown;

    // Headers: the whole cell sorts, and right-click chooses columns.
    let (head, _) = ui.allocate_exact_size(Vec2::new(width, HEADER_HEIGHT), Sense::hover());
    for (i, cell) in cells(head, &shown).into_iter().enumerate() {
        let Some(cell) = cell else { continue };
        let hit = ui.interact(
            cell,
            ui.scope_id().with(("tonepush-head", i)),
            Sense::click(),
        );
        paint_header(
            ui,
            cell,
            COLUMNS[i].0,
            (state.sort.0 == i).then_some(state.sort.1),
            hit.hovered(),
        );
        if hit.clicked() {
            state.sort_by(i);
        }
        let mut changed = None;
        hit.context_menu(|ui| changed = column_menu(ui, &state.shown, true));
        if let Some((column, on)) = changed {
            state.shown[column] = on;
        }
    }
    ui.painter().hline(
        head.x_range(),
        head.bottom() - 0.5,
        Stroke::new(1.0, t.line),
    );

    let playing = 4;
    let pointer = ui.input(|i| i.pointer.hover_pos());
    for k in 0..state.order.len() {
        let row = state.order[k];
        let (rect, hit) = ui.allocate_exact_size(Vec2::new(width, ROW_HEIGHT), Sense::click());
        if hit.clicked() {
            state.pick(row, ctrl, shift);
        }
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let picked = state.chosen[row] || state.selected == Some(row);
        let hovered = pointer.is_some_and(|p| rect.contains(p));
        // Selection is a neutral fill: the accent is kept for the next
        // action, and for the row playing on the pedal.
        let fill = if row == playing {
            Some(t.accent_soft)
        } else if picked {
            Some(t.hover)
        } else if hovered {
            Some(alpha(t.hover, 0.45))
        } else {
            None
        };
        if let Some(fill) = fill {
            ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            Stroke::new(1.0, t.line_soft),
        );
        if row == playing {
            ui.painter().rect_stroke(
                rect.shrink(0.5),
                CornerRadius::ZERO,
                Stroke::new(1.0, t.accent_line),
                egui::StrokeKind::Middle,
            );
        }
        let tone = TONES[row];
        let saved = if tone.4 == 1 {
            "1 day ago".to_owned()
        } else {
            format!("{} days ago", tone.4)
        };
        let pedal = format!("{} {}", tone.1, tone.2);
        for (i, cell) in cells(rect, &shown).into_iter().enumerate() {
            let Some(cell) = cell else { continue };
            let (text, font, ink) = match i {
                0 => (tone.0, kit::regular(kit::BODY), t.text),
                1 => (pedal.as_str(), kit::regular(12.0), t.muted),
                2 => (tone.3, kit::regular(12.0), t.muted),
                3 => (saved.as_str(), kit::regular(12.0), t.muted),
                _ => (tone.5, kit::medium(kit::LABEL), t.muted),
            };
            let room = cell.width() - PADDING * 2.0;
            let x = cell.left() + PADDING;
            let galley = kit::elided(ui, text, font, ink, room);
            if i == 0 && row == playing {
                kit::paint_icon(
                    ui,
                    Icon::Volume,
                    Pos2::new(x + 6.5, cell.center().y),
                    13.0,
                    t.accent,
                );
                kit::paint_line(ui, galley, x + 20.0, cell.center().y);
            } else {
                kit::paint_line(ui, galley, x, cell.center().y);
            }
        }
    }

    if state.chosen.iter().any(|c| *c)
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        state.chosen = [false; TONES.len()];
        state.selected = None;
    }
}

fn show_selection(ui: &mut Ui, state: &mut crate::stories::State) {
    let state = &mut state.specimens.tonepush.lists;
    let t = Tokens::of(ui);
    section(ui, "Click, Ctrl or Cmd-click, Shift-click, Escape", |ui| {
        kit::column(ui, 640.0, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let width = ui.available_width();
            table(ui, state, width);
            ui.add_space(10.0);
            let count = state.chosen.iter().filter(|c| **c).count();
            let inspected = state.selected.map_or("nothing", |row| TONES[row].0);
            let line = format!(
                "{count} chosen. The inspector shows {inspected}. Late Night Wash is playing."
            );
            kit::label(ui, &line, kit::regular(12.0), t.muted);
        });
    });
}

fn show_chooser(ui: &mut Ui, state: &mut crate::stories::State) {
    let state = &mut state.specimens.tonepush.lists;
    let t = Tokens::of(ui);
    section(ui, "Right-click a header", |ui| {
        kit::column(ui, 640.0, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let width = ui.available_width();
            table(ui, state, width);
        });
    });
    section(ui, "The menu", |ui| {
        egui::Frame::new()
            .fill(t.panel)
            .stroke(Stroke::new(1.0, t.line_strong))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(4))
            .shadow(egui::epaint::Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: egui::Color32::from_black_alpha(if t.dark { 90 } else { 30 }),
            })
            .show(ui, |ui| {
                if let Some((column, on)) = column_menu(ui, &state.shown, false) {
                    state.shown[column] = on;
                }
            });
    });
}

// ---------------------------------------------------------------------------
// The fading preset list

/// One slot of the sidebar's list: slot, name, empty, edited, favourite,
/// matches the library.
type Preset = (&'static str, &'static str, bool, bool, bool, bool);

const PRESETS: [Preset; 16] = [
    ("01A", "Glass Lead", false, false, true, true),
    ("01B", "Amber Crunch", false, true, false, true),
    ("01C", "Clean Room", false, false, false, true),
    ("01D", "", true, false, false, false),
    ("02A", "Desert Fuzz", false, false, true, false),
    ("02B", "Late Night Wash", false, false, false, true),
    ("02C", "Octave Bloom", false, false, false, false),
    ("02D", "Paper Tiger", false, false, false, true),
    ("03A", "Slow Swell", false, false, false, true),
    ("03B", "Tin Roof", false, false, true, true),
    ("03C", "", true, false, false, false),
    ("03D", "Velvet Drive", false, false, false, false),
    ("04A", "Winter Pad", false, false, false, true),
    ("04B", "Yard Sale Fuzz", false, false, false, true),
    ("04C", "Zinc Chorus", false, false, false, false),
    ("04D", "", true, false, false, false),
];

/// One 26-point row of the preset list (shell.rs:167).
fn preset_row(ui: &mut Ui, preset: &Preset, selected: bool) -> Response {
    let t = Tokens::of(ui);
    let (slot, name, empty, edited, favourite, same) = *preset;
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let corner = CornerRadius::same(7);
    if selected {
        ui.painter().rect_filled(rect, corner, t.hover);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, corner, t.raised);
    }
    let y = rect.center().y;
    let slot_ink = if selected { t.text_soft } else { t.muted };
    let galley = kit::galley(ui, slot, kit::medium(kit::LABEL), slot_ink);
    kit::paint_line(ui, galley, rect.left() + 8.0, y);
    let mut right = rect.right() - 8.0;
    if same {
        kit::paint_icon(ui, Icon::Check, Pos2::new(right - 6.5, y), 13.0, t.faint);
        right -= 17.0;
    }
    if favourite {
        kit::paint_icon(ui, Icon::Star, Pos2::new(right - 6.0, y), 12.0, t.accent);
        right -= 16.0;
    }
    if edited {
        let centre = Pos2::new(right - 3.5, y);
        ui.painter().circle_filled(centre, 6.5, t.hot_soft);
        ui.painter().circle_filled(centre, 3.5, t.hot);
        right -= 11.0;
    }
    right -= 4.0;
    let (name, font, ink) = if empty {
        ("Empty", kit::regular(kit::BODY), t.faint)
    } else if selected {
        (name, kit::medium(kit::BODY), t.text)
    } else {
        (name, kit::regular(kit::BODY), t.text_soft)
    };
    let left = rect.left() + 8.0 + 27.0 + 9.0;
    let galley = kit::elided(ui, name, font, ink, right - left);
    kit::paint_line(ui, galley, left, y);
    response
}

/// The list: banks apart, scrolled, fading out at the bottom while there is
/// more; or what to do when there is nothing to show.
fn preset_list(ui: &mut Ui, id: &str, rows: &[Preset], selected: &mut usize, empty: &str) {
    let t = Tokens::of(ui);
    if rows.is_empty() {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            kit::wrapped(ui, empty, kit::regular(12.5), t.muted);
        });
        return;
    }
    let output = egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin {
                    left: 8,
                    right: 8,
                    top: 2,
                    bottom: 8,
                })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    for (i, preset) in rows.iter().enumerate() {
                        if i > 0 && i.is_multiple_of(4) {
                            ui.add_space(6.0);
                        }
                        if preset_row(ui, preset, *selected == i).clicked() {
                            *selected = i;
                        }
                    }
                });
        });
    let shown = output.inner_rect;
    let more = output.state.clamped_offset().y + shown.height() < output.content_size.y - 1.0;
    if more {
        let fade = Rect::from_min_max(Pos2::new(shown.left(), shown.bottom() - 28.0), shown.max);
        paint::gradient_rect(
            ui.painter(),
            fade,
            0.0,
            &[(0.0, alpha(t.bg, 0.0)), (1.0, t.bg)],
        );
    }
}

fn list_box(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    let t = Tokens::of(ui);
    ui.vertical(|ui| {
        kit::caption(ui, title);
        ui.add_space(6.0);
        egui::Frame::new()
            .fill(t.bg)
            .stroke(Stroke::new(1.0, t.line))
            .corner_radius(CornerRadius::same(10))
            .show(ui, |ui| {
                ui.set_width(250.0);
                ui.set_height(250.0);
                add(ui);
            });
    });
}

fn show_fade(ui: &mut Ui, state: &mut crate::stories::State) {
    let state = &mut state.specimens.tonepush.lists;
    section(ui, "More below, all of it, nothing", |ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        list_box(ui, "Scroll to the end", |ui| {
            preset_list(ui, "tonepush-fade-long", &PRESETS, &mut state.preset, "");
        });
        list_box(ui, "Fits", |ui| {
            let mut selected = state.preset.min(7);
            preset_list(ui, "tonepush-fade-short", &PRESETS[..7], &mut selected, "");
        });
        list_box(ui, "Empty", |ui| {
            let mut selected = 0;
            preset_list(
                ui,
                "tonepush-fade-empty",
                &[],
                &mut selected,
                "No presets match. Clear the search to see every slot.",
            );
        });
    });
}
