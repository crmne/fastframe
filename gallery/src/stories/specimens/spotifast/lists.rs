//! Lists: picking rows and middle-click scrolling. Dragging, reordering,
//! paging and edge fades are fastframe-ui's own now (`ResponseExt`,
//! `List::reorderable`, `ScrollOutputExt`, `Scrollable::edge_fade`).

use std::collections::BTreeSet;
use std::time::Duration;

use eframe::egui;
use egui::{CornerRadius, Id, Pos2, Rect, Sense, Stroke, Ui, Vec2, vec2};
use fastframe_ui::Icon;

use super::kit::{self, Palette, SONGS, regular, song_row, virtual_rows};
use crate::stories::{Story, section};

#[derive(Default)]
pub(crate) struct State {
    picked: BTreeSet<usize>,
    anchor: Option<usize>,
    middle: Option<Active>,
}

fn state(state: &mut crate::stories::State) -> &mut State {
    &mut state.specimens.spotifast.lists
}

const ROW_HEIGHT: f32 = 48.0;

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
