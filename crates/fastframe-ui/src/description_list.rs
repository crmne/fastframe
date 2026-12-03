//! Description lists: labels and their values laid out in rows and
//! columns, as gpui-kit's `DescriptionList`.

use std::sync::Arc;

use egui::{
    CornerRadius, Galley, Rect, Response, Sense, Stroke, StrokeKind, Ui, WidgetText, pos2, vec2,
};

use crate::{Size, Tokens, tokens};

/// Labels and values in a grid of rows and columns: each item takes one
/// or more of the row's columns, and starts a new row when it does not
/// fit in the one before.
///
/// Labels sit beside their values, in a column of fixed width, or above
/// them with [`DescriptionList::vertical`].
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::DescriptionList;
///
/// ui.add(
///     DescriptionList::new()
///         .columns(2)
///         .item("Version", "0.1.0", 1)
///         .item("License", "Apache-2.0", 1)
///         .item("Repository", "github.com/longbridge/gpui-kit", 2),
/// );
/// # }
/// ```
#[must_use = "add it with `ui.add(list)`"]
pub struct DescriptionList {
    items: Vec<Entry>,
    size: Size,
    vertical: bool,
    label_width: f32,
    bordered: bool,
    columns: usize,
}

impl std::fmt::Debug for DescriptionList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DescriptionList").finish_non_exhaustive()
    }
}

enum Entry {
    Item {
        label: WidgetText,
        value: WidgetText,
        span: usize,
    },
    Separator,
}

impl Entry {
    /// How many columns the entry takes; a separator takes a whole row.
    fn span(&self) -> Option<usize> {
        match self {
            Self::Item { span, .. } => Some(*span),
            Self::Separator => None,
        }
    }
}

impl Default for DescriptionList {
    fn default() -> Self {
        Self::new()
    }
}

impl DescriptionList {
    /// An empty, bordered list of three columns with labels beside their
    /// values.
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            size: Size::Medium,
            vertical: false,
            label_width: 120.0,
            bordered: true,
            columns: 3,
        }
    }

    /// Labels above their values, when `vertical`.
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    /// Labels beside their values. The default.
    pub fn horizontal(mut self) -> Self {
        self.vertical = false;
        self
    }

    /// The width of the label column beside each value, in points (120).
    pub fn label_width(mut self, width: f32) -> Self {
        self.label_width = width;
        self
    }

    /// Draws an outline, lines between rows and shaded label cells. On by
    /// default; without it the cells lose their padding.
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    /// How many columns a row has, from 1 to 10 (3).
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.clamp(1, 10);
        self
    }

    /// The size: the cells' padding.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Adds a label and its value, `span` columns wide.
    pub fn item(
        mut self,
        label: impl Into<WidgetText>,
        value: impl Into<WidgetText>,
        span: usize,
    ) -> Self {
        self.items.push(Entry::Item {
            label: label.into(),
            value: value.into(),
            span: span.max(1),
        });
        self
    }

    /// Adds a gap row between groups of items, shaded when bordered.
    pub fn separator(mut self) -> Self {
        self.items.push(Entry::Separator);
        self
    }
}

/// Groups items into rows of at most `columns` columns, in order: an item
/// that does not fit starts the next row, and a separator (no span) takes
/// a row of its own.
pub(crate) fn group_rows(spans: &[Option<usize>], columns: usize) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut used = 0;
    for (index, span) in spans.iter().enumerate() {
        let span = span.unwrap_or(columns);
        if rows.is_empty() || used + span > columns {
            rows.push(Vec::new());
            used = 0;
        }
        if let Some(row) = rows.last_mut() {
            row.push(index);
        }
        used += span;
    }
    rows
}

/// The widths of a row's items across `width`: each starts at its share
/// of the columns and the room left over is split evenly, as flexbox does
/// with gpui-kit's `flex_1` and `flex_basis`.
pub(crate) fn item_widths(width: f32, spans: &[usize], columns: usize) -> Vec<f32> {
    if spans.is_empty() {
        return Vec::new();
    }
    let basis: Vec<f32> = spans
        .iter()
        .map(|&span| width * span as f32 / columns as f32)
        .collect();
    let free = width - basis.iter().sum::<f32>();
    if free < 0.0 {
        // Too wide for the row: shrink in proportion to the basis.
        let total: f32 = basis.iter().sum();
        return basis.iter().map(|basis| width * basis / total).collect();
    }
    let share = free / spans.len() as f32;
    basis.iter().map(|basis| basis + share).collect()
}

/// Padding inside each cell (the theme's
/// [`description_cell_paddings`](crate::Metrics::description_cell_paddings)),
/// and the gap between rows without borders.
fn metrics(theme: &Tokens, size: Size, bordered: bool) -> (egui::Vec2, f32) {
    let gap = match size {
        Size::XSmall | Size::Small => 2.0,
        Size::Medium => 4.0,
        Size::Large => 8.0,
    };
    let padding = theme.shape.metrics.description_cell_paddings[size];
    if bordered {
        (padding, 0.0)
    } else {
        (egui::Vec2::ZERO, gap)
    }
}

/// One item laid out: its width, its label and value, and its height.
struct Cell {
    width: f32,
    label: Option<Arc<Galley>>,
    value: Option<Arc<Galley>>,
    height: f32,
}

impl egui::Widget for DescriptionList {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        let (padding, gap) = metrics(&theme, self.size, self.bordered);
        let border = if self.bordered { 1.0 } else { 0.0 };
        let width = ui.available_width();
        let inner_width = width - 2.0 * border;
        let label_font = theme.shape.text_styles.body.font_id(ui.ctx());
        let value_font = theme.shape.text_styles.body.font_id(ui.ctx());
        let separator_height = 8.0;
        let spans: Vec<Option<usize>> = self.items.iter().map(Entry::span).collect();
        let rows = group_rows(&spans, self.columns);
        let mut items: Vec<Option<Entry>> = self.items.into_iter().map(Some).collect();
        let wrap = Some(egui::TextWrapMode::Wrap);

        // Lay out every cell first, so the rows know their heights.
        let mut laid_out: Vec<(Vec<Cell>, f32)> = Vec::new();
        for row in &rows {
            let row_spans: Vec<usize> = row
                .iter()
                .map(|&index| spans[index].unwrap_or(self.columns))
                .collect();
            let widths = item_widths(inner_width, &row_spans, self.columns);
            let mut cells = Vec::new();
            for (column, (&index, &item_width)) in row.iter().zip(&widths).enumerate() {
                let Some(Entry::Item { label, value, .. }) = items[index].take() else {
                    cells.push(Cell {
                        width: item_width,
                        label: None,
                        value: None,
                        height: separator_height,
                    });
                    continue;
                };
                let label = label.color(theme.description_list_label.foreground);
                let lead = if self.bordered && column > 0 {
                    1.0
                } else {
                    0.0
                };
                let cell = if self.vertical {
                    let text_width = (item_width - 2.0 * padding.x).max(1.0);
                    let label = crate::bidi::reorder(label.into_galley(
                        ui,
                        wrap,
                        text_width,
                        label_font.clone(),
                    ));
                    let value = crate::bidi::reorder(value.into_galley(
                        ui,
                        wrap,
                        text_width,
                        value_font.clone(),
                    ));
                    let height = label.size().y + value.size().y + 4.0 * padding.y + border;
                    Cell {
                        width: item_width,
                        label: Some(label),
                        value: Some(value),
                        height,
                    }
                } else {
                    let label_width = self.label_width.min(item_width);
                    let label_text = (label_width - lead - border - 2.0 * padding.x).max(1.0);
                    let value_text = (item_width - label_width - 2.0 * padding.x).max(1.0);
                    let label = crate::bidi::reorder(label.into_galley(
                        ui,
                        wrap,
                        label_text,
                        label_font.clone(),
                    ));
                    let value = crate::bidi::reorder(value.into_galley(
                        ui,
                        wrap,
                        value_text,
                        value_font.clone(),
                    ));
                    let height = label.size().y.max(value.size().y) + 2.0 * padding.y;
                    Cell {
                        width: item_width,
                        label: Some(label),
                        value: Some(value),
                        height,
                    }
                };
                cells.push(cell);
            }
            let height = cells
                .iter()
                .map(|cell| cell.height)
                .fold(0.0, f32::max)
                .ceil();
            laid_out.push((cells, height));
        }

        let rows_height: f32 = laid_out.iter().map(|(_, height)| height).sum();
        let lines = laid_out.len().saturating_sub(1) as f32;
        let total = rows_height + lines * if self.bordered { 1.0 } else { gap } + 2.0 * border;
        let (rect, response) = ui.allocate_exact_size(vec2(width, total), Sense::hover());
        if !ui.is_rect_visible(rect) {
            return response;
        }

        let inner = rect.shrink(border);
        let radius = if self.bordered {
            (theme.shape.radius - 1.0).max(0.0)
        } else {
            0.0
        };
        let shade = theme.description_list_label.background;
        let line = Stroke::new(1.0, theme.border);
        let mut labels: Vec<(Rect, Arc<Galley>)> = Vec::new();
        let mut y = inner.top();
        let count = laid_out.len();
        for (row_index, (cells, height)) in laid_out.into_iter().enumerate() {
            let mut x = inner.left();
            for (column, cell) in cells.into_iter().enumerate() {
                let item = Rect::from_min_size(pos2(x, y), vec2(cell.width, height));
                x += cell.width;
                let (Some(label), Some(value)) = (cell.label, cell.value) else {
                    if self.bordered {
                        ui.painter()
                            .rect_filled(item, corners(item, inner, radius), shade);
                    }
                    continue;
                };
                if self.vertical {
                    let label_rect = Rect::from_min_size(
                        item.min,
                        vec2(item.width(), label.size().y + 2.0 * padding.y + border),
                    );
                    if self.bordered {
                        ui.painter().rect_filled(
                            label_rect,
                            corners(label_rect, inner, radius),
                            shade,
                        );
                        let line_y = ui
                            .painter()
                            .round_to_pixel_center(label_rect.bottom() - 0.5);
                        ui.painter().hline(label_rect.x_range(), line_y, line);
                    }
                    labels.push((
                        Rect::from_min_size(label_rect.min + padding, label.size()),
                        label,
                    ));
                    let value_min = pos2(item.left() + padding.x, label_rect.bottom() + padding.y);
                    labels.push((Rect::from_min_size(value_min, value.size()), value));
                } else {
                    let lead = if self.bordered && column > 0 {
                        1.0
                    } else {
                        0.0
                    };
                    let label_width = self.label_width.min(item.width());
                    let label_rect = Rect::from_min_size(item.min, vec2(label_width, height));
                    if self.bordered {
                        ui.painter().rect_filled(
                            label_rect,
                            corners(label_rect, inner, radius),
                            shade,
                        );
                        let right = ui.painter().round_to_pixel_center(label_rect.right() - 0.5);
                        ui.painter().vline(right, label_rect.y_range(), line);
                        if lead > 0.0 {
                            let left = ui.painter().round_to_pixel_center(label_rect.left() + 0.5);
                            ui.painter().vline(left, label_rect.y_range(), line);
                        }
                    }
                    let label_min =
                        pos2(label_rect.left() + lead + padding.x, item.top() + padding.y);
                    labels.push((Rect::from_min_size(label_min, label.size()), label));
                    let value_min = pos2(label_rect.right() + padding.x, item.top() + padding.y);
                    labels.push((Rect::from_min_size(value_min, value.size()), value));
                }
            }
            y += height;
            if row_index + 1 < count {
                if self.bordered {
                    let line_y = ui.painter().round_to_pixel_center(y + 0.5);
                    ui.painter().hline(inner.x_range(), line_y, line);
                    y += 1.0;
                } else {
                    y += gap;
                }
            }
        }
        if self.bordered {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::from(theme.shape.radius),
                line,
                StrokeKind::Inside,
            );
        }
        // Each text as a label, so screen readers read the list.
        for (text_rect, galley) in labels {
            ui.place(text_rect, egui::Label::new(galley).selectable(false));
        }
        response
    }
}

/// Rounds the corners of `cell` that meet the corners of `outer`.
fn corners(cell: Rect, outer: Rect, radius: f32) -> CornerRadius {
    let near = |a: f32, b: f32| (a - b).abs() < 0.5;
    let r = |on: bool| if on { radius.round() as u8 } else { 0 };
    CornerRadius {
        nw: r(near(cell.left(), outer.left()) && near(cell.top(), outer.top())),
        ne: r(near(cell.right(), outer.right()) && near(cell.top(), outer.top())),
        sw: r(near(cell.left(), outer.left()) && near(cell.bottom(), outer.bottom())),
        se: r(near(cell.right(), outer.right()) && near(cell.bottom(), outer.bottom())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_wrap_to_a_new_row_when_they_do_not_fit() {
        let spans = [
            Some(1),
            Some(2),
            Some(1),
            Some(1),
            Some(1),
            Some(3),
            Some(1),
        ];
        let rows = group_rows(&spans, 3);
        assert_eq!(rows, vec![vec![0, 1], vec![2, 3, 4], vec![5], vec![6]]);
    }

    #[test]
    fn a_separator_takes_a_row_of_its_own() {
        let spans = [Some(1), None, Some(1)];
        assert_eq!(group_rows(&spans, 3), vec![vec![0], vec![1], vec![2]]);
    }

    #[test]
    fn a_short_row_shares_its_room_evenly() {
        assert_eq!(item_widths(300.0, &[1, 1, 1], 3), vec![100.0, 100.0, 100.0]);
        assert_eq!(item_widths(300.0, &[1, 1], 3), vec![150.0, 150.0]);
        assert_eq!(item_widths(300.0, &[2], 3), vec![300.0]);
        assert_eq!(item_widths(300.0, &[5], 3), vec![300.0]);
    }

    #[test]
    fn only_bordered_cells_are_padded() {
        assert_eq!(
            metrics(&Tokens::light(), Size::Medium, true),
            (vec2(8.0, 4.0), 0.0)
        );
        assert_eq!(
            metrics(&Tokens::light(), Size::Large, false),
            (egui::Vec2::ZERO, 8.0)
        );
    }

    #[test]
    fn the_list_spans_the_width_and_stacks_its_rows() {
        let mut sizes = Vec::new();
        crate::test_ui(|ui| {
            ui.set_width(600.0);
            let one = ui.add(DescriptionList::new().item("A", "1", 1));
            let two = ui.add(DescriptionList::new().item("A", "1", 3).item("B", "2", 3));
            sizes.push((one.rect, two.rect));
        });
        let (one, two) = sizes[0];
        assert_eq!(one.width(), 600.0);
        assert!(two.height() > one.height() * 1.5);
    }
}
