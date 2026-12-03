//! A [`TableStyle`] of an app's own: TonePush's library, which marks the
//! sort with a chevron after the title, washes a header cell under the
//! pointer, fills and outlines the tone playing and washes the hovered row
//! with a translucent colour.

use std::sync::{Arc, Mutex};

use egui::{Color32, CornerRadius, Event, Pos2, RawInput, Shape, Stroke, pos2};

use super::*;
use crate::ControlState;

const ACCENT_SOFT: Color32 = Color32::from_rgb(60, 44, 20);
const ACCENT_LINE: Color32 = Color32::from_rgb(214, 150, 50);
const SELECTED: Color32 = Color32::from_rgb(40, 40, 44);
const CHEVRON: Color32 = Color32::from_rgb(200, 200, 205);

/// TonePush's translucent wash under the pointer.
fn wash() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 24)
}

/// What the style was asked to paint.
#[derive(Default)]
struct Seen {
    rows: Vec<(usize, RowState, bool)>,
    headers: Vec<(String, Option<Rect>, ControlState, ColumnSort)>,
    edited: Vec<Rect>,
}

/// TonePush's table, as a style.
struct TonePush {
    seen: Arc<Mutex<Seen>>,
}

impl TableStyle for TonePush {
    fn paint_row(&self, row: &TableRowConfiguration<'_>) {
        self.seen
            .lock()
            .expect("not poisoned")
            .rows
            .push((row.row, row.state, row.fixed));
        let fill = if row.state.current {
            ACCENT_SOFT
        } else if row.state.selected {
            SELECTED
        } else if row.state.hovered {
            wash()
        } else {
            Color32::TRANSPARENT
        };
        row.paint_fill(fill);
        row.paint_divider(row.theme.table.row_border);
        if row.state.current {
            row.paint_outline(Stroke::new(1.0, ACCENT_LINE));
        }
    }

    fn paint_header(&self, header: &TableHeaderConfiguration<'_>) {
        self.seen.lock().expect("not poisoned").headers.push((
            header.key.to_owned(),
            header.title,
            header.state,
            header.sort,
        ));
        if header.state.hovered {
            header.painter().rect_filled(
                header.rect.shrink2(vec2(2.0, 4.0)),
                CornerRadius::same(6),
                wash(),
            );
        }
        header.paint_title(None);
        if let Some(title) = header.title
            && header.sort != ColumnSort::None
        {
            // A chevron 9 points after the title, up or down.
            let center = pos2(title.right() + 9.0, header.rect.center().y);
            let dy = if header.sort == ColumnSort::Ascending {
                -2.0
            } else {
                2.0
            };
            header.painter().add(Shape::line(
                vec![
                    center + vec2(-4.0, -dy),
                    center + vec2(0.0, dy),
                    center + vec2(4.0, -dy),
                ],
                Stroke::new(1.5, CHEVRON),
            ));
        }
    }

    fn paint_edited_cell(&self, painter: &egui::Painter, _theme: &Tokens, rect: Rect) {
        self.seen.lock().expect("not poisoned").edited.push(rect);
        painter.rect_stroke(
            rect.shrink(1.0),
            CornerRadius::same(4),
            Stroke::new(1.0, ACCENT_LINE),
            StrokeKind::Inside,
        );
    }

    // No line beside the fixed columns, and no resize handles.
    fn paint_fixed_divider(&self, _painter: &egui::Painter, _theme: &Tokens, _fixed: Rect) {}

    fn paint_resize_handle(
        &self,
        _painter: &egui::Painter,
        _theme: &Tokens,
        _rect: Rect,
        _state: ControlState,
    ) {
    }
}

/// Rows of tones, the second one playing.
struct Tones;

impl TableDelegate for Tones {
    fn row_count(&self) -> usize {
        6
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        cell.label(ui, "Tone");
    }

    fn is_current(&self, row: usize) -> bool {
        row == 1
    }
}

fn columns() -> [Column<'static>; 3] {
    [
        Column::new("number", "#").width(40.0).fixed(),
        Column::new("name", "Name").width(200.0).sortable(),
        Column::new("amp", "Amp").width(200.0).sortable().editable(),
    ]
}

/// Every shape painted, `Shape::Vec`s opened.
fn flatten(shapes: Vec<egui::epaint::ClippedShape>) -> Vec<Shape> {
    let mut stack: Vec<Shape> = shapes.into_iter().map(|clipped| clipped.shape).collect();
    let mut out = Vec::new();
    while let Some(shape) = stack.pop() {
        match shape {
            Shape::Vec(shapes) => stack.extend(shapes),
            shape => out.push(shape),
        }
    }
    out
}

/// Draws the tones in `look` a few frames with the pointer where `pointer`
/// puts it in the table's rect: the shapes of the last frame, and the
/// look's tokens.
fn draw(
    look: crate::Look,
    state: &mut TableState,
    pointer: impl Fn(Rect) -> Pos2,
) -> (Vec<Shape>, Arc<Tokens>) {
    let ctx = egui::Context::default();
    crate::set_look(&ctx, look);
    let columns = columns();
    let mut shapes = Vec::new();
    let mut table = Rect::NOTHING;
    for frame in 0..4 {
        let events = if frame == 0 {
            Vec::new()
        } else {
            vec![Event::PointerMoved(pointer(table))]
        };
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            events,
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            table = Table::new(state, &columns)
                .show(ui, &mut Tones)
                .response
                .rect;
        });
        output.textures_delta.clear();
        shapes = flatten(output.shapes);
    }
    (shapes, crate::tokens(&ctx))
}

/// Away from the table.
fn away(_: Rect) -> Pos2 {
    pos2(790.0, 590.0)
}

fn fills(shapes: &[Shape], color: Color32) -> Vec<Rect> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(rect) if rect.fill == color => Some(rect.rect),
            _ => None,
        })
        .collect()
}

fn strokes(shapes: &[Shape], color: Color32) -> Vec<Rect> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(rect) if rect.stroke.color == color && rect.stroke.width > 0.0 => {
                Some(rect.rect)
            }
            _ => None,
        })
        .collect()
}

/// The upright lines in the border or row line colour: the line beside
/// the fixed columns and the resize handles.
fn upright_lines(shapes: &[Shape], theme: &Tokens) -> usize {
    shapes
        .iter()
        .filter(|shape| match shape {
            Shape::LineSegment { stroke, points } => {
                points[0].x == points[1].x
                    && (stroke.color == theme.border || stroke.color == theme.table.row_border)
            }
            _ => false,
        })
        .count()
}

fn tonepush(seen: &Arc<Mutex<Seen>>) -> crate::Look {
    crate::Look::shadcn().replace(
        table_styles::Standard,
        TonePush {
            seen: Arc::clone(seen),
        },
    )
}

/// The style hears which row is current, and fills and outlines it across
/// the row, its fixed cell included; the other rows are not current.
#[test]
fn a_style_fills_and_outlines_the_current_row() {
    let seen = Arc::new(Mutex::new(Seen::default()));
    let mut state = TableState::default();
    let (shapes, _) = draw(tonepush(&seen), &mut state, away);
    let seen = seen.lock().expect("not poisoned");
    assert!(!seen.rows.is_empty());
    for (row, state, _) in &seen.rows {
        assert_eq!(state.current, *row == 1, "row {row}");
    }
    assert!(
        seen.rows.iter().any(|(row, _, fixed)| *row == 1 && *fixed),
        "the fixed cell of the current row is painted too"
    );
    let filled = fills(&shapes, ACCENT_SOFT);
    // Across the row, and again under its fixed cell.
    assert_eq!(filled.len(), 2, "{filled:?}");
    let outlined = strokes(&shapes, ACCENT_LINE);
    assert!(
        outlined
            .iter()
            .any(|rect| rect.width() >= filled[0].width().max(filled[1].width())),
        "an outline round the whole row: {outlined:?}"
    );
}

/// Under the pointer, the header cell takes the style's wash and a sorted
/// column's chevron sits 9 points after its title; an unsorted column
/// shows none, and the built-in arrows are not drawn.
#[test]
fn a_style_puts_the_sort_chevron_after_the_title_and_washes_the_header() {
    let seen = Arc::new(Mutex::new(Seen::default()));
    let mut state = TableState {
        sort: Some(TableSort {
            column: "name".to_owned(),
            sort: ColumnSort::Descending,
        }),
        ..TableState::default()
    };
    // Over the Name header: past the fixed column, inside the header.
    let (shapes, _) = draw(tonepush(&seen), &mut state, |table| {
        table.min + vec2(100.0, 12.0)
    });
    let seen = seen.lock().expect("not poisoned");
    let (_, title, header_state, sort) = seen
        .headers
        .iter()
        .rev()
        .find(|(key, ..)| key == "name")
        .expect("the name header was painted");
    assert!(header_state.hovered);
    assert!(header_state.selected, "it sorts the rows");
    assert_eq!(*sort, ColumnSort::Descending);
    let title = title.expect("the title is laid out");
    assert_eq!(fills(&shapes, wash()).len(), 1, "one header washed");
    let chevrons: Vec<f32> = shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Path(path) if path.stroke.color == egui::epaint::ColorMode::Solid(CHEVRON) => {
                Some(path.points[1].x)
            }
            _ => None,
        })
        .collect();
    assert_eq!(chevrons, vec![title.right() + 9.0]);
    let amp = seen
        .headers
        .iter()
        .rev()
        .find(|(key, ..)| key == "amp")
        .expect("the amp header was painted");
    assert!(!amp.2.hovered && amp.3 == ColumnSort::None);
}

/// A row under the pointer takes the style's translucent wash, not the
/// look's solid hover colour.
#[test]
fn a_style_washes_the_hovered_row() {
    let seen = Arc::new(Mutex::new(Seen::default()));
    let mut state = TableState::default();
    // The fourth row: under the 40-point header and three 36-point rows.
    let (shapes, theme) = draw(tonepush(&seen), &mut state, |table| {
        table.min + vec2(300.0, 40.0 + 36.0 * 3.5)
    });
    let hovered: Vec<usize> = seen
        .lock()
        .expect("not poisoned")
        .rows
        .iter()
        .filter(|(_, state, _)| state.hovered)
        .map(|(row, ..)| *row)
        .collect();
    assert!(
        !hovered.is_empty() && hovered.iter().all(|&row| row == 3),
        "{hovered:?}"
    );
    assert!(!fills(&shapes, wash()).is_empty());
    assert!(fills(&shapes, theme.table.hover).is_empty());
}

/// The marks a style turns off are not drawn: no line beside the fixed
/// columns, no resize handles. The cell being edited goes through the
/// style.
#[test]
fn a_style_restyles_or_drops_the_tables_marks() {
    let seen = Arc::new(Mutex::new(Seen::default()));
    let mut state = TableState {
        editing: Some((0, 2)),
        ..TableState::default()
    };
    let (shapes, theme) = draw(tonepush(&seen), &mut state, away);
    let lines = upright_lines(&shapes, &theme);
    assert_eq!(lines, 0, "no upright lines: neither divider nor handles");
    let seen = seen.lock().expect("not poisoned");
    // Once a frame, the same cell each time.
    assert_eq!(seen.edited.len(), 4);
    assert!(seen.edited.iter().all(|rect| *rect == seen.edited[0]));
    assert!(strokes(&shapes, ACCENT_LINE).contains(&seen.edited[0].shrink(1.0)));
}

/// Without a style of its own, the current row takes the built-in wash of
/// the primary colour, and a delegate that names no current row gets none.
#[test]
fn the_built_in_style_marks_the_current_row() {
    let mut state = TableState::default();
    let (shapes, theme) = draw(crate::Look::shadcn(), &mut state, away);
    let current = with_opacity(theme.primary.background, CURRENT_OPACITY);
    // Across the row, and again under its fixed cell.
    assert_eq!(fills(&shapes, current).len(), 2);
    // The fixed columns' line and three resize handles.
    assert_eq!(upright_lines(&shapes, &theme), 4);

    struct Plain;
    impl TableDelegate for Plain {
        fn row_count(&self) -> usize {
            3
        }
        fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
            cell.label(ui, "Row");
        }
    }
    assert!(!Plain.is_current(0));
}
