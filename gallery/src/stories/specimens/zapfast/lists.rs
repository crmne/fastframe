//! Lists and drag: the drop target card, edge autoscroll while selecting,
//! and edge fades over a scrolling row.

use eframe::egui;
use egui::{Color32, CornerRadius, Margin, Rect, Sense, Stroke, UiBuilder, pos2, vec2};
use fastframe_ui::Icon;

use super::{Palette, RADIUS, medium, regular, semibold, soft_button, text};
use crate::stories::{State as Gallery, Story, section};

pub(super) const DROP_TARGET: Story = Story {
    name: "Drop target",
    slug: "zapfast-drop-target",
    description: "A centred card with an accent edge saying where dragged files will go, shown while files are over the window. From ZapFast, ui/mod.rs:526.",
    show: show_drop_target,
};

pub(super) const EDGE_AUTOSCROLL: Story = Story {
    name: "Drag edge autoscroll",
    slug: "zapfast-edge-autoscroll",
    description: "Drag-selecting messages scrolls the list when the pointer nears its top or bottom edge, faster the closer it gets. From ZapFast, ui/conversation.rs:5231.",
    show: show_edge_autoscroll,
};

pub(super) const EDGE_FADE: Story = Story {
    name: "Scroll edge fade",
    slug: "zapfast-edge-fade",
    description: "A chip row that scrolls with the plain wheel and shows no scroll bar, its clipped edges fading into the background only while more lies beyond. From ZapFast, ui/widgets.rs:1334 and :1390.",
    show: show_edge_fade,
};

/// What the list specimens keep between frames.
#[derive(Default)]
pub(super) struct State {
    /// The message a drag selection started on, and where it is now.
    selecting: Option<(usize, usize)>,
    filter: usize,
}

// --- Drop target -----------------------------------------------------------

fn show_drop_target(ui: &mut egui::Ui, _state: &mut Gallery) {
    let palette = Palette::of(ui);
    section(ui, "The card", |ui| {
        drop_card(ui, &palette, "Mara Quint");
        drop_card(ui, &palette, "Hill walkers (12)");
    });
    section(ui, "While files are dragged over the window", |ui| {
        let size = vec2(ui.available_width().min(620.0), 300.0);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter().rect_filled(rect, 8.0, palette.chat);
        let hovering = ui.input(|input| !input.raw.hovered_files.is_empty());
        let mut child = ui.new_child(
            UiBuilder::new()
                .layout(egui::Layout::top_down(egui::Align::Min))
                .max_rect(rect.shrink(16.0)),
        );
        child.vertical_centered(|ui| {
            if hovering {
                ui.add_space(rect.height() / 2.0 - 64.0);
                drop_card(ui, &palette, "Mara Quint");
            } else {
                ui.add_space(rect.height() / 2.0 - 30.0);
                text(
                    ui,
                    "Drag a file from your desktop over this page.",
                    regular(13.0),
                    palette.secondary,
                );
            }
        });
    });
}

fn drop_card(ui: &mut egui::Ui, palette: &Palette, name: &str) {
    egui::Frame::new()
        .fill(palette.overlay)
        .stroke(Stroke::new(2.0, palette.accent))
        .corner_radius(CornerRadius::same(RADIUS + 4))
        .inner_margin(Margin::symmetric(28, 20))
        .show(ui, |ui| {
            let line = ui.painter().layout_no_wrap(
                format!("Drop to send to {name}"),
                semibold(15.0),
                palette.text,
            );
            ui.set_max_width(line.size().x);
            ui.vertical_centered(|ui| {
                ui.add(Icon::File.size(28.0).color(palette.accent));
                ui.label(line);
            });
        });
}

// --- Drag edge autoscroll --------------------------------------------------

/// Selection-scroll distance a frame from the pointer's nearness to the
/// view's edges (`conversation.rs:5231`).
fn edge_scroll(pointer: f32, top: f32, bottom: f32) -> f32 {
    const EDGE: f32 = 36.0;
    const PACE: f32 = 0.3;
    if pointer < top + EDGE {
        -(top + EDGE - pointer).min(EDGE * 1.5) * PACE
    } else if pointer > bottom - EDGE {
        (pointer - (bottom - EDGE)).min(EDGE * 1.5) * PACE
    } else {
        0.0
    }
}

const ROW: f32 = 34.0;
const MESSAGES: usize = 60;
const WORDS: [&str; 6] = [
    "Are we still on for Saturday?",
    "Bringing the big thermos.",
    "Train leaves at 8:12.",
    "Forecast says sun after ten.",
    "I'll book the second hut.",
    "Who has the map?",
];

fn show_edge_autoscroll(ui: &mut egui::Ui, state: &mut Gallery) {
    let state = &mut state.specimens.zapfast.lists;
    let palette = Palette::of(ui);
    section(ui, "Press on a message and drag past the edge", |ui| {
        ui.vertical(|ui| {
            let size = vec2(ui.available_width().min(460.0), 300.0);
            let (view, _) = ui.allocate_exact_size(size, Sense::hover());
            ui.painter().rect_filled(view, 8.0, palette.chat);
            let scroll_id = ui.scope_id().with("zapfast-autoscroll");
            let offset = egui::scroll_area::State::load(ui.ctx(), scroll_id.with("area"))
                .map_or(0.0, |scroll| scroll.clamped_offset().y);
            let pointer = ui.input(|input| input.pointer.latest_pos());
            let down = ui.input(|input| input.pointer.primary_down());
            let mut scroll = egui::ScrollArea::vertical().id_salt(scroll_id.with("area"));
            // While a selection is being dragged, the edge scrolls the view.
            let mut scrolling = false;
            if state.selecting.is_some()
                && down
                && let Some(pointer) = pointer
            {
                let step = edge_scroll(pointer.y, view.top(), view.bottom());
                if step != 0.0 {
                    scroll = scroll.vertical_scroll_offset((offset + step).max(0.0));
                    scrolling = true;
                }
            }
            let mut child = ui.new_child(
                UiBuilder::new()
                    .layout(egui::Layout::top_down(egui::Align::Min))
                    .max_rect(view),
            );
            child.set_clip_rect(view.intersect(ui.clip_rect()));
            let output = scroll.auto_shrink([false, false]).show(&mut child, |ui| {
                let top = ui.cursor().top();
                let selected = state
                    .selecting
                    .map(|(from, to)| from.min(to)..=from.max(to));
                for index in 0..MESSAGES {
                    let (row, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
                    if !ui.is_rect_visible(row) {
                        continue;
                    }
                    if selected
                        .as_ref()
                        .is_some_and(|range| range.contains(&index))
                    {
                        ui.painter()
                            .rect_filled(row, 0.0, palette.accent.gamma_multiply(0.18));
                    }
                    let own = index % 3 == 1;
                    let words = WORDS[index % WORDS.len()];
                    let galley =
                        ui.painter()
                            .layout_no_wrap(words.to_owned(), regular(13.5), palette.text);
                    let width = galley.size().x + 20.0;
                    let x = if own {
                        row.right() - 14.0 - width
                    } else {
                        row.left() + 14.0
                    };
                    let bubble =
                        Rect::from_min_size(pos2(x, row.top() + 3.0), vec2(width, ROW - 6.0));
                    ui.painter().add(super::bubble_shape(
                        &palette,
                        bubble,
                        if own {
                            palette.bubble_out
                        } else {
                            palette.bubble_in
                        },
                        None,
                    ));
                    ui.painter().galley(
                        bubble.left_center() + vec2(10.0, -galley.size().y / 2.0),
                        galley,
                        palette.text,
                    );
                }
                top
            });
            let content_top = output.inner;
            let row_at =
                |y: f32| (((y - content_top) / ROW).floor().max(0.0) as usize).min(MESSAGES - 1);
            let response = ui.interact(view, scroll_id.with("select"), Sense::drag());
            if response.drag_started()
                && let Some(pointer) = response.interact_pointer_pos()
            {
                let row = row_at(pointer.y);
                state.selecting = Some((row, row));
            }
            if response.dragged()
                && let (Some(pointer), Some((from, _))) = (pointer, state.selecting)
            {
                let y = pointer.y.clamp(view.top(), view.bottom() - 1.0);
                state.selecting = Some((from, row_at(y)));
            }
            if scrolling {
                ui.ctx().request_repaint();
            }
            ui.add_space(6.0);
            let count = state
                .selecting
                .map_or(0, |(from, to)| from.abs_diff(to) + 1);
            text(
                ui,
                format!("{count} selected"),
                medium(13.0),
                palette.secondary,
            );
        });
    });
}

// --- Edge fade -------------------------------------------------------------

const FILTERS: [&str; 11] = [
    "All",
    "Unread",
    "Favourites",
    "Groups",
    "Family",
    "Hill walkers",
    "Work",
    "Neighbours",
    "Book club",
    "Choir",
    "Archived",
];

/// Fades the rightmost `width` points of `rect` into `color`: one gradient
/// quad (`widgets.rs:1334`).
pub(super) fn fade_right(ui: &egui::Ui, rect: Rect, width: f32, color: Color32) {
    let fade = Rect::from_min_max(pos2(rect.right() - width, rect.top()), rect.max);
    quad(
        ui,
        fade,
        [Color32::TRANSPARENT, color, color, Color32::TRANSPARENT],
    );
}

/// The mirror of [`fade_right`].
pub(super) fn fade_left(ui: &egui::Ui, rect: Rect, width: f32, color: Color32) {
    let fade = Rect::from_min_max(rect.min, pos2(rect.left() + width, rect.bottom()));
    quad(
        ui,
        fade,
        [color, Color32::TRANSPARENT, Color32::TRANSPARENT, color],
    );
}

/// Fades the topmost `height` points of `rect` into `color`.
pub(super) fn fade_top(ui: &egui::Ui, rect: Rect, height: f32, color: Color32) {
    let fade = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + height));
    quad(
        ui,
        fade,
        [color, color, Color32::TRANSPARENT, Color32::TRANSPARENT],
    );
}

/// The mirror of [`fade_top`].
pub(super) fn fade_bottom(ui: &egui::Ui, rect: Rect, height: f32, color: Color32) {
    let fade = Rect::from_min_max(pos2(rect.left(), rect.bottom() - height), rect.max);
    quad(
        ui,
        fade,
        [Color32::TRANSPARENT, Color32::TRANSPARENT, color, color],
    );
}

/// One quad over `rect`, its corners (left top, right top, right bottom,
/// left bottom) in `colors`.
pub(super) fn quad(ui: &egui::Ui, rect: Rect, colors: [Color32; 4]) {
    let mut mesh = egui::Mesh::default();
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    for (corner, color) in corners.into_iter().zip(colors) {
        mesh.colored_vertex(corner, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
}

fn show_edge_fade(ui: &mut egui::Ui, state: &mut Gallery) {
    let state = &mut state.specimens.zapfast.lists;
    let palette = Palette::of(ui);
    section(ui, "Chip row (scroll it with the wheel)", |ui| {
        ui.vertical(|ui| {
            let width = ui.available_width().min(380.0);
            let (frame, _) = ui.allocate_exact_size(vec2(width, 52.0), Sense::hover());
            ui.painter().rect_filled(frame, 8.0, palette.panel);
            let rect = frame.shrink2(vec2(10.0, 8.0));
            let mut child = ui.new_child(
                UiBuilder::new()
                    .layout(egui::Layout::top_down(egui::Align::Min))
                    .max_rect(rect),
            );
            child.set_clip_rect(rect.intersect(ui.clip_rect()));
            child.style_mut().always_scroll_the_only_direction = true;
            let output = egui::ScrollArea::horizontal()
                .id_salt("zapfast-chip-row")
                .animated(false)
                .auto_shrink([false, true])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(&mut child, |ui| {
                    ui.horizontal(|ui| {
                        for (index, label) in FILTERS.iter().enumerate() {
                            if soft_button(ui, &palette, None, label, state.filter == index)
                                .clicked()
                            {
                                state.filter = index;
                            }
                        }
                    });
                });
            let hidden_left = output.state.clamped_offset().x;
            let hidden_right = output.content_size.x - output.inner_rect.width() - hidden_left;
            let fade = 24.0_f32.min(rect.width() / 3.0);
            let strength = |hidden: f32| (hidden / fade).clamp(0.0, 1.0);
            if hidden_left > 0.0 {
                fade_left(
                    &child,
                    output.inner_rect,
                    fade,
                    palette.panel.gamma_multiply(strength(hidden_left)),
                );
            }
            if hidden_right > 0.0 {
                fade_right(
                    &child,
                    output.inner_rect,
                    fade,
                    palette.panel.gamma_multiply(strength(hidden_right)),
                );
            }
        });
    });
    section(ui, "A column that scrolls on above and below", |ui| {
        let size = vec2(260.0, 220.0);
        let (frame, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter().rect_filled(frame, 8.0, palette.panel);
        let mut child = ui.new_child(
            UiBuilder::new()
                .layout(egui::Layout::top_down(egui::Align::Min))
                .max_rect(frame.shrink(8.0)),
        );
        child.set_clip_rect(frame.shrink(8.0).intersect(ui.clip_rect()));
        let output = egui::ScrollArea::vertical()
            .id_salt("zapfast-fade-column")
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                for label in FILTERS.iter().chain(FILTERS.iter()) {
                    ui.add_sized(
                        vec2(ui.available_width(), 30.0),
                        egui::Label::new(
                            egui::RichText::new(*label)
                                .font(regular(14.0))
                                .color(palette.text),
                        ),
                    );
                }
            });
        let above = output.state.clamped_offset().y;
        let below = output.content_size.y - output.inner_rect.height() - above;
        if above > 0.0 {
            fade_top(&child, output.inner_rect, 28.0, palette.panel);
        }
        if below > 0.0 {
            fade_bottom(&child, output.inner_rect, 28.0, palette.panel);
        }
    });
}
