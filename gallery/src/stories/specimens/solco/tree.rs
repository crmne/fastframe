//! Solco's playlist tree rows (ui.rs:35956-36380): folder and playlist rows
//! with counts, a row that turns into a focused name field with its text
//! selected (Enter commits, Escape cancels, clicking away commits), and
//! playlist rows that are drop targets for dragged tracks.

use eframe::egui::{self, Color32, Stroke};
use fastframe_ui::Icon;

use super::super::super::{Story, section};
use super::palette::{Pal, elided_galley, grouped_count, icon_at};

pub(crate) const RENAME: Story = Story {
    name: "Inline rename row",
    slug: "solco-inline-rename",
    description: "A tree row that becomes a focused name field with its name selected: Enter commits, Escape cancels, clicking away commits, an empty name keeps editing; right-click or double-click a row. From Solco, ui.rs:36219.",
    show: show_rename,
};

pub(crate) const DROP: Story = Story {
    name: "Drop target rows",
    slug: "solco-drop-rows",
    description: "Playlist rows that light up as drop targets while tracks are dragged over them and take the tracks when dropped; smart playlists refuse them. From Solco, ui.rs:36103.",
    show: show_drop,
};

const TREE_ROW_HEIGHT: f32 = 26.0;
const NAV_ICON_X: f32 = 16.0;
const NAV_TEXT_X: f32 = 33.0;
const INDENT: f32 = 22.0;

struct Node {
    parent: Option<usize>,
    folder: bool,
    smart: bool,
    name: String,
    count: usize,
}

struct Editor {
    node: usize,
    name: String,
    focus_requested: bool,
}

pub(crate) struct State {
    nodes: Vec<Node>,
    open: Vec<bool>,
    selected: Option<usize>,
    editor: Option<Editor>,
    dropped: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        let node = |parent, folder, smart, name: &str, count| Node {
            parent,
            folder,
            smart,
            name: name.to_owned(),
            count,
        };
        let nodes = vec![
            node(None, true, false, "Friday sets", 0),
            node(Some(0), false, false, "Warm-up, early doors", 38),
            node(
                Some(0),
                false,
                false,
                "Peak time at the Lantern Room with a long name",
                64,
            ),
            node(None, false, true, "Fresh and bright", 1_204),
            node(None, false, false, "Sunday garden", 21),
            node(None, true, false, "Archive", 0),
            node(Some(5), false, false, "Summer 2024", 112),
        ];
        let open = nodes
            .iter()
            .map(|node| node.folder && node.name != "Archive")
            .collect();
        Self {
            nodes,
            open,
            selected: Some(1),
            editor: Some(Editor {
                node: 4,
                name: "Sunday garden".to_owned(),
                focus_requested: true,
            }),
            dropped: None,
        }
    }
}

/// The rounded highlight behind a hovered or selected row (theme.rs:2323).
fn highlight(ui: &egui::Ui, pal: &Pal, rect: egui::Rect, selected: bool) {
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same(5),
        if selected { pal.active } else { pal.hover },
    );
}

fn folder_row(
    ui: &mut egui::Ui,
    pal: &Pal,
    node: &Node,
    depth: usize,
    open: bool,
    children: usize,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), TREE_ROW_HEIGHT),
        egui::Sense::click(),
    );
    if ui.is_rect_visible(rect) {
        let indent = depth as f32 * INDENT;
        if response.hovered() {
            highlight(ui, pal, rect, false);
        }
        icon_at(
            ui,
            if open {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            },
            egui::pos2(rect.left() + 8.0 + indent, rect.center().y),
            12.0,
            pal.dim,
        );
        icon_at(
            ui,
            Icon::Folder,
            egui::pos2(rect.left() + NAV_ICON_X + 11.0 + indent, rect.center().y),
            15.0,
            pal.secondary,
        );
        let count = children.to_string();
        let count_width = count.len() as f32 * 7.0 + 10.0;
        let galley = elided_galley(
            ui,
            &node.name,
            egui::FontId::proportional(13.0),
            pal.text,
            rect.width() - NAV_TEXT_X - 11.0 - indent - count_width,
        );
        ui.painter().galley(
            egui::pos2(
                rect.left() + NAV_TEXT_X + 11.0 + indent,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            pal.text,
        );
        ui.painter().text(
            egui::pos2(rect.right() - 2.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            count,
            egui::FontId::proportional(12.0),
            pal.dim,
        );
    }
    response
}

fn leaf_icon(node: &Node) -> Icon {
    if node.smart { Icon::Filter } else { Icon::Menu }
}

fn leaf_row(
    ui: &mut egui::Ui,
    pal: &Pal,
    node: &Node,
    depth: usize,
    selected: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), TREE_ROW_HEIGHT),
        egui::Sense::click(),
    );
    if ui.is_rect_visible(rect) {
        let indent = depth as f32 * INDENT;
        if selected || response.hovered() {
            highlight(ui, pal, rect, selected);
        }
        icon_at(
            ui,
            leaf_icon(node),
            egui::pos2(rect.left() + NAV_ICON_X + indent, rect.center().y),
            15.0,
            if selected { pal.accent } else { pal.dim },
        );
        let count = grouped_count(node.count);
        let count_width = count.len() as f32 * 7.0 + 10.0;
        let galley = elided_galley(
            ui,
            &node.name,
            egui::FontId::proportional(13.0),
            pal.text,
            rect.width() - NAV_TEXT_X - indent - count_width,
        );
        let elided = galley.elided;
        ui.painter().galley(
            egui::pos2(
                rect.left() + NAV_TEXT_X + indent,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            pal.text,
        );
        ui.painter().text(
            egui::pos2(rect.right() - 2.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            count,
            egui::FontId::proportional(12.0),
            if selected { pal.secondary } else { pal.dim },
        );
        if elided {
            return response.on_hover_text(&node.name);
        }
    }
    response
}

enum EditorAction {
    Commit,
    Cancel,
}

/// The row as a name field (ui.rs:36219).
fn editor_row(
    ui: &mut egui::Ui,
    pal: &Pal,
    node: &Node,
    editor: &mut Editor,
    depth: usize,
) -> Option<EditorAction> {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), TREE_ROW_HEIGHT),
        egui::Sense::hover(),
    );
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::ZERO, pal.active);
    let indent = depth as f32 * INDENT;
    let icon = if node.folder {
        Icon::Folder
    } else {
        leaf_icon(node)
    };
    icon_at(
        ui,
        icon,
        egui::pos2(rect.left() + NAV_ICON_X + indent, rect.center().y),
        15.0,
        pal.accent,
    );
    let edit_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + NAV_TEXT_X + indent, rect.top() + 2.0),
        egui::pos2(rect.right() - 2.0, rect.bottom() - 2.0),
    );
    let mut edit_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(edit_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let mut output = egui::TextEdit::singleline(&mut editor.name)
        .id(ui.make_persistent_id(("solco-rename", editor.node)))
        .hint_text(if node.folder {
            "Folder name"
        } else {
            "Playlist name"
        })
        .desired_width(f32::INFINITY)
        .font(egui::FontId::proportional(13.0))
        .text_color(pal.text)
        .align(egui::Align2::LEFT_CENTER)
        .frame(
            egui::Frame::new()
                .fill(pal.background)
                .stroke(Stroke::new(1.0, pal.accent))
                .corner_radius(2.0)
                .inner_margin(egui::Margin::symmetric(5, 1)),
        )
        .show(&mut edit_ui);
    let response = &output.response;
    if editor.focus_requested {
        response.request_focus();
        let selection = egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(editor.name.chars().count()),
        );
        output.state.cursor.set_char_range(Some(selection));
        output.state.store(ui.ctx(), response.id);
        editor.focus_requested = false;
    }
    let (escape, enter, pointer_pressed) = ui.input(|input| {
        (
            input.key_pressed(egui::Key::Escape),
            input.key_pressed(egui::Key::Enter),
            input.pointer.any_pressed(),
        )
    });
    let focused = response.has_focus() || response.lost_focus();
    if escape && focused {
        Some(EditorAction::Cancel)
    } else if enter && focused {
        if editor.name.trim().is_empty() {
            editor.focus_requested = true;
            None
        } else {
            Some(EditorAction::Commit)
        }
    } else if response.lost_focus() && pointer_pressed {
        Some(if editor.name.trim().is_empty() {
            EditorAction::Cancel
        } else {
            EditorAction::Commit
        })
    } else {
        if response.lost_focus() {
            editor.focus_requested = true;
        }
        None
    }
}

/// A dragged track's payload.
#[derive(Clone)]
struct TrackPayload(&'static str);

/// The tree's rows under `parent`, recursively.
fn children(
    ui: &mut egui::Ui,
    pal: &Pal,
    state: &mut State,
    parent: Option<usize>,
    depth: usize,
    drops: bool,
) {
    let ids = (0..state.nodes.len())
        .filter(|&index| state.nodes[index].parent == parent)
        .collect::<Vec<_>>();
    for id in ids {
        if let Some(editor) = state.editor.as_mut().filter(|editor| editor.node == id) {
            match editor_row(ui, pal, &state.nodes[id], editor, depth) {
                Some(EditorAction::Commit) => {
                    state.nodes[id].name = editor.name.trim().to_owned();
                    state.editor = None;
                }
                Some(EditorAction::Cancel) => state.editor = None,
                None => {}
            }
            if state.nodes[id].folder && state.open[id] {
                children(ui, pal, state, Some(id), depth + 1, drops);
            }
            continue;
        }
        let node = &state.nodes[id];
        let response = if node.folder {
            let count = state
                .nodes
                .iter()
                .filter(|child| child.parent == Some(id))
                .count();
            let response = folder_row(ui, pal, node, depth, state.open[id], count);
            if response.clicked() {
                state.open[id] = !state.open[id];
            }
            response
        } else if drops && !node.smart {
            let selected = state.selected == Some(id);
            let (inner, dropped) = ui
                .scope(|ui| {
                    ui.visuals_mut().widgets.inactive.bg_fill = Color32::TRANSPARENT;
                    ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                    ui.dnd_drop_zone::<TrackPayload, _>(egui::Frame::NONE, |ui| {
                        leaf_row(ui, pal, node, depth, selected)
                    })
                })
                .inner;
            if let Some(payload) = dropped {
                state.nodes[id].count += 1;
                state.dropped = Some(format!("Added “{}” to {}", payload.0, state.nodes[id].name));
            }
            inner.inner
        } else {
            leaf_row(ui, pal, node, depth, state.selected == Some(id))
        };
        if response.clicked() && !state.nodes[id].folder {
            state.selected = Some(id);
        }
        let rename = |state: &mut State| {
            state.editor = Some(Editor {
                node: id,
                name: state.nodes[id].name.clone(),
                focus_requested: true,
            });
        };
        if response.double_clicked() {
            rename(state);
        }
        response.context_menu(|ui| {
            if ui.button("Rename…").clicked() {
                rename(state);
                ui.close();
            }
        });
        if state.nodes[id].folder && state.open[id] {
            children(ui, pal, state, Some(id), depth + 1, drops);
        }
    }
}

fn sidebar(ui: &mut egui::Ui, pal: &Pal, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line_soft))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(8, 8))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(280.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                add(ui);
            });
        });
}

fn show_rename(ui: &mut egui::Ui, all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    let state = &mut all.specimens.solco.tree;
    section(
        ui,
        "Playlist tree: “Sunday garden” is being renamed",
        |ui| {
            sidebar(ui, &pal, |ui| children(ui, &pal, state, None, 0, false));
        },
    );
}

fn show_drop(ui: &mut egui::Ui, all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    let state = &mut all.specimens.solco.tree;
    section(ui, "Drag a track onto a playlist", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for title in ["Lantern Season", "Paper Harbour", "Slow Engine"] {
                let id = egui::Id::unique(("solco-drag-track", title));
                ui.dnd_drag_source(id, TrackPayload(title), |ui| {
                    egui::Frame::new()
                        .fill(pal.surface)
                        .stroke(Stroke::new(1.0, pal.line))
                        .corner_radius(4)
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(title).size(13.0).color(pal.text));
                        });
                });
            }
        });
        sidebar(ui, &pal, |ui| {
            let editor = state.editor.take();
            children(ui, &pal, state, None, 0, true);
            if state.editor.is_none() {
                state.editor = editor;
            }
        });
        if let Some(message) = &state.dropped {
            ui.label(egui::RichText::new(message).size(12.0).color(pal.secondary));
        }
    });
}
