//! A grid whose items the person drags and resizes into place, as
//! gpui-kit's `GridLayout`: items in grid cells on a fixed number of
//! columns, pushed out of each other's way and floated up as space opens,
//! a dashed placeholder where a dragged item will land, a grip in each
//! item's corner, and the keyboard moving and resizing the selected item.
//!
//! The same grid lays out read-only tiles: give it areas and turn dragging
//! and resizing off, and its responsive column counts reflow the tiles for
//! a narrow width.

mod layout;

use std::borrow::Cow;

use egui::emath::GuiRounding as _;
use egui::{
    Color32, CornerRadius, Key, Modifiers, Pos2, Rect, Response, Role, Sense, Shadow, Shape,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::color::with_opacity;
use crate::{paint, tokens};
use layout::LayoutRules;

/// An axis a grid compacts along.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum GridAxis {
    /// Items float toward the leading edge, wrapping into rows.
    Horizontal,
    /// Items float up.
    Vertical,
}

/// Where one item sits in a [`GridLayout`], in zero-based grid cells.
///
/// A layout is a list of areas keyed by `id`, which is what an app saves
/// to restore the person's arrangement. Every field after the place has a
/// serde default, so a layout saved with only the place still loads.
///
/// ```
/// use fastframe_ui::GridArea;
///
/// let revenue = GridArea::new("revenue").col_span(6).row_span(4).min_span(3, 2);
/// assert_eq!(revenue.col_span, 6);
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct GridArea {
    /// The stable identity that pairs the area with its content.
    pub id: String,
    /// The leading column, from zero.
    pub col: usize,
    /// The top row, from zero.
    pub row: usize,
    /// The number of columns covered; at least 1.
    pub col_span: usize,
    /// The number of rows covered; at least 1.
    pub row_span: usize,
    /// The fewest columns a resize may leave the item.
    #[serde(default = "one")]
    pub min_col_span: usize,
    /// The fewest rows a resize may leave the item.
    #[serde(default = "one")]
    pub min_row_span: usize,
    /// The most columns a resize may give the item; `None` allows the
    /// full width.
    #[serde(default)]
    pub max_col_span: Option<usize>,
    /// The most rows a resize may give the item; `None` is unbounded.
    #[serde(default)]
    pub max_row_span: Option<usize>,
    /// A locked item is neither dragged, resized nor pushed; others flow
    /// around it.
    #[serde(default)]
    pub locked: bool,
}

fn one() -> usize {
    1
}

impl GridArea {
    /// A one-cell area at the top-leading corner.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            col: 0,
            row: 0,
            col_span: 1,
            row_span: 1,
            min_col_span: 1,
            min_row_span: 1,
            max_col_span: None,
            max_row_span: None,
            locked: false,
        }
    }

    /// The leading column, from zero.
    #[must_use]
    pub fn col(mut self, col: usize) -> Self {
        self.col = col;
        self
    }

    /// The top row, from zero.
    #[must_use]
    pub fn row(mut self, row: usize) -> Self {
        self.row = row;
        self
    }

    /// How many columns the item covers.
    #[must_use]
    pub fn col_span(mut self, col_span: usize) -> Self {
        self.col_span = col_span.max(1);
        self
    }

    /// How many rows the item covers.
    #[must_use]
    pub fn row_span(mut self, row_span: usize) -> Self {
        self.row_span = row_span.max(1);
        self
    }

    /// The fewest columns and rows a resize may leave the item.
    #[must_use]
    pub fn min_span(mut self, col_span: usize, row_span: usize) -> Self {
        self.min_col_span = col_span.max(1);
        self.min_row_span = row_span.max(1);
        self
    }

    /// The most columns and rows a resize may give the item.
    #[must_use]
    pub fn max_span(mut self, col_span: usize, row_span: usize) -> Self {
        self.max_col_span = Some(col_span.max(1));
        self.max_row_span = Some(row_span.max(1));
        self
    }

    /// Locks the item in place.
    #[must_use]
    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    pub(crate) fn row_end(&self) -> usize {
        self.row + self.row_span
    }

    pub(crate) fn col_end(&self) -> usize {
        self.col + self.col_span
    }

    /// A requested span clamped to the item's limits and the grid's width.
    pub(crate) fn clamp_size(&self, w: usize, h: usize, columns: usize) -> (usize, usize) {
        let max_col_span = self
            .max_col_span
            .unwrap_or(usize::MAX)
            .min(columns.saturating_sub(self.col))
            .max(1);
        let max_row_span = self.max_row_span.unwrap_or(usize::MAX).max(1);
        (
            w.clamp(self.min_col_span.min(max_col_span), max_col_span),
            h.clamp(self.min_row_span.min(max_row_span), max_row_span),
        )
    }
}

/// The pixel geometry of a grid at one width: columns share what the gaps
/// leave, and an item spanning `n` columns covers the `n - 1` gaps between
/// them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Metrics {
    pub(crate) column_width: f32,
    pub(crate) row_height: f32,
    pub(crate) gap: Vec2,
}

impl Metrics {
    pub(crate) fn new(width: f32, columns: usize, row_height: f32, gap: Vec2) -> Self {
        let columns = columns.max(1) as f32;
        Self {
            column_width: ((width - gap.x * (columns - 1.0)) / columns).max(0.0),
            row_height,
            gap,
        }
    }

    pub(crate) fn rect(&self, origin: Pos2, area: &GridArea) -> Rect {
        Rect::from_min_size(
            origin
                + vec2(
                    (self.column_width + self.gap.x) * area.col as f32,
                    (self.row_height + self.gap.y) * area.row as f32,
                ),
            vec2(
                self.span(self.column_width, self.gap.x, area.col_span),
                self.span(self.row_height, self.gap.y, area.row_span),
            ),
        )
    }

    fn span(&self, cell: f32, gap: f32, span: usize) -> f32 {
        (cell * span as f32 + gap * span.saturating_sub(1) as f32).max(0.0)
    }

    pub(crate) fn height(&self, rows: usize) -> f32 {
        self.span(self.row_height, self.gap.y, rows)
    }

    /// The column whose leading edge is nearest `left`.
    pub(crate) fn column_at(&self, left: f32) -> usize {
        snap(left, self.column_width + self.gap.x)
    }

    /// The row whose top edge is nearest `top`.
    pub(crate) fn row_at(&self, top: f32) -> usize {
        snap(top, self.row_height + self.gap.y)
    }

    /// The number of columns whose span is nearest `width`.
    pub(crate) fn columns_spanning(&self, width: f32) -> usize {
        snap(width + self.gap.x, self.column_width + self.gap.x).max(1)
    }

    /// The number of rows whose span is nearest `height`.
    pub(crate) fn rows_spanning(&self, height: f32) -> usize {
        snap(height + self.gap.y, self.row_height + self.gap.y).max(1)
    }
}

fn snap(length: f32, step: f32) -> usize {
    if step <= 0.0 {
        return 0;
    }
    (length / step).round().max(0.0) as usize
}

/// The columns a grid shows at `width`: the count of the widest
/// breakpoint (`(least width, columns)`) the width reaches, or `columns`
/// when it reaches none, and never more than `columns`.
pub(crate) fn columns_for_width(columns: usize, breakpoints: &[(f32, usize)], width: f32) -> usize {
    breakpoints
        .iter()
        .filter(|(least, _)| width >= *least)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(columns, |&(_, count)| count.clamp(1, columns.max(1)))
}

/// What a key does to a grid's selected item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    /// Moves it by columns and rows.
    Move(i32, i32),
    /// Grows or shrinks it by columns and rows.
    Resize(i32, i32),
    /// Selects the next item in reading order, or the previous one.
    Select(bool),
    /// Lets go of the selection.
    Cancel,
}

/// gpui-kit's grid keys: the arrows move, Shift and the arrows resize, Tab
/// and Shift-Tab select the next and previous item, Escape lets go.
pub(crate) fn command(key: Key, modifiers: Modifiers) -> Option<Command> {
    let shift = modifiers.shift_only();
    if !modifiers.is_none() && !shift {
        return None;
    }
    let step = |dx, dy| {
        if shift {
            Command::Resize(dx, dy)
        } else {
            Command::Move(dx, dy)
        }
    };
    match key {
        Key::ArrowLeft => Some(step(-1, 0)),
        Key::ArrowRight => Some(step(1, 0)),
        Key::ArrowUp => Some(step(0, -1)),
        Key::ArrowDown => Some(step(0, 1)),
        Key::Tab => Some(Command::Select(!shift)),
        Key::Escape if !shift => Some(Command::Cancel),
        _ => None,
    }
}

/// The layout after `command` on `selected`, or `None` when it changes
/// nothing or the rules refuse it.
pub(crate) fn apply(
    areas: &[GridArea],
    selected: &str,
    command: Command,
    rules: LayoutRules,
) -> Option<Vec<GridArea>> {
    let area = areas.iter().find(|area| area.id == selected)?;
    let shift = |value: usize, by: i32| value.saturating_add_signed(by as isize);
    let next = match command {
        Command::Move(dx, dy) => layout::move_item(
            areas,
            selected,
            shift(area.col, dx),
            shift(area.row, dy),
            rules,
        )?,
        Command::Resize(dx, dy) => layout::resize_item(
            areas,
            selected,
            shift(area.col_span, dx).max(1),
            shift(area.row_span, dy).max(1),
            rules,
        )?,
        Command::Select(_) | Command::Cancel => return None,
    };
    (next != areas).then_some(next)
}

/// The item after `current` in reading order, or before it when not
/// `forward`; the first or last when nothing is selected, and `None` past
/// either end.
pub(crate) fn neighbour(
    areas: &[GridArea],
    current: Option<&str>,
    forward: bool,
) -> Option<String> {
    let order = layout::sorted_indices(areas, Some(GridAxis::Vertical));
    let position = current.and_then(|id| order.iter().position(|&ix| areas[ix].id == id));
    let next = match (position, forward) {
        (None, true) => order.first().copied(),
        (None, false) => order.last().copied(),
        (Some(at), true) => order.get(at + 1).copied(),
        (Some(at), false) => at.checked_sub(1).map(|at| order[at]),
    };
    next.map(|ix| areas[ix].id.clone())
}

/// A pointer gesture on an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gesture {
    Move,
    Resize,
}

/// An item being dragged or resized.
#[derive(Clone, Debug)]
struct Drag {
    item: String,
    gesture: Gesture,
    /// The layout when the gesture began; every step starts from it.
    start: Vec<GridArea>,
    /// Where the items settle if the pointer is let go now.
    preview: Vec<GridArea>,
    /// The pointer's travel.
    delta: Vec2,
    cancelled: bool,
}

#[derive(Clone, Debug, Default)]
struct Memory {
    selected: Option<String>,
    drag: Option<Drag>,
}

/// What a [`GridLayout`] did this frame.
#[derive(Debug)]
pub struct GridLayoutResponse {
    /// The whole grid. It takes keyboard focus for moving and resizing.
    pub response: Response,
    /// Whether a drag, a resize or a key changed the areas, so the app
    /// can save them.
    pub changed: bool,
    /// The selected item, if any.
    pub selected: Option<String>,
    /// The number of columns shown: fewer than the grid's when a
    /// breakpoint reflowed it.
    pub columns: usize,
}

/// A grid of items in cells the person can drag and resize into place.
///
/// The app owns the areas and draws each item's content; the grid places
/// it, moves and resizes it, and pushes the others out of the way.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{GridArea, GridLayout};
///
/// let mut areas = vec![
///     GridArea::new("revenue").col_span(8).row_span(3),
///     GridArea::new("orders").col(8).col_span(4).row_span(3),
/// ];
/// let shown = GridLayout::new("dashboard", &mut areas).show(ui, |ui, area| {
///     ui.label(&area.id);
/// });
/// if shown.changed {
///     // save `areas`
/// }
/// # }
/// ```
#[must_use = "show it with `grid.show(ui, |ui, area| ...)`"]
#[derive(Debug)]
pub struct GridLayout<'a> {
    id_salt: egui::IdSalt,
    areas: &'a mut Vec<GridArea>,
    columns: usize,
    row_height: f32,
    gap: Vec2,
    compaction: Option<GridAxis>,
    prevent_collision: bool,
    draggable: bool,
    resizable: bool,
    reflow: Option<usize>,
    breakpoints: Vec<(f32, usize)>,
    label: Option<Cow<'a, str>>,
}

/// The side of the resize corner, in points.
const GRIP: f32 = 16.0;
/// How long items take to settle, in seconds (gpui-kit's normal duration).
const SETTLE_SECONDS: f32 = 0.18;

impl<'a> GridLayout<'a> {
    /// A 12-column grid of `areas` that compacts vertically, with 40-point
    /// rows 12 points apart, whose items can be moved and resized.
    pub fn new(id_salt: impl egui::AsIdSalt, areas: &'a mut Vec<GridArea>) -> Self {
        Self {
            id_salt: egui::IdSalt::new(id_salt),
            areas,
            columns: 12,
            row_height: 40.0,
            gap: Vec2::splat(12.0),
            compaction: Some(GridAxis::Vertical),
            prevent_collision: false,
            draggable: true,
            resizable: true,
            reflow: None,
            breakpoints: Vec::new(),
            label: None,
        }
    }

    /// The number of equal columns.
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.max(1);
        self
    }

    /// The height of one row, in points.
    pub fn row_height(mut self, height: f32) -> Self {
        self.row_height = height.max(1.0);
        self
    }

    /// The space between items, across and down.
    pub fn gap(mut self, gap: impl Into<Vec2>) -> Self {
        self.gap = gap.into();
        self
    }

    /// The direction items float toward when space opens up, or `None`
    /// to leave them where they are put. `Horizontal` flows items into
    /// rows, like a wrapping list of tiles.
    pub fn compaction(mut self, compaction: Option<GridAxis>) -> Self {
        self.compaction = compaction;
        self
    }

    /// Refuses a move or resize that would overlap another item instead of
    /// pushing it away.
    pub fn prevent_collision(mut self, prevent: bool) -> Self {
        self.prevent_collision = prevent;
        self
    }

    /// Whether items can be moved.
    pub fn draggable(mut self, draggable: bool) -> Self {
        self.draggable = draggable;
        self
    }

    /// Whether items can be resized.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Shows the areas in this many columns, read-only, without changing
    /// them: one column stacks them, as gpui-kit's `reflow`; more scale
    /// each area's span to the narrower grid.
    pub fn reflow(mut self, columns: usize) -> Self {
        self.reflow = Some(columns.max(1));
        self
    }

    /// Fewer columns at narrow widths: each `(least width, columns)` pair
    /// shows that many columns from that width up, reflowing the areas
    /// read-only (see [`GridLayout::reflow`]), as TonePush's size tiers
    /// pick a layout by window width.
    pub fn breakpoints(mut self, breakpoints: impl IntoIterator<Item = (f32, usize)>) -> Self {
        self.breakpoints = breakpoints.into_iter().collect();
        self
    }

    /// The grid's name for screen readers.
    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = Some(label.into());
        self
    }

    fn rules(&self) -> LayoutRules {
        LayoutRules {
            columns: self.columns,
            compaction: self.compaction,
            prevent_collision: self.prevent_collision,
        }
    }

    /// Shows the grid across the available width, with `add` drawing each
    /// item's content into its cell.
    pub fn show(self, ui: &mut Ui, mut add: impl FnMut(&mut Ui, &GridArea)) -> GridLayoutResponse {
        let theme = tokens(ui.ctx());
        let id = ui.make_persistent_id(self.id_salt).with("fastframe-grid");
        let rules = self.rules();
        layout::normalize(self.areas, rules);
        let width = ui.available_width();
        let shown_columns = self
            .reflow
            .unwrap_or_else(|| columns_for_width(self.columns, &self.breakpoints, width));
        let reflowed = shown_columns < self.columns;
        let enabled = ui.is_enabled();
        let editable = enabled && !reflowed && (self.draggable || self.resizable);
        let metrics = Metrics::new(width, shown_columns, self.row_height, self.gap);
        let mut memory = ui
            .ctx()
            .data(|data| data.get_temp::<Memory>(id))
            .unwrap_or_default();
        if !editable {
            memory.drag = None;
        }
        memory.selected = memory
            .selected
            .filter(|id| self.areas.iter().any(|area| &area.id == id));

        let displayed = match (&memory.drag, reflowed) {
            (_, true) => layout::reflowed(self.areas, shown_columns, self.columns, self.compaction),
            (Some(drag), false) if !drag.cancelled => drag.preview.clone(),
            _ => self.areas.clone(),
        };
        let rows = layout::rows(&displayed).max(1);
        let (rect, response) = ui.allocate_exact_size(
            vec2(width, metrics.height(rows)),
            if editable {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let origin = rect.min;
        let label = self.label.clone().unwrap_or_default();
        response.widget_info(|| WidgetInfo::labeled(Role::Grid, enabled, &label));
        if response.clicked() {
            memory.selected = None;
        }
        let focused = response.has_focus();
        let mut changed = false;

        // Keys, while the grid has focus.
        if focused && editable && memory.drag.is_none() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    response.id,
                    egui::EventFilter {
                        tab: true,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: memory.selected.is_some(),
                    },
                );
            });
            let pressed = ui.input_mut(|input| {
                let mut found = None;
                input.events.retain(|event| match event {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } if found.is_none() => match command(*key, *modifiers) {
                        Some(command) => {
                            found = Some(command);
                            false
                        }
                        None => true,
                    },
                    _ => true,
                });
                found
            });
            match pressed {
                Some(Command::Select(forward)) => {
                    match neighbour(self.areas, memory.selected.as_deref(), forward) {
                        Some(next) => memory.selected = Some(next),
                        None => {
                            memory.selected = None;
                            ui.memory_mut(|m| {
                                m.move_focus(if forward {
                                    egui::FocusDirection::Next
                                } else {
                                    egui::FocusDirection::Previous
                                });
                            });
                        }
                    }
                }
                Some(Command::Cancel) => memory.selected = None,
                Some(command) => {
                    if memory.selected.is_none() {
                        memory.selected = neighbour(self.areas, None, true);
                    }
                    if let Some(selected) = memory.selected.clone()
                        && let Some(next) = apply(self.areas, &selected, command, rules)
                    {
                        *self.areas = next;
                        changed = true;
                    }
                }
                None => {}
            }
        }

        // The drop placeholder, under everything.
        if let Some(drag) = memory.drag.as_ref().filter(|drag| !drag.cancelled)
            && let Some(area) = drag.preview.iter().find(|area| area.id == drag.item)
        {
            placeholder(ui, metrics.rect(origin, area), &theme);
        }

        let reduced = crate::spinner::reduced_motion(ui);
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let dragged_id = memory
            .drag
            .as_ref()
            .filter(|drag| !drag.cancelled)
            .map(|drag| drag.item.clone());
        // The dragged item last, so it draws over the others.
        let mut order: Vec<&GridArea> = displayed
            .iter()
            .filter(|area| Some(&area.id) != dragged_id.as_ref())
            .collect();
        order.extend(
            displayed
                .iter()
                .filter(|area| Some(&area.id) == dragged_id.as_ref()),
        );

        let mut drag_started = None;
        let mut drag_ended = false;
        for area in order {
            let target = metrics.rect(origin, area);
            let is_dragged = dragged_id.as_ref() == Some(&area.id);
            let item_rect = match memory.drag.as_ref().filter(|_| is_dragged) {
                Some(drag) => {
                    let start = drag
                        .start
                        .iter()
                        .find(|start| start.id == drag.item)
                        .map_or(target, |start| metrics.rect(origin, start));
                    match drag.gesture {
                        Gesture::Move => {
                            let max_left = (rect.right() - start.width()).max(rect.left());
                            let left = (start.left() + drag.delta.x).clamp(rect.left(), max_left);
                            let top = (start.top() + drag.delta.y).max(rect.top());
                            Rect::from_min_size(pos2(left, top), start.size())
                        }
                        Gesture::Resize => Rect::from_min_size(
                            start.min,
                            vec2(
                                (start.width() + drag.delta.x)
                                    .clamp(metrics.column_width, rect.right() - start.left()),
                                (start.height() + drag.delta.y).max(metrics.row_height),
                            ),
                        ),
                    }
                }
                None => target,
            };
            let item_id = id.with(("item", &area.id));
            let seconds = if reduced || is_dragged {
                0.0
            } else {
                SETTLE_SECONDS
            };
            let animate = |name: &str, value: f32| {
                ui.ctx()
                    .animate_value_with_time(item_id.with(name), value, seconds)
            };
            let item_rect = Rect::from_min_size(
                pos2(
                    animate("x", item_rect.left()),
                    animate("y", item_rect.top()),
                ),
                vec2(
                    animate("w", item_rect.width()),
                    animate("h", item_rect.height()),
                ),
            )
            .round_to_pixels(ui.pixels_per_point());

            let movable = editable && self.draggable && !area.locked;
            let sense = if movable {
                Sense::click_and_drag()
            } else if editable {
                Sense::click()
            } else {
                Sense::hover()
            };
            let item = ui.interact(item_rect, item_id, sense);
            if item.clicked() || item.drag_started() {
                memory.selected = Some(area.id.clone());
            }
            if movable && item.drag_started() {
                drag_started = Some((area.id.clone(), Gesture::Move));
            }
            if item.drag_stopped() {
                drag_ended = true;
            }

            if is_dragged && theme.shape.elevation.casts_shadows() {
                let shadow = Shadow {
                    offset: [0, 10],
                    blur: 15,
                    spread: 0,
                    color: Color32::from_black_alpha(26),
                };
                ui.painter()
                    .add(shadow.as_shape(item_rect, CornerRadius::from(theme.shape.radius_lg)));
            }

            let mut child = ui.new_child(
                UiBuilder::new()
                    .id_salt(("grid-item", &area.id))
                    .max_rect(item_rect),
            );
            child.set_clip_rect(item_rect.expand(1.0).intersect(ui.clip_rect()));
            add(&mut child, area);

            let selected = memory.selected.as_deref() == Some(area.id.as_str());
            if selected && focused && crate::focus::keyboard_active(ui.ctx()) {
                paint::focus_ring(ui.painter(), item_rect, theme.shape.radius_lg, &theme);
            } else if selected && editable {
                ui.painter().rect_stroke(
                    item_rect,
                    CornerRadius::from(theme.shape.radius_lg),
                    Stroke::new(2.0, theme.primary.background),
                    StrokeKind::Outside,
                );
            }

            if editable && self.resizable && !area.locked {
                let corner =
                    Rect::from_min_size(item_rect.max - Vec2::splat(GRIP), Vec2::splat(GRIP));
                let grip = ui
                    .interact(corner, item_id.with("grip"), Sense::drag())
                    .on_hover_cursor(egui::CursorIcon::ResizeNwSe);
                let strong = grip.hovered() || grip.dragged();
                paint_grip(ui, corner, theme.muted_foreground, strong);
                if grip.drag_started() {
                    memory.selected = Some(area.id.clone());
                    drag_started = Some((area.id.clone(), Gesture::Resize));
                }
                if grip.drag_stopped() {
                    drag_ended = true;
                }
            }
        }

        if let Some((item, gesture)) = drag_started {
            memory.drag = Some(Drag {
                item,
                gesture,
                start: self.areas.clone(),
                preview: self.areas.clone(),
                delta: Vec2::ZERO,
                cancelled: false,
            });
            let press = ui.input(|input| input.pointer.press_origin());
            ui.ctx()
                .data_mut(|data| data.insert_temp(id.with("origin"), press));
        }
        if let Some(drag) = memory.drag.as_mut()
            && !drag_ended
        {
            if ui.input(|input| input.key_pressed(Key::Escape)) {
                drag.cancelled = true;
            }
            let origin_pos = ui
                .ctx()
                .data(|data| data.get_temp::<Option<Pos2>>(id.with("origin")))
                .flatten();
            if let (Some(origin_pos), Some(pointer)) = (origin_pos, pointer)
                && !drag.cancelled
            {
                drag.delta = pointer - origin_pos;
                if let Some(start) = drag.start.iter().find(|area| area.id == drag.item) {
                    let start_rect = metrics.rect(origin, start);
                    let next = match drag.gesture {
                        Gesture::Move => layout::move_item(
                            &drag.start,
                            &drag.item,
                            metrics.column_at(start_rect.left() - origin.x + drag.delta.x),
                            metrics.row_at(start_rect.top() - origin.y + drag.delta.y),
                            rules,
                        ),
                        Gesture::Resize => layout::resize_item(
                            &drag.start,
                            &drag.item,
                            metrics.columns_spanning(start_rect.width() + drag.delta.x),
                            metrics.rows_spanning(start_rect.height() + drag.delta.y),
                            rules,
                        ),
                    };
                    if let Some(next) = next {
                        drag.preview = next;
                    }
                }
            }
            ui.ctx().request_repaint();
        }
        if drag_ended
            && let Some(drag) = memory.drag.take()
            && !drag.cancelled
            && drag.preview != *self.areas
        {
            *self.areas = drag.preview;
            changed = true;
        }

        if focused && crate::focus::keyboard_active(ui.ctx()) && memory.selected.is_none() {
            paint::focus_ring(ui.painter(), rect, theme.shape.radius_lg, &theme);
        }
        let selected = memory.selected.clone();
        ui.ctx().data_mut(|data| data.insert_temp(id, memory));
        GridLayoutResponse {
            response,
            changed,
            selected,
            columns: shown_columns,
        }
    }
}

/// gpui-kit's drop placeholder: a faint primary fill under a dashed
/// primary border, with the large radius.
fn placeholder(ui: &Ui, rect: Rect, theme: &crate::Tokens) {
    let painter = ui.painter();
    let primary = theme.primary.background;
    painter.rect_filled(
        rect,
        CornerRadius::from(theme.shape.radius_lg),
        with_opacity(primary, 0.08),
    );
    let rect = rect.shrink(0.5);
    let r = theme
        .shape
        .radius_lg
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0);
    let stroke = Stroke::new(1.0, with_opacity(primary, 0.5));
    for (from, to) in [
        (
            pos2(rect.left() + r, rect.top()),
            pos2(rect.right() - r, rect.top()),
        ),
        (
            pos2(rect.right(), rect.top() + r),
            pos2(rect.right(), rect.bottom() - r),
        ),
        (
            pos2(rect.right() - r, rect.bottom()),
            pos2(rect.left() + r, rect.bottom()),
        ),
        (
            pos2(rect.left(), rect.bottom() - r),
            pos2(rect.left(), rect.top() + r),
        ),
    ] {
        painter.extend(Shape::dashed_line(&[from, to], stroke, 4.0, 3.0));
    }
}

/// gpui-kit's resize grip: the corner of a 6-point square, 3 points in
/// from the item's corner, stronger under the pointer.
fn paint_grip(ui: &Ui, corner: Rect, color: Color32, strong: bool) {
    let color = with_opacity(color, if strong { 0.9 } else { 0.35 });
    let stroke = Stroke::new(2.0, color);
    let end = corner.max - Vec2::splat(4.0);
    ui.painter().line(
        vec![end - vec2(6.0, 0.0), end, end - vec2(0.0, 6.0)],
        stroke,
    );
}

#[cfg(test)]
mod tests {
    use super::layout::tests::{area, assert_no_overlaps};
    use super::*;

    fn rules() -> LayoutRules {
        LayoutRules {
            columns: 12,
            compaction: Some(GridAxis::Vertical),
            prevent_collision: false,
        }
    }

    #[test]
    fn metrics_share_the_width_between_columns_and_gaps() {
        let metrics = Metrics::new(1190.0, 12, 40.0, vec2(10.0, 20.0));
        assert_eq!(metrics.column_width, 90.0);
        let rect = metrics.rect(Pos2::ZERO, &area("a", 1, 1, 12, 2));
        assert_eq!(rect.min, pos2(100.0, 60.0));
        assert_eq!(rect.size(), vec2(1190.0, 100.0));
        assert_eq!(metrics.column_at(140.0), 1);
        assert_eq!(metrics.column_at(160.0), 2);
        assert_eq!(metrics.column_at(-50.0), 0);
        assert_eq!(metrics.columns_spanning(90.0 * 3.0 + 20.0 + 20.0), 3);
        assert_eq!(metrics.rows_spanning(0.0), 1);
    }

    #[test]
    fn breakpoints_pick_the_widest_one_reached() {
        let tiers = [(0.0, 1), (640.0, 6), (1100.0, 12)];
        assert_eq!(columns_for_width(12, &tiers, 300.0), 1);
        assert_eq!(columns_for_width(12, &tiers, 800.0), 6);
        assert_eq!(columns_for_width(12, &tiers, 1100.0), 12);
        assert_eq!(columns_for_width(12, &[], 300.0), 12);
        assert_eq!(columns_for_width(4, &[(0.0, 8)], 300.0), 4);
    }

    #[test]
    fn keys_follow_gpui_kit() {
        assert_eq!(
            command(Key::ArrowLeft, Modifiers::NONE),
            Some(Command::Move(-1, 0))
        );
        assert_eq!(
            command(Key::ArrowDown, Modifiers::SHIFT),
            Some(Command::Resize(0, 1))
        );
        assert_eq!(
            command(Key::Tab, Modifiers::SHIFT),
            Some(Command::Select(false))
        );
        assert_eq!(command(Key::Escape, Modifiers::NONE), Some(Command::Cancel));
        assert_eq!(command(Key::ArrowLeft, Modifiers::COMMAND), None);
    }

    #[test]
    fn keys_move_and_resize_the_selected_item() {
        let areas = vec![area("a", 0, 0, 4, 2), area("b", 4, 0, 4, 2)];
        let moved = apply(&areas, "a", Command::Move(0, 1), rules());
        // Compaction floats it straight back up: nothing changes.
        assert!(moved.is_none());
        let wider = apply(&areas, "a", Command::Resize(1, 0), rules()).unwrap();
        assert_eq!(wider[0].col_span, 5);
        assert_no_overlaps(&wider);
        assert!(apply(&areas, "a", Command::Move(-1, 0), rules()).is_none());
    }

    #[test]
    fn tab_walks_the_items_in_reading_order() {
        let areas = vec![
            area("b", 4, 0, 4, 2),
            area("a", 0, 0, 4, 2),
            area("c", 0, 2, 4, 2),
        ];
        assert_eq!(neighbour(&areas, None, true).as_deref(), Some("a"));
        assert_eq!(neighbour(&areas, Some("a"), true).as_deref(), Some("b"));
        assert_eq!(neighbour(&areas, Some("b"), true).as_deref(), Some("c"));
        assert_eq!(neighbour(&areas, Some("c"), true), None);
        assert_eq!(neighbour(&areas, Some("a"), false), None);
    }

    #[test]
    fn the_grid_is_as_tall_as_its_rows() {
        let mut areas = vec![area("a", 0, 0, 6, 2), area("b", 6, 0, 6, 3)];
        let mut height = 0.0;
        crate::test_ui(|ui| {
            ui.set_width(600.0);
            height = GridLayout::new("grid", &mut areas)
                .show(ui, |_, _| {})
                .response
                .rect
                .height();
        });
        assert_eq!(height, 3.0 * 40.0 + 2.0 * 12.0);
    }

    #[test]
    fn a_narrow_grid_reflows_read_only() {
        let mut areas = vec![area("a", 0, 0, 6, 2), area("b", 6, 0, 6, 2)];
        let mut shown = None;
        crate::test_ui(|ui| {
            ui.set_width(300.0);
            shown = Some(
                GridLayout::new("grid", &mut areas)
                    .breakpoints([(0.0, 1), (640.0, 12)])
                    .show(ui, |_, _| {}),
            );
        });
        let shown = shown.unwrap();
        assert_eq!(shown.columns, 1);
        assert_eq!(shown.response.rect.height(), 4.0 * 40.0 + 3.0 * 12.0);
        // The areas themselves are left as they were.
        assert_eq!(areas[1].col, 6);
    }
}
