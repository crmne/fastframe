//! How a table draws: its rows, its header cells and the marks it puts
//! over them, as a [`TableStyle`] a look can replace.

use std::sync::Arc;

use egui::{Align, Color32, CornerRadius, Galley, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

use super::ColumnSort;
use crate::{ControlState, Tokens};

/// Draws a [`Table`](crate::Table)'s rows and header cells, and the marks
/// it puts over them: the line under the header, the line beside the
/// fixed columns, the resize handles, where a dragged column or row would
/// land, the cell being edited and the scrollbars.
///
/// The table lays everything out, follows the pointer and the keyboard,
/// and paints its frame and its header and footer backgrounds; the cells
/// are the [`TableDelegate`](crate::TableDelegate)'s.
/// The style paints the rest. Only [`paint_row`](Self::paint_row) and
/// [`paint_header`](Self::paint_header) have no default; the others draw
/// as the built-in [`table_styles::Standard`] does, and a style can
/// override one to restyle that mark or to draw nothing.
///
/// ```
/// use fastframe_ui::{ColumnSort, TableHeaderConfiguration, TableRowConfiguration, TableStyle};
///
/// /// Rows that wash under the pointer, and the playing row outlined.
/// struct Quiet;
///
/// impl TableStyle for Quiet {
///     fn paint_row(&self, row: &TableRowConfiguration<'_>) {
///         let theme = row.theme;
///         let fill = if row.state.current {
///             theme.primary.background.gamma_multiply(0.12)
///         } else if row.state.selected {
///             theme.table.active
///         } else if row.state.hovered {
///             theme.table.hover.gamma_multiply(0.5)
///         } else {
///             egui::Color32::TRANSPARENT
///         };
///         row.paint_fill(fill);
///         row.paint_divider(theme.table.row_border);
///         if row.state.current {
///             row.paint_outline(egui::Stroke::new(1.0, theme.primary.background));
///         }
///     }
///
///     fn paint_header(&self, header: &TableHeaderConfiguration<'_>) {
///         header.paint_title(None);
///         if let (Some(title), true) = (header.title, header.sort != ColumnSort::None) {
///             let dot = egui::pos2(title.right() + 8.0, title.center().y);
///             header.painter().circle_filled(dot, 2.5, header.theme.table.head_foreground);
///         }
///     }
/// }
/// ```
pub trait TableStyle: Send + Sync + std::any::Any {
    /// Paints a row's background and decoration, under its cells: once
    /// across the whole row, then once under each fixed column's cell
    /// ([`TableRowConfiguration::fixed`]), which stays put while the rest
    /// of the row scrolls under it.
    /// [`TableRowConfiguration::paint_fill`] keeps what scrolls under a
    /// fixed cell out of sight.
    fn paint_row(&self, row: &TableRowConfiguration<'_>);

    /// Paints a header cell over the header's background: its sort
    /// indicator, any hover or pressed look, and its title
    /// ([`TableHeaderConfiguration::paint_title`]), unless the delegate
    /// drew the cell's content ([`TableHeaderConfiguration::title`] is
    /// `None`), which then shows over what this paints.
    fn paint_header(&self, header: &TableHeaderConfiguration<'_>);

    /// Paints the line along the bottom of the header, across `rect`: the
    /// whole header, from the table's left edge to its right past the
    /// last column, then again over each fixed column's header cell,
    /// which covers it. A one-point line in the row line's colour by
    /// default, as between rows; a style can give the header its own.
    fn paint_header_divider(&self, painter: &Painter, theme: &Tokens, rect: Rect) {
        painter.hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            Stroke::new(1.0, theme.table.row_border),
        );
    }

    /// Paints a scrollbar while it shows
    /// ([`Table::scrollbar_mode`](crate::Table::scrollbar_mode)): the
    /// look's track and round thumb, as a [`Scrollable`](crate::Scrollable)'s,
    /// by default. A style can paint it as the app's egui scroll style
    /// does, read from `bar.painter().ctx()`.
    fn paint_scrollbar(&self, bar: &TableScrollbar<'_>) {
        crate::scrollable::paint_bar(bar.painter, bar.theme, &bar.look);
    }

    /// Paints over the cell being edited, after its content: `rect` is the
    /// whole cell, and `painter` is clipped to it. Nothing by default.
    fn paint_edited_cell(&self, painter: &Painter, theme: &Tokens, rect: Rect) {
        let _ = (painter, theme, rect);
    }

    /// Paints a resizable column's handle along the right edge of its
    /// header cell `rect`: hovered while the pointer is over it, pressed
    /// while it is dragged. A one-point line in the row line's colour, in
    /// the border colour while hovered or dragged, by default.
    fn paint_resize_handle(
        &self,
        painter: &Painter,
        theme: &Tokens,
        rect: Rect,
        state: ControlState,
    ) {
        let color = if state.hovered || state.pressed {
            theme.border
        } else {
            theme.table.row_border
        };
        let x = rect.right().round() - 0.5;
        painter.vline(x, rect.y_range(), Stroke::new(1.0, color));
    }

    /// Paints the edge of the fixed columns, `fixed` being the room they
    /// take from the header to the footer, when the table asks for it
    /// ([`Table::fixed_cols_border`](crate::Table::fixed_cols_border)). A
    /// one-point line in the border colour along its right edge by
    /// default.
    fn paint_fixed_divider(&self, painter: &Painter, theme: &Tokens, fixed: Rect) {
        let x = fixed.right().round() - 0.5;
        painter.vline(x, fixed.y_range(), Stroke::new(1.0, theme.border));
    }

    /// Paints where a column dragged sideways would land: at `x`, across
    /// `table`, the table inside its border. A two-point line in the
    /// primary colour by default.
    fn paint_column_drop(&self, painter: &Painter, theme: &Tokens, table: Rect, x: f32) {
        painter.vline(
            x.round(),
            table.y_range(),
            Stroke::new(2.0, theme.primary.background),
        );
    }

    /// Paints where something dragged over the rows would land: between
    /// two rows at `y`, across `rows`, the room the rows show in. The
    /// line a list's drop shows by default.
    fn paint_row_drop(&self, painter: &Painter, theme: &Tokens, rows: Rect, y: f32) {
        crate::drag::paint_drop_line(painter, theme, rows, y);
    }
}

/// What a row is doing, for a [`TableStyle`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct RowState {
    /// It is selected.
    pub selected: bool,
    /// The pointer is over it, anywhere along it.
    pub hovered: bool,
    /// The table is [striped](crate::Table::stripe) and this is one of
    /// the rows it tints (every other row, from the second).
    pub striped: bool,
    /// It is the current row, such as the one playing
    /// ([`TableDelegate::is_current`](crate::TableDelegate::is_current)).
    pub current: bool,
    /// It holds the keyboard's cursor in a focused
    /// [multi-select](crate::Table::multi_select) table, where the cursor
    /// and the selection part ways.
    pub cursor: bool,
    /// It is the selection's primary row, focused or not: the selected row
    /// clicked or stepped to last, which the arrow keys move from and
    /// which a library shows in full (its detail, its deck) while the
    /// other selected rows go along. The app names it
    /// ([`TableDelegate::is_primary`](crate::TableDelegate::is_primary))
    /// when it keeps the selection.
    pub primary: bool,
    /// The table has the keyboard's focus, for a style that marks the
    /// selection more firmly while it does.
    pub focused: bool,
    /// The colour the app tints the row with, from its data
    /// ([`TableDelegate::row_tint`](crate::TableDelegate::row_tint)), such
    /// as a DJ's colour for a track or a failed analysis.
    pub tint: Option<Color32>,
}

/// Everything a [`TableStyle`] needs to paint one row, or the part of it
/// under one fixed column.
pub struct TableRowConfiguration<'a> {
    /// Where to paint: the whole row, or under a fixed column, that
    /// column's cell.
    pub rect: Rect,
    /// The whole row, across the table.
    pub row_rect: Rect,
    /// This paints under one fixed column's cell, over the row painted
    /// already.
    pub fixed: bool,
    /// The row, in the order shown.
    pub row: usize,
    /// What it is doing.
    pub state: RowState,
    /// Whether a line goes along its bottom edge: every row's but the last
    /// one's when it ends at the bottom of the table. Under a fixed column
    /// it is always `true`, as the table has always drawn it there.
    pub divider: bool,
    /// The look's colours and shape.
    pub theme: &'a Tokens,
    painter: &'a Painter,
}

impl std::fmt::Debug for TableRowConfiguration<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TableRowConfiguration")
            .field("rect", &self.rect)
            .field("row", &self.row)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl<'a> TableRowConfiguration<'a> {
    #[allow(
        clippy::too_many_arguments,
        reason = "the row's parts, each named where the table calls it"
    )]
    pub(super) fn new(
        painter: &'a Painter,
        theme: &'a Tokens,
        rect: Rect,
        row_rect: Rect,
        fixed: bool,
        row: usize,
        state: RowState,
        divider: bool,
    ) -> Self {
        Self {
            rect,
            row_rect,
            fixed,
            row,
            state,
            divider,
            theme,
            painter,
        }
    }

    /// The painter, clipped to where rows show.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        self.painter
    }

    /// Fills [`rect`](Self::rect) with `color`; under a fixed column, over
    /// the table's background, so what scrolls under it stays hidden.
    pub fn paint_fill(&self, color: Color32) {
        if self.fixed {
            crate::paint::fill_layers(self.painter, self.rect, self.theme.table.background, color);
        } else if color != Color32::TRANSPARENT {
            // Most rows have no fill: nothing to tessellate.
            self.painter
                .rect_filled(self.rect, CornerRadius::ZERO, color);
        }
    }

    /// Draws the one-point line along the bottom of
    /// [`rect`](Self::rect) in `color`, when the row has one
    /// ([`divider`](Self::divider)).
    pub fn paint_divider(&self, color: Color32) {
        if self.divider {
            self.painter.hline(
                self.rect.x_range(),
                self.rect.bottom() - 0.5,
                Stroke::new(1.0, color),
            );
        }
    }

    /// Draws `stroke` round the whole row, inside its edge, the part under
    /// a fixed column included: as one outline across the row, and under
    /// a fixed column, the part of it along that cell.
    pub fn paint_outline(&self, stroke: Stroke) {
        if !self.fixed {
            self.painter.rect_stroke(
                self.row_rect,
                CornerRadius::ZERO,
                stroke,
                StrokeKind::Inside,
            );
            return;
        }
        let painter = self
            .painter
            .with_clip_rect(self.rect.intersect(self.painter.clip_rect()));
        painter.rect_stroke(
            self.row_rect,
            CornerRadius::ZERO,
            stroke,
            StrokeKind::Inside,
        );
    }
}

/// Everything a [`TableStyle`] needs to paint one header cell.
pub struct TableHeaderConfiguration<'a> {
    /// The header cell.
    pub rect: Rect,
    /// The column, as an index into the columns given to the table.
    pub column: usize,
    /// The column's key.
    pub key: &'a str,
    /// The column's title as given, for a style that lays it out its own
    /// way (spaced capitals, another weight) rather than
    /// [`paint_title`](Self::paint_title).
    pub text: &'a str,
    /// How the column aligns its cells and its title.
    pub align: Align,
    /// A click on it sorts the rows.
    pub sortable: bool,
    /// How the rows are sorted by it.
    pub sort: ColumnSort,
    /// It shows **Sort again** ([`Table::stale_sort`](crate::Table::stale_sort)),
    /// which the table draws, left of the room kept for the sort
    /// indicator.
    pub stale: bool,
    /// What the pointer is doing to it; selected while it sorts the rows.
    pub state: ControlState,
    /// The cell's padding: across, then up and down.
    pub padding: Vec2,
    /// Where the title is laid out, cut short to fit, or `None` when the
    /// delegate drew the cell's content
    /// ([`TableDelegate::header`](crate::TableDelegate::header)). A
    /// sortable column's title stops 20 points short of the padding at
    /// the right edge, the room the built-in style draws its arrow in.
    pub title: Option<Rect>,
    /// The look's colours and shape.
    pub theme: &'a Tokens,
    galley: Option<Arc<Galley>>,
    painter: &'a Painter,
}

impl std::fmt::Debug for TableHeaderConfiguration<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TableHeaderConfiguration")
            .field("rect", &self.rect)
            .field("key", &self.key)
            .field("sort", &self.sort)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl<'a> TableHeaderConfiguration<'a> {
    /// The painter, clipped to the part of the cell in view.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        self.painter
    }

    /// Draws the title where it is laid out, in `color`, or in the header's
    /// text colour for `None`. Nothing when the delegate drew the content.
    pub fn paint_title(&self, color: Option<Color32>) {
        let (Some(galley), Some(rect)) = (&self.galley, self.title) else {
            return;
        };
        match color {
            Some(color) => {
                self.painter
                    .galley_with_override_text_color(rect.min, Arc::clone(galley), color);
            }
            None => {
                self.painter.galley(
                    rect.min,
                    Arc::clone(galley),
                    self.theme.table.head_foreground,
                );
            }
        }
    }
}

/// The parts of a header cell the table hands its style.
pub(super) struct HeaderParts<'a> {
    pub(super) rect: Rect,
    pub(super) column: usize,
    pub(super) key: &'a str,
    pub(super) text: &'a str,
    pub(super) align: Align,
    pub(super) sortable: bool,
    pub(super) sort: ColumnSort,
    pub(super) stale: bool,
    pub(super) state: ControlState,
    pub(super) padding: Vec2,
    pub(super) title: Option<(Pos2, Arc<Galley>)>,
}

impl<'a> TableHeaderConfiguration<'a> {
    pub(super) fn new(painter: &'a Painter, theme: &'a Tokens, parts: HeaderParts<'a>) -> Self {
        let (title, galley) = match parts.title {
            Some((at, galley)) => (Some(Rect::from_min_size(at, galley.size())), Some(galley)),
            None => (None, None),
        };
        Self {
            rect: parts.rect,
            column: parts.column,
            key: parts.key,
            text: parts.text,
            align: parts.align,
            sortable: parts.sortable,
            sort: parts.sort,
            stale: parts.stale,
            state: parts.state,
            padding: parts.padding,
            title,
            theme,
            galley,
            painter,
        }
    }
}

/// One of a table's scrollbars, for [`TableStyle::paint_scrollbar`].
pub struct TableScrollbar<'a> {
    /// The room along the table's edge the bar takes: 16 points across,
    /// down the right edge below the header and above the footer, or
    /// along the bottom right of the fixed columns.
    pub track: Rect,
    /// The thumb as the look draws it: 6 points across, 8 under the
    /// pointer, inset from the track's outer edge.
    pub thumb: Rect,
    /// It runs down the right edge, rather than along the bottom.
    pub vertical: bool,
    /// Hovered while the pointer is on the thumb, pressed while the thumb
    /// is dragged.
    pub state: ControlState,
    /// How far it has faded in, from 0 to 1: scale its colours' alpha by
    /// it.
    pub opacity: f32,
    /// The look's colours and shape.
    pub theme: &'a Tokens,
    look: crate::scrollable::BarLook,
    painter: &'a Painter,
}

impl std::fmt::Debug for TableScrollbar<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TableScrollbar")
            .field("track", &self.track)
            .field("thumb", &self.thumb)
            .field("vertical", &self.vertical)
            .field("opacity", &self.opacity)
            .finish_non_exhaustive()
    }
}

impl<'a> TableScrollbar<'a> {
    pub(crate) fn new(
        painter: &'a Painter,
        theme: &'a Tokens,
        look: crate::scrollable::BarLook,
    ) -> Self {
        Self {
            track: look.track,
            thumb: look.thumb,
            vertical: look.vertical,
            state: ControlState {
                hovered: look.hovered,
                pressed: look.pressed,
                enabled: true,
                ..ControlState::default()
            },
            opacity: look.opacity,
            theme,
            look,
            painter,
        }
    }

    /// The painter, clipped to the table inside its border.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        self.painter
    }
}

/// The tables gpui-kit draws.
pub mod table_styles {
    use egui::{CornerRadius, Rect, Vec2, pos2};

    use super::{TableHeaderConfiguration, TableRowConfiguration, TableStyle};
    use crate::color::with_opacity;
    use crate::list::glyphs;
    use crate::table::ColumnSort;

    /// gpui-kit's `DataTable`, and the default: selected rows in the
    /// table's active colour, the hovered row in its hover colour, striped
    /// rows in its even colour, the current row in a wash of the primary
    /// colour, the app's [tint](super::RowState::tint) over the row (a
    /// third as strong on a selected row, so the selection still reads),
    /// and a sortable column's arrow at the right edge of its header.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Standard;

    impl TableStyle for Standard {
        fn paint_row(&self, row: &TableRowConfiguration<'_>) {
            let theme = row.theme;
            row.paint_fill(super::super::row_fill(theme, row.state));
            if let Some(tint) = super::super::row_tint(row.state) {
                row.painter()
                    .rect_filled(row.rect, CornerRadius::ZERO, tint);
            }
            row.paint_divider(theme.table.row_border);
            if row.state.cursor && !row.fixed {
                row.painter().rect_stroke(
                    row.rect.shrink(0.5),
                    CornerRadius::ZERO,
                    egui::Stroke::new(1.0, theme.table.active_border),
                    egui::StrokeKind::Inside,
                );
            }
        }

        fn paint_header(&self, header: &TableHeaderConfiguration<'_>) {
            if header.sortable {
                let theme = header.theme;
                let painter = header.painter();
                let rect = header.rect;
                let icon_size = 12.0;
                let icon = Rect::from_center_size(
                    pos2(
                        rect.right() - header.padding.x - icon_size / 2.0 - 2.0,
                        rect.center().y,
                    ),
                    Vec2::splat(icon_size + 4.0),
                );
                if header.state.hovered && !header.stale {
                    painter.rect_filled(
                        icon,
                        CornerRadius::from(theme.shape.radius / 2.0),
                        theme.secondary.background,
                    );
                }
                match header.sort {
                    ColumnSort::None => glyphs::chevrons_up_down(
                        painter,
                        icon.shrink(2.0),
                        with_opacity(theme.secondary.foreground, 0.5),
                    ),
                    ColumnSort::Ascending | ColumnSort::Descending => glyphs::sort_arrow(
                        painter,
                        icon.center(),
                        header.sort == ColumnSort::Ascending,
                        theme.secondary.foreground,
                    ),
                }
            }
            header.paint_title(None);
        }
    }
}

crate::environment::style_key!(
    /// The key of the [`TableStyle`] set around a point, for a
    /// [`Look`](crate::Look).
    TableStyleKey,
    TableStyle,
    "fastframe-ui-env-table-style"
);
