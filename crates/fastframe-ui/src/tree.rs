//! Trees of expandable items.

use std::borrow::Cow;
use std::collections::BTreeSet;

use egui::{Color32, Event, Key, Rect, Response, Role, Sense, Stroke, Ui, Vec2, WidgetInfo, pos2};

use crate::keys::consume_plain_key;
use crate::list::{ListItemLook, glyphs, list_item_with};
use crate::{Tokens, VirtualList, tokens};

/// The size of a row's chevron and icon, in points.
const ICON: f32 = 16.0;

/// One item of a [`Tree`]: a leaf, or a folder with children.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[must_use = "give it to a tree or add it with `.child(item)`"]
pub struct TreeItem {
    /// What the item is known by, unique in the tree.
    pub id: String,
    /// The text shown.
    pub label: String,
    /// The items under this one.
    pub children: Vec<TreeItem>,
    /// Whether this is a folder even without children: its children load
    /// when it is first expanded.
    pub folder: bool,
    /// Whether the item is greyed out and cannot be chosen.
    pub disabled: bool,
}

impl TreeItem {
    /// A leaf item.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            ..Self::default()
        }
    }

    /// Adds a child, making this a folder.
    pub fn child(mut self, child: TreeItem) -> Self {
        self.children.push(child);
        self
    }

    /// Adds children, making this a folder.
    pub fn children(mut self, children: impl IntoIterator<Item = TreeItem>) -> Self {
        self.children.extend(children);
        self
    }

    /// Makes this a folder whose children are not loaded yet: expanding it
    /// asks for them ([`TreeResponse::load_children`]) and shows a loading
    /// row until they come.
    pub fn lazy(mut self) -> Self {
        self.folder = true;
        self
    }

    /// Greys the item out.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the item has children, or will have.
    #[must_use]
    pub fn is_folder(&self) -> bool {
        self.folder || !self.children.is_empty()
    }
}

/// What a [`Tree`] keeps between frames: which folders are open and which
/// item is selected. Keep one per tree, in your state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TreeState {
    /// The ids of the expanded folders.
    pub expanded: BTreeSet<String>,
    /// The id of the selected item.
    pub selected: Option<String>,
    typed: (String, f64),
    reveal: bool,
}

impl TreeState {
    /// Opens the folder `id`.
    pub fn expand(&mut self, id: impl Into<String>) {
        self.expanded.insert(id.into());
    }

    /// Closes the folder `id`.
    pub fn collapse(&mut self, id: &str) {
        self.expanded.remove(id);
    }

    /// Whether the folder `id` is open.
    #[must_use]
    pub fn is_expanded(&self, id: &str) -> bool {
        self.expanded.contains(id)
    }

    /// Selects `id`, opens every folder above it and scrolls it into view
    /// on the next frame. Returns `false` if `items` has no such item.
    pub fn reveal(&mut self, items: &[TreeItem], id: &str) -> bool {
        fn path<'a>(items: &'a [TreeItem], id: &str, trail: &mut Vec<&'a str>) -> bool {
            for item in items {
                if item.id == id {
                    return true;
                }
                trail.push(&item.id);
                if path(&item.children, id, trail) {
                    return true;
                }
                trail.pop();
            }
            false
        }
        let mut trail = Vec::new();
        if !path(items, id, &mut trail) {
            return false;
        }
        for ancestor in trail {
            self.expanded.insert(ancestor.to_owned());
        }
        self.selected = Some(id.to_owned());
        self.reveal = true;
        true
    }
}

/// What happened to a [`Tree`] this frame.
#[derive(Clone, Debug)]
pub struct TreeResponse {
    /// The tree as a whole.
    pub response: Response,
    /// The item clicked this frame.
    pub clicked: Option<String>,
    /// The leaf chosen with Enter or a double click.
    pub activated: Option<String>,
    /// The item right-clicked this frame, to open a context menu on.
    pub secondary_clicked: Option<String>,
    /// Whether the selection moved this frame.
    pub selection_changed: bool,
    /// The folder opened this frame.
    pub expanded: Option<String>,
    /// The folder closed this frame.
    pub collapsed: Option<String>,
    /// A folder opened this frame whose children are not loaded yet: load
    /// them and add them to its item.
    pub load_children: Option<String>,
}

/// One visible row of a tree, flattened.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Row<'a> {
    pub(crate) item: Option<&'a TreeItem>,
    pub(crate) depth: usize,
    pub(crate) parent: Option<usize>,
    pub(crate) expanded: bool,
}

impl Row<'_> {
    fn folder(&self) -> bool {
        self.item.is_some_and(TreeItem::is_folder)
    }
}

/// The rows a tree shows: each item, then the children of the open
/// folders under it. An open folder whose children are not loaded yet
/// gets a loading row (`item: None`).
pub(crate) fn flatten<'a>(items: &'a [TreeItem], expanded: &BTreeSet<String>) -> Vec<Row<'a>> {
    fn walk<'a>(
        items: &'a [TreeItem],
        depth: usize,
        parent: Option<usize>,
        expanded: &BTreeSet<String>,
        rows: &mut Vec<Row<'a>>,
    ) {
        for item in items {
            let open = item.is_folder() && expanded.contains(&item.id);
            let index = rows.len();
            rows.push(Row {
                item: Some(item),
                depth,
                parent,
                expanded: open,
            });
            if open {
                if item.children.is_empty() {
                    rows.push(Row {
                        item: None,
                        depth: depth + 1,
                        parent: Some(index),
                        expanded: false,
                    });
                } else {
                    walk(&item.children, depth + 1, Some(index), expanded, rows);
                }
            }
        }
    }
    let mut rows = Vec::new();
    walk(items, 0, None, expanded, &mut rows);
    rows
}

/// A key a tree acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TreeKey {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Enter,
}

/// What a key does to a tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TreeAction {
    Select(usize),
    Expand(usize),
    Collapse(usize),
    Confirm(usize),
    Nothing,
}

/// What `key` does with row `selected` of `rows` selected. Up and Down
/// wrap at the ends, as gpui-kit's; Right opens a closed folder or steps
/// into an open one, Left closes an open folder or steps out to the
/// parent; Enter toggles a folder or activates a leaf.
pub(crate) fn key_action(rows: &[Row<'_>], selected: Option<usize>, key: TreeKey) -> TreeAction {
    let len = rows.len();
    if len == 0 {
        return TreeAction::Nothing;
    }
    let Some(current) = selected.filter(|&index| index < len) else {
        return match key {
            TreeKey::Up | TreeKey::End => TreeAction::Select(len - 1),
            _ => TreeAction::Select(0),
        };
    };
    let row = &rows[current];
    match key {
        TreeKey::Up => TreeAction::Select(current.checked_sub(1).unwrap_or(len - 1)),
        TreeKey::Down => TreeAction::Select(if current + 1 < len { current + 1 } else { 0 }),
        TreeKey::Home => TreeAction::Select(0),
        TreeKey::End => TreeAction::Select(len - 1),
        TreeKey::Right if row.folder() && !row.expanded => TreeAction::Expand(current),
        TreeKey::Right if row.folder() && current + 1 < len => TreeAction::Select(current + 1),
        TreeKey::Left if row.folder() && row.expanded => TreeAction::Collapse(current),
        TreeKey::Left => row.parent.map_or(TreeAction::Nothing, TreeAction::Select),
        TreeKey::Enter if row.folder() => {
            if row.expanded {
                TreeAction::Collapse(current)
            } else {
                TreeAction::Expand(current)
            }
        }
        TreeKey::Enter if row.item.is_some() => TreeAction::Confirm(current),
        _ => TreeAction::Nothing,
    }
}

/// An expandable tree of items, as gpui-kit's `Tree`: rows indented by
/// level with a chevron, a folder or file icon and indent guides, one
/// selected item, and only the rows in view laid out.
///
/// One Tab stop: Up and Down move the selection, Right opens a folder (or
/// steps into it), Left closes it (or steps out to its parent), Enter and
/// Space open a folder or choose a leaf, and typing jumps to the next item
/// whose label starts with the letters typed.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, state: &mut fastframe_ui::TreeState) {
/// use fastframe_ui::{Tree, TreeItem};
///
/// let items = vec![
///     TreeItem::new("src", "src").children([
///         TreeItem::new("src/main.rs", "main.rs"),
///         TreeItem::new("src/lib.rs", "lib.rs"),
///     ]),
///     TreeItem::new("Cargo.toml", "Cargo.toml"),
/// ];
/// let response = Tree::new(state, &items).show(ui);
/// if let Some(id) = response.activated {
///     println!("Open {id}");
/// }
/// # }
/// ```
#[must_use = "show it with `.show(ui)`"]
#[derive(Debug)]
pub struct Tree<'a> {
    state: &'a mut TreeState,
    items: &'a [TreeItem],
    indent_guides: bool,
    chevrons: bool,
    icons: bool,
    row_height: Option<f32>,
    max_height: Option<f32>,
    accessible_label: Cow<'a, str>,
    salt: egui::IdSalt,
}

impl<'a> Tree<'a> {
    /// A tree of `items`, its open folders and selection in `state`.
    pub fn new(state: &'a mut TreeState, items: &'a [TreeItem]) -> Self {
        Self {
            state,
            items,
            indent_guides: true,
            chevrons: true,
            icons: true,
            row_height: None,
            max_height: None,
            accessible_label: Cow::Borrowed(""),
            salt: egui::IdSalt::new("fastframe_tree"),
        }
    }

    /// Draws a faint line down each level (`true`).
    pub fn indent_guides(mut self, guides: bool) -> Self {
        self.indent_guides = guides;
        self
    }

    /// Draws a chevron before each folder (`true`).
    pub fn chevrons(mut self, chevrons: bool) -> Self {
        self.chevrons = chevrons;
        self
    }

    /// Draws a folder or file icon before each label (`true`).
    pub fn icons(mut self, icons: bool) -> Self {
        self.icons = icons;
        self
    }

    /// How tall each row is, instead of the theme's
    /// [`tree_row`](crate::Metrics::tree_row) height (28 points in
    /// gpui-kit's).
    pub fn row_height(mut self, height: f32) -> Self {
        self.row_height = Some(height.max(1.0));
        self
    }

    /// At most this tall, in points; the rows scroll beyond it.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self
    }

    /// What a screen reader calls the tree.
    pub fn accessibility_label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.accessible_label = label.into();
        self
    }

    /// A salt for the tree's id, when several share a parent.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.salt = egui::IdSalt::new(salt);
        self
    }

    /// Shows the tree, each row its item's label.
    pub fn show(self, ui: &mut Ui) -> TreeResponse {
        self.show_rows(ui, |ui, item| {
            ui.add(egui::Label::new(&item.label).truncate().selectable(false));
        })
    }

    /// Shows the tree, `content` drawing each row after its chevron and
    /// icon.
    #[allow(
        clippy::too_many_lines,
        reason = "one pass over the tree's parts, in drawing order"
    )]
    pub fn show_rows(self, ui: &mut Ui, content: impl FnMut(&mut Ui, &TreeItem)) -> TreeResponse {
        // Top to bottom whatever the caller's layout: the tree measures
        // itself by how far it moved the cursor down.
        ui.vertical(|ui| self.show_rows_top_down(ui, content)).inner
    }

    fn show_rows_top_down(
        self,
        ui: &mut Ui,
        mut content: impl FnMut(&mut Ui, &TreeItem),
    ) -> TreeResponse {
        let theme = tokens(ui.ctx());
        let id = ui.make_persistent_id(self.salt);
        let enabled = ui.is_enabled();
        let state = self.state;
        let mut events = Events::default();
        let mut rows = flatten(self.items, &state.expanded);
        let mut selected = state.selected.as_ref().and_then(|selected| {
            rows.iter()
                .position(|row| row.item.is_some_and(|item| item.id == *selected))
        });

        let focused = ui.memory(|memory| memory.has_focus(id));
        if focused && enabled {
            let key = ui.input_mut(|input| {
                [
                    (Key::ArrowUp, TreeKey::Up),
                    (Key::ArrowDown, TreeKey::Down),
                    (Key::ArrowLeft, TreeKey::Left),
                    (Key::ArrowRight, TreeKey::Right),
                    (Key::Home, TreeKey::Home),
                    (Key::End, TreeKey::End),
                    (Key::Enter, TreeKey::Enter),
                    (Key::Space, TreeKey::Enter),
                ]
                .into_iter()
                .find(|(key, _)| consume_plain_key(input, *key))
                .map(|(_, key)| key)
            });
            if let Some(key) = key {
                apply(
                    key_action(&rows, selected, key),
                    &rows,
                    state,
                    &mut events,
                    &mut selected,
                );
            }
            let typed = ui.input(|input| {
                input
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        Event::Text(text) if text != " " => Some(text.clone()),
                        _ => None,
                    })
                    .collect::<String>()
            });
            if !typed.is_empty() {
                let now = ui.input(|input| input.time);
                if now - state.typed.1 > 1.0 {
                    state.typed.0.clear();
                }
                state.typed.0.push_str(&typed);
                state.typed.1 = now;
                let found =
                    crate::list::type_ahead(rows.len(), selected, &state.typed.0, |index| {
                        rows[index]
                            .item
                            .map(|item| item.label.clone())
                            .unwrap_or_default()
                    });
                if let Some(found) = found {
                    apply(
                        TreeAction::Select(found),
                        &rows,
                        state,
                        &mut events,
                        &mut selected,
                    );
                }
            }
        }

        // Keys may have opened or closed a folder: show it this frame.
        if events.expanded.is_some() || events.collapsed.is_some() {
            rows = flatten(self.items, &state.expanded);
            selected = state.selected.as_ref().and_then(|selected| {
                rows.iter()
                    .position(|row| row.item.is_some_and(|item| item.id == *selected))
            });
        }

        let top = ui.cursor().min;
        let mut list = VirtualList::new(rows.len())
            .row_height(
                self.row_height
                    .unwrap_or(theme.shape.metrics.tree_row.height),
            )
            .id_salt(id.with("rows"))
            .row_id(|index| rows[index].item.map(|item| item.id.as_str()));
        if let Some(height) = self.max_height {
            list = list.max_height(height);
        }
        if state.reveal
            && let Some(index) = selected
        {
            list = list.scroll_to(index, None);
        }
        state.reveal = false;
        let mut clicked_row = None;
        let mut double_clicked_row = None;
        list.show(ui, |ui, index| {
            let row = rows[index];
            let selected_row = selected == Some(index);
            let disabled = !enabled || row.item.is_some_and(|item| item.disabled);
            let indent = theme.shape.metrics.tree_indent * row.depth as f32;
            let response = list_item_with(
                ui,
                &theme,
                ListItemLook {
                    selected: selected_row,
                    outlined: false,
                    disabled: disabled || row.item.is_none(),
                    draggable: false,
                },
                &theme.shape.metrics.tree_row,
                indent,
                |ui, _hovered| {
                    crate::derived_style::set_derived_style(
                        ui,
                        "fastframe_ui::tree_row",
                        |style| {
                            style.spacing.item_spacing.x = 0.0;
                        },
                    );
                    let color = if disabled {
                        theme.muted_foreground
                    } else {
                        theme.foreground
                    };
                    if self.chevrons {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
                        if row.folder() {
                            let angle = if row.expanded {
                                0.0
                            } else {
                                -std::f32::consts::FRAC_PI_2
                            };
                            crate::alert::icons::chevron_rotated(
                                ui.painter(),
                                rect.shrink(2.0),
                                theme.muted_foreground,
                                angle,
                            );
                        }
                        let space = crate::theme::spacing(ui.ctx());
                        ui.add_space(space.xsmall);
                    }
                    match row.item {
                        Some(item) => {
                            if self.icons {
                                let (rect, _) =
                                    ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
                                let icon_color = crate::color::with_opacity(color, 0.8);
                                if item.is_folder() && row.expanded {
                                    glyphs::folder_open(ui.painter(), rect.shrink(1.0), icon_color);
                                } else if item.is_folder() {
                                    glyphs::folder(ui.painter(), rect.shrink(1.0), icon_color);
                                } else {
                                    glyphs::file(ui.painter(), rect.shrink(1.0), icon_color);
                                }
                                let space = crate::theme::spacing(ui.ctx());
                                ui.add_space(space.small);
                            }
                            content(ui, item);
                        }
                        None => {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
                            crate::paint::spinner(
                                ui,
                                ui.painter(),
                                rect.shrink(2.0),
                                theme.muted_foreground,
                            );
                            let space = crate::theme::spacing(ui.ctx());
                            ui.add_space(space.small);
                            ui.label(
                                egui::RichText::new("Loading...").color(theme.muted_foreground),
                            );
                        }
                    }
                },
            );
            if self.indent_guides {
                paint_guides(ui, &theme, response.rect, row.depth);
            }
            let label = row.item.map_or("Loading...", |item| item.label.as_str());
            response.widget_info(|| {
                let mut info = WidgetInfo::labeled(Role::TreeItem, !disabled, label);
                info.selected = Some(selected_row);
                info
            });
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_level(row.depth + 1);
                if row.folder() {
                    node.set_expanded(row.expanded);
                }
            });
            if disabled || row.item.is_none() {
                return;
            }
            if response.clicked() {
                clicked_row = Some(index);
            }
            if response.double_clicked() {
                double_clicked_row = Some(index);
            }
            if response.secondary_clicked() {
                events.secondary_clicked = row.item.map(|item| item.id.clone());
            }
        });
        if let Some(index) = clicked_row {
            events.clicked = rows[index].item.map(|item| item.id.clone());
            apply(
                TreeAction::Select(index),
                &rows,
                state,
                &mut events,
                &mut selected,
            );
            state.reveal = false;
            // A click on a folder opens or closes it, as gpui-kit's.
            if rows[index].folder() {
                let action = if rows[index].expanded {
                    TreeAction::Collapse(index)
                } else {
                    TreeAction::Expand(index)
                };
                apply(action, &rows, state, &mut events, &mut selected);
            }
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        if let Some(index) = double_clicked_row
            && !rows[index].folder()
        {
            apply(
                TreeAction::Confirm(index),
                &rows,
                state,
                &mut events,
                &mut selected,
            );
        }

        let rect = Rect::from_min_max(top, pos2(ui.max_rect().right(), ui.cursor().top()));
        let sense = if enabled {
            Sense::focusable_noninteractive()
        } else {
            Sense::hover()
        };
        let response = ui.interact(rect, id, sense);
        if response.has_focus() {
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    id,
                    egui::EventFilter {
                        tab: false,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: false,
                    },
                );
            });
        }
        let accessible_label = self.accessible_label.clone();
        response.widget_info(|| WidgetInfo::labeled(Role::Tree, enabled, &accessible_label));
        TreeResponse {
            response,
            clicked: events.clicked,
            activated: events.activated,
            secondary_clicked: events.secondary_clicked,
            selection_changed: events.selection_changed,
            expanded: events.expanded,
            collapsed: events.collapsed,
            load_children: events.load_children,
        }
    }
}

/// What a tree gathers while it is drawn.
#[derive(Default)]
struct Events {
    clicked: Option<String>,
    activated: Option<String>,
    secondary_clicked: Option<String>,
    selection_changed: bool,
    expanded: Option<String>,
    collapsed: Option<String>,
    load_children: Option<String>,
}

/// Where the indent guide of level `level` runs in `theme`: under the
/// middle of that level's chevron.
pub(crate) fn guide_x(theme: &Tokens, row_left: f32, level: usize) -> f32 {
    let row = &theme.shape.metrics.tree_row;
    row_left
        + row.inset
        + row.padding.x
        + theme.shape.metrics.tree_indent * level as f32
        + ICON / 2.0
}

/// The guide lines down a row at `depth`, one per level above it.
fn paint_guides(ui: &Ui, theme: &Tokens, rect: Rect, depth: usize) {
    let color: Color32 = theme.border;
    for level in 0..depth {
        let x = (guide_x(theme, rect.left(), level)).round() + 0.5;
        ui.painter()
            .vline(x, rect.y_range(), Stroke::new(1.0, color));
    }
}

/// Applies a key's or a click's `action` to the tree.
fn apply(
    action: TreeAction,
    rows: &[Row<'_>],
    state: &mut TreeState,
    events: &mut Events,
    selected: &mut Option<usize>,
) {
    match action {
        TreeAction::Select(index) => {
            if let Some(item) = rows[index].item {
                events.selection_changed |= state.selected.as_deref() != Some(&item.id);
                state.selected = Some(item.id.clone());
                *selected = Some(index);
                state.reveal = true;
            }
        }
        TreeAction::Expand(index) => {
            if let Some(item) = rows[index].item {
                state.expanded.insert(item.id.clone());
                events.expanded = Some(item.id.clone());
                if item.children.is_empty() {
                    events.load_children = Some(item.id.clone());
                }
            }
        }
        TreeAction::Collapse(index) => {
            if let Some(item) = rows[index].item {
                state.expanded.remove(&item.id);
                events.collapsed = Some(item.id.clone());
            }
        }
        TreeAction::Confirm(index) => {
            if let Some(item) = rows[index].item.filter(|item| !item.disabled) {
                events.activated = Some(item.id.clone());
            }
        }
        TreeAction::Nothing => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_and_its_response_print_for_debugging() {
        let mut state = TreeState::default();
        let items = items();
        let tree = format!("{:?}", Tree::new(&mut state, &items));
        assert!(tree.starts_with("Tree {"), "{tree}");
        let mut response = None;
        crate::test_ui(|ui| {
            response = Some(Tree::new(&mut state, &items).show(ui));
        });
        let response = format!("{:?}", response.expect("the tree was shown"));
        assert!(response.contains("activated: None"), "{response}");
    }

    fn items() -> Vec<TreeItem> {
        vec![
            TreeItem::new("a", "Alpha").children([
                TreeItem::new("a1", "One"),
                TreeItem::new("a2", "Two").lazy(),
            ]),
            TreeItem::new("b", "Beta"),
        ]
    }

    #[test]
    fn only_open_folders_show_their_children() {
        let items = items();
        let mut expanded = BTreeSet::new();
        assert_eq!(flatten(&items, &expanded).len(), 2);
        expanded.insert("a".to_owned());
        let rows = flatten(&items, &expanded);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[1].depth, 1);
        assert_eq!(rows[1].parent, Some(0));
        // An open lazy folder gets a loading row.
        expanded.insert("a2".to_owned());
        let rows = flatten(&items, &expanded);
        assert_eq!(rows.len(), 5);
        assert!(rows[3].item.is_none());
        assert_eq!(rows[3].depth, 2);
    }

    #[test]
    fn arrows_open_close_and_move() {
        let items = items();
        let mut expanded = BTreeSet::new();
        let rows = flatten(&items, &expanded);
        assert_eq!(
            key_action(&rows, Some(0), TreeKey::Right),
            TreeAction::Expand(0)
        );
        assert_eq!(
            key_action(&rows, Some(0), TreeKey::Left),
            TreeAction::Nothing
        );
        assert_eq!(
            key_action(&rows, Some(1), TreeKey::Down),
            TreeAction::Select(0)
        );
        assert_eq!(
            key_action(&rows, Some(0), TreeKey::Up),
            TreeAction::Select(1)
        );
        assert_eq!(
            key_action(&rows, Some(1), TreeKey::Enter),
            TreeAction::Confirm(1)
        );
        expanded.insert("a".to_owned());
        let rows = flatten(&items, &expanded);
        assert_eq!(
            key_action(&rows, Some(0), TreeKey::Right),
            TreeAction::Select(1)
        );
        assert_eq!(
            key_action(&rows, Some(0), TreeKey::Left),
            TreeAction::Collapse(0)
        );
        assert_eq!(
            key_action(&rows, Some(2), TreeKey::Left),
            TreeAction::Select(0)
        );
        assert_eq!(
            key_action(&rows, None, TreeKey::Down),
            TreeAction::Select(0)
        );
    }

    #[test]
    fn revealing_an_item_opens_its_folders() {
        let items = items();
        let mut state = TreeState::default();
        assert!(state.reveal(&items, "a2"));
        assert!(state.is_expanded("a"));
        assert_eq!(state.selected.as_deref(), Some("a2"));
        assert!(!state.reveal(&items, "nowhere"));
    }

    #[test]
    fn guides_run_under_each_levels_chevron() {
        assert_eq!(guide_x(&Tokens::light(), 0.0, 0), 24.0);
        assert_eq!(guide_x(&Tokens::light(), 0.0, 2), 56.0);
    }

    #[test]
    fn a_tree_lays_out_its_rows() {
        let items = items();
        let mut state = TreeState::default();
        state.expand("a");
        let mut labels = Vec::new();
        crate::test_ui(|ui| {
            labels.clear();
            Tree::new(&mut state, &items).show_rows(ui, |ui, item| {
                labels.push(item.label.clone());
                ui.label(&item.label);
            });
        });
        assert_eq!(labels, vec!["Alpha", "One", "Two", "Beta"]);
    }

    #[test]
    fn only_plain_keys_move_or_choose_in_a_tree() {
        let ctx = egui::Context::default();
        let items = items();
        let mut state = TreeState {
            selected: Some("b".to_owned()),
            ..TreeState::default()
        };
        let run = |events: Vec<egui::Event>, state: &mut TreeState| {
            let mut out = None;
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            crate::input::test_frame(&ctx, input, |ui| {
                let shown = Tree::new(state, &items).show(ui);
                if !shown.response.has_focus() {
                    ui.memory_mut(|memory| memory.request_focus(shown.response.id));
                }
                out = Some(shown);
            });
            out.expect("the tree was shown")
        };
        let press = crate::keys::press;
        run(vec![], &mut state);
        run(vec![], &mut state);
        for modifiers in [egui::Modifiers::SHIFT, egui::Modifiers::ALT] {
            for key in [Key::ArrowUp, Key::Home, Key::Enter, Key::Space] {
                let out = run(vec![press(key, modifiers)], &mut state);
                assert_eq!(out.activated, None, "{key:?} {modifiers:?}");
                assert_eq!(
                    state.selected.as_deref(),
                    Some("b"),
                    "{key:?} {modifiers:?}"
                );
            }
        }
        let out = run(vec![press(Key::Enter, egui::Modifiers::NONE)], &mut state);
        assert_eq!(out.activated.as_deref(), Some("b"));
        run(vec![press(Key::ArrowUp, egui::Modifiers::NONE)], &mut state);
        assert_eq!(state.selected.as_deref(), Some("a"));
    }
}
