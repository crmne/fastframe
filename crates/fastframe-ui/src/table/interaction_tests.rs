//! The table's drags, drops and delegate hooks, driven by pointer events
//! in a headless context.

use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, pos2};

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

    /// One frame with `events`; returns what `add` returned.
    fn frame<R>(&mut self, events: Vec<Event>, mut add: impl FnMut(&mut Ui) -> R) -> R {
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
        out.expect("the frame ran")
    }

    /// The header's and the rows' heights at the default size.
    fn heights(&self) -> (f32, f32) {
        let table = crate::tokens(&self.ctx).shape.metrics.table;
        (
            table.header_heights[Size::Medium],
            table.row_heights[Size::Medium],
        )
    }
}

fn moved(pos: Pos2) -> Event {
    Event::PointerMoved(pos)
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// Presses at `from`, drags through `through` and lets go at the last.
fn drag(window: &mut Window, from: Pos2, through: &[Pos2], mut add: impl FnMut(&mut Ui)) {
    window.frame(vec![moved(from), button(from, true)], &mut add);
    for &pos in through {
        window.frame(vec![moved(pos)], &mut add);
    }
    let end = *through.last().unwrap_or(&from);
    window.frame(vec![button(end, false)], &mut add);
}

fn three_columns() -> [Column<'static>; 3] {
    [
        Column::new("a", "A").width(100.0),
        Column::new("b", "B").width(100.0),
        Column::new("c", "C").width(100.0),
    ]
}

#[test]
fn dragging_a_header_moves_its_column() {
    let columns = three_columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, _) = window.heights();
    let show = |ui: &mut Ui, state: &mut TableState| {
        Table::new(state, &columns)
            .reorder_columns(true)
            .show_cells(ui, 3, |ui, cell| {
                cell.label(ui, "x");
            })
    };
    let rect = window.frame(Vec::new(), |ui| show(ui, &mut state).response.rect);
    let y = rect.top() + 1.0 + header / 2.0;
    let x = |at: f32| rect.left() + 1.0 + at;
    // A past the middle of C lands after it.
    drag(
        &mut window,
        pos2(x(50.0), y),
        &[pos2(x(120.0), y), pos2(x(260.0), y)],
        |ui| {
            show(ui, &mut state);
        },
    );
    assert_eq!(state.order, vec!["b", "c", "a"]);
    // The cells follow the new order.
    let mut drawn = Vec::new();
    window.frame(Vec::new(), |ui| {
        Table::new(&mut state, &columns).show_cells(ui, 1, |ui, cell| {
            drawn.push((ui.max_rect().left(), cell.key.to_owned()));
        });
    });
    drawn.sort_by(|a, b| a.0.total_cmp(&b.0));
    let keys: Vec<&str> = drawn.iter().map(|(_, key)| key.as_str()).collect();
    assert_eq!(keys, vec!["b", "c", "a"]);
}

#[test]
fn a_header_without_reordering_does_not_move() {
    let columns = three_columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, _) = window.heights();
    let rect = window.frame(Vec::new(), |ui| {
        Table::new(&mut state, &columns)
            .show_cells(ui, 3, |_, _| {})
            .response
            .rect
    });
    let y = rect.top() + 1.0 + header / 2.0;
    drag(
        &mut window,
        pos2(rect.left() + 50.0, y),
        &[pos2(rect.left() + 260.0, y)],
        |ui| {
            Table::new(&mut state, &columns).show_cells(ui, 3, |_, _| {});
        },
    );
    assert!(state.order.is_empty());
}

#[test]
fn a_narrow_table_leaves_out_the_columns_hidden_below_its_width() {
    let columns = [
        Column::new("title", "Title").width(120.0),
        Column::new("album", "Album").width(120.0).hide_below(600.0),
    ];
    let mut state = TableState::default();
    for (width, expected) in [(800.0, vec![0, 1]), (400.0, vec![0])] {
        let ctx = egui::Context::default();
        let mut drawn = BTreeSet::new();
        for _ in 0..2 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 600.0))),
                ..RawInput::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                Table::new(&mut state, &columns).show_cells(ui, 3, |ui, cell| {
                    drawn.insert(cell.column);
                    cell.label(ui, "x");
                });
            });
            output.textures_delta.clear();
        }
        assert_eq!(drawn.into_iter().collect::<Vec<_>>(), expected, "{width}");
    }
}

// Dragging rows out and dropping between them.

#[test]
fn a_row_drag_carries_the_selection_or_the_row_under_the_pointer() {
    let columns = three_columns();
    let mut state = TableState::default();
    let key_of = |row: usize| row as u64 * 10;
    state.selection.pick_from(3, Pick::Only, None, key_of);
    state.selection.pick_from(1, Pick::Toggle, Some(3), key_of);
    let mut window = Window::new();
    let (header, row) = window.heights();
    struct Rows;
    impl TableDelegate for Rows {
        fn row_count(&self) -> usize {
            6
        }
        fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
            cell.label(ui, format!("Row {}", cell.row));
        }
        fn row_key(&self, row: usize) -> u64 {
            row as u64 * 10
        }
    }
    let show = |ui: &mut Ui, state: &mut TableState| {
        Table::new(state, &columns)
            .multi_select(true)
            .drag_rows(true)
            .show(ui, &mut Rows)
            .response
    };
    let response = window.frame(Vec::new(), |ui| show(ui, &mut state));
    let row_y = |index: usize| response.rect.top() + 1.0 + header + (index as f32 + 0.5) * row;
    let x = response.rect.left() + 150.0;
    let mut payload = None;
    // A selected row takes the selection along, in the order shown.
    window.frame(
        vec![moved(pos2(x, row_y(1))), button(pos2(x, row_y(1)), true)],
        |ui| {
            show(ui, &mut state);
        },
    );
    for step in 1..4 {
        window.frame(vec![moved(pos2(x, row_y(1) + 15.0 * step as f32))], |ui| {
            show(ui, &mut state);
            payload = DragAndDrop::payload::<TableRows>(ui.ctx());
        });
    }
    let payload = payload.expect("the drag carries the rows");
    assert_eq!(payload.table, response.id);
    assert_eq!(payload.keys, vec![10, 30]);
    assert_eq!(payload.rows, vec![1, 3]);
    assert_eq!(payload.tag, 0);
    window.frame(vec![button(pos2(x, row_y(4)), false)], |ui| {
        show(ui, &mut state);
    });
    window.frame(Vec::new(), |ui| {
        show(ui, &mut state);
    });

    // Any other row goes alone, and the selection stays.
    let mut payload = None;
    window.frame(
        vec![moved(pos2(x, row_y(4))), button(pos2(x, row_y(4)), true)],
        |ui| {
            show(ui, &mut state);
        },
    );
    for step in 1..4 {
        window.frame(vec![moved(pos2(x, row_y(4) - 15.0 * step as f32))], |ui| {
            show(ui, &mut state);
            payload = DragAndDrop::payload::<TableRows>(ui.ctx());
        });
    }
    assert_eq!(payload.expect("the drag carries the row").keys, vec![40]);
    assert_eq!(state.selection.keys().collect::<Vec<_>>(), vec![10, 30]);
}

#[test]
fn a_drop_between_rows_reports_the_gap() {
    let columns = three_columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let show = |ui: &mut Ui, state: &mut TableState| {
        DragAndDrop::set_payload(ui.ctx(), "a song");
        Table::new(state, &columns)
            .drop_between_rows(true)
            .show_cells(ui, 8, |ui, cell| {
                cell.label(ui, "x");
            })
    };
    let rect = window.frame(Vec::new(), |ui| show(ui, &mut state).response.rect);
    // Just under the line between the second and third rows.
    let at = pos2(
        rect.left() + 150.0,
        rect.top() + 1.0 + header + 2.0 * row + 3.0,
    );
    let hovering = window.frame(vec![moved(at)], |ui| show(ui, &mut state));
    assert_eq!(hovering.dropped, None);
    window.frame(vec![button(at, true)], |ui| show(ui, &mut state));
    let dropped = window.frame(vec![button(at, false)], |ui| show(ui, &mut state));
    assert_eq!(dropped.dropped, Some(2));
}

#[test]
fn a_table_without_drops_ignores_them() {
    let columns = three_columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let show = |ui: &mut Ui, state: &mut TableState| {
        DragAndDrop::set_payload(ui.ctx(), "a song");
        Table::new(state, &columns).show_cells(ui, 8, |_, _| {})
    };
    let rect = window.frame(Vec::new(), |ui| show(ui, &mut state).response.rect);
    let at = rect.center();
    window.frame(vec![moved(at), button(at, true)], |ui| show(ui, &mut state));
    let out = window.frame(vec![button(at, false)], |ui| show(ui, &mut state));
    assert_eq!(out.dropped, None);
}

// The delegate's hooks.

/// Draws an icon in column `b`'s header and plain text elsewhere,
/// noting the rows it is told about.
#[derive(Default)]
struct Hooks {
    headers: Vec<String>,
    prefetched: Vec<crate::TablePrefetch>,
    /// How many cells were drawn when each prefetch came.
    prefetched_after: Vec<usize>,
    cells: Vec<usize>,
}

impl TableDelegate for Hooks {
    fn row_count(&self) -> usize {
        1000
    }
    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        self.cells.push(cell.row);
        cell.label(ui, "x");
    }
    fn header(&mut self, ui: &mut Ui, _column: usize, key: &str) -> bool {
        self.headers.push(key.to_owned());
        if key == "b" {
            ui.label("Custom");
            true
        } else {
            false
        }
    }
    fn prefetch(&mut self, rows: &crate::TablePrefetch) {
        self.prefetched_after.push(self.cells.len());
        self.prefetched.push(rows.clone());
    }
}

fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_delegate_can_draw_a_header_cell() {
    let columns = three_columns();
    let mut state = TableState::default();
    let ctx = egui::Context::default();
    let mut hooks = Hooks::default();
    let mut shapes = Vec::new();
    for _ in 0..2 {
        hooks.headers.clear();
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            Table::new(&mut state, &columns).show(ui, &mut hooks);
        });
        output.textures_delta.clear();
        shapes = output.shapes;
    }
    assert_eq!(hooks.headers, vec!["a", "b", "c"]);
    let texts = texts(&shapes);
    assert!(texts.iter().any(|text| text == "Custom"), "{texts:?}");
    assert!(texts.iter().any(|text| text == "A"), "{texts:?}");
    assert!(!texts.iter().any(|text| text == "B"), "{texts:?}");
}

#[test]
fn the_delegate_hears_of_the_rows_about_to_show() {
    let columns = three_columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let mut hooks = Hooks::default();
    window.frame(Vec::new(), |ui| {
        Table::new(&mut state, &columns)
            .max_height(header + 4.0 * row + 2.0)
            .show(ui, &mut hooks);
    });
    // Once, before any cell.
    assert_eq!(hooks.prefetched_after, vec![0]);
    let prefetch = hooks.prefetched[0].clone();
    let visible = prefetch.visible.clone();
    assert_eq!(visible.start, 0);
    assert!((4..=6).contains(&visible.end), "{prefetch:?}");
    assert!(hooks.cells.iter().all(|cell| visible.contains(cell)));
    // A screenful past each edge by default, cut at the first row.
    assert_eq!(prefetch.rows, 0..2 * visible.end, "{prefetch:?}");

    // Not while loading.
    let mut hooks = Hooks::default();
    window.frame(Vec::new(), |ui| {
        Table::new(&mut state, &columns)
            .loading(true)
            .show(ui, &mut hooks);
    });
    assert!(hooks.prefetched.is_empty());
}

/// The table keeps where it scrolled to however many widgets the app
/// draws above it: egui_table's scroll area takes its id from the
/// table's own, never from a count of the widgets before it, so a
/// changing count can't reset the scroll and replay the bars' fade.
#[test]
fn widgets_above_a_table_leave_its_scroll_alone() {
    let columns = three_columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let height = header + 4.0 * row + 2.0;
    let mut hooks = Hooks::default();
    for frame in 0..3 {
        window.frame(Vec::new(), |ui| {
            ui.label("above");
            let mut table = Table::new(&mut state, &columns)
                .max_height(height)
                .prefetch_rows(0);
            if frame == 0 {
                table = table.scroll_to_row(500, Some(Align::Min));
            }
            table.show(ui, &mut hooks);
        });
    }
    let settled = hooks.prefetched.last().cloned().expect("told of rows");
    let mut seen = vec![(1, settled.visible.clone())];
    for above in [1, 0, 3, 1, 5] {
        hooks.prefetched.clear();
        window.frame(Vec::new(), |ui| {
            for _ in 0..above {
                ui.label("above");
            }
            Table::new(&mut state, &columns)
                .max_height(height)
                .prefetch_rows(0)
                .show(ui, &mut hooks);
        });
        let prefetch = hooks.prefetched.last().cloned().expect("told of rows");
        seen.push((above, prefetch.visible));
    }
    assert!(
        seen.iter().all(|(_, visible)| *visible == seen[0].1),
        "widgets above, rows shown: {seen:?}"
    );
}

#[test]
fn the_delegate_hears_of_the_rows_past_each_edge_it_asked_for() {
    let columns = three_columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let height = header + 4.0 * row + 2.0;

    // Scrolled into the middle, `prefetch_rows` past both edges.
    let mut hooks = Hooks::default();
    for _ in 0..3 {
        hooks.prefetched.clear();
        window.frame(Vec::new(), |ui| {
            Table::new(&mut state, &columns)
                .max_height(height)
                .prefetch_rows(10)
                .scroll_to_row(500, Some(Align::Min))
                .show(ui, &mut hooks);
        });
    }
    let prefetch = hooks.prefetched.last().cloned().expect("told of rows");
    let visible = prefetch.visible.clone();
    assert!(visible.contains(&500), "{prefetch:?}");
    assert_eq!(
        prefetch.rows,
        visible.start - 10..visible.end + 10,
        "{prefetch:?}"
    );

    // Cut at the last row, and none past the edges when asked for none.
    hooks.prefetched.clear();
    window.frame(Vec::new(), |ui| {
        Table::new(&mut state, &columns)
            .max_height(height)
            .prefetch_rows(10)
            .scroll_to_row(999, Some(Align::Max))
            .show(ui, &mut hooks);
    });
    // Two frames on, as egui scrolls to a rect.
    for _ in 0..2 {
        hooks.prefetched.clear();
        window.frame(Vec::new(), |ui| {
            Table::new(&mut state, &columns)
                .max_height(height)
                .prefetch_rows(10)
                .show(ui, &mut hooks);
        });
    }
    let prefetch = hooks.prefetched.last().cloned().expect("told of rows");
    assert_eq!(prefetch.rows.end, 1000, "{prefetch:?}");
    assert_eq!(
        prefetch.rows.start,
        prefetch.visible.start - 10,
        "{prefetch:?}"
    );

    hooks.prefetched.clear();
    window.frame(Vec::new(), |ui| {
        Table::new(&mut state, &columns)
            .max_height(height)
            .prefetch_rows(0)
            .show(ui, &mut hooks);
    });
    let prefetch = hooks.prefetched.last().cloned().expect("told of rows");
    assert_eq!(prefetch.rows, prefetch.visible, "{prefetch:?}");
}
