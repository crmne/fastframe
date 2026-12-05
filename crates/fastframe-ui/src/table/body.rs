//! What the table draws inside egui_table: the rows, the cells and the
//! header cells. egui_table lays out the rows in view, the sticky header
//! and two columns, the fixed ones as one and the rest as the other; this
//! lays the table's columns out inside those (only the ones in view),
//! paints them as the table always has and gathers what the person did.

use std::ops::Range;
use std::sync::Arc;

use egui::{
    Align, CornerRadius, CursorIcon, FontId, Id, Rect, Role, Sense, Style, Ui, UiBuilder, Vec2,
    WidgetInfo, pos2,
};

use super::style::{HeaderParts, RowParts, TableHeaderConfiguration, TableRowConfiguration};
use super::{
    ColumnSort, Events, Pick, RowState, Table, TableCell, TableDelegate, TableState, TableStyle,
};
use crate::list::glyphs;
use crate::{ControlState, Skeleton, Tokens};

/// How many shapes `layer` holds so far this frame.
fn shape_count(ui: &Ui, layer: egui::LayerId) -> usize {
    ui.ctx()
        .graphics(|graphics| graphics.get(layer).map_or(0, |list| list.next_idx().0))
}

/// Moves the shapes `layer` got from `later` on in front of the ones it
/// got from `start` to `later`, so they paint under them.
fn paint_first(ui: &Ui, layer: egui::LayerId, start: usize, later: usize) {
    ui.ctx().graphics_mut(|graphics| {
        let list = graphics.entry(layer);
        let end = list.next_idx().0;
        if start >= later || later >= end {
            return;
        }
        let mut shapes: Vec<egui::epaint::ClippedShape> =
            list.all_entries().skip(start).cloned().collect();
        shapes.rotate_left(later - start);
        for (at, shape) in (start..).zip(shapes) {
            list.mutate_shape(egui::layers::ShapeIdx(at), |slot| *slot = shape);
        }
    });
}

/// A click on a row: the row, how it picks, whether it was a double or a
/// secondary click, and where across the table it landed.
pub(super) type RowClick = (usize, Pick, bool, bool, Option<f32>);

/// What the table hands egui_table to draw, and what it gathers while
/// egui_table calls it.
pub(super) struct Body<'b, 'c, D> {
    pub(super) table: &'b Table<'c>,
    pub(super) delegate: &'b mut D,
    pub(super) state: &'b mut TableState,
    pub(super) theme: &'b Tokens,
    pub(super) font: &'b FontId,
    /// The style cells draw in: the table's own, with its font, without
    /// the changes made for egui_table's scroll area.
    pub(super) cell_style: Arc<Style>,
    pub(super) padding: Vec2,
    pub(super) row_height: f32,
    pub(super) id: Id,
    pub(super) enabled: bool,
    pub(super) focused: bool,
    pub(super) rows: usize,
    /// The rows egui_table draws: the placeholders while loading.
    pub(super) drawn_rows: usize,
    /// The columns shown, as indices into the table's columns, in order.
    pub(super) shown: &'b [usize],
    pub(super) fixed_count: usize,
    /// Where each shown column starts when nothing is scrolled, from the
    /// view's left edge.
    pub(super) lefts: &'b [f32],
    /// How wide each shown column is.
    pub(super) widths: &'b [f32],
    /// The view across the whole table, header to footer.
    pub(super) view: Rect,
    /// Where rows show: below the header, above the footer, short of the
    /// scrollbars by the table's inset.
    pub(super) rows_clip: Rect,
    /// Where the fixed columns' cells show: as the rows, but down to the
    /// footer, as the horizontal bar runs only under the other columns.
    pub(super) fixed_clip: Rect,
    /// The part of `fixed_clip` below `rows_clip`: the bottom inset under
    /// the fixed columns, empty without one.
    pub(super) fixed_tail: Rect,
    /// Where the first row starts when nothing is scrolled.
    pub(super) rows_top: f32,
    /// How tall the room for rows is, clipped or not, short of the
    /// bottom inset.
    pub(super) rows_height: f32,
    /// How far short of the bottom the rows stop, for a scrollbar along
    /// it: the rows scroll as much further, so the last one shows whole.
    /// egui_table gets a blank row this tall after the last one.
    pub(super) bottom_inset: f32,
    pub(super) events: &'b mut Events,
    /// What paints the rows, the header cells and the marks over them.
    pub(super) style: &'b dyn TableStyle,
    pub(super) row_clicks: Vec<RowClick>,
    pub(super) header_click: Option<usize>,
    pub(super) resize: Option<(usize, f32)>,
    /// The column whose edge was double-clicked, to fit to its content.
    pub(super) fit_width: Option<usize>,
    /// The rows in view, from egui_table.
    pub(super) visible: Range<usize>,
    /// How far the rows are scrolled.
    pub(super) scroll: Vec2,
    /// The shown column whose header is being dragged, and whether the
    /// drag ended this frame.
    pub(super) column_drag: Option<(usize, bool)>,
    /// The right edge of each resizable column whose handle is in view,
    /// the part of the table its group shows in across, and its handle's
    /// state, for [`TableStyle::paint_column_line`].
    pub(super) column_lines: Vec<(f32, egui::Rangef, ControlState)>,
    /// The row a drag started on this frame.
    pub(super) row_drag: Option<usize>,
    /// egui_table draws the scrolling columns of every row, then the fixed
    /// ones: the last row seen, to tell the second pass from the first.
    pub(super) last_row: Option<u64>,
    pub(super) fixed_pass: bool,
    /// What the row being drawn is doing, for its fixed cells.
    pub(super) row_state: RowState,
    pub(super) key: u64,
    /// The rows drawn so far this frame, in order, with their keys and
    /// states, for their fixed cells; kept only when there are some.
    pub(super) drawn: Vec<(usize, u64, RowState)>,
    /// Where the pointer is over the rows, once looked up
    /// ([`Self::pointer`]).
    pub(super) pointer: Option<Option<egui::Pos2>>,
    /// The rows' painter, once made ([`Self::rows_painter`]).
    pub(super) rows_painter: Option<egui::Painter>,
    /// The style the header cells draw in, once made.
    pub(super) head_style: Option<Arc<Style>>,
}

impl<D: TableDelegate> egui_table::TableDelegate for Body<'_, '_, D> {
    fn prepare(&mut self, info: &egui_table::PrefetchInfo) {
        let start = usize::try_from(info.visible_rows.start).unwrap_or(usize::MAX);
        let end = usize::try_from(info.visible_rows.end).unwrap_or(usize::MAX);
        self.visible = start.min(self.rows)..end.min(self.rows);
        self.scroll = Vec2::ZERO;
        if !self.table.loading && !self.visible.is_empty() {
            let ahead = self.table.prefetch_rows.unwrap_or(self.visible.len());
            self.delegate.prefetch(&super::TablePrefetch::new(
                self.visible.clone(),
                ahead,
                self.rows,
            ));
        }
    }

    fn header_cell_ui(&mut self, ui: &mut Ui, cell: &egui_table::HeaderCellInfo) {
        let group = ui.max_rect();
        for position in self.columns_in(cell.col_range.start, group, ui.clip_rect()) {
            let rect = self.column_rect(position, group);
            self.header(ui, position, rect);
        }
    }

    fn row_ui(&mut self, ui: &mut Ui, row_nr: u64) {
        if self.last_row.is_some_and(|last| row_nr <= last) {
            self.fixed_pass = true;
        }
        self.last_row = Some(row_nr);
        if self.table.loading || self.past_rows(row_nr) {
            return;
        }
        let Ok(row) = usize::try_from(row_nr) else {
            return;
        };
        if self.fixed_pass {
            // The fixed cells draw in the state the row was drawn in: the
            // same row, asked of the delegate once a frame.
            if self.fixed_count == 0 {
                return;
            }
            if let Ok(at) = self.drawn.binary_search_by_key(&row, |&(drawn, ..)| drawn) {
                (_, self.key, self.row_state) = self.drawn[at];
                return;
            }
        }
        let row_rect = Rect::from_x_y_ranges(self.view.x_range(), ui.max_rect().y_range());
        self.key = self.delegate.row_key(row);
        let shown_rect = row_rect.intersect(self.rows_clip);
        // Under the fixed columns, the row runs into the bottom inset.
        let tail = row_rect.intersect(self.fixed_tail);
        let tail = tail.is_positive().then_some(tail);
        // The whole row, fixed and scrolling parts alike, not just the
        // part egui_table draws in this pass.
        let hovered = self.enabled
            && [Some(shown_rect), tail].into_iter().flatten().any(|rect| {
                rect.is_positive()
                    && self
                        .pointer(ui)
                        .is_some_and(|pointer| rect.contains(pointer))
            });
        let app = self.table.app_selection;
        let selected = if app {
            self.delegate.is_selected(row)
        } else {
            self.state.selection.contains(self.key)
        };
        let on_cursor = !app && self.state.selection.cursor() == Some(self.key);
        self.row_state = RowState {
            selected,
            hovered,
            striped: self.table.stripe && row % 2 == 1,
            current: self.delegate.is_current(row),
            cursor: on_cursor && self.focused && self.table.multi_select,
            primary: selected
                && if app {
                    self.delegate.is_primary(row)
                } else {
                    on_cursor
                },
            focused: self.focused,
            tint: self.delegate.row_tint(row),
            disabled: !self.delegate.row_enabled(row),
        };
        let divider = row + 1 < self.rows || self.rows as f32 * self.row_height < self.rows_height;
        if self.fixed_pass {
            return;
        }
        if self.fixed_count > 0 {
            self.drawn.push((row, self.key, self.row_state));
        }
        // egui_table does not say how far it scrolled: the rows tell, by
        // how far they moved from where they start.
        self.scroll.y = self.rows_top + row as f32 * self.row_height - row_rect.top();
        self.scroll.x = self.view.left() - ui.max_rect().left();
        // A Tab stop of its own only when the app moves through the rows
        // with its keys; a table that keeps the selection is one.
        let enabled = self.enabled && !self.row_state.disabled;
        let sense = if enabled {
            let mut sense = Sense::CLICK;
            if self.table.drag_rows {
                sense |= Sense::DRAG;
            }
            if app && !self.table.one_tab_stop {
                sense |= Sense::FOCUSABLE;
            }
            sense
        } else {
            Sense::hover()
        };
        // Over the fixed columns too: egui_table's scroll area clips this
        // pass to the scrolling ones, which would keep a click on a fixed
        // column from the row. Into the bottom inset under the fixed
        // columns, and under the others the bar along it, laid out later,
        // takes the pointer first.
        // The response's rect is the whole row, so an app that scrolls to
        // it shows it whole: egui takes the pointer only where the clip
        // lets it, the part of the row that shows.
        let clip = ui.clip_rect();
        let reach = tail.map_or(shown_rect, |tail| shown_rect.union(tail));
        ui.set_clip_rect(reach);
        let response = ui.interact(row_rect, self.id.with(("row", self.key)), sense);
        ui.set_clip_rect(clip);
        self.delegate.row_response(row, &response);
        // Where the rows show, then under the fixed columns in the bottom
        // inset, which the first leaves out: never twice in one place.
        let rows_painter = self.rows_painter(ui);
        let tail_painter = tail.map(|tail| {
            let mut painter = ui.painter().clone();
            painter.set_clip_rect(tail);
            painter
        });
        for painter in std::iter::once(&rows_painter).chain(tail_painter.as_ref()) {
            self.style.paint_row(&TableRowConfiguration::new(
                painter,
                self.theme,
                RowParts {
                    rect: row_rect,
                    row_rect,
                    fixed: false,
                    row,
                    state: self.row_state,
                    divider,
                    scroll_x: self.scroll.x,
                    columns_right: self.columns_right(),
                },
            ));
        }
        let selected = self.row_state.selected;
        let delegate = &*self.delegate;
        response.widget_info(|| {
            let role = delegate.row_role(row);
            let enabled = enabled && !delegate.row_reads_disabled(row);
            let mut info = match delegate.row_label(row) {
                Some(label) => WidgetInfo::labeled(role, enabled, label),
                None => WidgetInfo::new(role),
            };
            info.enabled = enabled;
            info.selected = Some(selected);
            info
        });
        if response.drag_started() {
            self.row_drag = Some(row);
        }
        if response.clicked() || response.double_clicked() || response.secondary_clicked() {
            let modifiers = ui.input(|input| input.modifiers);
            let pick = if self.table.multi_select && modifiers.shift {
                Pick::Range
            } else if self.table.multi_select && modifiers.command {
                Pick::Toggle
            } else {
                Pick::Only
            };
            self.row_clicks.push((
                row,
                pick,
                response.double_clicked(),
                response.secondary_clicked(),
                response.interact_pointer_pos().map(|pos| pos.x),
            ));
        }
    }

    fn cell_ui(&mut self, ui: &mut Ui, cell: &egui_table::CellInfo) {
        if self.past_rows(cell.row_nr) {
            return;
        }
        let group = ui.max_rect();
        // Short of a scrollbar's edge, as the table asks: the fixed
        // columns' only on the right.
        let fixed = self.fixed_count > 0 && cell.col_nr == 0;
        let clip = ui.clip_rect().intersect(if fixed {
            self.fixed_clip
        } else {
            self.rows_clip
        });
        for position in self.columns_in(cell.col_nr, group, clip) {
            let rect = self.column_rect(position, group);
            self.body_cell(ui, cell.row_nr, position, rect, clip);
        }
    }

    fn default_row_height(&self) -> f32 {
        self.row_height
    }

    fn row_top_offset(&self, _ctx: &egui::Context, _table_id: Id, row_nr: u64) -> f32 {
        // Every row as tall as the rest, and the blank one past the last
        // as the bottom inset: egui_table makes a row as tall as the gap
        // to the next one's top, the last row's too.
        let drawn = self.drawn_rows as u64;
        let tail = if row_nr > drawn {
            self.bottom_inset
        } else {
            0.0
        };
        row_nr.min(drawn) as f32 * self.row_height + tail
    }
}

impl<D: TableDelegate> Body<'_, '_, D> {
    /// Whether egui_table's row `row_nr` is the blank one past the last,
    /// the room for the bottom inset.
    fn past_rows(&self, row_nr: u64) -> bool {
        row_nr >= self.drawn_rows as u64
    }

    /// Where the pointer is over the rows' layer, in its coordinates, as
    /// `Context::rect_contains_pointer` finds it for each row: looked up
    /// once a frame, every row on the same layer.
    fn pointer(&mut self, ui: &Ui) -> Option<egui::Pos2> {
        *self.pointer.get_or_insert_with(|| {
            let ctx = ui.ctx();
            let layer = ui.layer_id();
            let pointer = ctx.input(|input| input.pointer.interact_pos())?;
            if ctx.layer_id_at(pointer) != Some(layer) {
                return None;
            }
            Some(
                ctx.layer_transform_to_global(layer)
                    .map_or(pointer, |to_global| to_global.inverse() * pointer),
            )
        })
    }

    /// A painter on the rows' layer, clipped to where rows show: made
    /// once a frame.
    fn rows_painter(&mut self, ui: &Ui) -> egui::Painter {
        self.rows_painter
            .get_or_insert_with(|| {
                let mut painter = ui.painter().clone();
                painter.set_clip_rect(self.rows_clip);
                painter
            })
            .clone()
    }

    /// Where the last shown column ends, as scrolled.
    pub(super) fn columns_right(&self) -> f32 {
        let Some(last) = self.shown.len().checked_sub(1) else {
            return self.view.left();
        };
        let right = self.view.left() + self.lefts[last] + self.widths[last];
        if last < self.fixed_count {
            right
        } else {
            right - self.scroll.x
        }
    }

    /// The shown columns in egui_table's column `group` (the fixed ones,
    /// then the rest) that reach into `clip`, its Ui spanning `rect`.
    /// Notes how far the table is scrolled sideways on the way.
    fn columns_in(&mut self, group: usize, rect: Rect, clip: Rect) -> Range<usize> {
        let (start, end) = if self.fixed_count > 0 && group == 0 {
            (0, self.fixed_count)
        } else {
            (self.fixed_count, self.shown.len())
        };
        if start >= end {
            return 0..0;
        }
        if start == self.fixed_count {
            // egui_table does not say how far it scrolled: the scrolling
            // columns tell, by how far they moved from where they start.
            self.scroll.x = self.view.left() + self.lefts[start] - rect.left();
        }
        let origin = rect.left() - self.lefts[start];
        let first = (start..end)
            .find(|&at| origin + self.lefts[at] + self.widths[at] > clip.left())
            .unwrap_or(end);
        let last = (first..end)
            .find(|&at| origin + self.lefts[at] >= clip.right())
            .unwrap_or(end);
        first..last
    }

    /// Where the column shown at `position` is, in its group's Ui spanning
    /// `group`.
    fn column_rect(&self, position: usize, group: Rect) -> Rect {
        let start = if position < self.fixed_count {
            0
        } else {
            self.fixed_count
        };
        let left = group.left() + self.lefts[position] - self.lefts[start];
        Rect::from_x_y_ranges(left..=left + self.widths[position], group.y_range())
    }

    /// Draws the cell of row `row_nr` in the column shown at `position`.
    fn body_cell(&mut self, ui: &mut Ui, row_nr: u64, position: usize, rect: Rect, clip: Rect) {
        let column = self.shown[position];
        if self.table.loading {
            let bar = Rect::from_min_size(
                pos2(
                    rect.left() + self.padding.x,
                    rect.top() + self.row_height * 0.25,
                ),
                Vec2::new(
                    (rect.width() - 2.0 * self.padding.x).max(0.0) * 0.7,
                    self.row_height * 0.5,
                ),
            );
            let mut child = ui.new_child(UiBuilder::new().max_rect(bar));
            child.set_clip_rect(clip);
            child.add(
                Skeleton::new()
                    .size(bar.size())
                    .rounded(self.theme.shape.radius / 2.0),
            );
            return;
        }
        let Ok(row) = usize::try_from(row_nr) else {
            return;
        };
        if position < self.fixed_count {
            // The row again under each fixed cell, over what scrolled
            // under it.
            let mut painter = ui.painter().clone();
            painter.set_clip_rect(clip);
            let row_rect = Rect::from_x_y_ranges(self.view.x_range(), rect.y_range());
            self.style.paint_row(&TableRowConfiguration::new(
                &painter,
                self.theme,
                RowParts {
                    rect,
                    row_rect,
                    fixed: true,
                    row,
                    state: self.row_state,
                    // The fixed cells have always kept their line, the
                    // last row's too.
                    divider: true,
                    scroll_x: self.scroll.x,
                    columns_right: self.columns_right(),
                },
            ));
        }
        self.cell(ui, rect, clip, row, column);
    }

    /// Lays out one body cell.
    fn cell(&mut self, ui: &mut Ui, rect: Rect, clip: Rect, row: usize, column: usize) {
        let spec = &self.table.columns[column];
        let editing = self.state.editing == Some((row, column));
        let id = self.id.with(("cell", self.key, column));
        let cell = TableCell {
            row,
            column,
            rect,
            id,
            key: &spec.key,
            align: spec.align,
            selected: self.row_state.selected,
            editing,
            hovered: self.row_state.hovered,
            shown: self.shown,
        };
        if spec.painted && !editing {
            // Into the row's Ui, clipped to the cell: no Ui of its own.
            let row_clip = ui.clip_rect();
            ui.set_clip_rect(clip.intersect(rect));
            self.delegate.cell(ui, &cell);
            ui.set_clip_rect(row_clip);
        } else {
            let mut cell_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(rect.shrink2(self.padding))
                    .scope_id(id)
                    .layout(super::cell_layout(spec.align))
                    .style(Arc::clone(&self.cell_style)),
            );
            cell_ui.set_clip_rect(clip.intersect(rect));
            self.delegate.cell(&mut cell_ui, &cell);
        }
        if editing {
            self.style
                .paint_edited_cell(&ui.painter_at(clip.intersect(rect)), self.theme, rect);
        }
        if spec.editable && !editing && self.enabled {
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
                self.state.editing = Some((row, column));
                self.events.edit_started = Some((row, column));
            }
        }
    }

    /// Draws the header cell of the column shown at `position`: its title
    /// (or the delegate's content) and sort indicator through the style,
    /// **Sort again**, and its resize handle.
    #[allow(
        clippy::too_many_lines,
        reason = "one header cell's parts, in drawing order"
    )]
    fn header(&mut self, ui: &mut Ui, position: usize, rect: Rect) {
        let column = self.shown[position];
        let clip = ui.clip_rect();
        let theme = self.theme;
        let spec = &self.table.columns[column];
        let visible = rect.intersect(clip);
        if visible.width() <= 0.0 {
            return;
        }
        if position < self.fixed_count {
            let painter = ui.painter_at(clip);
            crate::paint::fill_layers(&painter, rect, theme.table.background, theme.table.head);
            self.style.paint_header_divider(&painter, theme, rect);
        }
        let enabled = self.enabled;
        let id = self.id;
        let padding = self.padding;
        // Every header takes clicks, sortable or not, for the app to hear.
        let sense = match (enabled, self.table.reorder_columns) {
            (false, _) => Sense::hover(),
            (true, true) => Sense::click_and_drag(),
            (true, false) => Sense::click(),
        };
        let response = ui.interact(visible, id.with(("header", &spec.key)), sense);
        let sort = self.state.sort_of(&spec.key);
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ColumnHeader, enabled, &spec.title);
            info.selected = (sort != ColumnSort::None).then_some(true);
            info
        });
        if response.secondary_clicked() {
            self.events.header_secondary_clicked = Some(column);
        }
        if response.clicked() {
            self.events.header_clicked = Some(column);
        }
        let response = if response.hovered() {
            self.events.header_hovered = Some(column);
            match self.delegate.header_tooltip(column, &spec.key) {
                Some(tooltip) => response.on_hover_text(tooltip),
                None => response,
            }
        } else {
            response
        };
        if response.dragged() || response.drag_stopped() {
            self.column_drag = Some((position, response.drag_stopped()));
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        let painter = ui.painter_at(visible);
        let icon_size = 12.0;
        let mut text_right = rect.right() - padding.x;
        let stale = self.table.stale_sort && sort != ColumnSort::None;
        if spec.sortable {
            // The room the built-in style's arrow takes at the right edge.
            let icon = Rect::from_center_size(
                pos2(
                    rect.right() - padding.x - icon_size / 2.0 - 2.0,
                    rect.center().y,
                ),
                Vec2::splat(icon_size + 4.0),
            );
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
                    self.events.sort_again = true;
                }
                text_right = again.left() - 4.0;
            }
        }
        let layer = ui.layer_id();
        let content_start = shape_count(ui, layer);
        let custom = self.custom_header(ui, rect, clip, text_right, column);
        let title = if custom {
            None
        } else {
            Some(self.title(ui, &painter, rect, text_right, column))
        };
        let style_start = shape_count(ui, layer);
        self.style.paint_header(&TableHeaderConfiguration::new(
            &painter,
            theme,
            HeaderParts {
                rect,
                column,
                key: &spec.key,
                text: &spec.title,
                align: spec.align,
                sortable: spec.sortable,
                sort,
                stale,
                state: ControlState::of(&response, enabled, sort != ColumnSort::None),
                padding,
                title,
            },
        ));
        if custom {
            // The style paints under what the delegate drew.
            paint_first(ui, layer, content_start, style_start);
        }
        if response.clicked() && spec.sortable {
            self.header_click = Some(column);
        }

        // The resize handle on the right edge.
        if spec.resizable {
            let handle = Rect::from_min_max(
                pos2(rect.right() - 4.0, rect.top()),
                pos2(rect.right(), rect.bottom()),
            )
            .intersect(clip);
            if handle.width() > 0.0 {
                let width = rect.width();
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
                    self.resize = Some((column, start + moved));
                }
                if handle_response.double_clicked() {
                    self.fit_width = Some(column);
                }
                let state = ControlState {
                    hovered: handle_response.hovered(),
                    pressed: handle_response.dragged(),
                    enabled,
                    ..ControlState::default()
                };
                self.style
                    .paint_resize_handle(&ui.painter_at(clip), theme, rect, state);
                self.column_lines
                    .push((rect.right(), clip.x_range(), state));
            }
        }
    }

    /// Lets the delegate draw the header's content left of `text_right`;
    /// whether it did.
    fn custom_header(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        clip: Rect,
        text_right: f32,
        column: usize,
    ) -> bool {
        let spec = &self.table.columns[column];
        let content = Rect::from_min_max(
            pos2(rect.left() + self.padding.x, rect.top() + self.padding.y),
            pos2(
                text_right.max(rect.left() + self.padding.x),
                rect.bottom() - self.padding.y,
            ),
        );
        let style = self.head_style.clone();
        let mut header_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(content)
                .scope_id(self.id.with(("header_content", column)))
                .layout(super::cell_layout(spec.align))
                .style(style.unwrap_or_else(|| Arc::clone(&self.cell_style))),
        );
        header_ui.set_clip_rect(clip.intersect(rect));
        if self.head_style.is_none() {
            // The header's text colour over the cells' style, made once a
            // frame for every header cell.
            let head = self.theme.table.head_foreground;
            crate::derived_style::set_derived_style(
                &mut header_ui,
                ("fastframe_ui::table_head", head),
                |style| style.visuals.override_text_color = Some(head),
            );
            self.head_style = Some(Arc::clone(header_ui.style()));
        }
        self.delegate.header(&mut header_ui, column, &spec.key)
    }

    /// Lays out the column's title, cut short with an ellipsis when it
    /// does not fit before `text_right`: where it goes, and the text.
    fn title(
        &self,
        ui: &Ui,
        painter: &egui::Painter,
        rect: Rect,
        text_right: f32,
        column: usize,
    ) -> (egui::Pos2, Arc<egui::Galley>) {
        let theme = self.theme;
        let spec = &self.table.columns[column];
        let font = self.font;
        let padding = self.padding;
        let galley = crate::bidi::reorder(painter.layout(
            spec.title.to_string(),
            font.clone(),
            theme.table.head_foreground,
            f32::INFINITY,
        ));
        let text_width = (text_right - rect.left() - padding.x).max(0.0);
        let galley = if galley.size().x > text_width {
            let mut job = egui::text::LayoutJob::simple_singleline(
                spec.title.to_string(),
                font.clone(),
                theme.table.head_foreground,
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
        let top = crate::paint::text_top(ui.ctx(), rect.center().y, &galley);
        (pos2(x, top), galley)
    }
}
