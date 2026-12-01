//! Data tables: sortable, resizable columns over virtualised rows.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::Hash;

use egui::{
    Align, Color32, CornerRadius, CursorIcon, Key, Layout, Modifiers, Rect, Response, Role, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::color::with_opacity;
use crate::keys::{consume_exact_key, consume_plain_key};
use crate::list::glyphs;
use crate::scrollable::Insets;
use crate::{Scrollable, Size, Skeleton, Tokens, theme};

/// Which way a column orders the rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ColumnSort {
    /// Not sorted by this column: the rows' own order.
    #[default]
    None,
    /// Smallest first.
    Ascending,
    /// Largest first.
    Descending,
}

impl ColumnSort {
    /// The sort after a click on a column sorted this way: ascending,
    /// descending, then back to the rows' own order, as the apps' tables
    /// cycle.
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::None => Self::Ascending,
            Self::Ascending => Self::Descending,
            Self::Descending => Self::None,
        }
    }
}

/// Each column's width: the one the user dragged it to, else its own,
/// within its limits; a [`Column::fill`] column the user has not dragged
/// takes an equal share of what is left of `available`, at least its own
/// width.
fn column_widths(columns: &[Column], dragged: &BTreeMap<String, f32>, available: f32) -> Vec<f32> {
    let filling = |column: &Column| column.fill && !dragged.contains_key(&column.key);
    let mut widths: Vec<f32> = columns
        .iter()
        .map(|column| column.clamp(*dragged.get(&column.key).unwrap_or(&column.width)))
        .collect();
    let fills = columns.iter().filter(|column| filling(column)).count();
    if fills > 0 {
        let taken: f32 = columns
            .iter()
            .zip(&widths)
            .filter(|(column, _)| !filling(column))
            .map(|(_, width)| width)
            .sum();
        let share = ((available - taken) / fills as f32).floor();
        for (column, width) in columns.iter().zip(&mut widths) {
            if filling(column) {
                *width = column.clamp(share.max(*width));
            }
        }
    }
    widths
}

/// One column of a [`Table`].
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    key: String,
    title: String,
    width: f32,
    min_width: f32,
    max_width: f32,
    align: Align,
    sortable: bool,
    fixed: bool,
    resizable: bool,
    editable: bool,
    fill: bool,
}

impl Column {
    /// A column known as `key` (for saved widths, sorting and presets),
    /// headed `title`, 100 points wide.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            width: 100.0,
            min_width: 20.0,
            max_width: 1200.0,
            align: Align::Min,
            sortable: false,
            fixed: false,
            resizable: true,
            editable: false,
            fill: false,
        }
    }

    /// The column's key.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The width it starts at, in points.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// The narrowest it can be dragged, in points (20).
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self.width = self.width.max(width);
        self
    }

    /// The widest it can be dragged, in points (1200).
    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = width;
        self.width = self.width.min(width);
        self
    }

    /// Right-aligns its cells, for numbers.
    pub fn text_right(mut self) -> Self {
        self.align = Align::Max;
        self
    }

    /// Centres its cells.
    pub fn text_center(mut self) -> Self {
        self.align = Align::Center;
        self
    }

    /// Lets a click on its header sort the rows by it.
    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }

    /// Keeps it at the left while the rest scroll sideways.
    pub fn fixed(mut self) -> Self {
        self.fixed = true;
        self
    }

    /// Whether its width can be dragged (`true`).
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Takes the width the table has left once the other columns have
    /// theirs (never less than its own width), so a table across a page
    /// ends with this column rather than an empty one. Several such
    /// columns share what is left. Once the user drags its width, it
    /// keeps that width.
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }

    /// Lets a double click on one of its cells start editing it.
    pub fn editable(mut self) -> Self {
        self.editable = true;
        self
    }

    fn clamp(&self, width: f32) -> f32 {
        width.clamp(self.min_width, self.max_width.max(self.min_width))
    }
}

/// The rows a [`Table`] shows and what is in their cells.
pub trait TableDelegate {
    /// How many rows there are.
    fn row_count(&self) -> usize;

    /// Draws the cell at `cell.row` and `cell.column` into `ui`, a
    /// left-to-right layout inside the cell's padding (right-to-left for a
    /// right-aligned column). [`TableCell::label`] draws plain text.
    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>);

    /// A key for row `row` that stays with it when the rows are sorted, so
    /// the selection and the widgets in its cells follow it. The row's
    /// index by default.
    fn row_key(&self, row: usize) -> u64 {
        row as u64
    }

    /// Whether the table has a footer row.
    fn has_footer(&self) -> bool {
        false
    }

    /// Draws the footer cell of column `column`, known as `key`.
    fn footer(&mut self, ui: &mut Ui, column: usize, key: &str) {
        let _ = (ui, column, key);
    }
}

/// What a cell is told about itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableCell<'a> {
    /// The row, in the order shown.
    pub row: usize,
    /// The column, as an index into the columns given to the table.
    pub column: usize,
    /// The column's key.
    pub key: &'a str,
    /// How the column aligns its cells.
    pub align: Align,
    /// Whether the row is selected.
    pub selected: bool,
    /// Whether this cell is being edited.
    pub editing: bool,
}

impl TableCell<'_> {
    /// Draws `text` on one line, cut short with an ellipsis (the whole of
    /// it on hover) when it does not fit.
    pub fn label(&self, ui: &mut Ui, text: impl Into<egui::WidgetText>) -> Response {
        let text = crate::bidi::label_text(ui, text, egui::TextWrapMode::Truncate);
        ui.add(egui::Label::new(text).truncate().selectable(false))
    }
}

/// The selected rows of a table, by their keys
/// ([`TableDelegate::row_key`]), with the anchor a Shift-click extends
/// from and the cursor the arrow keys move.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    keys: BTreeSet<u64>,
    anchor: Option<u64>,
    cursor: Option<u64>,
}

/// How a click changes a [`Selection`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    /// Only this row.
    Only,
    /// Add or remove this row (Ctrl or Cmd).
    Toggle,
    /// Every row from the anchor to this one (Shift).
    Range,
}

impl Selection {
    /// Whether the row with `key` is selected.
    #[must_use]
    pub fn contains(&self, key: u64) -> bool {
        self.keys.contains(&key)
    }

    /// How many rows are selected.
    #[must_use]
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Whether no row is selected.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// The keys of the selected rows.
    pub fn keys(&self) -> impl Iterator<Item = u64> + '_ {
        self.keys.iter().copied()
    }

    /// The row the arrow keys move from: the one clicked or stepped to
    /// last.
    #[must_use]
    pub fn cursor(&self) -> Option<u64> {
        self.cursor
    }

    /// Selects only the row with `key`.
    pub fn select(&mut self, key: u64) {
        self.keys.clear();
        self.keys.insert(key);
        self.anchor = Some(key);
        self.cursor = Some(key);
    }

    /// Selects nothing.
    pub fn clear(&mut self) {
        self.keys.clear();
        self.anchor = None;
        self.cursor = None;
    }

    /// Applies a pick of row `row` (key `key_of(row)`), the anchor being
    /// at row `anchor_row` if it is still shown.
    pub(crate) fn pick(
        &mut self,
        row: usize,
        pick: Pick,
        anchor_row: Option<usize>,
        key_of: impl Fn(usize) -> u64,
    ) {
        let key = key_of(row);
        match pick {
            Pick::Only => self.select(key),
            Pick::Toggle => {
                if !self.keys.remove(&key) {
                    self.keys.insert(key);
                }
                self.anchor = Some(key);
                self.cursor = Some(key);
            }
            Pick::Range => {
                let from = anchor_row.unwrap_or(row);
                self.keys.clear();
                for row in from.min(row)..=from.max(row) {
                    self.keys.insert(key_of(row));
                }
                if self.anchor.is_none() || anchor_row.is_none() {
                    self.anchor = Some(key_of(from));
                }
                self.cursor = Some(key);
            }
        }
    }
}

/// The active sort: which column, and which way.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TableSort {
    /// The column's key.
    pub column: String,
    /// Ascending or descending.
    pub sort: ColumnSort,
}

/// What a [`Table`] keeps between frames: the sort, the selection, the
/// cell being edited and the widths the user dragged. Keep one per table,
/// in your state; persist [`TableState::widths`] to keep dragged widths.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableState {
    /// The active sort, if any.
    pub sort: Option<TableSort>,
    /// The selected rows.
    pub selection: Selection,
    /// The cell being edited: its row and column. Set it back to `None`
    /// when the edit is committed.
    pub editing: Option<(usize, usize)>,
    /// Widths the user dragged, by column key.
    pub widths: BTreeMap<String, f32>,
    reveal: bool,
}

impl TableState {
    /// How column `key` is sorted.
    #[must_use]
    pub fn sort_of(&self, key: &str) -> ColumnSort {
        self.sort
            .as_ref()
            .filter(|sort| sort.column == key)
            .map_or(ColumnSort::None, |sort| sort.sort)
    }
}

/// What happened to a [`Table`] this frame.
#[derive(Clone, Debug)]
pub struct TableResponse {
    /// The table as a whole.
    pub response: Response,
    /// Whether a header click changed [`TableState::sort`]: sort the rows
    /// again.
    pub sort_changed: bool,
    /// Whether **Sort again** was clicked: sort the rows again by the
    /// same sort.
    pub sort_again: bool,
    /// The row clicked this frame.
    pub clicked: Option<usize>,
    /// The row chosen with Enter or a double click.
    pub activated: Option<usize>,
    /// The row right-clicked this frame, to open a context menu on.
    pub secondary_clicked: Option<usize>,
    /// The column whose header was right-clicked, to offer a column
    /// chooser.
    pub header_secondary_clicked: Option<usize>,
    /// Whether the selection changed.
    pub selection_changed: bool,
    /// The cell an edit started on (row and column).
    pub edit_started: Option<(usize, usize)>,
    /// Whether Escape cancelled an edit.
    pub edit_cancelled: bool,
    /// Whether the table scrolled near its end while more rows are to
    /// come: load the next page.
    pub load_more: bool,
}

/// A row's background: selected, else hovered, else striped, else none.
pub(crate) fn row_fill(
    theme: &Tokens,
    selected: bool,
    hovered: bool,
    odd: bool,
    stripe: bool,
) -> Color32 {
    if selected {
        theme.table_active
    } else if hovered {
        theme.table_hover
    } else if stripe && odd {
        theme.table_even
    } else {
        Color32::TRANSPARENT
    }
}

/// A data table, as gpui-kit's `DataTable`: a sticky header with sortable,
/// resizable columns, columns fixed at the left, striped rows, row
/// selection (Shift and Ctrl or Cmd for several), a footer and cell
/// editing, laying out only the rows and columns in view.
///
/// The table owns the sort, selection and widths (in a [`TableState`]);
/// the rows come from a [`TableDelegate`] or a closure. When
/// [`TableResponse::sort_changed`] says the sort changed, put your rows in
/// the new order; [`sort_rows`] and [`SortKey`] help, and [`StableOrder`]
/// keeps the order shown steady while the data refreshes.
///
/// One Tab stop: Up and Down move the selection (Shift extends it), Page
/// Up and Page Down, Home and End jump, Enter activates the row, Escape
/// clears the selection or cancels an edit, and Ctrl or Cmd+A selects
/// every row.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, state: &mut fastframe_ui::TableState) {
/// use fastframe_ui::{Column, Table};
///
/// let rows = [("Apple", 3), ("Banana", 12), ("Cherry", 7)];
/// let columns = [
///     Column::new("name", "Name").width(160.0).sortable(),
///     Column::new("count", "Count").text_right().sortable(),
/// ];
/// Table::new(&columns).stripe(true).show_cells(ui, state, rows.len(), |ui, cell| {
///     let (name, count) = rows[cell.row];
///     match cell.column {
///         0 => cell.label(ui, name),
///         _ => cell.label(ui, count.to_string()),
///     };
/// });
/// # }
/// ```
#[must_use = "show it with `.show(ui, state, delegate)`"]
pub struct Table<'a> {
    columns: &'a [Column],
    size: Size,
    stripe: bool,
    bordered: bool,
    attached_top: bool,
    fixed_border: bool,
    multi_select: bool,
    selectable: bool,
    max_height: f32,
    header_height: Option<f32>,
    stale_sort: bool,
    loading: bool,
    has_more: bool,
    threshold: usize,
    accessible_label: String,
    salt: egui::IdSalt,
}

impl<'a> Table<'a> {
    /// A table of `columns`.
    pub fn new(columns: &'a [Column]) -> Self {
        Self {
            columns,
            size: Size::Medium,
            stripe: false,
            bordered: true,
            attached_top: false,
            fixed_border: true,
            multi_select: false,
            selectable: true,
            max_height: 400.0,
            header_height: None,
            stale_sort: false,
            loading: false,
            has_more: false,
            threshold: 20,
            accessible_label: String::new(),
            salt: egui::IdSalt::new("fastframe_table"),
        }
    }

    /// Row height, padding and text size (gpui-kit's: 26, 30, 32 and 40
    /// points tall).
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Tints every other row.
    pub fn stripe(mut self, stripe: bool) -> Self {
        self.stripe = stripe;
        self
    }

    /// Draws a rounded border round the table (`true`).
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    /// Says something is attached along the table's top edge (`false`),
    /// such as an [`attached`](crate::Toolbar::attached) toolbar: the
    /// table's top corners are square, so the two read as one box, and
    /// its top border is the line between them.
    pub fn attached_top(mut self, attached: bool) -> Self {
        self.attached_top = attached;
        self
    }

    /// Draws a line on the inner edge of the fixed columns (`true`).
    pub fn fixed_cols_border(mut self, border: bool) -> Self {
        self.fixed_border = border;
        self
    }

    /// Lets Shift and Ctrl or Cmd select several rows.
    pub fn multi_select(mut self, multi: bool) -> Self {
        self.multi_select = multi;
        self
    }

    /// Whether rows can be selected (`true`).
    pub fn row_selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// At most this tall, header and footer included (400 points).
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = height;
        self
    }

    /// The header's height, instead of the look's
    /// [`header_heights`](crate::metrics::TableMetrics::header_heights)
    /// entry for the table's size.
    pub fn header_height(mut self, height: f32) -> Self {
        self.header_height = Some(height);
        self
    }

    /// Says the rows have changed since they were sorted, as Solco's
    /// library does: the sorted column shows **Sort again**, which
    /// reports [`TableResponse::sort_again`].
    pub fn stale_sort(mut self, stale: bool) -> Self {
        self.stale_sort = stale;
        self
    }

    /// Shows pulsing placeholder rows instead of the rows.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Whether more rows are to come; see [`TableResponse::load_more`].
    pub fn has_more(mut self, has_more: bool) -> Self {
        self.has_more = has_more;
        self
    }

    /// How close to the end, in rows, the table asks for more (20).
    pub fn load_more_threshold(mut self, rows: usize) -> Self {
        self.threshold = rows;
        self
    }

    /// What a screen reader calls the table.
    pub fn accessible_label(mut self, label: impl Into<String>) -> Self {
        self.accessible_label = label.into();
        self
    }

    /// A salt for the table's id, when several share a parent.
    pub fn id_salt(mut self, salt: impl Hash + std::fmt::Debug) -> Self {
        self.salt = egui::IdSalt::new(salt);
        self
    }

    /// Shows `rows` rows, `cell` drawing each cell.
    pub fn show_cells(
        self,
        ui: &mut Ui,
        state: &mut TableState,
        rows: usize,
        cell: impl FnMut(&mut Ui, &TableCell<'_>),
    ) -> TableResponse {
        struct Cells<F> {
            rows: usize,
            cell: F,
        }
        impl<F: FnMut(&mut Ui, &TableCell<'_>)> TableDelegate for Cells<F> {
            fn row_count(&self) -> usize {
                self.rows
            }
            fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
                (self.cell)(ui, cell);
            }
        }
        self.show(ui, state, &mut Cells { rows, cell })
    }

    /// Shows the rows `delegate` gives.
    #[allow(
        clippy::too_many_lines,
        reason = "one pass over the table's parts, in drawing order"
    )]
    pub fn show(
        self,
        ui: &mut Ui,
        state: &mut TableState,
        delegate: &mut impl TableDelegate,
    ) -> TableResponse {
        let theme = theme(ui.ctx());
        let id = ui.make_persistent_id(self.salt);
        let enabled = ui.is_enabled();
        let (row_height, padding) = theme.shape.metrics.table.at(self.size);
        let header_height = self
            .header_height
            .unwrap_or(theme.shape.metrics.table.header_height(self.size));
        let footer_height = if delegate.has_footer() {
            row_height
        } else {
            0.0
        };
        let rows = if self.loading {
            0
        } else {
            delegate.row_count()
        };
        let font = egui::FontId::proportional(
            theme
                .shape
                .controls
                .text_size(self.size)
                .min(theme.shape.font_size + 2.0),
        );
        let mut events = Events::default();

        // Columns: fixed ones first, at the widths the user left them, and
        // the filling ones sharing what the table has left.
        let border = if self.bordered { 1.0 } else { 0.0 };
        let widths = column_widths(
            self.columns,
            &state.widths,
            ui.available_width() - 2.0 * border,
        );
        let order: Vec<usize> = (0..self.columns.len())
            .filter(|&index| self.columns[index].fixed)
            .chain((0..self.columns.len()).filter(|&index| !self.columns[index].fixed))
            .collect();
        let fixed_count = self.columns.iter().filter(|column| column.fixed).count();
        let fixed_width: f32 = order[..fixed_count]
            .iter()
            .map(|&index| widths[index])
            .sum();
        let scroll_width: f32 = order[fixed_count..]
            .iter()
            .map(|&index| widths[index])
            .sum();

        // Keys first, so the rows drawn below show their effect.
        let focused = ui.memory(|memory| memory.has_focus(id));
        if focused && enabled {
            self.keys(ui, state, delegate, rows, id, &mut events);
        }

        let content_height = header_height
            + rows.max(if self.loading { 5 } else { 0 }) as f32 * row_height
            + footer_height;
        let empty_height = if rows == 0 && !self.loading {
            120.0
        } else {
            0.0
        };
        let width = ui.available_width();
        let height = (content_height + empty_height + 2.0 * border).min(
            self.max_height
                .max(header_height + footer_height + 2.0 * border),
        );
        let (outer, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let radius = if self.bordered {
            theme.shape.metrics.table.radius.resolve(&theme, height)
        } else {
            0.0
        };
        let corners = corners(radius, self.attached_top);
        ui.painter().rect_filled(outer, corners, theme.table);
        let inner = outer.shrink(border);

        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::top_down(Align::Min))
                .id_salt(id.with("body")),
        );
        child.set_clip_rect(inner.intersect(ui.clip_rect()));
        let content_width = (fixed_width + scroll_width).max(inner.width());
        let reveal = std::mem::take(&mut state.reveal);
        let cursor_row = state
            .selection
            .cursor()
            .and_then(|cursor| (0..rows).find(|&row| delegate.row_key(row) == cursor));
        let mut row_clicks: Vec<(usize, Pick, bool, bool)> = Vec::new();
        let mut header_clicks: Option<usize> = None;
        let mut drawn_end = 0;
        let mut resize: Option<(usize, f32)> = None;
        let mut reset_width: Option<usize> = None;

        Scrollable::both()
            .id_salt(id.with("scroll"))
            .auto_shrink([false, false])
            .insets(Insets {
                top: header_height,
                bottom: footer_height,
                left: fixed_width,
            })
            .show_viewport(&mut child, |ui, viewport| {
                let origin = ui.max_rect().min;
                ui.set_min_size(vec2(content_width, content_height + empty_height));
                let view = Rect::from_min_size(origin + viewport.min.to_vec2(), viewport.size());
                let body_top = view.top() + header_height;
                let body_bottom = view.bottom() - footer_height;
                let first = (((viewport.top()) / row_height).floor().max(0.0) as usize).min(rows);
                let last = ((viewport.bottom() - header_height - footer_height) / row_height)
                    .ceil()
                    .max(0.0) as usize
                    + 1;
                let last = last.min(rows);
                drawn_end = last;

                if reveal && let Some(row) = cursor_row {
                    let top = origin.y + header_height + row as f32 * row_height;
                    let rect = Rect::from_min_max(
                        pos2(view.left(), top - header_height),
                        pos2(view.right(), top + row_height + footer_height),
                    );
                    ui.scroll_to_rect_animation(rect, None, egui::style::ScrollAnimation::none());
                }

                let body_clip = Rect::from_min_max(
                    pos2(view.left(), body_top),
                    pos2(view.right(), body_bottom),
                )
                .intersect(ui.clip_rect());
                let scroll_clip = Rect::from_min_max(
                    pos2(view.left() + fixed_width, body_clip.top()),
                    body_clip.max,
                );

                for row in first..last {
                    let top = origin.y + header_height + row as f32 * row_height;
                    let row_rect = Rect::from_min_max(
                        pos2(view.left(), top),
                        pos2(view.right(), top + row_height),
                    );
                    let key = delegate.row_key(row);
                    let selected = state.selection.contains(key);
                    let row_id = id.with(("row", key));
                    let response = ui.interact(
                        row_rect.intersect(body_clip),
                        row_id,
                        if enabled {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    let hovered =
                        enabled && ui.rect_contains_pointer(row_rect.intersect(body_clip));
                    let fill = row_fill(&theme, selected, hovered, row % 2 == 1, self.stripe);
                    let painter = ui.painter_at(body_clip);
                    painter.rect_filled(row_rect, CornerRadius::ZERO, fill);
                    if row + 1 < rows
                        || rows as f32 * row_height < view.height() - header_height - footer_height
                    {
                        painter.hline(
                            row_rect.x_range(),
                            row_rect.bottom() - 0.5,
                            Stroke::new(1.0, theme.table_row_border),
                        );
                    }
                    if focused && cursor_row == Some(row) && self.multi_select {
                        painter.rect_stroke(
                            row_rect.shrink(0.5),
                            CornerRadius::ZERO,
                            Stroke::new(1.0, theme.table_active_border),
                            StrokeKind::Inside,
                        );
                    }
                    response.widget_info(|| {
                        let mut info = WidgetInfo::new(Role::Row);
                        info.selected = Some(selected);
                        info
                    });
                    if response.clicked()
                        || response.double_clicked()
                        || response.secondary_clicked()
                    {
                        let modifiers = ui.input(|input| input.modifiers);
                        let pick = if self.multi_select && modifiers.shift {
                            Pick::Range
                        } else if self.multi_select && modifiers.command {
                            Pick::Toggle
                        } else {
                            Pick::Only
                        };
                        row_clicks.push((
                            row,
                            pick,
                            response.double_clicked(),
                            response.secondary_clicked(),
                        ));
                    }

                    // Scrolled cells, then the fixed ones over them.
                    let mut x = origin.x + fixed_width;
                    for &column in &order[fixed_count..] {
                        let width = widths[column];
                        let cell_rect = Rect::from_min_size(pos2(x, top), vec2(width, row_height));
                        x += width;
                        if cell_rect.right() < view.left() + fixed_width
                            || cell_rect.left() > view.right()
                        {
                            continue;
                        }
                        self.draw_cell(
                            ui,
                            delegate,
                            state,
                            &font,
                            padding,
                            cell_rect,
                            scroll_clip,
                            row,
                            column,
                            key,
                            selected,
                            &mut events,
                        );
                    }
                    let mut x = view.left();
                    for &column in &order[..fixed_count] {
                        let width = widths[column];
                        let cell_rect = Rect::from_min_size(pos2(x, top), vec2(width, row_height));
                        x += width;
                        let painter = ui.painter_at(body_clip);
                        painter.rect_filled(cell_rect, CornerRadius::ZERO, theme.table);
                        painter.rect_filled(cell_rect, CornerRadius::ZERO, fill);
                        painter.hline(
                            cell_rect.x_range(),
                            cell_rect.bottom() - 0.5,
                            Stroke::new(1.0, theme.table_row_border),
                        );
                        self.draw_cell(
                            ui,
                            delegate,
                            state,
                            &font,
                            padding,
                            cell_rect,
                            body_clip,
                            row,
                            column,
                            key,
                            selected,
                            &mut events,
                        );
                    }
                }

                if self.loading {
                    let painter_clip = body_clip;
                    for row in 0..5 {
                        let top = origin.y + header_height + row as f32 * row_height;
                        let mut x = origin.x;
                        for &column in &order {
                            let width = widths[column];
                            let bar = Rect::from_min_size(
                                pos2(x + padding.x, top + row_height * 0.25),
                                vec2((width - 2.0 * padding.x).max(0.0) * 0.7, row_height * 0.5),
                            );
                            x += width;
                            let mut child = ui.new_child(UiBuilder::new().max_rect(bar));
                            child.set_clip_rect(painter_clip);
                            child.add(
                                Skeleton::new()
                                    .size(bar.size())
                                    .rounded(theme.shape.radius / 2.0),
                            );
                        }
                    }
                } else if rows == 0 {
                    let rect = Rect::from_center_size(
                        pos2(
                            view.center().x,
                            body_top + (empty_height.min(body_bottom - body_top)) / 2.0,
                        ),
                        Vec2::splat(48.0),
                    );
                    glyphs::inbox(
                        &ui.painter_at(body_clip),
                        rect,
                        with_opacity(theme.muted_foreground, 0.6),
                    );
                }

                // The sticky header over the rows.
                let header = Rect::from_min_size(view.min, vec2(view.width(), header_height));
                let painter = ui.painter_at(header.intersect(ui.clip_rect()));
                painter.rect_filled(header, CornerRadius::ZERO, theme.table);
                painter.rect_filled(header, CornerRadius::ZERO, theme.table_head);
                painter.hline(
                    header.x_range(),
                    header.bottom() - 0.5,
                    Stroke::new(1.0, theme.table_row_border),
                );
                let header_scroll_clip =
                    Rect::from_min_max(pos2(view.left() + fixed_width, header.top()), header.max)
                        .intersect(ui.clip_rect());
                let mut x = origin.x + fixed_width;
                for &column in &order[fixed_count..] {
                    let rect = Rect::from_min_size(
                        pos2(x, header.top()),
                        vec2(widths[column], header_height),
                    );
                    x += widths[column];
                    if rect.right() < header_scroll_clip.left() || rect.left() > view.right() {
                        continue;
                    }
                    self.draw_header(
                        ui,
                        &theme,
                        state,
                        &font,
                        padding,
                        rect,
                        header_scroll_clip,
                        column,
                        widths[column],
                        id,
                        &mut header_clicks,
                        &mut events,
                        &mut resize,
                        &mut reset_width,
                    );
                }
                let mut x = view.left();
                for &column in &order[..fixed_count] {
                    let rect = Rect::from_min_size(
                        pos2(x, header.top()),
                        vec2(widths[column], header_height),
                    );
                    x += widths[column];
                    painter.rect_filled(rect, CornerRadius::ZERO, theme.table);
                    painter.rect_filled(rect, CornerRadius::ZERO, theme.table_head);
                    painter.hline(
                        rect.x_range(),
                        rect.bottom() - 0.5,
                        Stroke::new(1.0, theme.table_row_border),
                    );
                    self.draw_header(
                        ui,
                        &theme,
                        state,
                        &font,
                        padding,
                        rect,
                        header.intersect(ui.clip_rect()),
                        column,
                        widths[column],
                        id,
                        &mut header_clicks,
                        &mut events,
                        &mut resize,
                        &mut reset_width,
                    );
                }

                // The footer under the rows.
                if footer_height > 0.0 {
                    let footer = Rect::from_min_max(
                        pos2(view.left(), view.bottom() - footer_height),
                        view.max,
                    );
                    let painter = ui.painter_at(footer.intersect(ui.clip_rect()));
                    painter.rect_filled(footer, CornerRadius::ZERO, theme.table);
                    painter.rect_filled(footer, CornerRadius::ZERO, theme.table_foot);
                    painter.hline(
                        footer.x_range(),
                        footer.top() + 0.5,
                        Stroke::new(1.0, theme.table_row_border),
                    );
                    let footer_scroll_clip = Rect::from_min_max(
                        pos2(view.left() + fixed_width, footer.top()),
                        footer.max,
                    )
                    .intersect(ui.clip_rect());
                    let mut x = origin.x + fixed_width;
                    let mut cells: Vec<(usize, Rect, Rect)> = Vec::new();
                    for &column in &order[fixed_count..] {
                        cells.push((
                            column,
                            Rect::from_min_size(
                                pos2(x, footer.top()),
                                vec2(widths[column], footer_height),
                            ),
                            footer_scroll_clip,
                        ));
                        x += widths[column];
                    }
                    let mut x = view.left();
                    for &column in &order[..fixed_count] {
                        let rect = Rect::from_min_size(
                            pos2(x, footer.top()),
                            vec2(widths[column], footer_height),
                        );
                        painter.rect_filled(rect, CornerRadius::ZERO, theme.table);
                        painter.rect_filled(rect, CornerRadius::ZERO, theme.table_foot);
                        cells.push((column, rect, footer.intersect(ui.clip_rect())));
                        x += widths[column];
                    }
                    for (column, rect, clip) in cells {
                        if rect.right() < clip.left() || rect.left() > clip.right() {
                            continue;
                        }
                        let mut cell_ui = ui.new_child(
                            UiBuilder::new()
                                .max_rect(rect.shrink2(padding))
                                .id_salt(("footer", column))
                                .layout(cell_layout(self.columns[column].align)),
                        );
                        cell_ui.set_clip_rect(clip.intersect(rect));
                        cell_ui.style_mut().override_font_id = Some(font.clone());
                        cell_ui.visuals_mut().override_text_color =
                            Some(theme.table_foot_foreground);
                        delegate.footer(&mut cell_ui, column, &self.columns[column].key);
                    }
                }

                if self.fixed_border && fixed_count > 0 {
                    let x = (view.left() + fixed_width).round() - 0.5;
                    ui.painter_at(view).vline(
                        x,
                        view.top()..=view.bottom(),
                        Stroke::new(1.0, theme.border),
                    );
                }
            });

        // Apply what the rows and headers reported.
        for (row, pick, double, secondary) in row_clicks {
            let key_of = |row: usize| delegate.row_key(row);
            if secondary {
                events.secondary_clicked = Some(row);
                if self.selectable && !state.selection.contains(key_of(row)) {
                    state.selection.select(key_of(row));
                    events.selection_changed = true;
                }
                continue;
            }
            events.clicked = Some(row);
            if self.selectable {
                let anchor_row = state
                    .selection
                    .anchor
                    .and_then(|anchor| (0..rows).find(|&row| key_of(row) == anchor));
                let before = state.selection.clone();
                state.selection.pick(row, pick, anchor_row, key_of);
                events.selection_changed |= before != state.selection;
            }
            if double && events.edit_started.is_none() {
                events.activated = Some(row);
            }
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        if let Some(column) = header_clicks {
            let key = self.columns[column].key.clone();
            let next = state.sort_of(&key).next();
            state.sort = (next != ColumnSort::None).then_some(TableSort {
                column: key,
                sort: next,
            });
            events.sort_changed = true;
        }
        if let Some((column, width)) = resize {
            state.widths.insert(
                self.columns[column].key.clone(),
                self.columns[column].clamp(width),
            );
        }
        if let Some(column) = reset_width {
            state.widths.remove(&self.columns[column].key);
        }
        events.load_more = self.has_more && !self.loading && drawn_end + self.threshold >= rows;

        let sense = if enabled {
            Sense::focusable_noninteractive()
        } else {
            Sense::hover()
        };
        let response = ui.interact(outer, id, sense);
        if response.has_focus() {
            paint_focus(ui, &theme, outer, corners);
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    id,
                    egui::EventFilter {
                        tab: false,
                        horizontal_arrows: false,
                        vertical_arrows: true,
                        escape: true,
                    },
                );
            });
        }
        if self.bordered {
            ui.painter().rect_stroke(
                outer,
                corners,
                Stroke::new(1.0, theme.border),
                StrokeKind::Inside,
            );
        }
        let label = self.accessible_label.clone();
        response.widget_info(|| WidgetInfo::labeled(Role::Table, enabled, &label));
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_row_count(rows);
            node.set_column_count(self.columns.len());
        });
        events.into_response(response)
    }

    /// Handles the keys while the table has focus.
    fn keys(
        &self,
        ui: &mut Ui,
        state: &mut TableState,
        delegate: &impl TableDelegate,
        rows: usize,
        id: egui::Id,
        events: &mut Events,
    ) {
        if state.editing.is_some() {
            if ui.input_mut(|input| consume_plain_key(input, Key::Escape)) {
                state.editing = None;
                events.edit_cancelled = true;
            }
            return;
        }
        let page = ui
            .data(|data| data.get_temp::<usize>(id.with("page")))
            .unwrap_or(10);
        let (step, shift) = ui.input_mut(|input| {
            let shift = input.modifiers.shift;
            let step = [
                (Key::ArrowUp, crate::list::Step::Previous),
                (Key::ArrowDown, crate::list::Step::Next),
                (Key::PageUp, crate::list::Step::PageUp(page)),
                (Key::PageDown, crate::list::Step::PageDown(page)),
                (Key::Home, crate::list::Step::First),
                (Key::End, crate::list::Step::Last),
            ]
            .into_iter()
            .find(|(key, _)| {
                consume_plain_key(input, *key) || consume_exact_key(input, Modifiers::SHIFT, *key)
            })
            .map(|(_, step)| step);
            (step, shift)
        });
        let key_of = |row: usize| delegate.row_key(row);
        let position =
            |key: Option<u64>| key.and_then(|key| (0..rows).find(|&row| key_of(row) == key));
        if let Some(step) = step
            && self.selectable
        {
            let current = position(state.selection.cursor);
            // Up and Down stop at the ends in a table.
            let next = match (step, current) {
                (crate::list::Step::Previous, Some(0)) => Some(0),
                (crate::list::Step::Next, Some(row)) if row + 1 >= rows => Some(row),
                _ => crate::list::step_ordinal(current, rows, step),
            };
            if let Some(next) = next {
                let before = state.selection.clone();
                let pick = if shift && self.multi_select {
                    Pick::Range
                } else {
                    Pick::Only
                };
                let anchor_row = position(state.selection.anchor);
                state.selection.pick(next, pick, anchor_row, key_of);
                events.selection_changed |= before != state.selection;
                state.reveal = true;
            }
        }
        if ui.input_mut(|input| consume_plain_key(input, Key::Enter))
            && let Some(row) = position(state.selection.cursor)
        {
            events.activated = Some(row);
        }
        if ui.input_mut(|input| consume_plain_key(input, Key::Escape))
            && !state.selection.is_empty()
        {
            state.selection.clear();
            events.selection_changed = true;
        }
        if self.multi_select && ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::A))
        {
            let cursor = state.selection.cursor;
            state.selection.keys = (0..rows).map(key_of).collect();
            state.selection.cursor = cursor.or_else(|| (rows > 0).then(|| key_of(0)));
            events.selection_changed = true;
        }
    }

    /// Lays out one body cell.
    #[allow(
        clippy::too_many_arguments,
        reason = "the cell's place and the table's state"
    )]
    fn draw_cell(
        &self,
        ui: &mut Ui,
        delegate: &mut impl TableDelegate,
        state: &mut TableState,
        font: &egui::FontId,
        padding: Vec2,
        rect: Rect,
        clip: Rect,
        row: usize,
        column: usize,
        key: u64,
        selected: bool,
        events: &mut Events,
    ) {
        let spec = &self.columns[column];
        let editing = state.editing == Some((row, column));
        let mut cell_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink2(padding))
                .id_salt(("cell", key, column))
                .layout(cell_layout(spec.align)),
        );
        cell_ui.set_clip_rect(clip.intersect(rect));
        cell_ui.style_mut().override_font_id = Some(font.clone());
        let cell = TableCell {
            row,
            column,
            key: &spec.key,
            align: spec.align,
            selected,
            editing,
        };
        delegate.cell(&mut cell_ui, &cell);
        if spec.editable && !editing && ui.is_enabled() {
            let double = ui.input(|input| {
                input
                    .pointer
                    .button_double_clicked(egui::PointerButton::Primary)
                    && input
                        .pointer
                        .interact_pos()
                        .is_some_and(|pos| rect.contains(pos) && clip.contains(pos))
            });
            if double {
                state.editing = Some((row, column));
                events.edit_started = Some((row, column));
            }
        }
    }

    /// Draws one header cell: its title, its sort arrow and its resize
    /// handle.
    #[allow(
        clippy::too_many_arguments,
        reason = "the header's place and what it reports"
    )]
    fn draw_header(
        &self,
        ui: &mut Ui,
        theme: &Tokens,
        state: &TableState,
        font: &egui::FontId,
        padding: Vec2,
        rect: Rect,
        clip: Rect,
        column: usize,
        width: f32,
        id: egui::Id,
        clicked: &mut Option<usize>,
        events: &mut Events,
        resize: &mut Option<(usize, f32)>,
        reset: &mut Option<usize>,
    ) {
        let spec = &self.columns[column];
        let visible = rect.intersect(clip);
        if visible.width() <= 0.0 {
            return;
        }
        let enabled = ui.is_enabled();
        let response = ui.interact(
            visible,
            id.with(("header", &spec.key)),
            if enabled && spec.sortable {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let sort = state.sort_of(&spec.key);
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ColumnHeader, enabled, &spec.title);
            info.selected = (sort != ColumnSort::None).then_some(true);
            info
        });
        if response.secondary_clicked() {
            events.header_secondary_clicked = Some(column);
        }
        let painter = ui.painter_at(visible);
        let icon_size = 12.0;
        let mut text_right = rect.right() - padding.x;
        let stale = self.stale_sort && sort != ColumnSort::None;
        if spec.sortable {
            let icon = Rect::from_center_size(
                pos2(
                    rect.right() - padding.x - icon_size / 2.0 - 2.0,
                    rect.center().y,
                ),
                Vec2::splat(icon_size + 4.0),
            );
            if response.hovered() && !stale {
                painter.rect_filled(
                    icon,
                    CornerRadius::from(theme.shape.radius / 2.0),
                    theme.secondary.background,
                );
            }
            match sort {
                ColumnSort::None => glyphs::chevrons_up_down(
                    &painter,
                    icon.shrink(2.0),
                    with_opacity(theme.secondary.foreground, 0.5),
                ),
                ColumnSort::Ascending | ColumnSort::Descending => glyphs::sort_arrow(
                    &painter,
                    icon.center(),
                    sort == ColumnSort::Ascending,
                    theme.secondary.foreground,
                ),
            }
            text_right = icon.left() - 4.0;
            if stale {
                let again = Rect::from_center_size(
                    pos2(icon.left() - 2.0 - icon_size / 2.0, rect.center().y),
                    Vec2::splat(icon_size + 4.0),
                );
                let again_response = ui
                    .interact(again.intersect(clip), id.with(("sort_again", &spec.key)), Sense::click())
                    .on_hover_text("Sort again\nThe rows changed since they were sorted; the order is kept while you work.");
                again_response
                    .widget_info(|| WidgetInfo::labeled(Role::Button, enabled, "Sort again"));
                if again_response.hovered() {
                    painter.rect_filled(
                        again,
                        CornerRadius::from(theme.shape.radius / 2.0),
                        theme.secondary.background,
                    );
                }
                glyphs::refresh(&painter, again.shrink(2.0), theme.primary.background);
                if again_response.clicked() {
                    events.sort_again = true;
                }
                text_right = again.left() - 4.0;
            }
        }
        let galley = crate::bidi::reorder(painter.layout(
            spec.title.clone(),
            font.clone(),
            theme.table_head_foreground,
            f32::INFINITY,
        ));
        let text_width = (text_right - rect.left() - padding.x).max(0.0);
        let galley = if galley.size().x > text_width {
            let mut job = egui::text::LayoutJob::simple_singleline(
                spec.title.clone(),
                font.clone(),
                theme.table_head_foreground,
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width(text_width);
            crate::bidi::reorder(painter.layout_job(job))
        } else {
            galley
        };
        let x = match spec.align {
            Align::Min => rect.left() + padding.x,
            Align::Center => (rect.left() + text_right - galley.size().x) / 2.0 + padding.x / 2.0,
            Align::Max => text_right - galley.size().x,
        };
        painter.galley(
            pos2(
                x,
                crate::paint::text_top(ui.ctx(), rect.center().y, &galley),
            ),
            galley,
            theme.table_head_foreground,
        );
        if response.clicked() && spec.sortable {
            *clicked = Some(column);
        }

        // The resize handle on the right edge.
        if spec.resizable {
            let handle = Rect::from_min_max(
                pos2(rect.right() - 4.0, rect.top()),
                pos2(rect.right(), rect.bottom()),
            )
            .intersect(clip);
            if handle.width() > 0.0 {
                let handle_response = ui
                    .interact(
                        handle,
                        id.with(("resize", &spec.key)),
                        if enabled {
                            Sense::click_and_drag()
                        } else {
                            Sense::hover()
                        },
                    )
                    .on_hover_cursor(CursorIcon::ResizeColumn);
                let start_id = id.with(("resize_start", &spec.key));
                if handle_response.drag_started() {
                    ui.data_mut(|data| data.insert_temp(start_id, width));
                }
                if handle_response.dragged() {
                    let start = ui
                        .data(|data| data.get_temp::<f32>(start_id))
                        .unwrap_or(width);
                    let moved = handle_response
                        .total_drag_delta()
                        .map_or(0.0, |delta| delta.x);
                    *resize = Some((column, start + moved));
                }
                if handle_response.double_clicked() {
                    *reset = Some(column);
                }
                let active = handle_response.hovered() || handle_response.dragged();
                let color = if active {
                    theme.border
                } else {
                    theme.table_row_border
                };
                let x = rect.right().round() - 0.5;
                ui.painter_at(clip)
                    .vline(x, rect.y_range(), Stroke::new(1.0, color));
            }
        }
    }
}

/// The layout of a cell aligned `align`.
fn cell_layout(align: Align) -> Layout {
    match align {
        Align::Max => Layout::right_to_left(Align::Center),
        Align::Center => Layout::centered_and_justified(egui::Direction::LeftToRight),
        Align::Min => Layout::left_to_right(Align::Center),
    }
}

/// The table's focus ring.
fn paint_focus(ui: &Ui, theme: &Tokens, rect: Rect, corners: CornerRadius) {
    let keyboard = ui.input(|input| !input.pointer.any_down());
    if keyboard {
        crate::paint::focus_ring_corners(ui.painter(), rect, corners, theme);
    }
}

/// A table's corners: `radius` round, or square along its top when
/// something is attached there.
fn corners(radius: f32, attached_top: bool) -> CornerRadius {
    let corners = CornerRadius::from(radius);
    if attached_top {
        CornerRadius {
            nw: 0,
            ne: 0,
            ..corners
        }
    } else {
        corners
    }
}

/// What a table gathers while it is drawn.
#[derive(Default)]
struct Events {
    sort_changed: bool,
    sort_again: bool,
    clicked: Option<usize>,
    activated: Option<usize>,
    secondary_clicked: Option<usize>,
    header_secondary_clicked: Option<usize>,
    selection_changed: bool,
    edit_started: Option<(usize, usize)>,
    edit_cancelled: bool,
    load_more: bool,
}

impl Events {
    fn into_response(self, response: Response) -> TableResponse {
        TableResponse {
            response,
            sort_changed: self.sort_changed,
            sort_again: self.sort_again,
            clicked: self.clicked,
            activated: self.activated,
            secondary_clicked: self.secondary_clicked,
            header_secondary_clicked: self.header_secondary_clicked,
            selection_changed: self.selection_changed,
            edit_started: self.edit_started,
            edit_cancelled: self.edit_cancelled,
            load_more: self.load_more,
        }
    }
}

/// What a cell sorts on, kept apart from what it shows, as TonePush's
/// tables do: a name sorts without case, a duration by its seconds rather
/// than its text, and a blank cell after every other in either direction.
#[derive(Clone, Debug, PartialEq)]
pub enum SortKey {
    /// Text, compared without case.
    Text(String),
    /// A number.
    Number(f64),
    /// Nothing: sorts last.
    Missing,
}

impl SortKey {
    /// Text compared without case.
    pub fn text(text: impl AsRef<str>) -> Self {
        Self::Text(text.as_ref().to_lowercase())
    }

    /// A number.
    #[must_use]
    pub fn number(value: f64) -> Self {
        if value.is_nan() {
            Self::Missing
        } else {
            Self::Number(value)
        }
    }

    fn rank(&self) -> u8 {
        match self {
            Self::Number(_) => 0,
            Self::Text(_) => 1,
            Self::Missing => 2,
        }
    }

    fn compare(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
            (Self::Number(a), Self::Number(b)) => a.total_cmp(b),
            _ => self.rank().cmp(&other.rank()),
        }
    }
}

/// Puts `rows` (indices of your rows) in the order `sort` asks for, by
/// each row's [`SortKey`], computing each key once. The sort is stable,
/// so rows with equal keys keep their order, and missing values stay last
/// both ways. [`ColumnSort::None`] leaves the order alone.
pub fn sort_rows(rows: &mut [usize], sort: ColumnSort, key: impl Fn(usize) -> SortKey) {
    if sort == ColumnSort::None {
        return;
    }
    let mut keyed: Vec<(SortKey, usize)> = rows.iter().map(|&row| (key(row), row)).collect();
    keyed.sort_by(|(a, _), (b, _)| {
        let missing = (a == &SortKey::Missing).cmp(&(b == &SortKey::Missing));
        if missing != std::cmp::Ordering::Equal {
            return missing;
        }
        let order = a.compare(b);
        if sort == ColumnSort::Descending {
            order.reverse()
        } else {
            order
        }
    });
    for (slot, (_, row)) in rows.iter_mut().zip(keyed) {
        *slot = row;
    }
}

/// The order rows are shown in, kept steady while the data under it
/// refreshes, as Solco's library keeps it: rows already shown stay where
/// they are, new ones join after the row they follow in the fresh order,
/// and rows that left are dropped. When the kept order differs from the
/// fresh one, the order is stale: offer **Sort again**
/// ([`Table::stale_sort`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StableOrder<K> {
    ids: Vec<K>,
    stale: bool,
}

impl<K: Clone + Eq + Hash> StableOrder<K> {
    /// The order just sorted: shown as is.
    #[must_use]
    pub fn sorted(ids: Vec<K>) -> Self {
        Self { ids, stale: false }
    }

    /// Takes a fresh sorted order, keeping the rows already shown where
    /// they are.
    pub fn refresh(&mut self, fresh: &[K]) {
        self.ids = merge_into_shown(&self.ids, fresh);
        self.stale = self.ids.as_slice() != fresh;
    }

    /// The ids in the order shown.
    #[must_use]
    pub fn ids(&self) -> &[K] {
        &self.ids
    }

    /// How many rows there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Whether there are no rows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Whether the order shown is no longer the sorted one.
    #[must_use]
    pub fn is_stale(&self) -> bool {
        self.stale
    }
}

/// Solco's merge: the shown order, less the ids that left, with each new
/// id after the last kept id before it in the fresh order. Repeated ids
/// are matched one for one.
pub(crate) fn merge_into_shown<K: Clone + Eq + Hash>(shown: &[K], fresh: &[K]) -> Vec<K> {
    let mut available: HashMap<&K, usize> = HashMap::new();
    for id in fresh {
        *available.entry(id).or_default() += 1;
    }
    let mut kept_count: HashMap<&K, usize> = HashMap::new();
    let mut kept: Vec<&K> = Vec::with_capacity(fresh.len());
    for id in shown {
        if let Some(left) = available.get_mut(id)
            && *left > 0
        {
            *left -= 1;
            *kept_count.entry(id).or_default() += 1;
            kept.push(id);
        }
    }
    let mut kept_index: HashMap<(&K, usize), usize> = HashMap::new();
    let mut occurrence: HashMap<&K, usize> = HashMap::new();
    for (index, id) in kept.iter().enumerate() {
        let nth = occurrence.entry(*id).or_default();
        kept_index.insert((*id, *nth), index);
        *nth += 1;
    }
    let mut leading = Vec::new();
    let mut after: HashMap<usize, Vec<&K>> = HashMap::new();
    let mut anchor = None;
    let mut seen: HashMap<&K, usize> = HashMap::new();
    for id in fresh {
        let nth = seen.entry(id).or_default();
        let current = *nth;
        *nth += 1;
        if current < kept_count.get(id).copied().unwrap_or(0) {
            anchor = kept_index.get(&(id, current)).copied();
            continue;
        }
        match anchor {
            Some(index) => after.entry(index).or_default().push(id),
            None => leading.push(id),
        }
    }
    let mut merged: Vec<K> = Vec::with_capacity(fresh.len());
    merged.extend(leading.into_iter().cloned());
    for (index, id) in kept.into_iter().enumerate() {
        merged.push(id.clone());
        if let Some(new) = after.remove(&index) {
            merged.extend(new.into_iter().cloned());
        }
    }
    merged
}

/// A named set of columns, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColumnPreset {
    /// The preset's name.
    pub name: String,
    /// The keys of the columns it shows, in order.
    pub columns: Vec<String>,
}

impl ColumnPreset {
    /// A preset showing `columns` in that order.
    pub fn new(
        name: impl Into<String>,
        columns: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            name: name.into(),
            columns: columns.into_iter().map(Into::into).collect(),
        }
    }
}

/// Why a preset name was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetNameProblem {
    /// The name is blank.
    Empty,
    /// The name is longer than 32 characters.
    TooLong,
    /// Another preset has the name.
    Taken,
}

impl PresetNameProblem {
    /// A sentence saying what is wrong, to show under the name field.
    #[must_use]
    pub fn message(self) -> &'static str {
        match self {
            Self::Empty => "Name the preset first.",
            Self::TooLong => "Use 32 characters or fewer.",
            Self::Taken => "A preset already has this name.",
        }
    }
}

/// Named column layouts, as Solco's library offers: built-in presets
/// that ship with the app and ones the user saved, and which of them the
/// columns shown match.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ColumnPresets {
    /// The presets the app ships.
    pub builtin: Vec<ColumnPreset>,
    /// The presets the user saved.
    pub saved: Vec<ColumnPreset>,
    /// The name of the preset chosen last.
    pub chosen: Option<String>,
}

impl ColumnPresets {
    /// The app's built-in presets.
    #[must_use]
    pub fn new(builtin: Vec<ColumnPreset>) -> Self {
        Self {
            builtin,
            ..Self::default()
        }
    }

    /// Every preset, built-in ones first.
    pub fn all(&self) -> impl Iterator<Item = &ColumnPreset> {
        self.builtin.iter().chain(&self.saved)
    }

    /// The preset named `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&ColumnPreset> {
        self.all().find(|preset| preset.name == name)
    }

    /// The preset the columns shown match, preferring the one chosen last.
    #[must_use]
    pub fn matching(&self, shown: &[impl AsRef<str>]) -> Option<&ColumnPreset> {
        let matches = |preset: &&ColumnPreset| {
            preset.columns.len() == shown.len()
                && preset
                    .columns
                    .iter()
                    .zip(shown)
                    .all(|(a, b)| a == b.as_ref())
        };
        self.chosen
            .as_deref()
            .and_then(|name| self.get(name))
            .filter(matches)
            .or_else(|| self.all().find(matches))
    }

    /// Chooses the preset `name`, returning its columns to show.
    pub fn choose(&mut self, name: &str) -> Option<Vec<String>> {
        let columns = self.get(name)?.columns.clone();
        self.chosen = Some(name.to_owned());
        Some(columns)
    }

    /// What is wrong with `name` for a new preset, if anything.
    #[must_use]
    pub fn name_problem(&self, name: &str) -> Option<PresetNameProblem> {
        let name = name.trim();
        if name.is_empty() {
            Some(PresetNameProblem::Empty)
        } else if name.chars().count() > 32 {
            Some(PresetNameProblem::TooLong)
        } else if self
            .all()
            .any(|preset| preset.name.eq_ignore_ascii_case(name))
        {
            Some(PresetNameProblem::Taken)
        } else {
            None
        }
    }

    /// Saves `columns` as a new preset called `name` and chooses it.
    ///
    /// # Errors
    ///
    /// The problem with the name, if it is blank, too long or taken.
    pub fn save(
        &mut self,
        name: &str,
        columns: impl IntoIterator<Item = impl Into<String>>,
    ) -> Result<(), PresetNameProblem> {
        if let Some(problem) = self.name_problem(name) {
            return Err(problem);
        }
        let name = name.trim().to_owned();
        self.saved.push(ColumnPreset::new(name.clone(), columns));
        self.chosen = Some(name);
        Ok(())
    }

    /// Removes the saved preset `name`. Built-in presets stay.
    pub fn remove(&mut self, name: &str) {
        self.saved.retain(|preset| preset.name != name);
        if self.chosen.as_deref() == Some(name) {
            self.chosen = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fill_column_takes_what_the_table_has_left() {
        let columns = [
            Column::new("id", "#").width(56.0),
            Column::new("title", "Title").width(200.0).fill(),
            Column::new("when", "When").width(80.0),
        ];
        let none = BTreeMap::new();
        assert_eq!(
            column_widths(&columns, &none, 1000.0),
            vec![56.0, 864.0, 80.0]
        );
        // Never narrower than its own width.
        assert_eq!(
            column_widths(&columns, &none, 200.0),
            vec![56.0, 200.0, 80.0]
        );
        // A width the user dragged it to stays.
        let dragged = BTreeMap::from([("title".to_owned(), 300.0)]);
        assert_eq!(
            column_widths(&columns, &dragged, 1000.0),
            vec![56.0, 300.0, 80.0]
        );
    }

    /// The rectangles a table drew in `look` with its border's stroke.
    fn table_borders(
        look: crate::Look,
        attached: bool,
    ) -> (Vec<egui::epaint::RectShape>, std::sync::Arc<Tokens>) {
        let ctx = egui::Context::default();
        crate::set_look(&ctx, look);
        let columns = [Column::new("name", "Name")];
        let mut state = TableState::default();
        let mut shapes = Vec::new();
        for _ in 0..2 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let _ = Table::new(&columns).attached_top(attached).show_cells(
                    ui,
                    &mut state,
                    3,
                    |ui, cell| {
                        cell.label(ui, "Row");
                    },
                );
            });
            output.textures_delta.clear();
            shapes = output.shapes;
        }
        let theme = crate::theme(&ctx);
        let borders = shapes
            .into_iter()
            .filter_map(|clipped| match clipped.shape {
                egui::Shape::Rect(rect) if rect.stroke.color == theme.border => Some(rect),
                _ => None,
            })
            .collect();
        (borders, theme)
    }

    /// A table with a toolbar attached to its top keeps its bottom
    /// corners round and squares its top ones, in every look, so the two
    /// read as one box (the Tracker's filters on its issues).
    #[test]
    fn a_table_with_something_on_top_squares_its_top_corners() {
        for look in [
            crate::Look::shadcn(),
            crate::Look::fastframe(),
            crate::Look::signal(),
            crate::Look::studio(),
        ] {
            let name = look.name.clone();
            let (borders, theme) = table_borders(look.clone(), false);
            let radius = CornerRadius::from(theme.shape.metrics.table.radius.resolve(&theme, 0.0));
            assert!(radius.sw > 0, "{name}: a table here has round corners");
            assert_eq!(borders.len(), 1, "{name}: one border");
            assert_eq!(borders[0].corner_radius, radius, "{name}: round all round");
            let (borders, _) = table_borders(look, true);
            assert_eq!(borders.len(), 1, "{name}: one border");
            assert_eq!(
                borders[0].corner_radius,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    ..radius
                },
                "{name}: square on top, round below"
            );
        }
    }

    #[test]
    fn sizes_follow_shadcns_table() {
        let table = Tokens::light().shape.metrics.table;
        assert_eq!(table.at(Size::XSmall).0, 28.0);
        assert_eq!(table.at(Size::Small).0, 32.0);
        // `p-2` round a 20-point line, under an `h-10` head.
        assert_eq!(table.at(Size::Medium), (36.0, vec2(8.0, 8.0)));
        assert_eq!(table.header_height(Size::Medium), 40.0);
        assert_eq!(table.at(Size::Large), (40.0, vec2(12.0, 10.0)));
    }

    #[test]
    fn a_header_click_cycles_the_sort() {
        assert_eq!(ColumnSort::None.next(), ColumnSort::Ascending);
        assert_eq!(ColumnSort::Ascending.next(), ColumnSort::Descending);
        assert_eq!(ColumnSort::Descending.next(), ColumnSort::None);
    }

    #[test]
    fn row_colours_follow_the_theme() {
        let theme = Tokens::light();
        assert_eq!(row_fill(&theme, true, true, true, true), theme.table_active);
        assert_eq!(row_fill(&theme, false, true, true, true), theme.table_hover);
        assert_eq!(row_fill(&theme, false, false, true, true), theme.table_even);
        assert_eq!(
            row_fill(&theme, false, false, true, false),
            Color32::TRANSPARENT
        );
        assert_eq!(
            row_fill(&theme, false, false, false, true),
            Color32::TRANSPARENT
        );
    }

    #[test]
    fn clicks_select_one_toggle_or_a_range() {
        let key_of = |row: usize| row as u64 * 10;
        let mut selection = Selection::default();
        selection.pick(2, Pick::Only, None, key_of);
        assert_eq!(selection.keys().collect::<Vec<_>>(), vec![20]);
        selection.pick(4, Pick::Toggle, Some(2), key_of);
        assert_eq!(selection.keys().collect::<Vec<_>>(), vec![20, 40]);
        selection.pick(4, Pick::Toggle, Some(4), key_of);
        assert_eq!(selection.keys().collect::<Vec<_>>(), vec![20]);
        // A range runs from the anchor, the row toggled last.
        selection.pick(1, Pick::Range, Some(4), key_of);
        assert_eq!(selection.keys().collect::<Vec<_>>(), vec![10, 20, 30, 40]);
        assert_eq!(selection.cursor(), Some(10));
        selection.pick(6, Pick::Range, Some(4), key_of);
        assert_eq!(selection.keys().collect::<Vec<_>>(), vec![40, 50, 60]);
    }

    #[test]
    fn sort_keys_keep_blanks_last_both_ways() {
        let values = [Some(3.0), None, Some(1.0), Some(2.0)];
        let key = |row: usize| values[row].map_or(SortKey::Missing, SortKey::number);
        let mut rows = vec![0, 1, 2, 3];
        sort_rows(&mut rows, ColumnSort::Ascending, key);
        assert_eq!(rows, vec![2, 3, 0, 1]);
        sort_rows(&mut rows, ColumnSort::Descending, key);
        assert_eq!(rows, vec![0, 3, 2, 1]);
        let names = ["beta", "Alpha", "alpha"];
        let mut rows = vec![0, 1, 2];
        sort_rows(&mut rows, ColumnSort::Ascending, |row| {
            SortKey::text(names[row])
        });
        // Without case, and stable: Alpha stays before alpha.
        assert_eq!(rows, vec![1, 2, 0]);
    }

    #[test]
    fn a_refresh_keeps_the_rows_shown_in_place() {
        let mut order = StableOrder::sorted(vec!["a", "b", "c", "d"]);
        // c rose to the top and e arrived after it; b left.
        order.refresh(&["c", "e", "a", "d"]);
        assert_eq!(order.ids(), &["a", "c", "e", "d"]);
        assert!(order.is_stale());
        order = StableOrder::sorted(vec!["x"]);
        order.refresh(&["n", "x"]);
        assert_eq!(order.ids(), &["n", "x"]);
        assert!(!order.is_stale());
    }

    #[test]
    fn presets_match_the_columns_shown() {
        let mut presets = ColumnPresets::new(vec![
            ColumnPreset::new("Basic", ["title", "artist"]),
            ColumnPreset::new("Details", ["title", "artist", "album"]),
        ]);
        assert_eq!(
            presets
                .matching(&["title", "artist"])
                .map(|p| p.name.as_str()),
            Some("Basic")
        );
        assert_eq!(presets.matching(&["artist", "title"]), None);
        assert_eq!(presets.name_problem("  "), Some(PresetNameProblem::Empty));
        assert_eq!(
            presets.name_problem("basic"),
            Some(PresetNameProblem::Taken)
        );
        assert_eq!(
            presets.name_problem(&"x".repeat(33)),
            Some(PresetNameProblem::TooLong)
        );
        assert!(presets.save("Mine", ["title"]).is_ok());
        assert_eq!(presets.chosen.as_deref(), Some("Mine"));
        assert_eq!(
            presets.choose("Basic"),
            Some(vec!["title".to_owned(), "artist".to_owned()])
        );
        presets.remove("Mine");
        assert!(presets.get("Mine").is_none());
    }

    #[test]
    fn a_table_lays_out_only_rows_in_view() {
        let columns = [Column::new("a", "A"), Column::new("b", "B").fixed()];
        let mut state = TableState::default();
        let mut cells = Vec::new();
        crate::test_ui(|ui| {
            cells.clear();
            Table::new(&columns)
                .max_height(32.0 * 4.0 + 2.0)
                .show_cells(ui, &mut state, 1000, |ui, cell| {
                    cells.push((cell.row, cell.column));
                    cell.label(ui, "x");
                });
        });
        // A header and three rows fit; a fourth is partly in view.
        assert!(cells.len() <= 2 * 4, "{cells:?}");
        assert!(cells.contains(&(0, 0)) && cells.contains(&(0, 1)));
        assert!(!cells.iter().any(|(row, _)| *row > 4));
    }

    #[test]
    fn table_keys_ignore_a_held_alt_and_enter_a_held_shift() {
        let ctx = egui::Context::default();
        let columns = [Column::new("a", "A")];
        let mut state = TableState::default();
        let press = |key, modifiers| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let frame = |events: Vec<egui::Event>, state: &mut TableState| {
            let mut out = None;
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            crate::input::test_frame(&ctx, input, |ui| {
                let shown = Table::new(&columns).show_cells(ui, state, 5, |ui, cell| {
                    cell.label(ui, "x");
                });
                // Once: asking again would drop the filter that keeps
                // Escape and the arrows with it.
                if !shown.response.has_focus() {
                    ui.memory_mut(|memory| memory.request_focus(shown.response.id));
                }
                out = Some(shown);
            });
            out.expect("the table was shown")
        };
        frame(Vec::new(), &mut state);
        frame(Vec::new(), &mut state);
        frame(vec![press(Key::ArrowDown, Modifiers::NONE)], &mut state);
        assert_eq!(state.selection.cursor(), Some(0));
        for (key, modifiers) in [
            (Key::ArrowDown, Modifiers::ALT),
            (Key::ArrowDown, Modifiers::ALT | Modifiers::SHIFT),
            (Key::Enter, Modifiers::SHIFT),
            (Key::Escape, Modifiers::ALT),
        ] {
            let out = frame(vec![press(key, modifiers)], &mut state);
            assert_eq!(out.activated, None, "{key:?} {modifiers:?}");
            assert!(!out.selection_changed, "{key:?} {modifiers:?}");
            assert_eq!(state.selection.cursor(), Some(0));
        }
        // Shift and an arrow still extend the selection.
        let out = frame(vec![press(Key::ArrowDown, Modifiers::SHIFT)], &mut state);
        assert!(out.selection_changed);
        assert_eq!(state.selection.cursor(), Some(1));
        let out = frame(vec![press(Key::Enter, Modifiers::NONE)], &mut state);
        assert_eq!(out.activated, Some(1));
    }
}
