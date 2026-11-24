//! Solco's library table behaviours on a small made-up list: the row
//! selection model (ui.rs:4801, fills at ui.rs:34177), the stable row order
//! with **Sort again** (ui/row_order.rs, header at ui.rs:33872) and the
//! column presets menu (ui/column_presets.rs:778).

use std::collections::BTreeSet;

use eframe::egui::{self, Stroke};
use fastframe_ui::{Button, Icon};

use super::super::super::{Story, section};
use super::palette::{
    MenuMark, Pal, icon_at, medium, menu_panel, menu_row, menu_section, menu_separator,
    physical_pixel, scale_color,
};

pub(crate) const SELECTION: Story = Story {
    name: "Row selection",
    slug: "solco-row-selection",
    description: "Click selects one row, Ctrl or Cmd toggles, Shift extends from the anchor; the primary row has the stronger fill and an accent edge, the others a softer one, Escape clears. From Solco, ui.rs:4801 and :34177.",
    show: show_selection,
};

pub(crate) const STABLE: Story = Story {
    name: "Stable row order",
    slug: "solco-stable-order",
    description: "A sorted list keeps the order it showed while readings change, new rows land beside their neighbours, and the sorted header offers Sort again instead of reordering under the user. From Solco, ui/row_order.rs:23 and ui.rs:33872.",
    show: show_stable,
};

pub(crate) const PRESETS: Story = Story {
    name: "Column presets",
    slug: "solco-column-presets",
    description: "The columns menu: built-in and saved layouts checked when they match, then Update, Save as new with name checks, Rename, Reset or Delete, and the column toggles. From Solco, ui/column_presets.rs:778.",
    show: show_presets,
};

#[derive(Clone, Copy)]
struct Track {
    id: usize,
    title: &'static str,
    artist: &'static str,
    bpm: f32,
    energy: f64,
}

const TRACKS: [Track; 10] = [
    Track {
        id: 0,
        title: "Lantern Season",
        artist: "Ivo Marchetti",
        bpm: 124.0,
        energy: 72.0,
    },
    Track {
        id: 1,
        title: "Paper Harbour",
        artist: "Noor & the Tides",
        bpm: 122.0,
        energy: 58.0,
    },
    Track {
        id: 2,
        title: "Slow Engine",
        artist: "Delphine Arcos",
        bpm: 118.0,
        energy: 41.0,
    },
    Track {
        id: 3,
        title: "Glass Orchard",
        artist: "Kofi Brandt",
        bpm: 126.0,
        energy: 83.0,
    },
    Track {
        id: 4,
        title: "Night Ferry",
        artist: "Mila Sorensen",
        bpm: 120.0,
        energy: 64.0,
    },
    Track {
        id: 5,
        title: "Static Bloom",
        artist: "Theo Vance",
        bpm: 128.0,
        energy: 90.0,
    },
    Track {
        id: 6,
        title: "Copper Rain",
        artist: "Ada Lindqvist",
        bpm: 121.0,
        energy: 47.0,
    },
    Track {
        id: 7,
        title: "Low Tide Disco",
        artist: "Ruben Okafor",
        bpm: 123.0,
        energy: 69.0,
    },
    Track {
        id: 8,
        title: "Velvet Signal",
        artist: "June Halvorsen",
        bpm: 125.0,
        energy: 77.0,
    },
    Track {
        id: 9,
        title: "Orbit Café",
        artist: "Sami Rahal",
        bpm: 119.0,
        energy: 52.0,
    },
];

const EXTRA: [Track; 3] = [
    Track {
        id: 10,
        title: "Harbour Lights",
        artist: "Lea Moreau",
        bpm: 124.0,
        energy: 66.0,
    },
    Track {
        id: 11,
        title: "Sundial",
        artist: "Pavel Duda",
        bpm: 117.0,
        energy: 38.0,
    },
    Track {
        id: 12,
        title: "Morning Static",
        artist: "Iris Tanaka",
        bpm: 127.0,
        energy: 86.0,
    },
];

const ROW_HEIGHT: f32 = 26.0;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Column {
    Title,
    Artist,
    Bpm,
    Key,
    Energy,
    Drive,
    Style,
    Genre,
    Album,
    Comment,
    Rating,
    Lufs,
    Gain,
    Analysis,
}

impl Column {
    const ALL: [Self; 14] = [
        Self::Title,
        Self::Artist,
        Self::Bpm,
        Self::Key,
        Self::Energy,
        Self::Drive,
        Self::Style,
        Self::Genre,
        Self::Album,
        Self::Comment,
        Self::Rating,
        Self::Lufs,
        Self::Gain,
        Self::Analysis,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Bpm => "BPM",
            Self::Key => "Key",
            Self::Energy => "Energy",
            Self::Drive => "Drive",
            Self::Style => "Style",
            Self::Genre => "Genre",
            Self::Album => "Album",
            Self::Comment => "Comment",
            Self::Rating => "Rating",
            Self::Lufs => "LUFS",
            Self::Gain => "Gain",
            Self::Analysis => "Analysis",
        }
    }
}

const CHARACTER: &[Column] = &[
    Column::Title,
    Column::Bpm,
    Column::Key,
    Column::Energy,
    Column::Drive,
    Column::Style,
];
const DETAILS: &[Column] = &[
    Column::Title,
    Column::Artist,
    Column::Album,
    Column::Genre,
    Column::Comment,
    Column::Rating,
];
const LEVELS: &[Column] = &[
    Column::Title,
    Column::Bpm,
    Column::Lufs,
    Column::Gain,
    Column::Analysis,
];
const BUILTINS: [(&str, &str, &[Column]); 3] = [
    ("Character", "Feel, style, energy, dance", CHARACTER),
    ("Details", "Artist, album, genre, comment", DETAILS),
    ("Levels", "Loudness, gain, analysis", LEVELS),
];

const MAX_PRESET_NAME: usize = 32;

pub(crate) struct State {
    selected: BTreeSet<usize>,
    anchor: Option<usize>,
    primary: Option<usize>,
    /// The stable list: every track's readings now, and the order shown.
    readings: Vec<Track>,
    shown: Vec<usize>,
    stale: bool,
    added: usize,
    changes: u32,
    /// The columns showing, the saved presets and the one being named.
    columns: Vec<Column>,
    saved: Vec<(String, Vec<Column>)>,
    naming: Option<(Option<String>, String, bool)>,
    /// The saved preset the columns were last set from.
    chosen: Option<usize>,
}

impl Default for State {
    fn default() -> Self {
        let readings = TRACKS.to_vec();
        let shown = sorted(&readings);
        Self {
            selected: BTreeSet::from([2, 3, 4, 7]),
            anchor: Some(2),
            primary: Some(4),
            readings,
            shown,
            stale: false,
            added: 0,
            changes: 0,
            columns: vec![
                Column::Title,
                Column::Bpm,
                Column::Key,
                Column::Energy,
                Column::Style,
                Column::Rating,
            ],
            saved: vec![(
                "Warm-up".to_owned(),
                vec![Column::Title, Column::Artist, Column::Bpm, Column::Energy],
            )],
            naming: None,
            chosen: Some(0),
        }
    }
}

/// Ids by energy, highest first: the list's sort.
fn sorted(tracks: &[Track]) -> Vec<usize> {
    let mut order = tracks.to_vec();
    order.sort_by(|a, b| b.energy.total_cmp(&a.energy).then(a.id.cmp(&b.id)));
    order.into_iter().map(|track| track.id).collect()
}

/// `fresh`'s rows in `shown`'s order: kept rows keep their places, rows only
/// in `fresh` follow the row `fresh` puts before them (row_order.rs:128).
fn merge_into_shown(shown: &[usize], fresh: &[usize]) -> Vec<usize> {
    let kept = shown
        .iter()
        .copied()
        .filter(|id| fresh.contains(id))
        .collect::<Vec<_>>();
    let mut leading = Vec::new();
    let mut after = vec![Vec::new(); kept.len()];
    let mut anchor = None;
    for id in fresh {
        if let Some(index) = kept.iter().position(|kept| kept == id) {
            anchor = Some(index);
        } else {
            match anchor {
                Some(index) => after[index].push(*id),
                None => leading.push(*id),
            }
        }
    }
    let mut merged = leading;
    for (index, id) in kept.iter().enumerate() {
        merged.push(*id);
        merged.extend(after[index].iter().copied());
    }
    merged
}

/// Click, Ctrl or Cmd, Shift (ui.rs:4801).
fn update_selection(state: &mut State, row: usize, command: bool, shift: bool) {
    let (selected, anchor, primary) = (&mut state.selected, &mut state.anchor, &mut state.primary);
    if shift {
        let from = anchor.or(*primary).unwrap_or(row);
        if !command {
            selected.clear();
        }
        selected.extend(from.min(row)..=from.max(row));
        *anchor = Some(from);
        *primary = Some(row);
    } else if command {
        if selected.remove(&row) {
            if *primary == Some(row) {
                *primary = selected
                    .range(..row)
                    .next_back()
                    .or_else(|| selected.range(row..).next())
                    .copied();
                if *anchor == Some(row) {
                    *anchor = *primary;
                }
            }
        } else {
            selected.insert(row);
            *anchor = Some(row);
            *primary = Some(row);
        }
    } else {
        selected.clear();
        selected.insert(row);
        *anchor = Some(row);
        *primary = Some(row);
    }
}

/// A header cell (ui.rs:33872): quiet label, the sorted one bright with its
/// chevron, numbers right-aligned, hairlines above and below. Returns
/// whether **Sort again** was clicked.
fn header_cell(
    ui: &mut egui::Ui,
    pal: &Pal,
    rect: egui::Rect,
    label: &str,
    right: bool,
    sorted: bool,
    stale: bool,
) -> bool {
    let response = ui.interact(
        rect,
        ui.scope_id().with(("solco-header", label)),
        egui::Sense::click(),
    );
    if response.hovered() {
        ui.painter().rect_filled(rect, 0.0, pal.hover);
    }
    let color = if sorted { pal.text } else { pal.dim };
    let chevron = if sorted { 12.0 } else { 0.0 } + if stale { 20.0 } else { 0.0 };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), medium(11.5), color);
    let left = if right {
        rect.right() - 8.0 - galley.size().x - chevron
    } else {
        rect.left() + 8.0
    };
    let label_rect = egui::Rect::from_min_size(
        egui::pos2(left, rect.center().y - galley.size().y / 2.0),
        galley.size(),
    );
    ui.painter().galley(label_rect.min, galley, color);
    let mut clicked = false;
    if sorted {
        let center = egui::pos2(label_rect.right() + 7.0, rect.center().y);
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(center.x, center.y + 2.5),
                egui::pos2(center.x - 3.5, center.y - 2.0),
                egui::pos2(center.x + 3.5, center.y - 2.0),
            ],
            pal.text,
            Stroke::NONE,
        ));
        if stale {
            let icon = egui::Rect::from_center_size(
                egui::pos2((center.x + 14.0).min(rect.right() - 9.0), rect.center().y),
                egui::vec2(13.0, 13.0),
            );
            let hovered = response
                .hover_pos()
                .is_some_and(|pointer| icon.expand(3.0).contains(pointer));
            if hovered {
                ui.painter().circle_filled(icon.center(), 9.0, pal.active);
            }
            Icon::RefreshCw.paint(ui.painter(), icon, pal.accent);
            if hovered {
                clicked = response.clicked();
                response.on_hover_text(
                    "Sort again\nSome readings changed since this list was sorted. The list keeps its order while you work.",
                );
            }
        }
    }
    let pixel = physical_pixel(ui.ctx());
    for y in [rect.top(), rect.bottom()] {
        ui.painter().line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(pixel, pal.line_soft),
        );
    }
    clicked
}

/// Column x positions for the small table: title, artist, BPM, energy.
fn table_columns(rect: egui::Rect) -> [(f32, f32); 4] {
    let left = rect.left();
    let right = rect.right();
    [
        (left, left + 180.0),
        (left + 180.0, right - 150.0),
        (right - 150.0, right - 75.0),
        (right - 75.0, right),
    ]
}

/// Draws one track row's cells.
fn track_cells(ui: &egui::Ui, pal: &Pal, row: egui::Rect, track: &Track) {
    let columns = table_columns(row);
    let painter = ui.painter_at(row);
    let y = row.center().y;
    painter.text(
        egui::pos2(columns[0].0 + 8.0, y),
        egui::Align2::LEFT_CENTER,
        track.title,
        egui::FontId::proportional(13.0),
        pal.text,
    );
    painter.text(
        egui::pos2(columns[1].0 + 8.0, y),
        egui::Align2::LEFT_CENTER,
        track.artist,
        egui::FontId::proportional(13.0),
        pal.secondary,
    );
    painter.text(
        egui::pos2(columns[2].1 - 8.0, y),
        egui::Align2::RIGHT_CENTER,
        format!("{:.0}", track.bpm),
        egui::FontId::proportional(13.0),
        pal.text,
    );
    painter.text(
        egui::pos2(columns[3].1 - 8.0, y),
        egui::Align2::RIGHT_CENTER,
        format!("{:.0}", track.energy),
        egui::FontId::proportional(13.0),
        scale_color(track.energy),
    );
}

fn table_header(ui: &mut egui::Ui, pal: &Pal, width: f32, sorted: bool, stale: bool) -> bool {
    let (header, _) = ui.allocate_exact_size(egui::vec2(width, 24.0), egui::Sense::hover());
    let columns = table_columns(header);
    let mut again = false;
    for (index, (label, right)) in [
        ("Title", false),
        ("Artist", false),
        ("BPM", true),
        ("Energy", true),
    ]
    .into_iter()
    .enumerate()
    {
        let rect =
            egui::Rect::from_x_y_ranges(columns[index].0..=columns[index].1, header.y_range());
        again |= header_cell(
            ui,
            pal,
            rect,
            label,
            right,
            sorted && index == 3,
            stale && index == 3,
        );
    }
    again
}

fn show_selection(ui: &mut egui::Ui, all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    let state = &mut all.specimens.solco.lists;
    section(
        ui,
        "Click, Ctrl or Cmd click, Shift click; Escape clears",
        |ui| {
            ui.vertical(|ui| {
                let width = ui.available_width().min(620.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                table_header(ui, &pal, width, false, false);
                for (row, track) in TRACKS.iter().enumerate() {
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), egui::Sense::click());
                    let primary = state.primary == Some(row);
                    let fill = if primary {
                        Some(pal.selection)
                    } else if state.selected.contains(&row) {
                        Some(pal.selection_soft)
                    } else if response.hovered() {
                        Some(pal.hover)
                    } else if row % 2 == 1 {
                        Some(pal.stripe())
                    } else {
                        None
                    };
                    if let Some(fill) = fill {
                        ui.painter().rect_filled(rect, 0.0, fill);
                    }
                    if primary {
                        ui.painter().rect_filled(
                            egui::Rect::from_min_max(
                                rect.left_top(),
                                egui::pos2(rect.left() + 3.0, rect.bottom()),
                            ),
                            0.0,
                            pal.accent,
                        );
                    }
                    track_cells(ui, &pal, rect, track);
                    if response.clicked() {
                        let modifiers = ui.input(|input| input.modifiers);
                        update_selection(state, row, modifiers.command, modifiers.shift);
                    }
                }
                if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                    state.selected.clear();
                    state.primary = None;
                    state.anchor = None;
                }
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{} selected, primary row {}",
                        state.selected.len(),
                        state
                            .primary
                            .map_or("none".to_owned(), |row| (row + 1).to_string())
                    ))
                    .size(12.0)
                    .color(pal.dim),
                );
            });
        },
    );
}

fn show_stable(ui: &mut egui::Ui, all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    let state = &mut all.specimens.solco.lists;
    section(
        ui,
        "Sorted by Energy: change readings, add a track, then Sort again",
        |ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    if ui.add(Button::new("Readings change")).clicked() {
                        // Analysis finishes for three tracks and moves their energy.
                        state.changes += 1;
                        let count = state.readings.len();
                        for step in 0..3 {
                            let index = (state.changes as usize * 7 + step * 3) % count;
                            let delta = if (state.changes + step as u32).is_multiple_of(2) {
                                31.0
                            } else {
                                -27.0
                            };
                            let track = &mut state.readings[index];
                            track.energy = (track.energy + delta).clamp(5.0, 98.0);
                        }
                        let fresh = sorted(&state.readings);
                        state.shown = merge_into_shown(&state.shown, &fresh);
                        state.stale = state.shown != fresh;
                    }
                    let can_add = state.added < EXTRA.len();
                    if ui
                        .add(Button::new("A scan adds a track").disabled(!can_add))
                        .clicked()
                        && can_add
                    {
                        state.readings.push(EXTRA[state.added]);
                        state.added += 1;
                        let fresh = sorted(&state.readings);
                        state.shown = merge_into_shown(&state.shown, &fresh);
                        state.stale = state.shown != fresh;
                    }
                    if ui.add(Button::ghost("Start over")).clicked() {
                        let fresh = State::default();
                        state.readings = fresh.readings;
                        state.shown = fresh.shown;
                        state.stale = false;
                        state.added = 0;
                        state.changes = 0;
                    }
                });
                ui.add_space(8.0);
                let width = ui.available_width().min(620.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                if table_header(ui, &pal, width, true, state.stale) {
                    state.shown = sorted(&state.readings);
                    state.stale = false;
                }
                for (row, id) in state.shown.iter().enumerate() {
                    let Some(track) = state.readings.iter().find(|track| track.id == *id) else {
                        continue;
                    };
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), egui::Sense::hover());
                    if response.hovered() {
                        ui.painter().rect_filled(rect, 0.0, pal.hover);
                    } else if row % 2 == 1 {
                        ui.painter().rect_filled(rect, 0.0, pal.stripe());
                    }
                    track_cells(ui, &pal, rect, track);
                }
            });
        },
    );
}

/// The columns showing in `columns`, the built-in or saved preset they
/// match, by index into [`BUILTINS`] then `saved`.
fn matching(state: &State) -> Option<usize> {
    BUILTINS
        .iter()
        .map(|(_, _, columns)| *columns)
        .chain(state.saved.iter().map(|(_, columns)| columns.as_slice()))
        .position(|columns| columns == state.columns.as_slice())
}

/// Why a name can't be used, if it can't (column_presets.rs:400).
fn name_problem(
    saved: &[(String, Vec<Column>)],
    name: &str,
    renaming: Option<&str>,
) -> Option<&'static str> {
    let name = name.trim();
    if name.is_empty() {
        return Some("Name the preset first.");
    }
    if name.chars().count() > MAX_PRESET_NAME {
        return Some("Use 32 characters or fewer.");
    }
    let taken = BUILTINS
        .iter()
        .any(|(label, _, _)| label.eq_ignore_ascii_case(name))
        || saved.iter().any(|(saved, _)| {
            saved.eq_ignore_ascii_case(name)
                && renaming.is_none_or(|current| !saved.eq_ignore_ascii_case(current))
        });
    taken.then_some("A preset already has this name.")
}

/// What a saved preset shows, in a few words (column_presets.rs:295).
fn summary(columns: &[Column]) -> String {
    let named = columns
        .iter()
        .filter(|column| **column != Column::Title)
        .collect::<Vec<_>>();
    if named.is_empty() {
        return "Title only".to_owned();
    }
    let words = named
        .iter()
        .take(3)
        .enumerate()
        .map(|(index, column)| {
            let label = column.label();
            if index == 0 || label.chars().all(|c| c.is_ascii_uppercase()) {
                label.to_owned()
            } else {
                label.to_lowercase()
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    match named.len() {
        0..=3 => words,
        count => format!("{words} +{}", count - 3),
    }
}

/// The name field in place of a row: Enter saves, Escape stops. Returns
/// (commit, cancel).
fn name_editor_row(
    ui: &mut egui::Ui,
    pal: &Pal,
    renaming: bool,
    name: &mut String,
    focus: &mut bool,
    problem: Option<&str>,
) -> (bool, bool) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), super::palette::MENU_ROW_HEIGHT),
        egui::Sense::hover(),
    );
    icon_at(
        ui,
        if renaming { Icon::Pencil } else { Icon::Plus },
        egui::pos2(rect.left() + 18.0, rect.center().y),
        15.0,
        pal.secondary,
    );
    let field = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 36.0, rect.top() + 3.0),
        egui::pos2(rect.right() - 6.0, rect.bottom() - 3.0),
    );
    let mut field_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(field)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let mut output = egui::TextEdit::singleline(name)
        .id(ui.make_persistent_id(("solco-preset-name", renaming)))
        .hint_text("Preset name")
        .char_limit(MAX_PRESET_NAME + 8)
        .desired_width(f32::INFINITY)
        .font(egui::FontId::proportional(13.0))
        .text_color(pal.text)
        .align(egui::Align2::LEFT_CENTER)
        .frame(
            egui::Frame::new()
                .fill(pal.background)
                .stroke(Stroke::new(1.0, pal.accent))
                .corner_radius(3.0)
                .inner_margin(egui::Margin::symmetric(6, 2)),
        )
        .show(&mut field_ui);
    if *focus {
        output.response.request_focus();
        if renaming {
            let selection = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(name.chars().count()),
            );
            output.state.cursor.set_char_range(Some(selection));
            output.state.store(ui.ctx(), output.response.id);
        }
        *focus = false;
    }
    let (enter, escape) = ui.input(|input| {
        (
            input.key_pressed(egui::Key::Enter),
            input.key_pressed(egui::Key::Escape),
        )
    });
    let focused = output.response.has_focus() || output.response.lost_focus();
    if let Some(problem) = problem.filter(|problem| *problem != "Name the preset first.") {
        let (note, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 18.0), egui::Sense::hover());
        ui.painter().text(
            egui::pos2(note.left() + 36.0, note.center().y),
            egui::Align2::LEFT_CENTER,
            problem,
            egui::FontId::proportional(11.5),
            pal.dim,
        );
    }
    (focused && enter && problem.is_none(), escape)
}

fn presets_menu(ui: &mut egui::Ui, pal: &Pal, state: &mut State) {
    menu_section(ui, pal, "Column presets");
    let matched = matching(state);
    let mut apply = None;
    for (index, (label, hint, columns)) in BUILTINS.iter().enumerate() {
        if menu_row(
            ui,
            pal,
            MenuMark::Check(matched == Some(index)),
            label,
            Some(hint),
            false,
        )
        .clicked()
        {
            apply = Some((columns.to_vec(), None));
        }
    }
    let mut rename_done = None;
    for (index, (name, columns)) in state.saved.iter().enumerate() {
        let renaming_this = state
            .naming
            .as_ref()
            .is_some_and(|(renaming, _, _)| renaming.as_deref() == Some(name.as_str()));
        if renaming_this {
            let (_, new_name, focus) = state.naming.as_mut().expect("renaming");
            let mut new_name_copy = std::mem::take(new_name);
            let problem = name_problem(&state.saved, &new_name_copy, Some(name));
            let (commit, cancel) =
                name_editor_row(ui, pal, true, &mut new_name_copy, focus, problem);
            if commit {
                rename_done = Some((index, new_name_copy.trim().to_owned()));
            } else if cancel {
                rename_done = Some((index, name.clone()));
            } else if let Some((_, slot, _)) = state.naming.as_mut() {
                *slot = new_name_copy;
            }
            continue;
        }
        if menu_row(
            ui,
            pal,
            MenuMark::Check(matched == Some(BUILTINS.len() + index)),
            name,
            Some(&summary(columns)),
            false,
        )
        .clicked()
        {
            apply = Some((columns.clone(), Some(index)));
        }
    }
    if let Some((index, name)) = rename_done {
        state.saved[index].0 = name;
        state.naming = None;
    }
    if let Some((columns, chosen)) = apply {
        state.columns = columns;
        state.chosen = chosen;
        state.naming = None;
        return;
    }
    menu_separator(ui, pal);
    match matched {
        None => {
            if let Some(index) = state.chosen
                && let Some((name, _)) = state.saved.get(index)
                && menu_row(
                    ui,
                    pal,
                    MenuMark::Icon(Icon::RefreshCw),
                    &format!("Update {name}"),
                    None,
                    false,
                )
                .on_hover_text(format!("Save the columns showing as {name}"))
                .clicked()
            {
                state.saved[index].1 = state.columns.clone();
                state.naming = None;
                return;
            }
            let naming_new = state
                .naming
                .as_ref()
                .is_some_and(|(renaming, _, _)| renaming.is_none());
            if naming_new {
                let problem = name_problem(
                    &state.saved,
                    &state.naming.as_ref().expect("naming").1,
                    None,
                );
                let (_, name, focus) = state.naming.as_mut().expect("naming");
                let (commit, cancel) = name_editor_row(ui, pal, false, name, focus, problem);
                if commit {
                    let name = name.trim().to_owned();
                    state.saved.push((name, state.columns.clone()));
                    state.chosen = Some(state.saved.len() - 1);
                    state.naming = None;
                } else if cancel {
                    state.naming = None;
                }
            } else if menu_row(
                ui,
                pal,
                MenuMark::Icon(Icon::Plus),
                "Save as new preset…",
                None,
                false,
            )
            .on_hover_text("Keep the columns showing as a preset of your own")
            .clicked()
            {
                state.naming = Some((None, String::new(), true));
            }
        }
        Some(index) if index >= BUILTINS.len() && state.naming.is_none() => {
            let name = state.saved[index - BUILTINS.len()].0.clone();
            if menu_row(
                ui,
                pal,
                MenuMark::Icon(Icon::Pencil),
                &format!("Rename {name}…"),
                None,
                false,
            )
            .clicked()
            {
                state.naming = Some((Some(name.clone()), name.clone(), true));
            }
            menu_separator(ui, pal);
            if menu_row(
                ui,
                pal,
                MenuMark::Icon(Icon::Trash),
                &format!("Delete {name}"),
                None,
                true,
            )
            .clicked()
            {
                state.saved.remove(index - BUILTINS.len());
                state.chosen = None;
            }
        }
        Some(_) => {}
    }
    menu_section(ui, pal, "Columns");
    for column in Column::ALL {
        let on = state.columns.contains(&column);
        let response = ui.add_enabled_ui(column != Column::Title, |ui| {
            menu_row(ui, pal, MenuMark::Check(on), column.label(), None, false)
        });
        if response.inner.clicked() {
            if on {
                state.columns.retain(|shown| *shown != column);
            } else {
                state.columns.push(column);
                state.columns.sort();
            }
        }
    }
}

fn show_presets(ui: &mut egui::Ui, all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    let state = &mut all.specimens.solco.lists;
    section(
        ui,
        "The columns menu, open; the header shows the columns it sets",
        |ui| {
            ui.vertical(|ui| {
                let (header, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width().min(620.0), 24.0),
                    egui::Sense::hover(),
                );
                let width = header.width() / state.columns.len().max(1) as f32;
                for (index, column) in state.columns.iter().enumerate() {
                    let rect = egui::Rect::from_x_y_ranges(
                        header.left() + index as f32 * width
                            ..=header.left() + (index + 1) as f32 * width,
                        header.y_range(),
                    );
                    header_cell(ui, &pal, rect, column.label(), false, false, false);
                }
                ui.add_space(10.0);
                menu_panel(ui, &pal, 300.0, |ui| presets_menu(ui, &pal, state));
            });
        },
    );
}
