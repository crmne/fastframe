//! Lists: dragging, reordering, picking rows, loading and scrolling.

use std::collections::BTreeSet;
use std::time::Duration;

use eframe::egui;
use egui::{Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use fastframe_ui::{Icon, Progress};

use super::kit::{self, Palette, RADIUS, SONGS, art, medium, regular, song_row, virtual_rows};
use crate::stories::{Story, section};

#[derive(Default)]
pub(crate) struct State {
    reorder: Vec<usize>,
    still: Vec<usize>,
    autoscroll: Vec<usize>,
    picked: BTreeSet<usize>,
    anchor: Option<usize>,
    loaded: usize,
    loading_since: Option<f64>,
    middle: Option<Active>,
    chip: usize,
    wrapped_chip: usize,
}

fn state(state: &mut crate::stories::State) -> &mut State {
    &mut state.specimens.spotifast.lists
}

// Drag ghost -------------------------------------------------------------

pub(super) const DRAG_GHOST: Story = Story {
    name: "Drag ghost",
    slug: "spotifast-drag-ghost",
    description: "The chip that rides the pointer while songs are dragged: a cover thumbnail and the song, or the first song and how many more, on the tooltip layer. From Spotifast, ui/widgets.rs:2470.",
    show: show_drag_ghost,
};

/// What a dragged row carries.
struct DragSong {
    list: Id,
    from: usize,
    song: usize,
    more: usize,
}

fn ghost_frame(palette: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(palette.overlay)
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(egui::Margin::symmetric(10, 6))
        .shadow(egui::epaint::Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: palette.shadow,
        })
}

fn ghost_chip(ui: &mut Ui, palette: &Palette, song: usize, more: usize) {
    ui.scope(|ui| {
        ui.set_opacity(0.9);
        ghost_frame(palette).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_max_width(280.0);
                ui.spacing_mut().item_spacing.x = 8.0;
                kit::cover(ui, palette, Some(&art(ui.ctx(), song)), 24.0, 4.0);
                let title = SONGS[song % SONGS.len()].0;
                let label = if more == 0 {
                    egui::RichText::new(title)
                } else {
                    egui::RichText::new(format!("{title} + {more} more"))
                };
                ui.add(
                    egui::Label::new(label.font(medium(13.0)).color(palette.text))
                        .truncate()
                        .selectable(false),
                );
            });
        });
    });
}

/// Draws the ghost beside the pointer while a song is dragged.
fn drag_ghost(ui: &Ui, palette: &Palette) {
    let ctx = ui.ctx();
    let Some(song) = egui::DragAndDrop::payload::<DragSong>(ctx) else {
        return;
    };
    if !ctx.input(|input| input.pointer.any_down()) {
        return;
    }
    let Some(pos) = ctx.pointer_latest_pos() else {
        return;
    };
    egui::Area::new(Id::unique("spotifast-drag-ghost"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(pos + vec2(16.0, 6.0))
        .show(ctx, |ui| ghost_chip(ui, palette, song.song, song.more));
}

fn show_drag_ghost(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    section(ui, "One song, and several", |ui| {
        ghost_chip(ui, &palette, 0, 0);
        ghost_chip(ui, &palette, 4, 2);
        ghost_chip(ui, &palette, 10, 0);
    });
    section(ui, "Drag a row", |ui| {
        ui.vertical(|ui| {
            ui.set_max_width(420.0);
            queue(ui, &palette, &mut state.reorder, "ghost", 8, None, false);
        });
    });
    drag_ghost(ui, &palette);
}

// Reorder ----------------------------------------------------------------

pub(super) const REORDER: Story = Story {
    name: "Reorder parting and drop line",
    slug: "spotifast-reorder",
    description: "Rows that ease four points apart around the slot a dragged song would land in, with a two-point accent line in the gap. From Spotifast, ui/queue.rs:520.",
    show: show_reorder,
};

const ROW_HEIGHT: f32 = 48.0;
const ROW_GAP: f32 = 2.0;

/// A queue whose rows drag to reorder, as Playing next does: rows part
/// around the slot under the pointer, an accent line marks it, and a drop
/// moves the song. With `scroll`, the list sits in a view that tall and
/// scrolls when a drag nears its edges.
fn queue(
    ui: &mut Ui,
    palette: &Palette,
    order: &mut Vec<usize>,
    salt: &str,
    count: usize,
    scroll: Option<f32>,
    preview_slot: bool,
) {
    if order.len() != count {
        order.clear();
        order.extend(0..count);
    }
    let list = ui.scope_id().with(salt);
    let mut body = |ui: &mut Ui| {
        let dragging =
            egui::DragAndDrop::payload::<DragSong>(ui.ctx()).is_some_and(|song| song.list == list);
        if dragging && scroll.is_some() {
            scroll_during_drag(ui);
        }
        let list_top = ui.cursor().top();
        let section_rect = Rect::from_min_max(
            pos2(ui.clip_rect().left(), list_top),
            pos2(
                ui.clip_rect().right(),
                list_top + count as f32 * (ROW_HEIGHT + ROW_GAP) + 16.0,
            ),
        );
        let move_slot = if dragging {
            ui.ctx()
                .pointer_latest_pos()
                .filter(|pos| section_rect.contains(*pos) && ui.rect_contains_pointer(section_rect))
                .and_then(|pos| {
                    let row = (pos.y - list_top) / (ROW_HEIGHT + ROW_GAP);
                    (row >= 0.0).then(|| (row.round() as usize).min(count))
                })
        } else if preview_slot {
            Some(2)
        } else {
            None
        };
        virtual_rows(ui, count, ROW_HEIGHT + ROW_GAP, |ui, index| {
            let width = ui.available_width();
            let shift = ui.ctx().animate_value_with_time(
                list.with(("move-shift", index)),
                match move_slot {
                    Some(slot) if index < slot => -4.0,
                    Some(_) => 4.0,
                    None => 0.0,
                },
                // The app's `motion::seconds`: none under reduced motion.
                if ui.style().animation_time > 0.0 {
                    0.12
                } else {
                    0.0
                },
            );
            let song = order[index];
            let response = song_row(
                ui,
                palette,
                list.with(("row", song)),
                song,
                ROW_HEIGHT,
                shift,
                Sense::click_and_drag(),
            );
            if response.drag_started() {
                egui::DragAndDrop::set_payload(
                    ui.ctx(),
                    DragSong {
                        list,
                        from: index,
                        song,
                        more: 0,
                    },
                );
            }
            ui.allocate_space(vec2(width, ROW_GAP));
        });
        if let Some(slot) = move_slot {
            let y = list_top + slot as f32 * (ROW_HEIGHT + ROW_GAP);
            ui.painter().hline(
                ui.max_rect().x_range().shrink(8.0),
                y,
                Stroke::new(2.0, palette.accent),
            );
            if dragging
                && ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
                && let Some(song) = egui::DragAndDrop::take_payload::<DragSong>(ui.ctx())
            {
                let from = song.from;
                // A row dropped back on its own edges moves nothing.
                if slot != from && slot != from + 1 {
                    let moved = order.remove(from);
                    let to = if slot > from { slot - 1 } else { slot };
                    order.insert(to, moved);
                }
            }
        }
    };
    match scroll {
        Some(height) => {
            egui::ScrollArea::vertical()
                .id_salt(list.with("scroll"))
                .max_height(height)
                .min_scrolled_height(height)
                .auto_shrink([false, true])
                .show(ui, |ui| body(ui));
        }
        None => body(ui),
    }
}

fn show_reorder(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    section(ui, "Parted around slot 2, as during a drag", |ui| {
        ui.vertical(|ui| {
            ui.set_max_width(420.0);
            queue(ui, &palette, &mut state.still, "still", 4, None, true);
        });
    });
    section(ui, "Drag a song to move it", |ui| {
        ui.vertical(|ui| {
            ui.set_max_width(420.0);
            queue(ui, &palette, &mut state.reorder, "reorder", 8, None, false);
        });
    });
    drag_ghost(ui, &palette);
}

// Drag edge autoscroll ---------------------------------------------------

pub(super) const DRAG_AUTOSCROLL: Story = Story {
    name: "Drag edge autoscroll",
    slug: "spotifast-drag-autoscroll",
    description: "A list that scrolls while a held drag nears its top or bottom 48 points, up to 900 points a second whatever the frame rate, stopping the moment the pointer leaves the edge. From Spotifast, ui/widgets.rs:2412.",
    show: show_drag_autoscroll,
};

/// Scrolls the enclosing list while a held drag nears its visible edges.
fn scroll_during_drag(ui: &Ui) {
    let viewport = ui.clip_rect();
    let Some(pos) = ui.ctx().pointer_hover_pos() else {
        return;
    };
    if !ui.is_enabled()
        || !ui.rect_contains_pointer(viewport)
        || !ui.input(|input| input.focused && input.pointer.primary_down())
    {
        return;
    }
    let edge = 48.0_f32.min(viewport.height() / 2.0);
    if edge <= 0.0 {
        return;
    }
    let strength = if pos.y < viewport.top() + edge {
        (viewport.top() + edge - pos.y) / edge
    } else if pos.y > viewport.bottom() - edge {
        -(pos.y - viewport.bottom() + edge) / edge
    } else {
        return;
    };
    let delta = strength * 900.0 * ui.input(|input| input.stable_dt.min(0.05));
    ui.scroll_with_delta_animation(vec2(0.0, delta), egui::style::ScrollAnimation::none());
    ui.ctx().request_repaint();
}

fn show_drag_autoscroll(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    section(ui, "Drag a song towards the top or bottom edge", |ui| {
        ui.vertical(|ui| {
            ui.set_max_width(420.0);
            let edges = ui.cursor();
            queue(
                ui,
                &palette,
                &mut state.autoscroll,
                "autoscroll",
                SONGS.len(),
                Some(260.0),
                false,
            );
            // The two bands that scroll, shown faintly.
            let top = Rect::from_min_size(edges.min, vec2(ui.min_rect().width(), 48.0));
            let bottom = Rect::from_min_size(
                pos2(edges.left(), ui.min_rect().bottom() - 48.0),
                vec2(ui.min_rect().width(), 48.0),
            );
            for (band, from_top) in [(top, true), (bottom, false)] {
                let (near, far) = (palette.accent.gamma_multiply(0.12), Color32::TRANSPARENT);
                let (a, b) = if from_top { (near, far) } else { (far, near) };
                ui.painter().add(kit::vertical_gradient(band, a, b));
            }
        });
    });
    drag_ghost(ui, &palette);
}

// Row selection ----------------------------------------------------------

pub(super) const ROW_SELECTION: Story = Story {
    name: "Row selection",
    slug: "spotifast-row-selection",
    description: "Single, toggle and range picks with an anchor, a neutral translucent fill that never reads as playing, arrows and Shift to extend, Escape to clear. From Spotifast, app.rs:14417 and ui/collection.rs:1312.",
    show: show_row_selection,
};

#[derive(Clone, Copy)]
enum RowPick {
    Only,
    Toggle,
    Range,
}

fn pick_row(state: &mut State, row: usize, pick: RowPick, len: usize) {
    match pick {
        RowPick::Only => {
            let only_this = state.picked.len() == 1 && state.picked.contains(&row);
            state.picked.clear();
            if only_this {
                state.anchor = None;
            } else {
                state.picked.insert(row);
                state.anchor = Some(row);
            }
        }
        RowPick::Toggle => {
            if !state.picked.remove(&row) {
                state.picked.insert(row);
            }
            state.anchor = Some(row);
        }
        RowPick::Range => {
            let anchor = state.anchor.unwrap_or(row);
            let (from, to) = if anchor <= row {
                (anchor, row)
            } else {
                (row, anchor)
            };
            state.picked.clear();
            state.picked.extend((from..=to).filter(|row| *row < len));
            state.anchor = Some(anchor);
        }
    }
    if state.picked.is_empty() {
        state.anchor = None;
    }
}

fn row_id(ui: &Ui, row: usize) -> Id {
    ui.scope_id().with(("pick-row", row))
}

fn show_row_selection(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    const ROWS: usize = 8;
    if state.anchor.is_none() && state.picked.is_empty() {
        state.picked.extend([1, 2, 3]);
        state.anchor = Some(1);
    }
    section(
        ui,
        "Click, Ctrl or Cmd click, Shift click; arrows move, Shift extends, Esc clears",
        |ui| {
            ui.vertical(|ui| {
                ui.set_max_width(460.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                let mut focused = None;
                for row in 0..ROWS {
                    let (rect, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), ROW_HEIGHT),
                        Sense::hover(),
                    );
                    let response = ui.interact(rect, row_id(ui, row), Sense::click());
                    let picked = state.picked.contains(&row);
                    let hovered = ui.rect_contains_pointer(rect) || response.has_focus();
                    if picked {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(6),
                            palette
                                .secondary
                                .gamma_multiply(if hovered { 0.30 } else { 0.20 }),
                        );
                    } else if hovered {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(6),
                            palette.surface_hover.gamma_multiply(if palette.dark {
                                0.7
                            } else {
                                1.0
                            }),
                        );
                    }
                    kit::paint_song(ui, &palette, rect, row + 8);
                    if response.clicked() {
                        let modifiers = ui.input(|input| input.modifiers);
                        let pick = if modifiers.shift {
                            RowPick::Range
                        } else if modifiers.command {
                            RowPick::Toggle
                        } else {
                            RowPick::Only
                        };
                        pick_row(state, row, pick, ROWS);
                    }
                    if response.has_focus() {
                        focused = Some(row);
                    }
                }
                if let Some(current) = focused {
                    let (down, up, extend) = ui.input_mut(|input| {
                        let down = input
                            .count_and_consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowDown);
                        let up =
                            input.count_and_consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowUp);
                        let extend = down + up > 0;
                        (
                            down + input
                                .count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                            up + input
                                .count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                            extend,
                        )
                    });
                    if down + up > 0 {
                        let next = current
                            .saturating_add_signed(down as isize - up as isize)
                            .min(ROWS - 1);
                        ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                        let next_id = row_id(ui, next);
                        ui.memory_mut(|memory| memory.request_focus(next_id));
                        let pick = if extend {
                            RowPick::Range
                        } else {
                            state.picked.clear();
                            RowPick::Only
                        };
                        pick_row(state, next, pick, ROWS);
                    }
                }
                if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                    state.picked.clear();
                    state.anchor = None;
                }
            });
        },
    );
}

// Load more --------------------------------------------------------------

pub(super) const LOAD_MORE: Story = Story {
    name: "Load more on scroll",
    slug: "spotifast-load-more",
    description: "Asks for the next page once the end of the list comes within 900 points of the visible bottom, with a loading row while it comes. From Spotifast, ui/widgets.rs:416.",
    show: show_load_more,
};

const PAGE: usize = 30;
const TOTAL: usize = 150;

fn show_load_more(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    if state.loaded == 0 {
        state.loaded = PAGE;
    }
    let now = ui.input(|input| input.time);
    if let Some(since) = state.loading_since {
        if now - since >= 0.6 {
            state.loaded = (state.loaded + PAGE).min(TOTAL);
            state.loading_since = None;
        } else {
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(since + 0.6 - now));
        }
    }
    section(ui, "Scroll down", |ui| {
        ui.vertical(|ui| {
            ui.set_max_width(460.0);
            kit::text(
                ui,
                format!("{} of {TOTAL} songs loaded", state.loaded),
                regular(13.0),
                palette.secondary,
            );
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt("spotifast-load-more")
                .max_height(320.0)
                .min_scrolled_height(320.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let id = ui.scope_id();
                    virtual_rows(ui, state.loaded, ROW_HEIGHT, |ui, index| {
                        song_row(
                            ui,
                            &palette,
                            id.with(("load-row", index)),
                            index,
                            ROW_HEIGHT,
                            0.0,
                            Sense::click(),
                        );
                    });
                    if state.loading_since.is_some() {
                        ui.horizontal(|ui| {
                            ui.add_space(8.0);
                            ui.add(Progress::new().color(palette.accent));
                            kit::text(ui, "Loading...", regular(13.0), palette.secondary);
                        });
                    }
                    // The app's `load_more_when_near_end`.
                    let can_load = state.loaded < TOTAL && state.loading_since.is_none();
                    if can_load && ui.cursor().top() - ui.clip_rect().bottom() < 900.0 {
                        state.loading_since = Some(now);
                        ui.ctx().request_repaint();
                    }
                });
        });
    });
}

// Middle-click autoscroll ------------------------------------------------

pub(super) const MIDDLE_AUTOSCROLL: Story = Story {
    name: "Middle-click autoscroll",
    slug: "spotifast-middle-autoscroll",
    description: "Chromium's middle-click autoscroll, owned by the list it starts in: hold and move, or click to toggle, with a dead zone, Chromium's speed curve and its direction cursors. From Spotifast, autoscroll/active.rs:358.",
    show: show_middle_autoscroll,
};

const DEAD_ZONE: f32 = 15.0;
const EXPONENT: f32 = 2.2;
const MULTIPLIER: f32 = 0.000_008 * 5000.0;
const MAX_STEP: f64 = 0.1;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Pressed,
    Held,
    Toggled,
}

#[derive(Clone, Copy)]
struct Active {
    anchor: Pos2,
    offset: Vec2,
    time: f64,
    velocity: Vec2,
    mode: Mode,
}

fn scroll_velocity(distance: Vec2) -> Vec2 {
    let axis = |distance: f32| {
        if distance.abs() <= DEAD_ZONE {
            0.0
        } else {
            distance.signum() * distance.abs().powf(EXPONENT) * MULTIPLIER
        }
    };
    Vec2::new(axis(distance.x), axis(distance.y))
}

fn cursor(velocity: Vec2, max: Vec2) -> egui::CursorIcon {
    use egui::CursorIcon::*;
    let sign = |velocity: f32, scrolls: bool| {
        if scrolls && velocity != 0.0 {
            velocity.signum() as i8
        } else {
            0
        }
    };
    match (sign(velocity.x, max.x > 0.0), sign(velocity.y, max.y > 0.0)) {
        (1, -1) => ResizeNorthEast,
        (-1, -1) => ResizeNorthWest,
        (0, -1) => ResizeNorth,
        (1, 1) => ResizeSouthEast,
        (-1, 1) => ResizeSouthWest,
        (0, 1) => ResizeSouth,
        (1, 0) => ResizeEast,
        (-1, 0) => ResizeWest,
        _ => AllScroll,
    }
}

fn show_middle_autoscroll(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    section(
        ui,
        "Middle-click in the list, then move away from where you pressed",
        |ui| {
            ui.vertical(|ui| {
                ui.set_max_width(460.0);
                let mut area = egui::ScrollArea::vertical()
                    .id_salt("spotifast-middle-autoscroll")
                    .max_height(300.0)
                    .min_scrolled_height(300.0)
                    .auto_shrink([false, true]);
                if let Some(active) = state.middle {
                    area = area.vertical_scroll_offset(active.offset.y);
                }
                let output = area.show(ui, |ui| {
                    let id = ui.scope_id();
                    virtual_rows(ui, SONGS.len() * 3, ROW_HEIGHT, |ui, index| {
                        song_row(
                            ui,
                            &palette,
                            id.with(("middle-row", index)),
                            index,
                            ROW_HEIGHT,
                            0.0,
                            Sense::click(),
                        );
                    });
                });
                let max = (output.content_size - output.inner_rect.size()).max(Vec2::ZERO)
                    * vec2(0.0, 1.0);
                let (pointer, middle, released, cancel, focused, time) = ui.input(|input| {
                    (
                        input.pointer.hover_pos(),
                        input.pointer.button_pressed(egui::PointerButton::Middle),
                        input.pointer.any_released(),
                        input.pointer.any_pressed()
                            || input.key_pressed(egui::Key::Escape)
                            || input
                                .events
                                .iter()
                                .any(|event| matches!(event, egui::Event::MouseWheel { .. })),
                        input.focused,
                        input.time,
                    )
                });
                if let Some(mut active) = state.middle {
                    if let Some(pointer) = pointer {
                        active.velocity = scroll_velocity(pointer - active.anchor);
                    }
                    if active.mode == Mode::Pressed && active.velocity != Vec2::ZERO {
                        active.mode = Mode::Held;
                    }
                    let mut stop = cancel || !focused || max == Vec2::ZERO;
                    if released {
                        match active.mode {
                            Mode::Pressed => active.mode = Mode::Toggled,
                            Mode::Held => stop = true,
                            Mode::Toggled => {}
                        }
                    }
                    if stop {
                        state.middle = None;
                    } else {
                        let dt = (time - active.time).clamp(0.0, MAX_STEP) as f32;
                        active.time = time;
                        let velocity = active.velocity * vec2(0.0, 1.0);
                        let offset = (active.offset + velocity * dt).clamp(Vec2::ZERO, max);
                        if offset != active.offset {
                            ui.ctx()
                                .request_repaint_after(Duration::from_micros(33_334));
                        }
                        active.offset = offset;
                        ui.ctx().set_cursor_icon(cursor(velocity, max));
                        // Chromium's origin mark, where the press was.
                        let painter = ui.painter();
                        painter.circle_filled(active.anchor, 13.0, palette.overlay);
                        painter.circle_stroke(
                            active.anchor,
                            13.0,
                            Stroke::new(1.0, palette.outline),
                        );
                        for icon_up in [true, false] {
                            let centre =
                                active.anchor + vec2(0.0, if icon_up { -6.0 } else { 6.0 });
                            let icon = if icon_up {
                                Icon::ChevronUp
                            } else {
                                Icon::ChevronDown
                            };
                            icon.paint(
                                painter,
                                Rect::from_center_size(centre, Vec2::splat(10.0)),
                                palette.text,
                            );
                        }
                        state.middle = Some(active);
                    }
                } else if middle
                    && max != Vec2::ZERO
                    && let Some(position) = pointer.filter(|pos| output.inner_rect.contains(*pos))
                {
                    state.middle = Some(Active {
                        anchor: position,
                        offset: output.state.clamped_offset(),
                        time,
                        velocity: Vec2::ZERO,
                        mode: if released {
                            Mode::Toggled
                        } else {
                            Mode::Pressed
                        },
                    });
                    ui.ctx().set_cursor_icon(cursor(Vec2::ZERO, max));
                }
                ui.add_space(6.0);
                let status = match state.middle.map(|active| active.mode) {
                    None => "Idle",
                    Some(Mode::Pressed) => "Pressed: move to hold, release to toggle",
                    Some(Mode::Held) => "Held: release to stop",
                    Some(Mode::Toggled) => "Toggled: click or press Esc to stop",
                };
                kit::text(ui, status, regular(13.0), palette.secondary);
            });
        },
    );
}

// Chip row ---------------------------------------------------------------

pub(super) const CHIP_ROW: Story = Story {
    name: "Chip row edge fade",
    slug: "spotifast-chip-row",
    description: "A row of filter chips that scrolls sideways with a plain wheel and no scroll bar, fading into its background on the clipped edge while more chips lie beyond. From Spotifast, ui/widgets.rs:3459.",
    show: show_chip_row,
};

const CHIP_FADE: f32 = 24.0;

const CHIPS: [&str; 9] = [
    "All",
    "Playlists",
    "Albums",
    "Artists",
    "Podcasts & shows",
    "Downloaded",
    "By you",
    "Recently added",
    "Alphabetical",
];

fn chip_row(ui: &mut Ui, id: Id, fill: Color32, add_contents: impl FnOnce(&mut Ui)) {
    let row = ui
        .scope(|ui| {
            ui.style_mut().always_scroll_the_only_direction = true;
            egui::ScrollArea::horizontal()
                .id_salt(id)
                .animated(false)
                .auto_shrink([false, true])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(add_contents);
                })
        })
        .inner;
    let rect = row.inner_rect;
    let hidden = row.content_size.x - row.state.clamped_offset().x - rect.width();
    if hidden > 0.5 {
        let fade = Rect::from_min_max(pos2(rect.right() - CHIP_FADE, rect.top()), rect.max);
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(fade.left_top(), Color32::TRANSPARENT);
        mesh.colored_vertex(fade.right_top(), fill);
        mesh.colored_vertex(fade.right_bottom(), fill);
        mesh.colored_vertex(fade.left_bottom(), Color32::TRANSPARENT);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        ui.painter().add(egui::Shape::mesh(mesh));
    }
}

fn chips(ui: &mut Ui, palette: &Palette, salt: &str, current: &mut usize) {
    let id = ui.scope_id().with(salt);
    chip_row(ui, id, palette.window, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (index, label) in CHIPS.iter().enumerate() {
            let chip = kit::soft_button(ui, palette, None, label, index == *current);
            if chip.clicked() {
                chip.scroll_to_me(None);
                *current = index;
            }
        }
    });
}

fn show_chip_row(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    section(
        ui,
        "Narrow: the last chip fades out; the wheel scrolls it",
        |ui| {
            ui.vertical(|ui| {
                ui.set_max_width(360.0);
                chips(ui, &palette, "narrow", &mut state.chip);
            });
        },
    );
    section(ui, "Wide enough: no fade", |ui| {
        ui.vertical(|ui| {
            chips(ui, &palette, "wide", &mut state.chip);
        });
    });
    section(ui, "Wrapped chips, for a list of any length", |ui| {
        ui.vertical(|ui| {
            ui.set_max_width(360.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for (index, label) in CHIPS.iter().enumerate() {
                    let icon = (index == 0).then_some(Icon::Folder);
                    if kit::soft_button(ui, &palette, icon, label, index == state.wrapped_chip)
                        .clicked()
                    {
                        state.wrapped_chip = index;
                    }
                }
            });
        });
    });
}
