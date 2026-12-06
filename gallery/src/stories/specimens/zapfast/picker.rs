//! The emoji picker: search, category tabs that follow the scroll, a
//! virtualised grid with headers, and arrow keys from the search field.

use eframe::egui;
use egui::{Align, Align2, Key, Layout, Sense, Stroke, Vec2, pos2, vec2};

use super::{Palette, medium, regular, semibold, text};
use crate::stories::{State as Gallery, Story, section};

pub(super) const EMOJI_PICKER: Story = Story {
    name: "Emoji picker",
    slug: "zapfast-emoji-picker",
    description: "A searchable emoji grid: category tabs that jump to a group and light the one in view, headers in a virtualised grid of whole columns, and arrow keys and Enter from the search field. From ZapFast, ui/picker.rs:647 and :574.",
    show: show_emoji_picker,
};

/// What the picker keeps between frames.
#[derive(Default)]
pub(super) struct State {
    search: String,
    selected: usize,
    jump: Option<&'static str>,
    picked: Vec<&'static str>,
    /// The grid's rows for the current query and column count.
    rows: Vec<Row>,
    built_for: Option<(String, usize)>,
}

enum Row {
    Header(&'static str),
    Emoji {
        first: usize,
        values: Vec<&'static str>,
    },
}

const WIDTH: f32 = 420.0;
const HEIGHT: f32 = 400.0;
const CELL: f32 = 40.0;

/// Groups of made-up size: a tab glyph, a name, and (emoji, words) pairs.
/// An emoji and the words it is found by.
type Named = (&'static str, &'static str);

const GROUPS: [(&str, &str, &[Named]); 5] = [
    (
        "😀",
        "Smileys",
        &[
            ("😀", "grinning face"),
            ("😃", "smiley"),
            ("😄", "smile"),
            ("😁", "grin"),
            ("😆", "laughing"),
            ("😅", "sweat smile"),
            ("😂", "joy tears"),
            ("🙂", "slightly smiling"),
            ("😉", "wink"),
            ("😊", "blush"),
            ("😍", "heart eyes"),
            ("😘", "kiss"),
            ("😎", "sunglasses cool"),
            ("🤔", "thinking"),
            ("😴", "sleeping"),
            ("😢", "cry"),
            ("😡", "angry"),
            ("😮", "open mouth surprise"),
        ],
    ),
    (
        "🐶",
        "Animals & Nature",
        &[
            ("🐶", "dog"),
            ("🐱", "cat"),
            ("🐭", "mouse"),
            ("🐰", "rabbit"),
            ("🦊", "fox"),
            ("🐻", "bear"),
            ("🐼", "panda"),
            ("🐨", "koala"),
            ("🐯", "tiger"),
            ("🦁", "lion"),
            ("🐮", "cow"),
            ("🐷", "pig"),
            ("🐸", "frog"),
            ("🐙", "octopus"),
            ("🦀", "crab"),
            ("🌲", "evergreen tree"),
            ("🌻", "sunflower"),
            ("🌙", "moon"),
        ],
    ),
    (
        "🍎",
        "Food & Drink",
        &[
            ("🍎", "red apple"),
            ("🍐", "pear"),
            ("🍊", "orange tangerine"),
            ("🍋", "lemon"),
            ("🍌", "banana"),
            ("🍉", "watermelon"),
            ("🍇", "grapes"),
            ("🍓", "strawberry"),
            ("🍒", "cherries"),
            ("🍑", "peach"),
            ("🍞", "bread"),
            ("🧀", "cheese"),
            ("🍕", "pizza"),
            ("🍔", "burger"),
            ("☕", "coffee hot"),
            ("🍵", "tea"),
        ],
    ),
    (
        "🚗",
        "Travel & Places",
        &[
            ("🚗", "car"),
            ("🚕", "taxi"),
            ("🚌", "bus"),
            ("🚆", "train"),
            ("🚲", "bicycle"),
            ("✈", "airplane"),
            ("🚀", "rocket"),
            ("⛵", "sailboat"),
            ("🏠", "house"),
            ("🏔", "snow mountain"),
            ("🏕", "camping tent"),
            ("🌋", "volcano"),
        ],
    ),
    (
        "⚽",
        "Activities",
        &[
            ("⚽", "soccer ball football"),
            ("🏀", "basketball"),
            ("🎾", "tennis"),
            ("🎳", "bowling"),
            ("🎯", "dart target"),
            ("🎲", "die game"),
            ("🎸", "guitar"),
            ("🎹", "piano keyboard"),
            ("🎨", "art palette"),
            ("🎉", "party popper tada"),
            ("🎁", "gift present"),
            ("🏆", "trophy"),
        ],
    ),
];

/// The grid's rows: every group under its header, or the matches alone.
fn build_rows(query: &str, columns: usize, rows: &mut Vec<Row>) {
    rows.clear();
    let query = query.trim().to_lowercase();
    let mut first = 0;
    let mut push = |rows: &mut Vec<Row>, values: Vec<&'static str>| {
        for chunk in values.chunks(columns) {
            rows.push(Row::Emoji {
                first,
                values: chunk.to_vec(),
            });
            first += chunk.len();
        }
    };
    if query.is_empty() {
        for (_, label, emoji) in GROUPS {
            rows.push(Row::Header(label));
            push(rows, emoji.iter().map(|(emoji, _)| *emoji).collect());
        }
    } else {
        let found = GROUPS
            .iter()
            .flat_map(|(_, _, emoji)| emoji.iter())
            .filter(|(_, words)| words.contains(query.as_str()))
            .map(|(emoji, _)| *emoji)
            .collect();
        push(rows, found);
    }
}

fn move_selection(selected: usize, count: usize, columns: usize, key: Key) -> usize {
    if count == 0 {
        return 0;
    }
    let selected = selected.min(count - 1);
    match key {
        Key::ArrowLeft => selected.saturating_sub(1),
        Key::ArrowRight => (selected + 1).min(count - 1),
        Key::ArrowUp if selected >= columns => selected - columns,
        Key::ArrowDown if selected + columns < count => selected + columns,
        _ => selected,
    }
}

fn show_emoji_picker(ui: &mut egui::Ui, state: &mut Gallery) {
    let state = &mut state.specimens.zapfast.picker;
    let palette = Palette::of(ui);
    section(ui, "Search, tabs, arrows and Enter", |ui| {
        ui.vertical(|ui| {
            egui::Frame::new()
                .fill(palette.overlay)
                .stroke(Stroke::new(1.0, palette.outline))
                .corner_radius(super::RADIUS)
                .inner_margin(10)
                .shadow(palette.float_shadow())
                .show(ui, |ui| {
                    ui.set_width(WIDTH - 20.0);
                    ui.set_height(HEIGHT - 20.0);
                    picker(ui, &palette, state);
                });
            ui.add_space(8.0);
            text(
                ui,
                if state.picked.is_empty() {
                    "Pick an emoji".to_owned()
                } else {
                    format!("Picked: {}", state.picked.concat())
                },
                regular(14.0),
                palette.secondary,
            );
        });
    });
}

fn picker(ui: &mut egui::Ui, palette: &Palette, state: &mut State) {
    let search_id = egui::Id::unique("zapfast-emoji-search");
    let search_active = ui.memory(|memory| memory.has_focus(search_id));
    let take = |ui: &mut egui::Ui, key: Key| {
        ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key))
    };
    let movement = if search_active {
        [
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::ArrowUp,
            Key::ArrowDown,
        ]
        .into_iter()
        .find(|key| take(ui, *key))
    } else {
        None
    };
    let submit = search_active && take(ui, Key::Enter);
    // The search field takes the arrows only after the grid has.
    let query_changed = ui
        .add(
            egui::TextEdit::singleline(&mut state.search)
                .id(search_id)
                .hint_text("Search emoji")
                .desired_width(f32::INFINITY),
        )
        .changed();
    if query_changed {
        state.selected = 0;
    }
    ui.add_space(6.0);
    category_tabs(ui, palette, state);
    ui.add_space(4.0);
    let width = ui.available_width() - 6.0;
    let columns = ((width / CELL).floor() as usize).max(1);
    let cell = width / columns as f32;
    if state
        .built_for
        .as_ref()
        .is_none_or(|(query, built)| *query != state.search || *built != columns)
    {
        build_rows(&state.search, columns, &mut state.rows);
        state.built_for = Some((state.search.clone(), columns));
    }
    let count: usize = state
        .rows
        .iter()
        .map(|row| match row {
            Row::Header(_) => 0,
            Row::Emoji { values, .. } => values.len(),
        })
        .sum();
    state.selected = match movement {
        Some(key) => move_selection(state.selected, count, columns, key),
        None => state.selected.min(count.saturating_sub(1)),
    };
    if submit
        && count > 0
        && let Some(emoji) = state
            .rows
            .iter()
            .filter_map(|row| match row {
                Row::Header(_) => None,
                Row::Emoji { values, .. } => Some(values.as_slice()),
            })
            .flatten()
            .nth(state.selected)
    {
        state.picked.push(emoji);
    }
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let scroll_salt = "zapfast-emoji-grid";
    let scroll_id = ui.make_persistent_id(scroll_salt);
    let mut grid = egui::ScrollArea::vertical()
        .id_salt(scroll_salt)
        .auto_shrink([false, false]);
    if let Some(label) = state.jump.take()
        && let Some(row) = state
            .rows
            .iter()
            .position(|row| matches!(row, Row::Header(found) if *found == label))
    {
        grid = grid.vertical_scroll_offset(row as f32 * CELL);
    } else if query_changed {
        grid = grid.vertical_scroll_offset(0.0);
    } else if movement.is_some()
        && let Some(row) = state.rows.iter().position(|row| match row {
            Row::Header(_) => false,
            Row::Emoji { first, values } => {
                (*first..*first + values.len()).contains(&state.selected)
            }
        })
    {
        let current = egui::scroll_area::State::load(ui.ctx(), scroll_id)
            .map_or(0.0, |scroll| scroll.clamped_offset().y);
        let visible = ui.available_height();
        let top = row as f32 * CELL;
        let bottom = top + CELL;
        let target = if top < current {
            top
        } else if bottom > current + visible {
            bottom - visible
        } else {
            current
        };
        grid = grid.vertical_scroll_offset(target.max(0.0));
    }
    let selected = state.selected;
    let mut picked = None;
    grid.show_rows(ui, CELL, state.rows.len(), |ui, range| {
        for row in &state.rows[range] {
            match row {
                Row::Header(label) => {
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), CELL), Sense::hover());
                    ui.painter().text(
                        pos2(rect.left() + 4.0, rect.bottom() - 8.0),
                        Align2::LEFT_BOTTOM,
                        *label,
                        semibold(12.5),
                        palette.secondary,
                    );
                }
                Row::Emoji { first, values } => {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        for (offset, emoji) in values.iter().enumerate() {
                            let chosen = *first + offset == selected;
                            let (rect, response) =
                                ui.allocate_exact_size(vec2(cell, CELL), Sense::click());
                            if ui.is_rect_visible(rect) {
                                if chosen {
                                    ui.painter().rect_filled(
                                        rect.shrink(2.0),
                                        6.0,
                                        palette.accent.gamma_multiply(0.22),
                                    );
                                    ui.painter().rect_stroke(
                                        rect.shrink(2.0),
                                        6.0,
                                        Stroke::new(1.0, palette.accent),
                                        egui::StrokeKind::Inside,
                                    );
                                } else if response.hovered() {
                                    ui.painter().rect_filled(
                                        rect.shrink(2.0),
                                        6.0,
                                        palette.surface_hover,
                                    );
                                }
                                ui.painter().text(
                                    rect.center(),
                                    Align2::CENTER_CENTER,
                                    *emoji,
                                    regular(24.0),
                                    palette.text,
                                );
                            }
                            if response
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                picked = Some((*first + offset, *emoji));
                            }
                        }
                    });
                }
            }
        }
    });
    if let Some((index, emoji)) = picked {
        state.selected = index;
        state.picked.push(emoji);
    }
    if state.rows.is_empty() {
        text(ui, "No emoji found", medium(13.0), palette.secondary);
    }
    // Which group's header is at the top of the grid, for the tabs.
    let offset = egui::scroll_area::State::load(ui.ctx(), scroll_id)
        .map_or(0.0, |scroll| scroll.clamped_offset().y);
    let index = (offset / CELL).floor() as usize;
    let visible = state
        .rows
        .iter()
        .take(index.saturating_add(1).min(state.rows.len()))
        .rev()
        .find_map(|row| match row {
            Row::Header(label) => Some(*label),
            Row::Emoji { .. } => None,
        });
    ui.ctx()
        .data_mut(|data| data.insert_temp(egui::Id::unique("zapfast-emoji-visible"), visible));
}

fn category_tabs(ui: &mut egui::Ui, palette: &Palette, state: &mut State) {
    let current = if state.search.trim().is_empty() {
        ui.ctx()
            .data(|data| {
                data.get_temp::<Option<&'static str>>(egui::Id::unique("zapfast-emoji-visible"))
            })
            .flatten()
            .or(Some(GROUPS[0].1))
    } else {
        None
    };
    let cell = ((ui.available_width() - 4.0) / GROUPS.len() as f32).clamp(24.0, 36.0);
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), cell),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let extra = (ui.available_width() - cell * GROUPS.len() as f32).max(0.0) / 2.0;
            ui.add_space(extra);
            for (glyph, label, _) in GROUPS {
                let selected = current == Some(label);
                let (rect, response) = ui.allocate_exact_size(vec2(cell, cell), Sense::click());
                if ui.is_rect_visible(rect) {
                    if selected {
                        ui.painter().rect_filled(
                            rect.shrink(2.0),
                            6.0,
                            palette.accent.gamma_multiply(0.22),
                        );
                    } else if response.hovered() {
                        ui.painter()
                            .rect_filled(rect.shrink(2.0), 6.0, palette.surface_hover);
                    }
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        glyph,
                        regular(16.0),
                        palette.text,
                    );
                    if selected {
                        ui.painter().hline(
                            rect.x_range().shrink(6.0),
                            rect.bottom() - 3.0,
                            Stroke::new(2.0, palette.accent),
                        );
                    }
                }
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(label)
                    .clicked()
                {
                    state.search.clear();
                    state.selected = 0;
                    state.jump = Some(label);
                }
            }
        },
    );
}
