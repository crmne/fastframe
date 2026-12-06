//! A list that lays out only the rows in view.

use std::ops::Range;

use egui::{Align, IdSalt, Rect, Ui, UiBuilder, Vec2, pos2, vec2};

use crate::Scrollable;

/// How tall a [`VirtualList`]'s rows are.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Heights {
    /// Every row is this tall.
    Fixed(f32),
    /// Rows are as tall as their content; unseen rows count as this tall
    /// until they have been laid out once.
    Measured(f32),
    /// Cells of this size in rows as wide as the list, this far apart.
    Grid(Vec2, f32),
}

/// A scrolling list that lays out only the rows in view, so it stays
/// quick with a hundred thousand of them.
///
/// Each row is laid out in a [`Ui`] of its own whose id comes from the
/// row's key, not its place, so a text field or a hover animation in a
/// row keeps its state when the rows above it change or the list is
/// re-sorted. Give rows a key with [`VirtualList::row_id`]; without one a
/// row's key is its index.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::VirtualList;
///
/// let names: Vec<String> = (0..100_000).map(|n| format!("Track {n}")).collect();
/// VirtualList::new(names.len())
///     .row_height(28.0)
///     .max_height(300.0)
///     .show(ui, |ui, index| {
///         ui.label(&names[index]);
///     });
/// # }
/// ```
#[must_use = "show it with `.show(ui, |ui, index| ...)`"]
pub struct VirtualList<'a> {
    count: usize,
    heights: Heights,
    overscan: usize,
    scroll_to: Option<(usize, Option<Align>)>,
    scrollable: Scrollable,
    row_id: Option<Box<dyn Fn(usize) -> IdSalt + 'a>>,
    salt: IdSalt,
}

impl<'a> std::fmt::Debug for VirtualList<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VirtualList").finish_non_exhaustive()
    }
}

/// What a [`VirtualList`] did this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct VirtualListResponse {
    /// The rows at least partly in view.
    pub visible: Range<usize>,
    /// The rows laid out: those in view and a neighbour or so either side.
    pub drawn: Range<usize>,
    /// Where on screen the visible part of the list is.
    pub inner_rect: Rect,
    /// How far the list is scrolled, in points.
    pub offset: f32,
    /// How tall all the rows are together.
    pub content_height: f32,
    /// About how many rows fill the view, for Page Up and Page Down.
    pub page_rows: usize,
}

impl<'a> VirtualList<'a> {
    /// A list of `count` rows, each 32 points tall.
    pub fn new(count: usize) -> Self {
        Self {
            count,
            heights: Heights::Fixed(32.0),
            overscan: 1,
            scroll_to: None,
            scrollable: Scrollable::vertical().auto_shrink([false, true]),
            row_id: None,
            salt: IdSalt::new("fastframe_virtual_list"),
        }
    }

    /// A grid of `count` cells of `cell` size, `gap` apart, as many to a row
    /// as fit the width, laid out a row at a time as a list's rows are.
    pub fn grid(count: usize, cell: Vec2, gap: f32) -> Self {
        Self {
            heights: Heights::Grid(cell, gap),
            ..Self::new(count)
        }
    }

    /// Every row is `height` points tall. The quickest kind of list.
    pub fn row_height(mut self, height: f32) -> Self {
        self.heights = Heights::Fixed(height.max(1.0));
        self
    }

    /// Rows are as tall as what they hold. A row not yet laid out counts
    /// as `estimate` points tall until it has been.
    pub fn measured(mut self, estimate: f32) -> Self {
        self.heights = Heights::Measured(estimate.max(1.0));
        self
    }

    /// How many rows to lay out beyond each edge of the view (one by
    /// default, so Tab can reach the row just out of sight and scroll it
    /// in).
    pub fn overscan(mut self, rows: usize) -> Self {
        self.overscan = rows;
        self
    }

    /// A stable key for each row, such as its track's id, so the widgets
    /// in a row keep their state when it moves.
    pub fn row_id<K: std::hash::Hash + std::fmt::Debug>(
        mut self,
        key: impl Fn(usize) -> K + 'a,
    ) -> Self {
        self.row_id = Some(Box::new(move |index| IdSalt::new(key(index))));
        self
    }

    /// Scrolls row `index` into view this frame: to its top, centre or
    /// bottom, or with `None` just far enough to show it, without an
    /// animation, as a step with the arrow keys does.
    pub fn scroll_to(mut self, index: usize, align: Option<Align>) -> Self {
        self.scroll_to = Some((index, align));
        self
    }

    /// A salt for the list's id, when several share a parent.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.salt = IdSalt::new(&salt);
        self.scrollable = self.scrollable.id_salt(salt);
        self
    }

    /// At most this tall, in points.
    pub fn max_height(mut self, height: f32) -> Self {
        self.scrollable = self.scrollable.max_height(height);
        self
    }

    /// Any other [`Scrollable`] option, such as its scrollbar mode.
    pub fn scrollable(mut self, configure: impl FnOnce(Scrollable) -> Scrollable) -> Self {
        self.scrollable = configure(self.scrollable);
        self
    }

    /// Lays out the rows in view, calling `row` for each with its index.
    pub fn show(self, ui: &mut Ui, mut row: impl FnMut(&mut Ui, usize)) -> VirtualListResponse {
        let Self {
            count,
            heights,
            overscan,
            scroll_to,
            scrollable,
            row_id,
            salt,
        } = self;
        let cache_id = ui.make_persistent_id(salt).with("fastframe_heights");
        let mut measured: Vec<f32> = match heights {
            Heights::Measured(_) => ui
                .data_mut(|data| data.remove_temp::<Vec<f32>>(cache_id))
                .filter(|cache| cache.len() == count)
                .unwrap_or_else(|| vec![f32::NAN; count]),
            _ => Vec::new(),
        };
        let mut drawn = 0..0;
        let mut visible = 0..0;
        let mut page_rows = 1;
        let mut content_height = 0.0;
        let output = scrollable.show_viewport(ui, |ui, viewport| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let width = ui.available_width();
            let (per_row, row_count, layout) = match heights {
                Heights::Grid(cell, gap) => {
                    let per_row = cells_per_row(width, cell.x, gap);
                    (
                        per_row,
                        count.div_ceil(per_row),
                        RowLayout::Fixed(cell.y + gap),
                    )
                }
                Heights::Fixed(height) => (1, count, RowLayout::Fixed(height)),
                Heights::Measured(estimate) => (
                    1,
                    count,
                    RowLayout::Prefix(prefix_sums(&measured, estimate)),
                ),
            };
            content_height = layout.top(row_count);
            visible = layout.rows_in(viewport.top(), viewport.bottom(), row_count);
            drawn = visible.start.saturating_sub(overscan)..(visible.end + overscan).min(row_count);
            page_rows = (viewport.height() / layout.average(row_count))
                .floor()
                .max(1.0) as usize;
            let origin = ui.max_rect().min;
            ui.set_min_size(vec2(width, content_height));

            if let Some((index, align)) = scroll_to {
                let row = (index / per_row).min(row_count.saturating_sub(1));
                if row_count > 0 {
                    let top = origin.y + layout.top(row);
                    let bottom = origin.y + layout.top(row + 1);
                    let rect =
                        Rect::from_min_max(pos2(origin.x, top), pos2(origin.x + width, bottom));
                    ui.scroll_to_rect_animation(rect, align, egui::style::ScrollAnimation::none());
                }
            }

            for line in drawn.clone() {
                let top = origin.y + layout.top(line);
                let height = layout.top(line + 1) - layout.top(line);
                match heights {
                    Heights::Grid(cell, gap) => {
                        let start = line * per_row;
                        for index in start..(start + per_row).min(count) {
                            let column = (index - start) as f32;
                            let rect = Rect::from_min_size(
                                pos2(origin.x + column * (cell.x + gap), top),
                                cell,
                            );
                            let key = row_id.as_ref().map_or(IdSalt::new(index), |key| key(index));
                            ui.scope_builder(UiBuilder::new().max_rect(rect).id_salt(key), |ui| {
                                row(ui, index)
                            });
                        }
                    }
                    _ => {
                        let rect = Rect::from_min_size(pos2(origin.x, top), vec2(width, height));
                        let key = row_id.as_ref().map_or(IdSalt::new(line), |key| key(line));
                        let builder = UiBuilder::new()
                            .max_rect(if matches!(heights, Heights::Measured(_)) {
                                Rect::from_min_size(rect.min, vec2(width, f32::INFINITY))
                            } else {
                                rect
                            })
                            .id_salt(key)
                            .layout(egui::Layout::top_down(Align::Min));
                        let inner = ui.scope_builder(builder, |ui| row(ui, line));
                        if let Heights::Measured(_) = heights {
                            let height = inner.response.rect.height().max(1.0);
                            if let Some(slot) = measured.get_mut(line)
                                && (slot.is_nan() || (*slot - height).abs() > 0.5)
                            {
                                *slot = height;
                                ui.ctx().request_repaint();
                            }
                        }
                    }
                }
            }
            if per_row > 1 {
                drawn = (drawn.start * per_row).min(count)..(drawn.end * per_row).min(count);
                visible = (visible.start * per_row).min(count)..(visible.end * per_row).min(count);
            }
        });
        if matches!(heights, Heights::Measured(_)) {
            ui.data_mut(|data| data.insert_temp(cache_id, measured));
        }
        VirtualListResponse {
            visible,
            drawn,
            inner_rect: output.inner_rect,
            offset: output.state.clamped_offset().y,
            content_height,
            page_rows,
        }
    }
}

/// How many cells `cell` wide fit in `width`, `gap` apart: at least one.
pub(crate) fn cells_per_row(width: f32, cell: f32, gap: f32) -> usize {
    (((width + gap) / (cell + gap).max(1.0)).floor() as usize).max(1)
}

/// The top of each row and the bottom of the last, from measured heights
/// (NaN for a row not laid out yet, which counts as `estimate`).
pub(crate) fn prefix_sums(heights: &[f32], estimate: f32) -> Vec<f32> {
    let mut tops = Vec::with_capacity(heights.len() + 1);
    let mut y = 0.0;
    tops.push(y);
    for height in heights {
        y += if height.is_nan() { estimate } else { *height };
        tops.push(y);
    }
    tops
}

/// Where rows sit, for either kind of height.
enum RowLayout {
    Fixed(f32),
    Prefix(Vec<f32>),
}

impl RowLayout {
    /// The top of row `row` (the bottom of the list for `row == count`).
    fn top(&self, row: usize) -> f32 {
        match self {
            Self::Fixed(height) => row as f32 * height,
            Self::Prefix(tops) => tops[row.min(tops.len() - 1)],
        }
    }

    /// The rows that overlap `top..bottom` of the content.
    fn rows_in(&self, top: f32, bottom: f32, count: usize) -> Range<usize> {
        match self {
            Self::Fixed(height) => fixed_rows_in(top, bottom, *height, count),
            Self::Prefix(tops) => measured_rows_in(tops, top, bottom),
        }
    }

    /// The average row height.
    fn average(&self, count: usize) -> f32 {
        match self {
            Self::Fixed(height) => *height,
            Self::Prefix(tops) => (tops[tops.len() - 1] / count.max(1) as f32).max(1.0),
        }
    }
}

/// The rows of `height` among `count` that overlap `top..bottom`.
pub(crate) fn fixed_rows_in(top: f32, bottom: f32, height: f32, count: usize) -> Range<usize> {
    let first = ((top / height).floor().max(0.0) as usize).min(count);
    let last = ((bottom / height).ceil().max(0.0) as usize).min(count);
    first..last.max(first)
}

/// The rows whose span in `tops` overlaps `top..bottom`.
pub(crate) fn measured_rows_in(tops: &[f32], top: f32, bottom: f32) -> Range<usize> {
    let count = tops.len().saturating_sub(1);
    // The first row whose bottom is below `top`.
    let first = tops[1..]
        .partition_point(|&row_bottom| row_bottom <= top)
        .min(count);
    // The first row whose top is at or below `bottom`.
    let last = tops[..count].partition_point(|&row_top| row_top < bottom);
    first..last.max(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_rows_cover_the_view() {
        assert_eq!(fixed_rows_in(0.0, 100.0, 32.0, 1000), 0..4);
        assert_eq!(fixed_rows_in(64.0, 100.0, 32.0, 1000), 2..4);
        assert_eq!(fixed_rows_in(0.0, 100.0, 32.0, 2), 0..2);
        assert_eq!(fixed_rows_in(500.0, 600.0, 32.0, 2), 2..2);
    }

    #[test]
    fn measured_rows_cover_the_view() {
        let tops = prefix_sums(&[10.0, f32::NAN, 30.0, 40.0], 20.0);
        assert_eq!(tops, vec![0.0, 10.0, 30.0, 60.0, 100.0]);
        assert_eq!(measured_rows_in(&tops, 0.0, 10.0), 0..1);
        assert_eq!(measured_rows_in(&tops, 15.0, 35.0), 1..3);
        assert_eq!(measured_rows_in(&tops, 60.0, 500.0), 3..4);
        assert_eq!(measured_rows_in(&tops, 500.0, 600.0), 4..4);
    }

    #[test]
    fn a_grid_fits_as_many_cells_as_the_width_allows() {
        assert_eq!(cells_per_row(500.0, 100.0, 10.0), 4);
        assert_eq!(cells_per_row(530.0, 100.0, 10.0), 4);
        assert_eq!(cells_per_row(540.0, 100.0, 10.0), 5);
        assert_eq!(cells_per_row(20.0, 100.0, 10.0), 1);
    }

    #[test]
    fn only_rows_in_view_are_laid_out() {
        let mut laid_out = Vec::new();
        crate::test_ui(|ui| {
            laid_out.clear();
            let response = VirtualList::new(100_000)
                .row_height(20.0)
                .max_height(100.0)
                .show(ui, |ui, index| {
                    laid_out.push(index);
                    ui.label(format!("Row {index}"));
                });
            assert_eq!(response.visible, 0..5);
            assert_eq!(response.content_height, 2_000_000.0);
        });
        // The five in view and one neighbour below.
        assert_eq!(laid_out, (0..6).collect::<Vec<_>>());
    }

    #[test]
    fn a_row_keeps_its_id_when_it_moves() {
        let mut ids = Vec::new();
        for order in [[7usize, 8], [8, 7]] {
            crate::test_ui(|ui| {
                VirtualList::new(2)
                    .row_id(|index| order[index])
                    .show(ui, |ui, index| {
                        if order[index] == 7 {
                            ids.push(ui.scope_id());
                        }
                    });
            });
        }
        assert_eq!(ids.len(), 2);
        assert_eq!(ids[0], ids[1]);
    }

    #[test]
    fn a_list_in_a_row_keeps_its_height() {
        let ctx = egui::Context::default();
        let mut height = 0.0;
        for _ in 0..2 {
            crate::input::test_frame(&ctx, egui::RawInput::default(), |ui| {
                // A wrapped row offers its children only a row's height.
                ui.horizontal_wrapped(|ui| {
                    height = VirtualList::new(1_000)
                        .max_height(200.0)
                        .show(ui, |ui, index| {
                            ui.label(format!("Row {index}"));
                        })
                        .inner_rect
                        .height();
                });
            });
        }
        assert!(height >= 199.0, "scrolls at its own height: {height}");
    }
}
