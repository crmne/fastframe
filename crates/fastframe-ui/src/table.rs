//! Data tables: sortable, resizable, movable columns over virtualised
//! rows, laid out by egui_table.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::Hash;
use std::ops::{Range, RangeInclusive};
use std::sync::Arc;

use egui::{
    Align, Color32, CornerRadius, Key, Layout, Modifiers, Rect, Response, Role, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2, Vec2b, WidgetInfo, pos2, vec2,
};

use crate::color::with_opacity;
use crate::keys::{consume_exact_key, consume_plain_key};
use crate::list::glyphs;
use crate::scrollable::{BarLook, Bars, Insets, TRACK_WIDTH, paint_bars_at};
use crate::{ScrollbarMode, Size, Tokens, tokens};
use egui::DragAndDrop;

#[cfg(test)]
mod app_tests;
mod body;
#[cfg(test)]
mod interaction_tests;
mod layout;
#[cfg(test)]
mod library_tests;
mod presets;
mod sort;
mod style;
#[cfg(test)]
mod style_tests;
#[cfg(test)]
mod view_tests;

pub use presets::{ColumnPreset, ColumnPresets, PresetNameProblem};
pub use sort::{SortKey, StableOrder, sort_rows};
pub use style::{
    RowState, TableHeaderConfiguration, TableRowConfiguration, TableRowOverlay, TableScrollbar,
    TableStyle, TableStyleKey, TableViewport, table_styles,
};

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

/// The rows [`TableDelegate::prefetch`] is told of in a frame: those
/// about to show, and those within [`Table::prefetch_rows`] of them on
/// either side, for the app to load first and next.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TablePrefetch {
    /// The rows about to be drawn this frame, in the order shown.
    pub visible: Range<usize>,
    /// [`visible`](Self::visible) and the rows just past each of its
    /// edges, within the table's rows: what to load now, so rows a
    /// scroll brings in are ready when they show.
    pub rows: Range<usize>,
}

impl TablePrefetch {
    /// `visible` and `ahead` rows past each edge of it, within `count`
    /// rows.
    fn new(visible: Range<usize>, ahead: usize, count: usize) -> Self {
        let rows =
            visible.start.saturating_sub(ahead)..visible.end.saturating_add(ahead).min(count);
        Self { visible, rows }
    }
}

/// The sorts a click on a sortable header steps through
/// ([`Table::sort_cycle`]). A column not sorted yet starts ascending.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SortCycle {
    /// Ascending, descending, then back to the rows' own order, as
    /// [`ColumnSort::next`] steps.
    #[default]
    ThroughUnsorted,
    /// Ascending and descending, turning round on each click: for a table
    /// that is always sorted by some column.
    AscendingDescending,
}

impl SortCycle {
    /// The sort after a click on a column sorted `sort`.
    #[must_use]
    pub fn next(self, sort: ColumnSort) -> ColumnSort {
        match (self, sort) {
            (Self::AscendingDescending, ColumnSort::Descending) => ColumnSort::Ascending,
            _ => sort.next(),
        }
    }
}

/// One column of a [`Table`].
#[derive(Clone, Debug, PartialEq)]
#[must_use = "give it to a table with `Table::new(state, &columns)`"]
pub struct Column<'a> {
    key: Cow<'a, str>,
    title: Cow<'a, str>,
    width: f32,
    min_width: f32,
    max_width: f32,
    align: Align,
    sortable: bool,
    fixed: bool,
    resizable: bool,
    editable: bool,
    painted: bool,
    fill: bool,
    hide_below: Option<f32>,
}

impl<'a> Column<'a> {
    /// A column known as `key` (for saved widths, sorting and presets),
    /// headed `title`, 100 points wide.
    pub fn new(key: impl Into<Cow<'a, str>>, title: impl Into<Cow<'a, str>>) -> Self {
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
            painted: false,
            fill: false,
            hide_below: None,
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

    /// Centres its cells, when `center`.
    pub fn text_center(mut self, center: bool) -> Self {
        self.align = if center { Align::Center } else { Align::Min };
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

    /// Hides it while the table is narrower than `width` points, so a
    /// narrow window keeps the columns that matter. Give the less
    /// important columns the larger widths: they go first.
    pub fn hide_below(mut self, width: f32) -> Self {
        self.hide_below = Some(width);
        self
    }

    /// Lets a double click on one of its cells start editing it.
    pub fn editable(mut self) -> Self {
        self.editable = true;
        self
    }

    /// Draws its cells without a Ui of their own, for cells that paint
    /// (text, an image, a mark) or place what they hold themselves: a Ui
    /// per cell is most of what a table of such cells costs a frame.
    /// [`TableDelegate::cell`] then gets the row's Ui, clipped to the
    /// cell, which lays nothing out where the cell is: draw at
    /// [`TableCell::rect`], and name what senses by [`TableCell::id`] (a
    /// button with [`Button::show_at`](crate::Button::show_at), or with
    /// [`Button::show_in_cell`](crate::Button::show_in_cell) to sense the
    /// whole cell), as the row's Ui gives its own widgets ids that change
    /// as the rows scroll. A cell being edited gets its Ui back.
    pub fn painted(mut self) -> Self {
        self.painted = true;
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
    /// the selection and the widgets in its cells follow it. No two rows
    /// share one: two rows of one item, such as a track twice in a
    /// playlist, take keys of their own (the playlist entries'). The
    /// row's index by default.
    fn row_key(&self, row: usize) -> u64 {
        row as u64
    }

    /// Whether row `row` is the current one, such as the song playing or
    /// the track loaded: the table's style marks it whether or not it is
    /// selected ([`RowState::current`]). No row is, by default.
    fn is_current(&self, row: usize) -> bool {
        let _ = row;
        false
    }

    /// What a screen reader calls row `row`: its title, say, or what the
    /// row's cells read as one. Asked for only while accessibility is on.
    /// None, by default: the row is announced by its cells.
    fn row_label(&self, row: usize) -> Option<String> {
        let _ = row;
        None
    }

    /// Whether row `row` can be used: a disabled row, such as a song that
    /// cannot play, takes no clicks, picks and selects nothing, starts no
    /// drag, and the arrow keys and Select All pass it by. It still shows,
    /// hovers and draws its cells; its style hears it
    /// ([`RowState::disabled`]), and screen readers hear it disabled.
    /// Every row is enabled, by default.
    fn row_enabled(&self, row: usize) -> bool {
        let _ = row;
        true
    }

    /// Whether screen readers hear row `row` disabled while it stays fully
    /// usable: a song that cannot play but still picks, opens its menu,
    /// drags and is in Select All. Only what screen readers hear changes;
    /// [`row_enabled`](Self::row_enabled) makes a row inert as well. Asked
    /// for only while accessibility is on. No row, by default.
    fn row_reads_disabled(&self, row: usize) -> bool {
        let _ = row;
        false
    }

    /// The role screen readers give row `row`: [`Role::Row`] by default,
    /// or [`Role::Button`] for a row that acts when clicked, as a song
    /// list's rows play their songs.
    fn row_role(&self, row: usize) -> Role {
        let _ = row;
        Role::Row
    }

    /// Whether row `row` is selected, for a table whose app keeps the
    /// selection ([`Table::app_selection`]); a table that keeps its own
    /// never asks. No row is, by default.
    fn is_selected(&self, row: usize) -> bool {
        let _ = row;
        false
    }

    /// Whether row `row` is the selection's primary row
    /// ([`RowState::primary`]), for a table whose app keeps the selection
    /// ([`Table::app_selection`]): the one shown in full while the other
    /// selected rows go along. Only a selected row is. A table that keeps
    /// its own takes the row its cursor is on. No row is, by default.
    fn is_primary(&self, row: usize) -> bool {
        let _ = row;
        false
    }

    /// The colour to tint row `row` with, from what is in it: a DJ's
    /// colour for a track, a wash of the danger colour for one whose
    /// analysis failed. The table's style paints it
    /// ([`RowState::tint`]); the built-in one washes it over the row,
    /// fainter on a selected row. Give it the strength to show at, in its
    /// alpha. None, by default.
    fn row_tint(&self, row: usize) -> Option<Color32> {
        let _ = row;
        None
    }

    /// Hears how the person handled row `row` this frame: its `response`,
    /// the table's own sensing of the row (hovered, clicked, double or
    /// right-clicked, dragged with [`Table::drag_rows`], focused), before
    /// any of its cells are drawn. For an app that handles clicks and
    /// drags its own way, so it needs no widget of its own over each row.
    /// A widget in a cell takes the clicks on it first. Asked for each row
    /// drawn, not while the table is [loading](Table::loading). Nothing by
    /// default.
    fn row_response(&mut self, row: usize, response: &Response) {
        let _ = (row, response);
    }

    /// Paints over a row once all its cells are drawn: `row.rect` is the
    /// whole row across the table, as scrolled, `row.columns_right` where
    /// the columns end, and `row.painter()` is clipped to where the rows
    /// show, not to a cell. For what reads across the row rather than in
    /// a column, such as a group's caption ("SETLISTS 2") or a disc's
    /// heading over empty cells. Nothing by default.
    fn row_overlay(&mut self, row: &TableRowOverlay<'_>) {
        let _ = row;
    }

    /// Starts a drag of rows out of the table ([`Table::drag_rows`]) with
    /// a payload of the app's own: put it in egui's [`DragAndDrop`]
    /// (`DragAndDrop::set_payload(ctx, ..)`) and return `true`, for an app
    /// whose drops already take its own type (a playlist's tracks, a
    /// tone). `rows` are the rows dragged, as the table would carry them.
    /// The table carries `rows` itself when this returns `false`, as it
    /// does by default.
    fn row_drag_payload(&mut self, ctx: &egui::Context, rows: &TableRows) -> bool {
        let _ = (ctx, rows);
        false
    }

    /// Draws what follows the pointer while this table's rows are dragged,
    /// in `ui`, a row laid out left to right beside the pointer; returns
    /// whether it drew anything. The first cell of the row the drag
    /// started on shows, with the count of the others, when it did not,
    /// as by default. Return `true` and paint nothing for an app that
    /// draws its own ghost elsewhere: the table then shows no frame.
    fn row_drag_ghost(&mut self, ui: &mut Ui, rows: &TableRows) -> bool {
        let _ = (ui, rows);
        false
    }

    /// Whether what is dragged over the rows can be dropped in the gap
    /// before row `row` (the row count for after the last), for a table
    /// that takes drops between rows ([`Table::drop_between_rows`]): read
    /// the payload with `DragAndDrop::payload::<T>(ctx)`. The table shows
    /// no line where a drop is refused, and reports no drop there. Any
    /// payload, anywhere, by default.
    fn accepts_drop(&self, ctx: &egui::Context, row: usize) -> bool {
        let _ = (ctx, row);
        true
    }

    /// Draws what an empty table shows under its header, in `ui`, the
    /// room the rows would take (120 points tall, or what the table has
    /// left), laid out top down and centred; returns whether it drew it.
    /// The table shows an inbox when this returns `false`, as it does by
    /// default; return `true` having drawn nothing for no picture at all.
    /// Not asked while the table is [loading](Table::loading).
    fn empty_state(&mut self, ui: &mut Ui) -> bool {
        let _ = ui;
        false
    }

    /// Whether the table has a footer row.
    fn has_footer(&self) -> bool {
        false
    }

    /// Draws the footer cell of column `column`, known as `key`.
    fn footer(&mut self, ui: &mut Ui, column: usize, key: &str) {
        let _ = (ui, column, key);
    }

    /// Draws the content of column `column`'s header cell, known as
    /// `key`, in place of its title: an icon, a checkbox, a title with a
    /// count. `ui` is the room left of the sort arrow, laid out as the
    /// column's cells; the header still sorts, resizes and drags. A
    /// sortable column keeps that room (20 points) whatever its
    /// [`TableStyle`] paints there, so place what must line up with the
    /// column's cells from the left of `ui.max_rect()`, which is the
    /// column's own left edge plus its padding. Its painter reaches the
    /// whole cell, for an arrow of the app's own in that room. Returns
    /// whether it drew anything; the title shows when it did not, as it
    /// does by default.
    fn header(&mut self, ui: &mut Ui, column: usize, key: &str) -> bool {
        let _ = (ui, column, key);
        false
    }

    /// Decides the widths of the columns shown this frame, before
    /// anything is drawn: `widths` holds each as the table laid it out
    /// (the width the person dragged or fitted it to, else its own, a
    /// [`Column::fill`] column with its share of what is left) and the
    /// room they share, for an app whose widths follow its own rules,
    /// such as giving the room left to one column first, or keeping the
    /// widths the person set ([`ColumnWidths::set_by_person`]) and
    /// refitting the rest to the window. The table keeps each within its
    /// column's limits. They stay as laid out by default.
    fn column_widths(&mut self, widths: &mut ColumnWidths<'_>) {
        let _ = widths;
    }

    /// The tooltip of column `column`'s header cell, known as `key`, asked
    /// for while the pointer is over it: what the column means, or its
    /// whole title when it is cut short. None, by default.
    fn header_tooltip(&self, column: usize, key: &str) -> Option<egui::WidgetText> {
        let _ = (column, key);
        None
    }

    /// Told the rows about to be drawn this frame, in the order shown,
    /// and the rows within [`Table::prefetch_rows`] past each edge of
    /// them, before any of their cells: load or decode what they need (a
    /// page of rows, artwork, waveforms), the visible rows first, so a
    /// scroll finds the next ones ready. Not called while the table is
    /// [loading](Table::loading) or empty.
    fn prefetch(&mut self, rows: &TablePrefetch) {
        let _ = rows;
    }
}

/// The widths of the columns a [`Table`] shows this frame, in the order
/// shown, for [`TableDelegate::column_widths`] to change. Positions count
/// the columns shown, from the left; [`column`](Self::column) says which
/// of the columns given to the table each one is.
#[derive(Debug)]
pub struct ColumnWidths<'a> {
    available: f32,
    columns: &'a [Column<'a>],
    shown: &'a [usize],
    widths: &'a mut [f32],
    set_by_person: &'a BTreeMap<String, f32>,
}

impl ColumnWidths<'_> {
    /// The room the columns share: the table's width inside its border,
    /// less the room a scrollbar shown at rest takes. Columns narrower in
    /// all leave the rest to a blank stretch the rows still span; wider,
    /// the table scrolls sideways. Widths that come to less than a point
    /// over it, as rounding leaves widths fitted to it, end on its edge:
    /// the last column gives up the difference.
    #[must_use]
    pub fn available(&self) -> f32 {
        self.available
    }

    /// How many columns show.
    #[must_use]
    pub fn len(&self) -> usize {
        self.shown.len()
    }

    /// Whether no column shows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    /// Which of the columns given to the table shows at `position`, as an
    /// index into them.
    #[must_use]
    pub fn column(&self, position: usize) -> usize {
        self.shown[position]
    }

    /// The key of the column at `position`.
    #[must_use]
    pub fn key(&self, position: usize) -> &str {
        &self.columns[self.shown[position]].key
    }

    /// The width of the column at `position`, in points.
    #[must_use]
    pub fn width(&self, position: usize) -> f32 {
        self.widths[position]
    }

    /// Sets the width of the column at `position`, in points, kept within
    /// its [minimum](Column::min_width) and [maximum](Column::max_width).
    pub fn set(&mut self, position: usize, width: f32) {
        self.widths[position] = self.columns[self.shown[position]].clamp(width);
    }

    /// Whether the person set the width of the column at `position`,
    /// dragging its edge or double-clicking it to fit, as
    /// [`TableState::widths`] keeps.
    #[must_use]
    pub fn set_by_person(&self, position: usize) -> bool {
        self.set_by_person
            .contains_key(&*self.columns[self.shown[position]].key)
    }
}

/// What a cell is told about itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableCell<'a> {
    /// The row, in the order shown.
    pub row: usize,
    /// The column, as an index into the columns given to the table.
    pub column: usize,
    /// Where the cell is, padding and all: the cell's Ui lays out inside
    /// its padding, and a [painted](Column::painted) cell, which has no
    /// Ui of its own, draws here.
    pub rect: Rect,
    /// The cell's id, the same from frame to frame wherever the row
    /// scrolls to (it follows the row's key): the id of the cell's Ui,
    /// and the one to name the widgets of a [painted](Column::painted)
    /// cell by, such as [`Button::show_at`](crate::Button::show_at)'s.
    pub id: egui::Id,
    /// The column's key.
    pub key: &'a str,
    /// How the column aligns its cells.
    pub align: Align,
    /// Whether the row is selected.
    pub selected: bool,
    /// Whether this cell is being edited.
    pub editing: bool,
    /// Whether the pointer is over the cell's row, anywhere along it, as
    /// the table's style hears it ([`RowState::hovered`]): for a cell that
    /// shows its controls only on the row under the pointer.
    pub hovered: bool,
    /// The columns shown, as indices into the columns given to the table,
    /// in the order shown: a narrow table leaves some out
    /// ([`Column::hide_below`]), and a cell can show what a hidden column
    /// would have (a title that takes in the album while its column is
    /// gone). See [`is_shown`](Self::is_shown).
    pub shown: &'a [usize],
}

impl TableCell<'_> {
    /// Whether the column at `column` (an index into the columns given to
    /// the table) is shown, not left out of a narrow table.
    #[must_use]
    pub fn is_shown(&self, column: usize) -> bool {
        self.shown.contains(&column)
    }

    /// Draws `text` on one line, cut short with an ellipsis (the whole of
    /// it on hover) when it does not fit.
    pub fn label(&self, ui: &mut Ui, text: impl Into<egui::WidgetText>) -> Response {
        let text = crate::bidi::label_text(ui, text, egui::TextWrapMode::Truncate);
        ui.add(egui::Label::new(text).truncate().selectable(false))
    }

    /// Sets the gap between the items of a cell that holds more than one
    /// (a title and its tag, an avatar and a name), as
    /// `ui.spacing_mut().item_spacing.x = gap` would, without copying the
    /// whole style for every cell of every frame.
    pub fn gap(&self, ui: &mut Ui, gap: f32) {
        crate::derived_style::set_derived_style(
            ui,
            ("fastframe_ui::table_cell_gap", gap.to_bits()),
            |style| style.spacing.item_spacing.x = gap,
        );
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

/// How a click or a key picks a row: what it does to a [`Selection`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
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

    /// Selects exactly the rows with `keys`. The anchor and the cursor
    /// move to the first of them, or go when there are none.
    pub fn set(&mut self, keys: impl IntoIterator<Item = u64>) {
        let mut keys = keys.into_iter().peekable();
        let first = keys.peek().copied();
        self.keys = keys.collect();
        self.anchor = first;
        self.cursor = first;
    }

    /// Adds the row with `key`, or removes it when it is selected, as a
    /// Ctrl or Cmd click does; a Shift-click extends from it next.
    pub fn toggle(&mut self, key: u64) {
        if !self.keys.remove(&key) {
            self.keys.insert(key);
        }
        self.anchor = Some(key);
        self.cursor = Some(key);
    }

    /// Selects nothing.
    pub fn clear(&mut self) {
        self.keys.clear();
        self.anchor = None;
        self.cursor = None;
    }

    /// Applies a pick of row `row` of `rows` as the table does to its
    /// own selection, `key_of` giving each row's key: for an app that
    /// keeps a selection of its own ([`Table::app_selection`]) from
    /// [`TableResponse::picked`].
    pub fn pick(&mut self, row: usize, pick: Pick, rows: usize, key_of: impl Fn(usize) -> u64) {
        let anchor_row = self
            .anchor
            .and_then(|anchor| (0..rows).find(|&row| key_of(row) == anchor));
        self.pick_from(row, pick, anchor_row, key_of);
    }

    /// Applies a pick of row `row` (key `key_of(row)`), the anchor being
    /// at row `anchor_row` if it is still shown.
    pub(crate) fn pick_from(
        &mut self,
        row: usize,
        pick: Pick,
        anchor_row: Option<usize>,
        key_of: impl Fn(usize) -> u64,
    ) {
        let key = key_of(row);
        match pick {
            Pick::Only => self.select(key),
            Pick::Toggle => self.toggle(key),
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
/// cell being edited, and the widths and order the user dragged the
/// columns to. Keep one per table, in your state; persist
/// [`TableState::widths`] and [`TableState::order`] to keep them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableState {
    /// The active sort, if any.
    pub sort: Option<TableSort>,
    /// The selected rows.
    pub selection: Selection,
    /// The cell being edited: its row and column. Set it back to `None`
    /// when the edit is committed.
    pub editing: Option<(usize, usize)>,
    /// Widths the person set, by column key: dragging a column's edge,
    /// or double-clicking it to fit the column to its content.
    pub widths: BTreeMap<String, f32>,
    /// The order the user dragged the columns into, by key
    /// ([`Table::reorder_columns`]); empty for the order they were given.
    /// Persist it beside [`widths`](Self::widths). Columns it does not name
    /// follow the ones it does, and fixed columns stay first.
    pub order: Vec<String>,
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
    /// again. The column clicked is [`header_clicked`](Self::header_clicked),
    /// also when the click took the sort away
    /// ([`SortCycle::ThroughUnsorted`]).
    pub sort_changed: bool,
    /// Whether **Sort again** was clicked: sort the rows again by the
    /// same sort.
    pub sort_again: bool,
    /// The row clicked this frame.
    pub clicked: Option<usize>,
    /// The row a click picked this frame, and how (Shift or Ctrl or Cmd
    /// held, in a [multi-select](Table::multi_select) table): what an app
    /// that keeps the selection ([`Table::app_selection`]) applies, with
    /// [`Selection::pick`] or its own.
    pub picked: Option<(usize, Pick)>,
    /// The row chosen with Enter or a double click.
    pub activated: Option<usize>,
    /// The row right-clicked this frame, to open a context menu on.
    pub secondary_clicked: Option<usize>,
    /// The column (an index into the columns given to the table) of the
    /// cell this frame's click on a row landed on, for
    /// [`clicked`](Self::clicked), [`picked`](Self::picked),
    /// [`secondary_clicked`](Self::secondary_clicked) and an
    /// [`activated`](Self::activated) double click: what an app that edits
    /// a cell on a click needs. `None` without a click (Enter), or past the
    /// last column.
    pub clicked_column: Option<usize>,
    /// The column whose header was right-clicked, to offer a column
    /// chooser: open a [`Menu`](crate::Menu) at the pointer with
    /// [`Menu::open_at`](crate::Menu::open_at).
    pub header_secondary_clicked: Option<usize>,
    /// The column whose header was clicked this frame, sortable or not
    /// (a sortable one sorts as well); not a click on **Sort again** or
    /// on a column's edge.
    pub header_clicked: Option<usize>,
    /// The column whose header the pointer is over.
    pub header_hovered: Option<usize>,
    /// Whether the selection changed.
    pub selection_changed: bool,
    /// The cell an edit started on (row and column).
    pub edit_started: Option<(usize, usize)>,
    /// Whether Escape cancelled an edit.
    pub cancelled: bool,
    /// Whether the table scrolled near its end while more rows are to
    /// come: load the next page.
    pub load_more: bool,
    /// Where something dragged was dropped between rows this frame
    /// ([`Table::drop_between_rows`]): the index of the row it goes
    /// before, in the order shown, or the row count for after the last.
    /// Take the payload from egui's [`DragAndDrop`], such as the
    /// [`TableRows`] of a row drag.
    pub dropped: Option<usize>,
    /// Where the rows were laid out, for
    /// [`scroll_to_rows`](Self::scroll_to_rows).
    place: RowsPlace,
}

/// Rows to scroll to, and how to align them.
type ScrollTo = (RangeInclusive<usize>, Option<Align>);

/// Where a table laid its rows out this frame.
#[derive(Clone, Debug)]
struct RowsPlace {
    id: egui::Id,
    /// Its rows all fit, on a page that scrolls.
    with_page: bool,
    /// The rows drawn, placeholders while loading included.
    rows: usize,
    row_height: f32,
    /// Where the first row starts when nothing is scrolled.
    top: f32,
    /// Across the table.
    x: egui::Rangef,
}

impl TableResponse {
    /// Scrolls row `row` (in the order shown) into view, aligned as
    /// [`Table::scroll_to_row`] aligns it: for an app that moves its own
    /// cursor with the keys it reads after the table has drawn. A table
    /// whose rows all fit on a page that scrolls scrolls the page this
    /// frame, so the next frame shows the row and the key after it moves
    /// from there; a table that scrolls its own rows does from the next
    /// frame, as `Table::scroll_to_row` would.
    pub fn scroll_to_row(&self, ui: &Ui, row: usize, align: Option<Align>) {
        self.scroll_to_rows(ui, row..=row, align);
    }

    /// Scrolls the rows `rows` into view, as
    /// [`scroll_to_row`](Self::scroll_to_row) scrolls one.
    pub fn scroll_to_rows(&self, ui: &Ui, rows: RangeInclusive<usize>, align: Option<Align>) {
        let place = &self.place;
        if place.rows == 0 {
            return;
        }
        if place.with_page {
            ui.scroll_to_rect(place.rect(&rows), align);
        } else {
            let next: Option<ScrollTo> = Some((rows, align));
            ui.data_mut(|data| data.insert_temp(place.id.with("scroll_to_next"), next));
            ui.ctx().request_repaint();
        }
    }
}

impl RowsPlace {
    /// Where `rows` are, clamped to the rows drawn, as the table lays
    /// them out unscrolled.
    fn rect(&self, rows: &RangeInclusive<usize>) -> Rect {
        let last = self.rows.saturating_sub(1);
        let first = (*rows.start()).min(last);
        let end = (*rows.end()).clamp(first, last);
        Rect::from_x_y_ranges(
            self.x,
            self.top + first as f32 * self.row_height
                ..=self.top + (end + 1) as f32 * self.row_height,
        )
    }
}

/// The rows a drag out of a [`Table`] carries ([`Table::drag_rows`]), as
/// egui's [`DragAndDrop`] payload: the selection when the drag starts on
/// a selected row, else the row dragged, by their places in the order
/// shown and their keys ([`TableDelegate::row_key`]), in the order shown.
/// Take it where it is dropped, with
/// `DragAndDrop::take_payload::<TableRows>` or
/// [`ResponseExt::drop_target`](crate::ResponseExt::drop_target).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableRows {
    /// The id of the table they came from (its
    /// [`TableResponse::response`]'s), to tell a reorder from a drop
    /// from elsewhere.
    pub table: egui::Id,
    /// The rows' keys.
    pub keys: Vec<u64>,
    /// The rows themselves, in the order shown when the drag started,
    /// beside their keys: what tells apart two rows of one item, such as
    /// a track twice in a playlist.
    pub rows: Vec<usize>,
    /// The app's own value for the drag ([`Table::drag_tag`]), such as
    /// the generation of the search that listed the rows: a drop whose
    /// tag is no longer the app's is of rows that have since moved.
    pub tag: u64,
}

/// A row's background in the built-in style: selected, else current,
/// else hovered, else striped, else none.
pub(crate) fn row_fill(theme: &Tokens, state: RowState) -> Color32 {
    if state.selected {
        theme.table.active
    } else if state.current {
        with_opacity(theme.primary.background, CURRENT_OPACITY)
    } else if state.hovered && !state.disabled {
        theme.table.hover
    } else if state.striped {
        theme.table.even
    } else {
        Color32::TRANSPARENT
    }
}

/// The app's tint over a row in the built-in style: as given, or a third
/// as strong on a selected row, so the selection still reads under it.
pub(crate) fn row_tint(state: RowState) -> Option<Color32> {
    let tint = state.tint?;
    Some(if state.selected {
        tint.gamma_multiply(SELECTED_TINT)
    } else {
        tint
    })
}

/// How much of the app's tint the built-in style keeps on a selected row.
const SELECTED_TINT: f32 = 1.0 / 3.0;

/// How strongly the built-in style washes the current row with the
/// primary colour.
const CURRENT_OPACITY: f32 = 0.08;

/// A data table, as gpui-kit's `DataTable`: a sticky header with sortable,
/// resizable columns, columns fixed at the left, striped rows, row
/// selection (Shift and Ctrl or Cmd for several), a footer and cell
/// editing, building only the rows and columns in view (the rows laid out
/// by egui_table). Off until asked for: columns the person drags into a new order
/// ([`reorder_columns`](Self::reorder_columns)), rows dragged out
/// ([`drag_rows`](Self::drag_rows)) or dropped between
/// ([`drop_between_rows`](Self::drop_between_rows)), and columns that
/// leave a narrow table ([`Column::hide_below`]).
///
/// The table owns the sort, selection, widths and column order (in a
/// [`TableState`]), or leaves the selection to the app
/// ([`app_selection`](Self::app_selection)); the rows come from a [`TableDelegate`] or a closure. When
/// [`TableResponse::sort_changed`] says the sort changed, put your rows in
/// the new order; [`sort_rows`] and [`SortKey`] help, and [`StableOrder`]
/// keeps the order shown steady while the data refreshes.
///
/// The rows are one Tab stop while the table keeps its own selection: Up
/// and Down move the selection (Shift extends it), Page Up and Page Down,
/// Home and End jump, Enter activates the row, Escape clears the selection
/// or cancels an edit, and Ctrl or Cmd+A selects every row. A table whose
/// app keeps the selection ([`app_selection`](Table::app_selection)) takes
/// no Tab stop of its own: each row is one, for the app's keys. Escape
/// still cancels an edit while the focus is in the table.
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
/// Table::new(state, &columns).stripe(true).show_cells(ui, rows.len(), |ui, cell| {
///     let (name, count) = rows[cell.row];
///     match cell.column {
///         0 => cell.label(ui, name),
///         _ => cell.label(ui, count.to_string()),
///     };
/// });
/// # }
/// ```
#[must_use = "show it with `.show(ui, delegate)`"]
pub struct Table<'a> {
    // Always `Some` until `show` takes it, so `show` can hold the state
    // while it calls the table's own helpers.
    state: Option<&'a mut TableState>,
    columns: &'a [Column<'a>],
    size: Size,
    stripe: bool,
    bordered: bool,
    attached_top: bool,
    fixed_border: bool,
    multi_select: bool,
    selectable: bool,
    max_height: f32,
    header_height: Option<f32>,
    row_height: Option<f32>,
    cell_padding: Option<Vec2>,
    stale_sort: bool,
    sort_cycle: SortCycle,
    loading: bool,
    has_more: bool,
    threshold: usize,
    accessible_label: Cow<'a, str>,
    salt: egui::IdSalt,
    reorder_columns: bool,
    drag_rows: bool,
    drag_tag: u64,
    drop_rows: bool,
    style: Option<&'a (dyn TableStyle + 'static)>,
    app_selection: bool,
    one_tab_stop: bool,
    scrollbars: ScrollbarMode,
    scrollbar_gap: f32,
    scrollbar_inset: f32,
    scroll_to: Option<(RangeInclusive<usize>, Option<Align>)>,
    prefetch_rows: Option<usize>,
}

impl std::fmt::Debug for Table<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Table")
            .field("columns", &self.columns)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl<'a> Table<'a> {
    /// A table of `columns`, keeping its selection, sort, widths and
    /// edits in `state`.
    pub fn new(state: &'a mut TableState, columns: &'a [Column<'a>]) -> Self {
        Self {
            state: Some(state),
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
            row_height: None,
            cell_padding: None,
            stale_sort: false,
            sort_cycle: SortCycle::ThroughUnsorted,
            loading: false,
            has_more: false,
            threshold: 20,
            accessible_label: Cow::Borrowed(""),
            salt: egui::IdSalt::new("fastframe_table"),
            reorder_columns: false,
            drag_rows: false,
            drag_tag: 0,
            drop_rows: false,
            style: None,
            app_selection: false,
            one_tab_stop: false,
            scrollbars: ScrollbarMode::Scrolling,
            scrollbar_gap: TRACK_WIDTH,
            scrollbar_inset: 0.0,
            scroll_to: None,
            prefetch_rows: None,
        }
    }

    /// Draws it with `style` instead of the style set around it
    /// ([`UiExt::table_style`](crate::UiExt::table_style)) or the look's.
    pub fn style(mut self, style: &'a (dyn TableStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// Row height, padding and text size (gpui-kit's: 26, 30, 32 and 40
    /// points tall). A font the app sets around the table
    /// ([`egui::Style::override_font_id`]) takes the text size's place,
    /// in the cells, the titles and what fitting a column measures.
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

    /// Lets the app keep the selection (`false`): the rows
    /// [`TableDelegate::is_selected`] names show selected, and the table
    /// only reports what the person does ([`TableResponse::clicked`],
    /// [`picked`](TableResponse::picked),
    /// [`secondary_clicked`](TableResponse::secondary_clicked),
    /// [`activated`](TableResponse::activated) on a double click). It
    /// leaves [`TableState::selection`] alone and handles none of the keys
    /// that move or use the selection (the arrows, Enter, Escape, Ctrl or
    /// Cmd+A), which are the app's. It takes no focus itself: each row is
    /// a Tab stop instead, which the app hears in
    /// [`TableDelegate::row_response`] and moves on with its keys, unless
    /// the table is [one Tab stop](Self::one_tab_stop).
    pub fn app_selection(mut self, app: bool) -> Self {
        self.app_selection = app;
        self
    }

    /// For a table whose app keeps the selection
    /// ([`app_selection`](Self::app_selection)), makes the table one Tab
    /// stop rather than each row (`false`): it takes the focus when Tab
    /// reaches it and when a row is clicked, and keeps it while the up and
    /// down arrows are pressed; Escape leaves it, as egui's widgets. It
    /// handles no key itself: while
    /// [`TableResponse::response`] has the focus, the app reads the keys
    /// it moves through and uses its rows with. It draws no focus ring
    /// unless its style does ([`TableStyle::paint_focus`]). A table that
    /// keeps its own selection is one Tab stop already.
    pub fn one_tab_stop(mut self, one: bool) -> Self {
        self.one_tab_stop = one;
        self
    }

    /// When the scrollbars show (`ScrollbarMode::Scrolling`: while it
    /// scrolls). With `ScrollbarMode::Always` they show at rest, and the
    /// columns leave room for the one down the right edge while the rows
    /// overflow. The table's style paints them
    /// ([`TableStyle::paint_scrollbar`]).
    pub fn scrollbar_mode(mut self, mode: ScrollbarMode) -> Self {
        self.scrollbars = mode;
        self
    }

    /// The room the columns leave down the right edge for a scrollbar
    /// shown at rest ([`ScrollbarMode::Always`]) while the rows overflow,
    /// in points: the bar's whole track (16) by default.
    pub fn scrollbar_gap(mut self, gap: f32) -> Self {
        self.scrollbar_gap = gap.max(0.0);
        self
    }

    /// How far short of a scrollbar's edge of the table the rows stop, in
    /// points, while there is something to scroll that way: the right
    /// edge while the rows overflow, the bottom while the columns do, as
    /// egui's scroll area keeps its content clear of its floating bars
    /// (`ScrollStyle::floating_allocated_width`). As egui's scroll area,
    /// the table grows by the bottom inset (up to its
    /// [`max_height`](Self::max_height)), so rows that fit show whole,
    /// and rows that overflow scroll as much further, so the last one
    /// does too. The rows run right up to the edges (0) by default, under
    /// the bars.
    pub fn scrollbar_inset(mut self, inset: f32) -> Self {
        self.scrollbar_inset = inset.max(0.0);
        self
    }

    /// Scrolls row `row` (in the order shown) into view this frame:
    /// `None` scrolls as little as it takes, `Some(Align::Min)` puts it at
    /// the top, `Some(Align::Center)` in the middle and `Some(Align::Max)`
    /// at the bottom. Ask on the frame it should scroll, as with
    /// egui_table's `scroll_to_row`; asking again on the next frames, as
    /// an app that keeps its current row in view every frame does, keeps
    /// the row where the first ask put it. The rows move as egui scrolls
    /// to a rect, and the table does not scroll sideways.
    pub fn scroll_to_row(self, row: usize, align: Option<Align>) -> Self {
        self.scroll_to_rows(row..=row, align)
    }

    /// Scrolls the rows `rows` into view this frame, aligned as
    /// [`scroll_to_row`](Self::scroll_to_row) aligns one: `row - 2..=row`
    /// with `Some(Align::Min)` shows a row with two above it at the top.
    pub fn scroll_to_rows(mut self, rows: RangeInclusive<usize>, align: Option<Align>) -> Self {
        self.scroll_to = Some((rows, align));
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

    /// The rows' height (the footer's too), instead of the look's
    /// [`row_heights`](crate::metrics::TableMetrics::row_heights) entry for
    /// the table's size: for one table shown in views of their own, such
    /// as a library's tall rows with artwork and its compact ones of one
    /// line.
    pub fn row_height(mut self, height: f32) -> Self {
        self.row_height = Some(height);
        self
    }

    /// The padding inside every cell, header and footer cells included
    /// (across, then up and down), instead of the look's
    /// [`cell_paddings`](crate::metrics::TableMetrics::cell_paddings) entry
    /// for the table's size.
    pub fn cell_padding(mut self, padding: Vec2) -> Self {
        self.cell_padding = Some(padding);
        self
    }

    /// Says the rows have changed since they were sorted, as Solco's
    /// library does: the sorted column shows **Sort again**, which
    /// reports [`TableResponse::sort_again`].
    pub fn stale_sort(mut self, stale: bool) -> Self {
        self.stale_sort = stale;
        self
    }

    /// The sorts a click on a sortable header steps through
    /// ([`SortCycle::ThroughUnsorted`]: ascending, descending, then
    /// none).
    pub fn sort_cycle(mut self, cycle: SortCycle) -> Self {
        self.sort_cycle = cycle;
        self
    }

    /// How many rows past each edge of the visible ones
    /// [`TableDelegate::prefetch`] is told of, to load before a scroll
    /// shows them. By default as many as are visible: a screenful above
    /// and a screenful below. 0 tells it only of the visible rows.
    pub fn prefetch_rows(mut self, rows: usize) -> Self {
        self.prefetch_rows = Some(rows);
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
    pub fn accessibility_label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.accessible_label = label.into();
        self
    }

    /// Lets the person drag a column's header sideways to move the column
    /// (`false`). A line shows where it would land; the new order goes in
    /// [`TableState::order`]. Fixed columns move among themselves, the
    /// others among themselves.
    pub fn reorder_columns(mut self, reorder: bool) -> Self {
        self.reorder_columns = reorder;
        self
    }

    /// Lets the person drag rows out of the table (`false`): the selection
    /// when the drag starts on a selected row, else the row under the
    /// pointer. egui's [`DragAndDrop`] carries their keys as
    /// [`TableRows`], or the app's own payload
    /// ([`TableDelegate::row_drag_payload`]), with the row's first cell
    /// beside the pointer ([`TableDelegate::row_drag_ghost`]), for the app
    /// to take where they are dropped (a playlist, the queue, a folder).
    pub fn drag_rows(mut self, drag: bool) -> Self {
        self.drag_rows = drag;
        self
    }

    /// A value of the app's own that a drag of rows out of the table
    /// carries in [`TableRows::tag`] (0): the generation of the search or
    /// page that listed the rows, say, so a drop can tell rows dragged
    /// from a list since replaced.
    pub fn drag_tag(mut self, tag: u64) -> Self {
        self.drag_tag = tag;
        self
    }

    /// Takes drops between rows (`false`): while anything is dragged with
    /// egui's [`DragAndDrop`] over the rows, a line shows the gap it would
    /// land in ([`TableStyle::paint_row_drop`]) and the table scrolls near
    /// its edges (or the page, for a table whose rows all fit), and a
    /// drop reports the gap in [`TableResponse::dropped`].
    /// [`TableDelegate::accepts_drop`] refuses a payload, or a gap. With
    /// [`drag_rows`](Self::drag_rows), the person reorders rows.
    pub fn drop_between_rows(mut self, drop: bool) -> Self {
        self.drop_rows = drop;
        self
    }

    /// A salt for the table's id, when several share a parent.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.salt = egui::IdSalt::new(salt);
        self
    }

    /// Shows `rows` rows, `cell` drawing each cell.
    pub fn show_cells(
        self,
        ui: &mut Ui,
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
        self.show(ui, &mut Cells { rows, cell })
    }

    /// Shows the rows `delegate` gives.
    #[allow(
        clippy::too_many_lines,
        reason = "one pass over the table's parts, in drawing order"
    )]
    pub fn show(mut self, ui: &mut Ui, delegate: &mut impl TableDelegate) -> TableResponse {
        let state = self.state.take().expect("a table is shown once");
        let theme = tokens(ui.ctx());
        let style = crate::environment::style::<TableStyleKey>(
            ui.ctx(),
            self.style,
            &table_styles::Standard,
        );
        let id = ui.make_persistent_id(self.salt);
        let enabled = ui.is_enabled();
        let row_height = self
            .row_height
            .unwrap_or(theme.shape.metrics.table.row_heights[self.size]);
        let padding = self
            .cell_padding
            .unwrap_or(theme.shape.metrics.table.cell_paddings[self.size]);
        let header_height = self
            .header_height
            .unwrap_or(theme.shape.metrics.table.header_heights[self.size]);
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
        // Placeholder rows while loading.
        let drawn_rows = if self.loading { 5 } else { rows };
        // The font the app set around the table, else its size's.
        let font = ui.style().override_font_id.clone().unwrap_or_else(|| {
            egui::FontId::proportional(
                theme.shape.controls.text_sizes[self.size].min(theme.shape.font_size() + 2.0),
            )
        });
        let mut events = Events::default();
        let border = if self.bordered { 1.0 } else { 0.0 };
        let content_height = header_height + drawn_rows as f32 * row_height + footer_height;
        let empty_height = if rows == 0 && !self.loading {
            120.0
        } else {
            0.0
        };
        let natural = content_height + empty_height + 2.0 * border;
        let cap = self
            .max_height
            .max(header_height + footer_height + 2.0 * border);

        // Columns: the ones shown at this width, fixed ones first, at the
        // widths the user left them, and the filling ones sharing what
        // the table has left, less the room of a scrollbar shown at rest.
        let width = ui.available_width();
        let shown = layout::shown_columns(self.columns, &state.order, width);
        let fixed_count = shown
            .iter()
            .take_while(|&&index| self.columns[index].fixed)
            .count();
        let barred = self.scrollbars != ScrollbarMode::Hidden;
        let mut bar_gap = scrollbar_gap(
            self.scrollbars,
            natural,
            natural.min(cap),
            self.scrollbar_gap,
        );
        let mut again = true;
        let (widths, bottom_inset, height) = loop {
            let available = width - 2.0 * border - bar_gap;
            let mut widths = layout::column_widths(self.columns, &shown, &state.widths, available);
            delegate.column_widths(&mut ColumnWidths {
                available,
                columns: self.columns,
                shown: &shown,
                widths: &mut widths,
                set_by_person: &state.widths,
            });
            layout::trim_hair(&mut widths, available);
            // The rows stop short of the bottom while the columns overflow,
            // and the table grows by as much, as egui's scroll areas grow
            // by their bars' room: rows that fit show whole above the bar,
            // and only a table at its height cuts into them.
            let overflows = widths.iter().sum::<f32>() > width - 2.0 * border + 0.5;
            let bottom_inset = if barred && overflows {
                self.scrollbar_inset
            } else {
                0.0
            };
            let height = (natural + bottom_inset).min(cap);
            // The inset alone can make the rows overflow a table at its
            // height, and a bar at rest then takes its room from the
            // columns, which then overflow all the more: once more is
            // enough.
            let gap = scrollbar_gap(
                self.scrollbars,
                natural + bottom_inset,
                height,
                self.scrollbar_gap,
            );
            if gap == bar_gap || !again {
                break (widths, bottom_inset, height);
            }
            bar_gap = gap;
            again = false;
        };
        // Every row fits, as in a table laid out at full height on a page
        // that scrolls: nothing scrolls inside the table, so revealing a
        // row and the drop's auto-scroll scroll the page instead, which
        // egui_table's own scroll area would keep from it.
        let with_page = natural + bottom_inset <= height + 0.5;
        let lefts: Vec<f32> = widths
            .iter()
            .scan(0.0, |left, width| {
                let this = *left;
                *left += width;
                Some(this)
            })
            .collect();
        let fixed_width: f32 = widths[..fixed_count].iter().sum();
        let total_width: f32 = widths.iter().sum();

        // Keys first, so the rows drawn below show their effect.
        let focused = ui.memory(|memory| memory.has_focus(id));
        if state.editing.is_some() {
            // Escape cancels an edit wherever in the table the focus is
            // (the editor's, as a rule), whether or not the table's keys
            // work: with app_selection the table takes no focus of its own.
            if enabled
                && edit_focused(ui, id)
                && ui.input_mut(|input| consume_plain_key(input, Key::Escape))
            {
                state.editing = None;
                events.cancelled = true;
            }
        } else if focused && self.keyboard(enabled) {
            self.keys(ui, state, delegate, rows, id, &mut events);
        }

        let (outer, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let radius = if self.bordered {
            theme.shape.metrics.table.radius.resolve(&theme, height)
        } else {
            0.0
        };
        let corners = corners(radius, self.attached_top);
        ui.painter()
            .rect_filled(outer, corners, theme.table.background);
        let inner = outer.shrink(border);
        let clip = inner.intersect(ui.clip_rect());
        let rows_top = inner.top() + header_height;
        let body_bottom = inner.bottom() - footer_height;
        // Past the last column, a blank one to the table's edge, so the
        // rows' fills, lines and clicks reach it.
        let spare = (inner.width() - total_width).max(0.0);
        // The rows stop short of the edges a scrollbar can show along.
        let inset = vec2(
            if barred && !with_page {
                self.scrollbar_inset
            } else {
                0.0
            },
            bottom_inset,
        );
        let rows_area = Rect::from_min_max(
            pos2(inner.left(), rows_top),
            pos2(inner.right() - inset.x, body_bottom - inset.y),
        );
        let rows_clip = rows_area.intersect(ui.clip_rect());
        // The fixed columns run to the bottom: the horizontal bar runs
        // only under the columns that scroll, as egui_table's did.
        let fixed_right = inner.left() + fixed_width;
        let fixed_clip = Rect::from_min_max(
            pos2(inner.left(), rows_top),
            pos2(fixed_right.min(rows_area.right()), body_bottom),
        )
        .intersect(ui.clip_rect());
        let fixed_tail = fixed_clip.intersect(Rect::everything_below(rows_area.bottom()));

        // The header's background, under egui_table's header cells.
        let header = Rect::from_min_size(inner.min, vec2(inner.width(), header_height));
        let painter = ui.painter_at(header.intersect(clip));
        crate::paint::fill_layers(&painter, header, theme.table.background, theme.table.head);
        style.paint_header_divider(&painter, &theme, header);

        // Only a key that moved the cursor looks for its row.
        let reveal = std::mem::take(&mut state.reveal);
        let cursor_row = state
            .selection
            .cursor()
            .filter(|_| reveal)
            .and_then(|cursor| (0..rows).find(|&row| delegate.row_key(row) == cursor));
        let body_rect = Rect::from_min_max(inner.min, pos2(inner.right(), body_bottom));
        let cell_style = crate::derived_style::derived_style(
            ui,
            ("fastframe_ui::table_cells", &font),
            |style| style.override_font_id = Some(font.clone()),
        );
        let mut body_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(body_rect)
                .layout(Layout::top_down(Align::Min))
                .id_salt(id.with("body")),
        );
        body_ui.set_clip_rect(body_rect.intersect(ui.clip_rect()));
        // The table draws its own scrollbars over egui_table's area, and
        // jumps to the row the keys moved to.
        // The table paints its own header, stripes and selected and hovered
        // rows: egui_table paints none of its own under them.
        crate::derived_style::set_derived_style(
            &mut body_ui,
            "fastframe_ui::table_body",
            |style| {
                style.spacing.scroll = hidden_scroll_bars(style.spacing.scroll);
                style.scroll_animation = egui::style::ScrollAnimation::none();
                style.visuals.table = no_table_fills(style.visuals.table);
            },
        );
        let pending_id = id.with("scroll_pending");
        if let Some(delta) = ui.data_mut(|data| data.remove_temp::<Vec2>(pending_id)) {
            // Taken by egui_table's scroll area, the next to end.
            body_ui.scroll_with_delta_animation(-delta, egui::style::ScrollAnimation::none());
        }
        // How far the rows were scrolled last frame, for the rows the app
        // asks to scroll to.
        let offset_id = id.with("scroll_offset");
        // Where the last scroll to rows lands, and the pass it was asked
        // on: egui_table's rows get there a frame or two later, and until
        // they do, a row asked for again scrolls from there, not once more.
        let landing_id = id.with("scroll_landing");
        let pass = ui.ctx().cumulative_pass_nr();
        // What the app asked for after the last frame drew
        // (`TableResponse::scroll_to_rows`), unless it asks again now.
        let next_id = id.with("scroll_to_next");
        let later = ui.data_mut(|data| data.remove_temp::<Option<ScrollTo>>(next_id));
        if self.scroll_to.is_none() {
            self.scroll_to = later.flatten();
        }
        if let Some((asked, align)) = self.scroll_to.clone()
            && drawn_rows > 0
            && !with_page
        {
            let measured = ui
                .data(|data| data.get_temp::<Vec2>(offset_id))
                .unwrap_or_default()
                .y;
            let landing = ui
                .data(|data| data.get_temp::<(f32, u64)>(landing_id))
                .filter(|&(_, asked_on)| pass <= asked_on + LANDING_PASSES)
                .map(|(y, _)| y);
            let current = landing.unwrap_or(measured);
            let view = layout::RowsView {
                rows: drawn_rows,
                row_height,
                height: body_bottom - bottom_inset - rows_top,
            };
            let delta = view.scroll_to(asked, align, current) - current;
            if delta != 0.0 {
                // Taken by egui_table's scroll area, as the pending scroll.
                body_ui.scroll_with_delta_animation(
                    vec2(0.0, -delta),
                    egui::style::ScrollAnimation::none(),
                );
                ui.data_mut(|data| data.insert_temp(landing_id, (current + delta, pass)));
                // egui's scroll area takes a scroll as it ends, after the
                // rows, and egui_table gives no way to set its offset
                // before: a second pass draws them where it lands, once
                // egui lands a finished scroll before laying out (it lands
                // it after, as published, so this pass still draws them
                // where they were).
                ui.ctx().request_discard("a table scrolled to a row");
            }
        }
        // A state of its own from the first frame, so egui_table skips the
        // invisible pass it sizes new columns in: the widths are set here.
        let table_id = egui_table::TableState::id(&body_ui, egui::IdSalt::new("table"));
        ui.data_mut(|data| {
            data.get_persisted_mut_or_default::<egui_table::TableState>(table_id);
        });
        // egui_table gets two columns, the fixed ones as one and the rest
        // (with the spare room) as the other, and the table lays its own
        // columns out inside them: egui_table gives every column of every
        // row a Ui of its own, and the cells need one each anyway.
        let mut table_columns = Vec::with_capacity(2);
        if fixed_count > 0 {
            table_columns.push(fixed_column(fixed_width));
        }
        table_columns.push(fixed_column(total_width - fixed_width + spare));
        let mut table = egui_table::Table::new()
            .id_salt("table")
            // And a blank row past the last for the bottom inset, so the
            // rows scroll clear of the bar.
            .num_rows(drawn_rows as u64 + u64::from(drawn_rows > 0 && bottom_inset > 0.0))
            .columns(table_columns)
            .num_sticky_cols(usize::from(fixed_count > 0))
            .headers([egui_table::HeaderRow::new(header_height)]);
        if let Some(row) = cursor_row
            && self.scroll_to.is_none()
            && !with_page
        {
            table = table.scroll_to_row(row as u64, None);
        }
        let mut body = body::Body {
            table: &self,
            delegate: &mut *delegate,
            state: &mut *state,
            theme: &theme,
            font: &font,
            cell_style,
            padding,
            row_height,
            id,
            enabled,
            focused,
            rows,
            drawn_rows,
            shown: &shown,
            fixed_count,
            lefts: &lefts,
            widths: &widths,
            view: inner,
            rows_clip,
            fixed_clip,
            fixed_tail,
            rows_top,
            rows_height: body_bottom - bottom_inset - rows_top,
            bottom_inset,
            events: &mut events,
            style: &*style,
            row_clicks: Vec::new(),
            header_click: None,
            resize: None,
            fit_width: None,
            visible: 0..0,
            scroll: Vec2::ZERO,
            column_drag: None,
            column_lines: Vec::new(),
            row_drag: None,
            last_row: None,
            fixed_pass: false,
            row_state: RowState::default(),
            key: 0,
            drawn: Vec::new(),
            pointer: None,
            rows_painter: None,
            head_style: None,
        };
        table.show(&mut body_ui, &mut body);
        let body::Body {
            row_clicks,
            header_click,
            resize,
            fit_width,
            visible,
            scroll,
            column_drag,
            column_lines,
            row_drag,
            ..
        } = body;
        let max_scroll = vec2(
            total_width + spare - inner.width(),
            header_height + drawn_rows as f32 * row_height + bottom_inset - body_rect.height(),
        )
        .max(Vec2::ZERO);
        let scroll = scroll.clamp(Vec2::ZERO, max_scroll);
        ui.data_mut(|data| {
            *data.get_temp_mut_or_default::<Vec2>(offset_id) = scroll;
            if data
                .get_temp::<(f32, u64)>(landing_id)
                .is_some_and(|(y, asked_on)| {
                    (scroll.y - y).abs() < 0.5 || pass > asked_on + LANDING_PASSES
                })
            {
                data.remove::<(f32, u64)>(landing_id);
            }
        });
        let place = RowsPlace {
            id,
            with_page,
            rows: drawn_rows,
            row_height,
            top: rows_top,
            x: inner.x_range(),
        };
        if with_page {
            // After egui_table's scroll area has ended, so the page's
            // takes it.
            let page_rows = self
                .scroll_to
                .clone()
                .filter(|_| drawn_rows > 0)
                .or_else(|| cursor_row.map(|row| (row..=row, None)));
            let asked_id = id.with("page_asked");
            let last = ui.data(|data| data.get_temp::<(ScrollTo, u64)>(asked_id));
            if let Some((asked, align)) = page_rows {
                let rect = place.rect(&asked);
                // At once, as the table scrolls its own rows: the frame
                // the row is asked on shows it where it lands.
                ui.scroll_to_rect_animation(rect, align, egui::style::ScrollAnimation::none());
                // The page has laid out before the table, at its old
                // offset, and takes the scroll as it ends: a second pass
                // draws it scrolled. Once for an ask, not again for an app
                // that asks for the same rows on every frame.
                let fresh = last.is_none_or(|((rows, was), on)| {
                    rows != asked || was != align || pass > on + LANDING_PASSES
                });
                if fresh && !page_shows(rect, ui.clip_rect(), align) {
                    ui.ctx()
                        .request_discard("a table scrolled its page to a row");
                }
                ui.data_mut(|data| data.insert_temp(asked_id, ((asked, align), pass)));
            }
        }

        if footer_height > 0.0 {
            let footer = Footer {
                view: inner,
                height: footer_height,
                padding,
                shown: &shown,
                widths: &widths,
                fixed_count,
                scroll_x: scroll.x,
            };
            self.footer(ui, delegate, &theme, &font, &footer);
        }

        if !self.loading && rows == 0 {
            let room = Rect::from_x_y_ranges(
                inner.x_range(),
                rows_top..=rows_top + empty_height.min(body_bottom - rows_top),
            );
            let mut empty_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(room)
                    .id_salt(id.with("empty"))
                    .layout(Layout::top_down(Align::Center)),
            );
            empty_ui.set_clip_rect(rows_clip);
            if !delegate.empty_state(&mut empty_ui) {
                let rect = Rect::from_center_size(room.center(), Vec2::splat(48.0));
                glyphs::inbox(
                    &ui.painter_at(rows_clip),
                    rect,
                    with_opacity(theme.muted_foreground, 0.6),
                );
            }
        }

        let columns_right = if fixed_count < shown.len() {
            inner.left() + total_width - scroll.x
        } else {
            inner.left() + total_width
        };

        if self.fixed_border && fixed_count > 0 {
            let fixed =
                Rect::from_min_max(inner.min, pos2(inner.left() + fixed_width, inner.bottom()));
            style.paint_fixed_divider(&ui.painter_at(clip), &theme, fixed);
        }

        // Down the resizable columns' edges, over the rows: each where its
        // group shows across and as far up and down as the table's Ui
        // shows, and a point past its edge, where the line goes.
        for (x, across, state) in column_lines {
            let shown =
                Rect::from_x_y_ranges(across.min..=across.max + 1.0, ui.clip_rect().y_range())
                    .intersect(ui.clip_rect());
            style.paint_column_line(&ui.painter_at(shown), &theme, inner, x, state);
        }

        // What the delegate paints across whole rows, over their cells.
        if !self.loading && !visible.is_empty() {
            let painter = ui.painter_at(rows_clip);
            for row in visible.clone() {
                let top = rows_top + row as f32 * row_height - scroll.y;
                let rect = Rect::from_x_y_ranges(inner.x_range(), top..=top + row_height);
                delegate.row_overlay(&TableRowOverlay::new(
                    &painter,
                    row,
                    rect,
                    scroll.x,
                    columns_right,
                ));
            }
        }

        // What reads across the view, such as fades at its edges.
        style.paint_viewport(&TableViewport::new(
            &ui.painter_at(rows_clip),
            &theme,
            style::ViewportParts {
                rect: rows_area,
                offset: scroll,
                columns: egui::Rangef::new(inner.left(), columns_right),
                rows: egui::Rangef::new(
                    rows_top - scroll.y,
                    rows_top - scroll.y + drawn_rows as f32 * row_height,
                ),
                fixed_right,
                fade: ui.spacing().scroll.fade,
            },
        ));

        // A header dragged sideways: where it would land, and the new
        // order once it is let go.
        if let Some((position, dropped)) = column_drag
            && let Some(pointer) = ui.ctx().pointer_latest_pos()
        {
            let column = shown[position];
            let fixed = self.columns[column].fixed;
            let left_of = |at: usize| {
                if at < fixed_count {
                    inner.left() + lefts[at]
                } else {
                    inner.left() + lefts[at] - scroll.x
                }
            };
            let group: Vec<usize> = (0..shown.len())
                .filter(|&at| at != position && (at < fixed_count) == fixed)
                .collect();
            let group_lefts: Vec<f32> = group.iter().map(|&at| left_of(at)).collect();
            let group_widths: Vec<f32> = group.iter().map(|&at| widths[at]).collect();
            let slot = layout::column_slot(&group_lefts, &group_widths, pointer.x);
            if dropped {
                let order = layout::moved_order(self.columns, &state.order, &shown, column, slot);
                if layout::display_order(self.columns, &order)
                    != layout::display_order(self.columns, &state.order)
                {
                    state.order = order;
                }
            } else {
                let x = match (group.get(slot), group.last()) {
                    (Some(&at), _) => left_of(at),
                    (None, Some(&at)) => left_of(at) + widths[at],
                    (None, None) => left_of(position),
                };
                style.paint_column_drop(&ui.painter_at(clip), &theme, inner, x);
            }
        }

        let mut scroll_by = Vec2::ZERO;
        if self.drag_rows {
            let ghost = Ghost {
                shown: &shown,
                widths: &widths,
                padding,
                row_height,
                font: &font,
            };
            self.drag_out(ui, delegate, state, id, row_drag, rows, &ghost);
        }
        if self.drop_rows
            && enabled
            && DragAndDrop::has_any_payload(ui.ctx())
            && ui.rect_contains_pointer(rows_clip)
            && let Some(pointer) = ui.ctx().pointer_latest_pos()
        {
            let first_top = rows_top - scroll.y;
            let index = layout::insertion_index(pointer.y, first_top, row_height, rows);
            if delegate.accepts_drop(ui.ctx(), index) {
                let y = (first_top + index as f32 * row_height).clamp(
                    rows_clip.top() + 1.0,
                    (rows_clip.bottom() - 1.0).max(rows_clip.top() + 1.0),
                );
                style.paint_row_drop(&ui.painter_at(rows_clip), &theme, rows_clip, y);
                if ui.input(|input| input.pointer.any_released()) {
                    events.dropped = Some(index);
                }
            }
            let speed =
                crate::scrollable::autoscroll_speed(pointer.y, rows_clip.top(), rows_clip.bottom());
            if speed != 0.0 {
                let dt = ui.input(|input| input.stable_dt).min(0.1);
                scroll_by.y -= speed * dt;
            }
        }

        // Where a thumb drag or a track click last asked the rows to go.
        // egui_table's scroll area is animated: a scroll asked for lands
        // as it begins two frames on, after it has laid the rows out, so
        // during a drag two are on their way, and a scroll measured from
        // where the rows were laid out would count them again.
        let aim_id = id.with("scroll_aim");
        let aim = ui
            .data(|data| data.get_temp::<(Vec2, u64)>(aim_id))
            .filter(|&(aim, asked_on)| {
                pass <= asked_on + LANDING_PASSES && (aim - scroll).length() > 0.5
            })
            .map(|(aim, _)| aim);
        let bars = Bars {
            id: id.with("scroll"),
            inner,
            content: vec2(
                total_width + spare,
                content_height + empty_height + bottom_inset,
            ),
            // Where the bars last asked the rows to go, while they are on
            // their way: a dragged thumb follows the pointer, and asks for
            // the next scroll from there.
            offset: aim.unwrap_or(scroll),
        };
        let insets = Insets {
            top: header_height,
            bottom: footer_height,
            left: fixed_width,
            // A bar has room of its own where the rows stop short of it:
            // the gap the columns leave a bar at rest, and the bottom
            // inset the rows scroll clear of.
            clear: Vec2b::new(
                bottom_inset >= TRACK_WIDTH - 0.5,
                bar_gap >= TRACK_WIDTH - 0.5,
            ),
        };
        let paint_bar = |painter: &egui::Painter, theme: &Tokens, bar: &BarLook| {
            style.paint_scrollbar(&TableScrollbar::new(painter, theme, *bar));
        };
        if let Some(target) =
            paint_bars_at(ui, bars, Vec2b::TRUE, self.scrollbars, insets, &paint_bar)
        {
            let target = target.clamp(Vec2::ZERO, max_scroll);
            scroll_by += target - bars.offset;
            ui.data_mut(|data| data.insert_temp(aim_id, (target, pass)));
        }
        if with_page && scroll_by.y != 0.0 {
            // The table does not scroll up and down: its page does.
            ui.scroll_with_delta_animation(
                vec2(0.0, -scroll_by.y),
                egui::style::ScrollAnimation::none(),
            );
            ui.ctx().request_repaint();
            scroll_by.y = 0.0;
        }
        if scroll_by != Vec2::ZERO {
            ui.data_mut(|data| data.insert_temp(pending_id, scroll_by));
            ui.ctx().request_repaint();
        }

        // Apply what the rows and headers reported; the app applies its
        // own selection.
        let owns_selection = self.selectable && !self.app_selection;
        let mut focus_on_click = false;
        for (row, pick, double, secondary, x) in row_clicks {
            let key_of = |row: usize| delegate.row_key(row);
            events.clicked_column = x.and_then(|x| {
                layout::column_at(x - inner.left(), &lefts, &widths, fixed_count, scroll.x)
                    .map(|at| shown[at])
            });
            if secondary {
                events.secondary_clicked = Some(row);
                if owns_selection && !state.selection.contains(key_of(row)) {
                    state.selection.select(key_of(row));
                    events.selection_changed = true;
                }
                continue;
            }
            events.clicked = Some(row);
            events.picked = Some((row, pick));
            if owns_selection {
                let anchor_row = state
                    .selection
                    .anchor
                    .and_then(|anchor| (0..rows).find(|&row| key_of(row) == anchor));
                let before = state.selection.clone();
                state.selection.pick_from(row, pick, anchor_row, key_of);
                if pick == Pick::Range {
                    leave_out_disabled(&mut state.selection, delegate, rows);
                }
                events.selection_changed |= before != state.selection;
            }
            if double && events.edit_started.is_none() {
                events.activated = Some(row);
            }
            focus_on_click |= self.focusable(enabled);
        }
        if let Some(column) = header_click {
            let key = self.columns[column].key.to_string();
            let next = self.sort_cycle.next(state.sort_of(&key));
            state.sort = (next != ColumnSort::None).then_some(TableSort {
                column: key,
                sort: next,
            });
            events.sort_changed = true;
        }
        if let Some((column, width)) = resize {
            state.widths.insert(
                self.columns[column].key.to_string(),
                self.columns[column].clamp(width),
            );
        }
        if let Some(column) = fit_width {
            let fit = Fit {
                shown: &shown,
                padding,
                row_height,
                font: &font,
                rows: if self.loading { 0..0 } else { visible.clone() },
                stale: self.stale_sort
                    && state.sort_of(&self.columns[column].key) != ColumnSort::None,
            };
            let width = self.content_width(ui, delegate, &fit, column);
            state.widths.insert(
                self.columns[column].key.to_string(),
                self.columns[column].clamp(width),
            );
        }
        events.load_more = self.has_more && !self.loading && visible.end + self.threshold >= rows;

        // A Tab stop only while its keys do something, its own or the
        // app's.
        let sense = if self.focusable(enabled) {
            Sense::focusable_noninteractive()
        } else {
            Sense::hover()
        };
        let response = ui.interact(outer, id, sense);
        if focus_on_click {
            // Once the table is sensed: egui takes the focus back from a
            // widget the pointer clicked away from, and the click was on
            // a row, not on the table's own area.
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        if response.has_focus() {
            // While the pointer is up: a click shows where it lands.
            if ui.input(|input| !input.pointer.any_down()) {
                style.paint_focus(ui.painter(), &theme, outer, corners, self.app_selection);
            }
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    id,
                    egui::EventFilter {
                        tab: false,
                        horizontal_arrows: false,
                        vertical_arrows: true,
                        // The table's own Escape clears its selection; an
                        // app's leaves the table.
                        escape: !self.app_selection,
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
            node.set_column_count(shown.len());
        });
        events.into_response(response, place)
    }

    /// Draws the footer under the rows, its scrolling cells as far along
    /// as the rows and its fixed ones over them.
    fn footer(
        &self,
        ui: &mut Ui,
        delegate: &mut impl TableDelegate,
        theme: &Tokens,
        font: &egui::FontId,
        place: &Footer<'_>,
    ) {
        let Footer {
            view,
            height,
            padding,
            shown,
            widths,
            fixed_count,
            scroll_x,
        } = *place;
        let fixed_width: f32 = widths[..fixed_count].iter().sum();
        let footer = Rect::from_min_max(pos2(view.left(), view.bottom() - height), view.max);
        let painter = ui.painter_at(footer.intersect(ui.clip_rect()));
        crate::paint::fill_layers(&painter, footer, theme.table.background, theme.table.foot);
        painter.hline(
            footer.x_range(),
            footer.top() + 0.5,
            Stroke::new(1.0, theme.table.row_border),
        );
        let footer_scroll_clip =
            Rect::from_min_max(pos2(view.left() + fixed_width, footer.top()), footer.max)
                .intersect(ui.clip_rect());
        let mut cells: Vec<(usize, Rect, Rect)> = Vec::new();
        let mut x = view.left() + fixed_width - scroll_x;
        for (&column, &width) in shown.iter().zip(widths).skip(fixed_count) {
            cells.push((
                column,
                Rect::from_min_size(pos2(x, footer.top()), vec2(width, height)),
                footer_scroll_clip,
            ));
            x += width;
        }
        let mut x = view.left();
        for (&column, &width) in shown.iter().zip(widths).take(fixed_count) {
            let rect = Rect::from_min_size(pos2(x, footer.top()), vec2(width, height));
            crate::paint::fill_layers(&painter, rect, theme.table.background, theme.table.foot);
            cells.push((column, rect, footer.intersect(ui.clip_rect())));
            x += width;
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
            crate::derived_style::set_derived_style(
                &mut cell_ui,
                (
                    "fastframe_ui::table_footer",
                    &font,
                    theme.table.foot_foreground,
                ),
                |style| {
                    style.override_font_id = Some(font.clone());
                    style.visuals.override_text_color = Some(theme.table.foot_foreground);
                },
            );
            delegate.footer(&mut cell_ui, column, &self.columns[column].key);
        }
    }

    /// Starts a drag of rows from `started`, the row a drag began on this
    /// frame, and draws the ghost of the rows this table is dragging.
    #[allow(
        clippy::too_many_arguments,
        reason = "the drag's rows and the table's state"
    )]
    fn drag_out(
        &self,
        ui: &Ui,
        delegate: &mut impl TableDelegate,
        state: &TableState,
        id: egui::Id,
        started: Option<usize>,
        rows: usize,
        ghost: &Ghost<'_>,
    ) {
        let ghost_id = id.with("row_drag");
        if let Some(row) = started {
            let dragged: Vec<usize> = if self.app_selection {
                if delegate.is_selected(row) {
                    (0..rows).filter(|&row| delegate.is_selected(row)).collect()
                } else {
                    vec![row]
                }
            } else if state.selection.contains(delegate.row_key(row)) {
                (0..rows)
                    .filter(|&row| state.selection.contains(delegate.row_key(row)))
                    .collect()
            } else {
                vec![row]
            };
            let keys = dragged.iter().map(|&row| delegate.row_key(row)).collect();
            let payload = TableRows {
                table: id,
                keys,
                rows: dragged,
                tag: self.drag_tag,
            };
            if !delegate.row_drag_payload(ui.ctx(), &payload) {
                DragAndDrop::set_payload(ui.ctx(), payload.clone());
            }
            ui.data_mut(|data| data.insert_temp(ghost_id, (row, Arc::new(payload))));
        }
        // This table's drag lasts while egui carries a payload: the
        // table's rows, or the app's own.
        if !DragAndDrop::has_any_payload(ui.ctx()) {
            if started.is_none() {
                ui.data_mut(|data| data.remove::<(usize, Arc<TableRows>)>(ghost_id));
            }
            return;
        }
        let Some((row, payload)) =
            ui.data(|data| data.get_temp::<(usize, Arc<TableRows>)>(ghost_id))
        else {
            return;
        };
        if DragAndDrop::payload::<TableRows>(ui.ctx()).is_some_and(|other| other.table != id) {
            // Another table's rows, dragged since.
            return;
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        crate::drag::ghost_at_pointer(ui.ctx(), None, |ui| {
            if delegate.row_drag_ghost(ui, &payload) {
                return;
            }
            let (Some(&column), Some(&width)) = (ghost.shown.first(), ghost.widths.first()) else {
                return;
            };
            if row >= rows {
                return;
            }
            let spec = &self.columns[column];
            ui.horizontal(|ui| {
                let size = vec2(
                    (width - 2.0 * ghost.padding.x).max(0.0),
                    (ghost.row_height - 2.0 * ghost.padding.y).max(0.0),
                );
                ui.allocate_ui_with_layout(size, cell_layout(spec.align), |ui| {
                    ui.style_mut().override_font_id = Some(ghost.font.clone());
                    let cell = TableCell {
                        row,
                        column,
                        rect: ui.max_rect(),
                        id: ui.scope_id(),
                        key: &spec.key,
                        align: spec.align,
                        selected: false,
                        editing: false,
                        hovered: false,
                        shown: ghost.shown,
                    };
                    delegate.cell(ui, &cell);
                });
                if payload.keys.len() > 1 {
                    ui.label(format!("+{}", payload.keys.len() - 1));
                }
            });
        });
    }

    /// How wide column `column` must be to show its title and sort marks
    /// whole, and the content of its cells in `fit.rows` (the rows in
    /// view), each laid out once more, unseen, in a sizing pass in the
    /// column's own width: text takes the width it needs, and what fills
    /// the room it is given takes that width.
    fn content_width(
        &self,
        ui: &mut Ui,
        delegate: &mut impl TableDelegate,
        fit: &Fit<'_>,
        column: usize,
    ) -> f32 {
        let spec = &self.columns[column];
        let room = (spec.clamp(spec.width) - 2.0 * fit.padding.x).max(0.0);
        let title = ui
            .ctx()
            .fonts_mut(|fonts| {
                fonts.layout_no_wrap(spec.title.to_string(), fit.font.clone(), Color32::WHITE)
            })
            .size()
            .x;
        // The room the sort arrow and Sort again take right of the title,
        // as the header lays them out.
        let marks = match (spec.sortable, fit.stale) {
            (false, _) => 0.0,
            (true, false) => 22.0,
            (true, true) => 42.0,
        };
        let mut content = title + marks;
        let height = (fit.row_height - 2.0 * fit.padding.y).max(0.0);
        for row in fit.rows.clone() {
            let mut sizing = ui.new_child(
                UiBuilder::new()
                    .max_rect(Rect::from_min_size(ui.max_rect().min, vec2(room, height)))
                    .layout(Layout::left_to_right(Align::Center))
                    .id_salt(("fit", column, row))
                    .sizing_pass()
                    .invisible(),
            );
            sizing.style_mut().override_font_id = Some(fit.font.clone());
            let cell = TableCell {
                row,
                column,
                rect: sizing.max_rect(),
                id: sizing.scope_id(),
                key: &spec.key,
                align: spec.align,
                selected: false,
                editing: false,
                hovered: false,
                shown: fit.shown,
            };
            delegate.cell(&mut sizing, &cell);
            content = content.max(sizing.min_rect().width());
        }
        content.ceil() + 2.0 * fit.padding.x
    }

    /// Whether the table's keys work, so it takes the focus: it keeps its
    /// own selection and rows can be selected.
    fn keyboard(&self, enabled: bool) -> bool {
        enabled && self.selectable && !self.app_selection
    }

    /// Whether the table is a Tab stop of its own: its keys work, or its
    /// app's do ([`one_tab_stop`](Self::one_tab_stop)).
    fn focusable(&self, enabled: bool) -> bool {
        self.keyboard(enabled) || (enabled && self.app_selection && self.one_tab_stop)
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
        if self.app_selection {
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
            // Past the disabled rows, on the way the key went; where none
            // is left that way, the cursor stays.
            let forward = match (step, current, next) {
                (crate::list::Step::First, ..) => true,
                (crate::list::Step::Last, ..) => false,
                (_, Some(current), Some(next)) => next >= current,
                _ => true,
            };
            let enabled = |row: &usize| delegate.row_enabled(*row);
            let next = next.and_then(|next| {
                if forward {
                    (next..rows).find(enabled)
                } else {
                    (0..=next).rev().find(enabled)
                }
                .or(current.filter(enabled))
            });
            if let Some(next) = next {
                let before = state.selection.clone();
                let pick = if shift && self.multi_select {
                    Pick::Range
                } else {
                    Pick::Only
                };
                let anchor_row = position(state.selection.anchor);
                state.selection.pick_from(next, pick, anchor_row, key_of);
                if pick == Pick::Range {
                    leave_out_disabled(&mut state.selection, delegate, rows);
                }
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
            state.selection.keys = (0..rows)
                .filter(|&row| delegate.row_enabled(row))
                .map(key_of)
                .collect();
            state.selection.cursor = cursor.or_else(|| (rows > 0).then(|| key_of(0)));
            events.selection_changed = true;
        }
    }
}

/// Takes the disabled rows ([`TableDelegate::row_enabled`]) out of a
/// range just picked: the rows between its ends stay unselected.
fn leave_out_disabled(selection: &mut Selection, delegate: &impl TableDelegate, rows: usize) {
    for row in 0..rows {
        if !delegate.row_enabled(row) {
            selection.keys.remove(&delegate.row_key(row));
        }
    }
}

/// The room the columns leave at the right for the scrollbar, `gap`,
/// while it shows at rest (`mode`) and the content, `content` tall with
/// the border, overflows the table's `height`.
/// Whether the focus is the table's during an edit: on the table itself,
/// on a widget inside its rect (the cell's editor), or on nothing, as an
/// editor that took none leaves it. A widget elsewhere, such as a search
/// field, keeps its Escape.
fn edit_focused(ui: &Ui, id: egui::Id) -> bool {
    let Some(focused) = ui.memory(egui::Memory::focused) else {
        return true;
    };
    if focused == id {
        return true;
    }
    let ctx = ui.ctx();
    ctx.read_response(id)
        .zip(ctx.read_response(focused))
        .is_some_and(|(table, widget)| table.rect.contains_rect(widget.rect))
}

fn scrollbar_gap(mode: ScrollbarMode, content: f32, height: f32, gap: f32) -> f32 {
    if mode == ScrollbarMode::Always && content > height + 0.5 {
        gap
    } else {
        0.0
    }
}

/// An egui_table column exactly `width` wide, which egui_table neither
/// resizes nor grows: the table sets the widths and draws the handles.
fn fixed_column(width: f32) -> egui_table::Column {
    egui_table::Column::new(width)
        .range(width..=width)
        .resizable(false)
}

/// egui's table style without the fills egui_table paints (the header, the
/// stripes, and the selected and hovered rows): the table paints the look's
/// own.
fn no_table_fills(style: egui::style::TableStyle) -> egui::style::TableStyle {
    egui::style::TableStyle {
        striped: false,
        stripe_fill: Some(Color32::TRANSPARENT),
        header_fill: Color32::TRANSPARENT,
        hovered_row_fill: Some(Color32::TRANSPARENT),
        selected_row_fill: Some(Color32::TRANSPARENT),
        ..style
    }
}

/// egui's scroll style with its scrollbars out of sight, for egui_table's
/// scroll area: the table draws the look's own over it.
fn hidden_scroll_bars(style: egui::style::ScrollStyle) -> egui::style::ScrollStyle {
    egui::style::ScrollStyle {
        // Not floating: egui fades floating bars in and out as the
        // pointer comes and goes, a dozen frames each way, even with
        // nothing to see. Solid bars of no width take no room.
        floating: false,
        bar_width: 0.0,
        handle_min_length: 0.0,
        bar_inner_margin: 0.0,
        bar_outer_margin: 0.0,
        floating_width: 0.0,
        floating_allocated_width: 0.0,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.0,
        dormant_handle_opacity: 0.0,
        active_handle_opacity: 0.0,
        interact_handle_opacity: 0.0,
        // The table's style fades the edges itself (`paint_viewport`).
        fade: egui::style::ScrollFadeStyle {
            strength: 0.0,
            ..style.fade
        },
        ..style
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

/// How many passes a scroll to rows has to land in before the table
/// takes the rows where they are again.
const LANDING_PASSES: u64 = 4;

/// Whether `rect`, a table's rows on a page that scrolls, already shows
/// in the page's visible `clip` as a scroll to it aligned by `align`
/// would leave it: whole, or at the edge or centre it asks for.
fn page_shows(rect: Rect, clip: Rect, align: Option<Align>) -> bool {
    const SLACK: f32 = 0.5;
    match align {
        None => rect.top() >= clip.top() - SLACK && rect.bottom() <= clip.bottom() + SLACK,
        Some(Align::Min) => (rect.top() - clip.top()).abs() < SLACK,
        Some(Align::Center) => (rect.center().y - clip.center().y).abs() < SLACK,
        Some(Align::Max) => (rect.bottom() - clip.bottom()).abs() < SLACK,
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

/// Where a table's footer goes and what is in it.
#[derive(Clone, Copy)]
struct Footer<'a> {
    /// The table inside its border, footer included.
    view: Rect,
    height: f32,
    padding: Vec2,
    shown: &'a [usize],
    widths: &'a [f32],
    fixed_count: usize,
    scroll_x: f32,
}

/// What the ghost of a row drag draws: the row's first shown cell.
struct Ghost<'a> {
    shown: &'a [usize],
    widths: &'a [f32],
    padding: Vec2,
    row_height: f32,
    font: &'a egui::FontId,
}

/// What fitting a column to its content measures: the rows in view, as
/// the table lays them out.
struct Fit<'a> {
    shown: &'a [usize],
    padding: Vec2,
    row_height: f32,
    font: &'a egui::FontId,
    rows: Range<usize>,
    /// The column shows **Sort again**.
    stale: bool,
}

/// What a table gathers while it is drawn.
#[derive(Default)]
struct Events {
    sort_changed: bool,
    sort_again: bool,
    clicked: Option<usize>,
    picked: Option<(usize, Pick)>,
    activated: Option<usize>,
    secondary_clicked: Option<usize>,
    clicked_column: Option<usize>,
    header_secondary_clicked: Option<usize>,
    header_clicked: Option<usize>,
    header_hovered: Option<usize>,
    selection_changed: bool,
    edit_started: Option<(usize, usize)>,
    cancelled: bool,
    load_more: bool,
    dropped: Option<usize>,
}

impl Events {
    fn into_response(self, response: Response, place: RowsPlace) -> TableResponse {
        TableResponse {
            response,
            place,
            sort_changed: self.sort_changed,
            sort_again: self.sort_again,
            clicked: self.clicked,
            picked: self.picked,
            activated: self.activated,
            secondary_clicked: self.secondary_clicked,
            clicked_column: self.clicked_column,
            header_secondary_clicked: self.header_secondary_clicked,
            header_clicked: self.header_clicked,
            header_hovered: self.header_hovered,
            selection_changed: self.selection_changed,
            edit_started: self.edit_started,
            cancelled: self.cancelled,
            load_more: self.load_more,
            dropped: self.dropped,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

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
                let _ = Table::new(&mut state, &columns)
                    .attached_top(attached)
                    .show_cells(ui, 3, |ui, cell| {
                        cell.label(ui, "Row");
                    });
            });
            output.textures_delta.clear();
            shapes = output.shapes;
        }
        let theme = crate::tokens(&ctx);
        let borders = shapes
            .into_iter()
            .filter_map(|clipped| match clipped.shape {
                egui::Shape::Rect(rect) if rect.stroke.color == theme.border => Some(rect),
                _ => None,
            })
            .collect();
        (borders, theme)
    }

    /// A cell's gap spaces its items as setting the item spacing would,
    /// and every cell given the same gap shares one style.
    #[test]
    fn cells_with_the_same_gap_share_one_style() {
        let ctx = egui::Context::default();
        let columns = [Column::new("name", "Name")];
        let mut state = TableState::default();
        let mut styles = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = Table::new(&mut state, &columns).show_cells(ui, 3, |ui, cell| {
                cell.gap(ui, 7.0);
                assert_eq!(ui.spacing().item_spacing.x, 7.0);
                styles.push(Arc::clone(ui.style()));
            });
        });
        output.textures_delta.clear();
        assert_eq!(styles.len(), 3);
        assert!(styles.iter().all(|style| Arc::ptr_eq(style, &styles[0])));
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
            let name = look.name().to_owned();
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

    /// egui_table paints a header fill and stripes from egui's table style;
    /// the table paints the look's own, so none of egui's shows under them,
    /// even when an app's style stripes tables and colours their headers.
    #[test]
    fn egui_tables_own_fills_stay_off() {
        let marker = Color32::from_rgb(255, 0, 255);
        let ctx = egui::Context::default();
        crate::set_look(&ctx, crate::Look::shadcn());
        ctx.all_styles_mut(|style| {
            style.visuals.table = egui::style::TableStyle {
                striped: true,
                stripe_fill: Some(marker),
                header_fill: marker,
                hovered_row_fill: Some(marker),
                selected_row_fill: Some(marker),
                ..style.visuals.table
            };
        });
        let columns = [Column::new("name", "Name"), Column::new("size", "Size")];
        let mut state = TableState::default();
        for _ in 0..3 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events: vec![egui::Event::PointerMoved(pos2(40.0, 60.0))],
                    ..Default::default()
                },
                |ui| {
                    let _ = Table::new(&mut state, &columns).stripe(true).show_cells(
                        ui,
                        6,
                        |ui, cell| {
                            cell.label(ui, "Row");
                        },
                    );
                },
            );
            let painted = output.shapes.iter().any(
                |clipped| matches!(&clipped.shape, egui::Shape::Rect(rect) if rect.fill == marker),
            );
            output.textures_delta.clear();
            assert!(!painted, "egui_table painted a fill of its own");
        }
    }

    #[test]
    fn sizes_follow_shadcns_table() {
        let table = Tokens::light().shape.metrics.table;
        assert_eq!(table.row_heights[Size::XSmall], 28.0);
        assert_eq!(table.row_heights[Size::Small], 32.0);
        // `p-2` round a 20-point line, under an `h-10` head.
        assert_eq!(
            (
                table.row_heights[Size::Medium],
                table.cell_paddings[Size::Medium]
            ),
            (36.0, vec2(8.0, 8.0))
        );
        assert_eq!(table.header_heights[Size::Medium], 40.0);
        assert_eq!(
            (
                table.row_heights[Size::Large],
                table.cell_paddings[Size::Large]
            ),
            (40.0, vec2(12.0, 10.0))
        );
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
        let state = |selected, current, hovered, striped| RowState {
            selected,
            current,
            hovered,
            striped,
            ..RowState::default()
        };
        assert_eq!(
            row_fill(&theme, state(true, true, true, true)),
            theme.table.active
        );
        assert_eq!(
            row_fill(&theme, state(false, true, true, true)),
            with_opacity(theme.primary.background, CURRENT_OPACITY)
        );
        assert_eq!(
            row_fill(&theme, state(false, false, true, true)),
            theme.table.hover
        );
        assert_eq!(
            row_fill(&theme, state(false, false, false, true)),
            theme.table.even
        );
        assert_eq!(
            row_fill(&theme, state(false, false, false, false)),
            Color32::TRANSPARENT
        );
    }

    #[test]
    fn clicks_select_one_toggle_or_a_range() {
        let key_of = |row: usize| row as u64 * 10;
        let mut selection = Selection::default();
        selection.pick_from(2, Pick::Only, None, key_of);
        assert_eq!(selection.keys().collect::<Vec<_>>(), vec![20]);
        selection.pick_from(4, Pick::Toggle, Some(2), key_of);
        assert_eq!(selection.keys().collect::<Vec<_>>(), vec![20, 40]);
        selection.pick_from(4, Pick::Toggle, Some(4), key_of);
        assert_eq!(selection.keys().collect::<Vec<_>>(), vec![20]);
        // A range runs from the anchor, the row toggled last.
        selection.pick_from(1, Pick::Range, Some(4), key_of);
        assert_eq!(selection.keys().collect::<Vec<_>>(), vec![10, 20, 30, 40]);
        assert_eq!(selection.cursor(), Some(10));
        selection.pick_from(6, Pick::Range, Some(4), key_of);
        assert_eq!(selection.keys().collect::<Vec<_>>(), vec![40, 50, 60]);
    }

    #[test]
    fn a_table_lays_out_only_rows_in_view() {
        let columns = [Column::new("a", "A"), Column::new("b", "B").fixed()];
        let mut state = TableState::default();
        let mut cells = Vec::new();
        crate::test_ui(|ui| {
            cells.clear();
            Table::new(&mut state, &columns)
                .max_height(32.0 * 4.0 + 2.0)
                .show_cells(ui, 1000, |ui, cell| {
                    cells.push((cell.row, cell.column));
                    cell.label(ui, "x");
                });
        });
        // A header and three rows fit; a fourth is partly in view.
        assert!(cells.len() <= 2 * 4, "{cells:?}");
        assert!(cells.contains(&(0, 0)) && cells.contains(&(0, 1)));
        assert!(!cells.iter().any(|(row, _)| *row > 4));
    }

    /// Columns scrolled out of a narrow table are not laid out: the table
    /// culls them itself, as egui_table only sees its two groups.
    #[test]
    fn a_table_lays_out_only_columns_in_view() {
        let columns: Vec<Column<'_>> = (0..8)
            .map(|index| {
                let column = Column::new(format!("c{index}"), "C").width(100.0);
                if index == 0 { column.fixed() } else { column }
            })
            .collect();
        let mut state = TableState::default();
        let mut drawn = BTreeSet::new();
        crate::test_ui(|ui| {
            drawn.clear();
            let narrow = Rect::from_min_size(pos2(0.0, 0.0), vec2(250.0, 400.0));
            ui.scope_builder(UiBuilder::new().max_rect(narrow), |ui| {
                Table::new(&mut state, &columns).show_cells(ui, 3, |ui, cell| {
                    drawn.insert(cell.column);
                    cell.label(ui, "x");
                });
            });
        });
        // The fixed column, the first scrolling one and the one cut off.
        assert_eq!(drawn.into_iter().collect::<Vec<_>>(), vec![0, 1, 2]);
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
                let shown = Table::new(state, &columns).show_cells(ui, 5, |ui, cell| {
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
