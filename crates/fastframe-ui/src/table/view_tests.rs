//! What a library with views of its own asks of a table, as Solco's
//! does: rows and padding of the view's own. Headless.

use egui::epaint::ClippedShape;
use egui::{Event, Pos2, RawInput};

use super::*;

/// A headless window that runs frames of a table.
struct Window {
    ctx: egui::Context,
    time: f64,
}

impl Window {
    fn new() -> Self {
        Self {
            ctx: egui::Context::default(),
            time: 0.0,
        }
    }

    /// One frame with `events`: what `add` returned, and the shapes.
    fn frame<R>(
        &mut self,
        events: Vec<Event>,
        mut add: impl FnMut(&mut Ui) -> R,
    ) -> (R, Vec<ClippedShape>) {
        self.time += 1.0 / 60.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            time: Some(self.time),
            events,
            ..RawInput::default()
        };
        let mut out = None;
        let mut output = self.ctx.run_ui(input, |ui| out = Some(add(ui)));
        output.textures_delta.clear();
        (out.expect("the frame ran"), output.shapes)
    }

    fn header_height(&self) -> f32 {
        crate::tokens(&self.ctx).shape.metrics.table.header_heights[Size::Medium]
    }
}

fn columns() -> [Column<'static>; 2] {
    [
        Column::new("title", "Title").width(160.0),
        Column::new("bpm", "BPM").width(80.0).text_right(),
    ]
}

/// A table's rows take the height it is given, and its cells the
/// padding, in place of the look's for its size.
#[test]
fn a_table_takes_a_row_height_and_padding_of_its_own() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let header = window.header_height();
    let mut cells = Vec::new();
    let mut rect = Rect::NOTHING;
    for _ in 0..2 {
        cells.clear();
        (rect, _) = window.frame(Vec::new(), |ui| {
            Table::new(&mut state, &columns)
                .row_height(24.0)
                .cell_padding(vec2(5.0, 3.0))
                .show_cells(ui, 4, |ui, cell| {
                    cells.push((cell.row, cell.column, ui.max_rect()));
                    cell.label(ui, "x");
                })
                .response
                .rect
        });
    }
    let rows_top = rect.top() + 1.0 + header;
    // Four rows of 24 under the header, within the border.
    assert_eq!(rect.height(), header + 4.0 * 24.0 + 2.0);
    for &(row, column, cell) in &cells {
        let left = rect.left() + 1.0 + if column == 0 { 0.0 } else { 160.0 };
        assert_eq!(cell.left(), left + 5.0, "{row} {column}");
        assert_eq!(cell.top(), rows_top + row as f32 * 24.0 + 3.0, "{row}");
        assert_eq!(cell.height(), 24.0 - 6.0, "{row}");
    }
    assert_eq!(cells.len(), 8);
}

/// Without them, the look's row height and padding for the table's size
/// stay.
#[test]
fn a_table_keeps_the_looks_row_height_and_padding_by_default() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let metrics = crate::tokens(&window.ctx).shape.metrics.table;
    let (row, padding) = (
        metrics.row_heights[Size::Small],
        metrics.cell_paddings[Size::Small],
    );
    let header = metrics.header_heights[Size::Small];
    let mut cells = Vec::new();
    let mut rect = Rect::NOTHING;
    for _ in 0..2 {
        cells.clear();
        (rect, _) = window.frame(Vec::new(), |ui| {
            Table::new(&mut state, &columns)
                .size(Size::Small)
                .show_cells(ui, 2, |ui, cell| {
                    cells.push((cell.row, ui.max_rect()));
                    cell.label(ui, "x");
                })
                .response
                .rect
        });
    }
    let rows_top = rect.top() + 1.0 + header;
    for &(index, cell) in &cells {
        assert_eq!(cell.top(), rows_top + index as f32 * row + padding.y);
        assert_eq!(cell.height(), row - 2.0 * padding.y);
    }
}
