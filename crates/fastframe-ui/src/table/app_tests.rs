//! What Spotifast's playlist and TonePush's tones ask of a table: the
//! rows' own responses, the cell a click lands on, scrolling with the
//! page, drags and drops of the app's own, its sort cycle, and labels for
//! screen readers. Headless.

use std::sync::{Arc, Mutex};

use egui::epaint::ClippedShape;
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

    /// A click of `which` at `pos`, the pointer over it a frame before,
    /// as a person's is: what `add` returned on the click's frame.
    fn click<R>(
        &mut self,
        pos: Pos2,
        which: PointerButton,
        mut add: impl FnMut(&mut Ui) -> R,
    ) -> R {
        self.frame(vec![Event::PointerMoved(pos)], &mut add);
        self.frame(click_with(pos, which), &mut add).0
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

fn button(pos: Pos2, button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// A click of `which` at `pos`: moving there, pressing and letting go.
fn click_with(pos: Pos2, which: PointerButton) -> Vec<Event> {
    vec![
        Event::PointerMoved(pos),
        button(pos, which, true),
        button(pos, which, false),
    ]
}

fn click(pos: Pos2) -> Vec<Event> {
    click_with(pos, PointerButton::Primary)
}

fn columns() -> [Column<'static>; 3] {
    [
        Column::new("title", "Title").width(160.0),
        Column::new("artist", "Artist").width(120.0),
        Column::new("time", "Time").width(80.0).text_right(),
    ]
}

/// A delegate that keeps what the table told it.
#[derive(Default)]
struct Heard {
    rows: usize,
    /// Rows whose response said clicked, and hovered.
    clicked: Vec<usize>,
    hovered_rows: Vec<usize>,
    /// Cells told their row is hovered.
    hovered_cells: Vec<(usize, usize)>,
}

impl TableDelegate for Heard {
    fn row_count(&self) -> usize {
        self.rows
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        if cell.hovered {
            self.hovered_cells.push((cell.row, cell.column));
        }
        cell.label(ui, "x");
    }

    fn row_response(&mut self, row: usize, response: &Response) {
        if response.clicked() {
            self.clicked.push(row);
        }
        if response.hovered() {
            self.hovered_rows.push(row);
        }
    }
}

/// The delegate hears each row's own response, and a cell whether its
/// row is under the pointer, with no widget of the app's over the rows.
#[test]
fn the_delegate_hears_each_rows_response() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let mut heard = Heard {
        rows: 5,
        ..Heard::default()
    };
    let (shown, _) = window.frame(Vec::new(), |ui| {
        Table::new(&mut state, &columns).show(ui, &mut heard)
    });
    let rect = shown.response.rect;
    let at = |row_nr: f32, x: f32| {
        pos2(
            rect.left() + 1.0 + x,
            rect.top() + 1.0 + header + row * row_nr,
        )
    };

    // Over row 2: its response is hovered, and each of its cells hears it.
    window.frame(vec![Event::PointerMoved(at(2.5, 200.0))], |ui| {
        Table::new(&mut state, &columns).show(ui, &mut heard)
    });
    heard = Heard {
        rows: 5,
        ..Heard::default()
    };
    window.frame(Vec::new(), |ui| {
        Table::new(&mut state, &columns).show(ui, &mut heard)
    });
    assert_eq!(heard.hovered_rows, vec![2]);
    assert_eq!(heard.hovered_cells, vec![(2, 0), (2, 1), (2, 2)]);

    // A click on row 3 is heard on its response, as the table reports it.
    heard.clicked.clear();
    let (shown, _) = window.frame(click(at(3.5, 40.0)), |ui| {
        Table::new(&mut state, &columns).show(ui, &mut heard)
    });
    assert_eq!(heard.clicked, vec![3]);
    assert_eq!(shown.clicked, Some(3));
}

/// A click on a row names the cell it landed on, a right click and a
/// double click too, so an app can edit the cell clicked.
#[test]
fn a_click_on_a_row_names_its_column() {
    let columns = [
        Column::new("title", "Title").width(160.0).fixed(),
        Column::new("artist", "Artist").width(120.0),
        Column::new("time", "Time").width(80.0).text_right(),
    ];
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let mut show = |ui: &mut Ui| {
        Table::new(&mut state, &columns).show_cells(ui, 5, |ui, cell| {
            cell.label(ui, "x");
        })
    };
    let (shown, _) = window.frame(Vec::new(), &mut show);
    let rect = shown.response.rect;
    let y = rect.top() + 1.0 + header + row * 1.5;
    let x = |x: f32| pos2(rect.left() + 1.0 + x, y);

    let shown = window.click(x(40.0), PointerButton::Primary, &mut show);
    assert_eq!(shown.picked, Some((1, Pick::Only)));
    assert_eq!(shown.clicked_column, Some(0));
    window.time += 1.0;
    let shown = window.click(x(300.0), PointerButton::Primary, &mut show);
    assert_eq!(shown.clicked, Some(1));
    assert_eq!(shown.clicked_column, Some(2));
    window.time += 1.0;
    let shown = window.click(x(200.0), PointerButton::Secondary, &mut show);
    assert_eq!(shown.secondary_clicked, Some(1));
    assert_eq!(shown.clicked_column, Some(1));
    // A double click activates the row, in the column clicked.
    window.time += 1.0;
    window.click(x(200.0), PointerButton::Primary, &mut show);
    let shown = window.click(x(200.0), PointerButton::Primary, &mut show);
    assert_eq!(shown.activated, Some(1));
    assert_eq!(shown.clicked_column, Some(1));
    // Past the last column, the row is clicked in no column.
    window.time += 1.0;
    let shown = window.click(x(500.0), PointerButton::Primary, &mut show);
    assert_eq!(shown.clicked, Some(1));
    assert_eq!(shown.clicked_column, None);
    // Nothing clicked, no column.
    let (shown, _) = window.frame(Vec::new(), &mut show);
    assert_eq!(shown.clicked_column, None);
}

/// A page that scrolls, with a line above a table laid out at full
/// height: how far the page is scrolled after the frame, and where its
/// view starts.
fn on_a_page(ui: &mut Ui, add: impl FnOnce(&mut Ui)) -> (f32, f32) {
    let page = egui::ScrollArea::vertical().animated(false).show(ui, |ui| {
        ui.label("Above the table");
        add(ui);
    });
    (page.state.unclamped_offset().y, page.inner_rect.top())
}

/// A table whose rows all fit, laid out at full height on a page that
/// scrolls, scrolls the page to the row asked for: egui_table's own
/// scroll area, with nothing to scroll, would keep the request.
#[test]
fn a_full_height_table_scrolls_its_page_to_a_row() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (_, row) = window.heights();
    let mut table_top = 0.0;
    let mut frame = |window: &mut Window, ask: Option<usize>| {
        let ((offset, page_top), _) = window.frame(Vec::new(), |ui| {
            on_a_page(ui, |ui| {
                let mut table = Table::new(&mut state, &columns).max_height(f32::INFINITY);
                if let Some(row) = ask {
                    table = table.scroll_to_row(row, Some(Align::Min));
                }
                let shown = table.show_cells(ui, 100, |ui, cell| {
                    cell.label(ui, "x");
                });
                table_top = shown.response.rect.top();
            })
        });
        (offset, page_top)
    };
    frame(&mut window, None);
    assert_eq!(frame(&mut window, None).0, 0.0);
    frame(&mut window, Some(60));
    let (offset, page_top) = frame(&mut window, None);
    assert!(offset > 0.0, "the page did not scroll");
    // Row 60 at the page's top, the item spacing below it, as egui aligns
    // a rect there.
    let (header, _) = window.heights();
    let row_top = table_top + 1.0 + header + 60.0 * row;
    let spacing = window.ctx.global_style().spacing.item_spacing.y;
    assert!(
        (row_top - page_top - spacing).abs() < 1.0,
        "row 60 is at {row_top}, the page's view at {page_top}"
    );
}

/// Rows scrolled to the top show flush under the header, the first one
/// asked for right at its line, whatever the item spacing: egui's own
/// `scroll_to_rect` keeps a gap of the item spacing above a rect it
/// aligns, which egui_table's scrolling did.
#[test]
fn rows_scrolled_to_the_top_sit_flush_under_the_header() {
    for spacing in [0.0, 2.0, 6.0] {
        let columns = columns();
        let mut state = TableState::default();
        let mut window = Window::new();
        window
            .ctx
            .global_style_mut(|style| style.spacing.item_spacing.y = spacing);
        let (header, _) = window.heights();
        let padding = crate::tokens(&window.ctx).shape.metrics.table.cell_paddings[Size::Medium];
        let mut tops = Vec::new();
        let mut top = 0.0;
        for frame in 0..4 {
            tops.clear();
            window.frame(Vec::new(), |ui| {
                let mut table = Table::new(&mut state, &columns).max_height(300.0);
                if frame == 1 {
                    table = table.scroll_to_rows(28..=30, Some(Align::Min));
                }
                let shown = table.show_cells(ui, 100, |ui, cell| {
                    if cell.column == 0 {
                        tops.push((cell.row, ui.max_rect().top() - padding.y));
                    }
                    cell.label(ui, "x");
                });
                top = shown.response.rect.top();
            });
        }
        let row_28 = tops.iter().find(|(row, _)| *row == 28).map(|(_, top)| *top);
        assert_eq!(row_28, Some(top + 1.0 + header), "item spacing {spacing}");
    }
}

/// One arrow key's press.
fn down() -> Event {
    Event::Key {
        key: Key::ArrowDown,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// A frame of a full-height table of 100 rows on a page that scrolls,
/// `add` drawing it on each of the frame's passes: where each row's first
/// cell was drawn on the last, and the page's view.
fn page_of_rows(
    window: &mut Window,
    events: Vec<Event>,
    add: impl FnMut(&mut Ui, &mut Vec<(usize, Rect)>),
) -> (Vec<(usize, Rect)>, Rect) {
    page_of_rows_in(window, events, false, add)
}

/// [`page_of_rows`] on a page whose scrolling is `animated` or not.
fn page_of_rows_in(
    window: &mut Window,
    events: Vec<Event>,
    animated: bool,
    mut add: impl FnMut(&mut Ui, &mut Vec<(usize, Rect)>),
) -> (Vec<(usize, Rect)>, Rect) {
    let (out, _) = window.frame(events, |ui| {
        let mut drawn = Vec::new();
        let page = egui::ScrollArea::vertical()
            .animated(animated)
            .show(ui, |ui| {
                ui.label("Above the table");
                add(ui, &mut drawn);
            });
        (drawn, page.inner_rect)
    });
    out
}

/// Whether row `row` was drawn wholly inside the page's `view`.
fn shown_whole(drawn: &[(usize, Rect)], view: Rect, row: usize) -> bool {
    drawn.iter().any(|(at, rect)| {
        *at == row && view.top() <= rect.top() + 0.5 && rect.bottom() <= view.bottom() + 0.5
    })
}

/// An app that moves its own cursor with the keys it reads once a
/// full-height table has drawn scrolls the page to the row that frame
/// (`TableResponse::scroll_to_row`): each Down shows the next row whole
/// on the next frame, none skipped, past the first screenful.
#[test]
fn keys_read_after_a_full_height_table_scroll_its_page_in_step() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let mut cursor = 0;
    for step in 0..40 {
        let (drawn, view) = page_of_rows(&mut window, vec![down()], |ui, drawn| {
            let shown = Table::new(&mut state, &columns)
                .max_height(f32::INFINITY)
                .app_selection(true)
                .show_cells(ui, 100, |ui, cell| {
                    if cell.column == 0 {
                        drawn.push((cell.row, ui.max_rect()));
                    }
                    cell.label(ui, "x");
                });
            if ui.input_mut(|input| consume_plain_key(input, Key::ArrowDown)) {
                cursor += 1;
                shown.scroll_to_row(ui, cursor, None);
            }
        });
        assert_eq!(cursor, step + 1);
        assert!(
            shown_whole(&drawn, view, step),
            "row {step}, moved to the frame before, is not shown whole"
        );
    }
}

/// A full-height table that keeps its own selection scrolls its page to
/// the row each Down moves to, in the frame of the key: none skipped.
#[test]
fn the_tables_own_keys_scroll_its_page_in_step() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let table = |window: &mut Window, events, state: &mut TableState| {
        page_of_rows(window, events, |ui, drawn| {
            let shown = Table::new(&mut *state, &columns)
                .max_height(f32::INFINITY)
                .show_cells(ui, 100, |ui, cell| {
                    if cell.column == 0 {
                        drawn.push((cell.row, ui.max_rect()));
                    }
                    cell.label(ui, "x");
                });
            ui.memory_mut(|memory| memory.request_focus(shown.response.id));
        })
    };
    table(&mut window, Vec::new(), &mut state);
    state.selection.select(0);
    for step in 1..40 {
        let (drawn, view) = table(&mut window, vec![down()], &mut state);
        assert_eq!(state.selection.cursor(), Some(step as u64));
        if step > 1 {
            assert!(
                shown_whole(&drawn, view, step - 1),
                "row {}, moved to the frame before, is not shown whole",
                step - 1
            );
        }
    }
}

/// Where a table is, for [`rows_reached_by_keys`].
#[derive(Clone, Copy, Debug)]
enum Place {
    /// Scrolling its own rows.
    Own,
    /// Laid out at full height on a page that scrolls, at once or
    /// `animated`.
    Page { animated: bool },
}

/// An app that reads Down before it shows a table, as Spotifast does, and
/// asks the builder to scroll to the row it reaches
/// (`Table::scroll_to_row`), 30 times, with a bottom `inset` or none:
/// each press whose row did not show whole on the key's own frame.
fn rows_reached_by_keys(place: Place, inset: f32) -> Vec<String> {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let cursor = std::cell::Cell::new(0_usize);
    let mut frame = |window: &mut Window, events: Vec<Event>| {
        let mut draw = |ui: &mut Ui, drawn: &mut Vec<(usize, Rect)>| {
            // With an inset, narrower than its columns, so the bar along
            // the bottom can show and the rows stop short of it.
            if inset > 0.0 {
                ui.set_max_width(300.0);
            }
            // The app's keys, read before the table. A second pass of the
            // frame has no input, as Spotifast's has none.
            let pressed = ui.input(|input| input.key_pressed(Key::ArrowDown));
            if pressed {
                cursor.set(cursor.get() + 1);
            }
            let mut table = Table::new(&mut state, &columns)
                .app_selection(true)
                .scrollbar_inset(inset)
                .max_height(match place {
                    Place::Own => header + 5.5 * row + 2.0,
                    Place::Page { .. } => f32::INFINITY,
                });
            if pressed {
                table = table.scroll_to_row(cursor.get(), None);
            }
            let shown = table.show_cells(ui, 100, |ui, cell| {
                if cell.column == 0 {
                    drawn.push((cell.row, ui.max_rect()));
                }
                cell.label(ui, "x");
            });
            shown.response.rect
        };
        match place {
            Place::Page { animated } => page_of_rows_in(window, events, animated, |ui, drawn| {
                draw(ui, drawn);
            }),
            Place::Own => {
                let ((drawn, rect), _) = window.frame(events, |ui| {
                    let mut drawn = Vec::new();
                    let rect = draw(ui, &mut drawn);
                    (drawn, rect)
                });
                // The rows' room: under the header, above the inset,
                // inside the border.
                let view = Rect::from_x_y_ranges(
                    rect.x_range(),
                    rect.top() + 1.0 + header..=rect.bottom() - 1.0 - inset,
                );
                (drawn, view)
            }
        }
    };
    frame(&mut window, Vec::new());
    frame(&mut window, Vec::new());
    let mut cut = Vec::new();
    for press in 1..=30 {
        let (drawn, view) = frame(&mut window, vec![down()]);
        let cursor = cursor.get();
        assert_eq!(cursor, press);
        if !shown_whole(&drawn, view, cursor) {
            cut.push(format!(
                "{place:?}, inset {inset}, press {press}: row {cursor} at {:?} in {view:?}",
                drawn
                    .iter()
                    .find(|(at, _)| *at == cursor)
                    .map(|(_, rect)| rect)
            ));
        }
    }
    cut
}

/// Spotifast reads Down before it shows its song table and asks the
/// builder to scroll to the row it reaches: on a page that scrolls, the
/// row shows whole on the key's own frame, with no inset and with one
/// along the bottom. The table used to pass the scroll on to the page as
/// its rows ended, which the page took on the next frame; it now draws the
/// frame again, once the page has scrolled.
#[test]
fn a_row_asked_for_before_a_page_table_shows_whole_on_the_keys_frame() {
    let cut: Vec<_> = [0.0, 12.0]
        .into_iter()
        .flat_map(|inset| rows_reached_by_keys(Place::Page { animated: false }, inset))
        .collect();
    assert!(cut.is_empty(), "{}", cut.join("\n"));
}

/// The same in a table that scrolls its own rows, and on a page whose
/// scrolling is animated (egui's default): egui's scroll area lays its
/// content out before it lands a scroll asked for on the frame before,
/// even one asked for with no animation, so a second pass of the frame
/// still draws the rows where they were. Passes with egui changed to land
/// a scroll whose time is up before it lays the content out.
#[test]
#[ignore = "needs egui's scroll area to land a finished scroll before laying out"]
fn a_row_asked_for_before_the_table_shows_whole_on_the_keys_frame() {
    let cut: Vec<_> = [
        (Place::Own, 0.0),
        (Place::Own, 12.0),
        (Place::Page { animated: true }, 0.0),
    ]
    .into_iter()
    .flat_map(|(place, inset)| rows_reached_by_keys(place, inset))
    .collect();
    assert!(cut.is_empty(), "{}", cut.join("\n"));
}

/// A delegate that moves the focus through its rows' own responses, as
/// Spotifast's song list does.
#[derive(Default)]
struct Focusing {
    /// The row to focus once it is built.
    pending: Option<usize>,
    /// The rows built this frame, and their responses.
    responses: Vec<(usize, Response)>,
    /// Where each row's first cell was drawn.
    drawn: Vec<(usize, Rect)>,
}

impl TableDelegate for Focusing {
    fn row_count(&self) -> usize {
        40
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        if cell.column == 0 {
            self.drawn.push((cell.row, ui.max_rect()));
        }
        cell.label(ui, "x");
    }

    fn row_response(&mut self, row: usize, response: &Response) {
        if self.pending == Some(row) {
            response.request_focus();
            self.pending = None;
        }
        self.responses.push((row, response.clone()));
    }
}

/// Spotifast's song list: 40 rows 56 points tall on a page 240 points
/// tall, the app moving the focus with Down itself. A row already built
/// takes the focus and the page scrolls to its response's rect; a row past
/// those built is scrolled to (`TableResponse::scroll_to_row`) and focused
/// once it is. After every press, not only the last, the focused row shows
/// whole: a row the page cut off at its edge answered a rect of the part
/// that showed, 4 points of it, and the page, finding that in view, left
/// the row there.
#[test]
fn every_down_shows_the_row_the_app_focuses_whole() {
    for inset in [0.0, 12.0] {
        every_down_shows_the_focused_row_whole(inset);
    }
}

/// [`every_down_shows_the_row_the_app_focuses_whole`], with the rows
/// inset by `inset` from the bottom.
fn every_down_shows_the_focused_row_whole(inset: f32) {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let mut rows = Focusing {
        pending: Some(0),
        ..Focusing::default()
    };
    let mut frame = |window: &mut Window, events: Vec<Event>, rows: &mut Focusing| {
        let (view, _) = window.frame(events, |ui| {
            rows.responses.clear();
            rows.drawn.clear();
            egui::ScrollArea::vertical()
                .animated(false)
                .max_height(240.0)
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.label("Above the table");
                    let shown = Table::new(&mut state, &columns)
                        .max_height(f32::INFINITY)
                        .row_height(56.0)
                        .scrollbar_inset(inset)
                        .app_selection(true)
                        .show(ui, rows);
                    let current = rows
                        .responses
                        .iter()
                        .position(|(_, response)| response.has_focus());
                    if let Some(current) = current
                        && ui.input_mut(|input| consume_plain_key(input, Key::ArrowDown))
                    {
                        // Not egui's own move to the widget below.
                        ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
                        if let Some((_, next)) = rows.responses.get(current + 1) {
                            next.request_focus();
                            ui.scroll_to_rect(next.rect, None);
                        } else {
                            let next = rows.responses[current].0 + 1;
                            rows.pending = Some(next);
                            shown.scroll_to_row(ui, next, None);
                        }
                    }
                })
                .inner_rect
        });
        let focused = rows
            .responses
            .iter()
            .find(|(_, response)| response.has_focus())
            .map(|(row, _)| *row);
        (focused, view)
    };
    frame(&mut window, Vec::new(), &mut rows);
    frame(&mut window, Vec::new(), &mut rows);
    for press in 1..=30 {
        frame(&mut window, vec![down()], &mut rows);
        let (focused, view) = frame(&mut window, Vec::new(), &mut rows);
        assert_eq!(focused, Some(press), "inset {inset}, press {press}");
        assert!(
            shown_whole(&rows.drawn, view, press),
            "inset {inset}, press {press}: row {press} shows {:?} of the view {view:?}",
            rows.drawn.iter().find(|(row, _)| *row == press)
        );
    }
}

/// A drag held near the bottom of a full-height table's part of the page
/// scrolls the page, not the table.
#[test]
fn a_drop_near_the_edge_scrolls_the_page_of_a_full_height_table() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let mut frame = |window: &mut Window, events: Vec<Event>| {
        window
            .frame(events, |ui| {
                DragAndDrop::set_payload(ui.ctx(), "a song");
                on_a_page(ui, |ui| {
                    let _ = Table::new(&mut state, &columns)
                        .max_height(f32::INFINITY)
                        .drop_between_rows(true)
                        .show_cells(ui, 100, |ui, cell| {
                            cell.label(ui, "x");
                        });
                })
            })
            .0
            .0
    };
    frame(&mut window, Vec::new());
    let near_bottom = pos2(200.0, 595.0);
    let mut offset = 0.0;
    for _ in 0..10 {
        offset = frame(&mut window, vec![Event::PointerMoved(near_bottom)]);
    }
    assert!(offset > 0.0, "the page did not scroll: {offset}");
}

/// A style that keeps what the table told it about its rows and its
/// viewport.
#[derive(Clone, Default)]
struct Viewed(Arc<Mutex<Viewing>>);

#[derive(Default)]
struct Viewing {
    viewport: Option<(Rect, Vec2, egui::Rangef, egui::Rangef, f32)>,
    rows: Vec<(usize, f32, f32)>,
}

impl TableStyle for Viewed {
    fn paint_row(&self, row: &TableRowConfiguration<'_>) {
        if !row.fixed {
            let mut viewing = self.0.lock().expect("not poisoned");
            viewing
                .rows
                .push((row.row, row.scroll_x, row.columns_right));
        }
    }

    fn paint_header(&self, header: &TableHeaderConfiguration<'_>) {
        header.paint_title(None);
    }

    fn paint_viewport(&self, viewport: &TableViewport<'_>) {
        let mut viewing = self.0.lock().expect("not poisoned");
        viewing.viewport = Some((
            viewport.rect,
            viewport.offset,
            viewport.columns,
            viewport.rows,
            viewport.fixed_right,
        ));
    }
}

/// The style hears the viewport after the rows (where they show, how far
/// they are scrolled, where the columns and rows run), and each row how
/// far it is scrolled sideways and where the columns end; so does the
/// delegate's overlay.
#[test]
fn the_style_hears_the_viewport_and_the_rows_their_columns_edge() {
    let columns = [
        Column::new("title", "Title").width(160.0).fixed(),
        Column::new("artist", "Artist").width(500.0),
        Column::new("time", "Time").width(400.0),
    ];
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let style = Viewed::default();
    let mut overlays = Vec::new();
    struct Overlaid<'a>(&'a mut Vec<(usize, f32, f32)>);
    impl TableDelegate for Overlaid<'_> {
        fn row_count(&self) -> usize {
            40
        }
        fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
            cell.label(ui, "x");
        }
        fn row_overlay(&mut self, row: &TableRowOverlay<'_>) {
            self.0.push((row.row, row.scroll_x, row.columns_right));
        }
    }
    let mut show = |ui: &mut Ui, overlays: &mut Vec<(usize, f32, f32)>| {
        Table::new(&mut state, &columns)
            .style(&style)
            .max_height(300.0)
            .show(ui, &mut Overlaid(overlays))
    };
    let (shown, _) = window.frame(Vec::new(), |ui| show(ui, &mut overlays));
    let rect = shown.response.rect;
    // Scrolled down and sideways with the wheel, over the rows.
    let over = pos2(rect.left() + 400.0, rect.top() + 150.0);
    let wheel = |delta: Vec2| Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    };
    window.frame(
        vec![Event::PointerMoved(over), wheel(vec2(-100.0, -90.0))],
        |ui| show(ui, &mut overlays),
    );
    style.0.lock().expect("not poisoned").rows.clear();
    overlays.clear();
    window.frame(Vec::new(), |ui| show(ui, &mut overlays));
    let viewing = style.0.lock().expect("not poisoned");
    let (view, offset, across, down, fixed_right) =
        viewing.viewport.expect("the style heard the viewport");
    let inner = rect.shrink(1.0);
    assert_eq!(view.min, pos2(inner.left(), inner.top() + header));
    assert_eq!(view.max, inner.max);
    assert!(offset.x > 0.0 && offset.y > 0.0, "{offset:?}");
    assert_eq!(across.min, inner.left());
    assert_eq!(across.max, inner.left() + 1060.0 - offset.x);
    assert_eq!(down.min, inner.top() + header - offset.y);
    assert_eq!(down.max, down.min + 40.0 * row);
    assert_eq!(fixed_right, inner.left() + 160.0);
    assert!(!viewing.rows.is_empty());
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    for &(_, scroll_x, right) in viewing.rows.iter().chain(&overlays) {
        assert!(near(scroll_x, offset.x), "{scroll_x} against {}", offset.x);
        assert!(near(right, across.max), "{right} against {}", across.max);
    }
    assert!(!overlays.is_empty());
}

/// The gradients a frame drew: egui's fades are meshes.
fn meshes(shapes: &[ClippedShape]) -> usize {
    shapes
        .iter()
        .filter(|clipped| matches!(clipped.shape, egui::Shape::Mesh(_)))
        .count()
}

/// The built-in look fades the rows at the edges they scroll past when
/// egui's scroll style asks for fades, and not otherwise.
#[test]
fn the_built_in_look_fades_the_edges_the_rows_scroll_past() {
    for strength in [0.0, 0.5] {
        let columns = columns();
        let mut state = TableState::default();
        let mut window = Window::new();
        window.ctx.global_style_mut(|style| {
            style.spacing.scroll.fade = egui::style::ScrollFadeStyle {
                strength,
                size: 20.0,
            };
        });
        let mut show = |ui: &mut Ui, at: Option<usize>| {
            let mut table = Table::new(&mut state, &columns).max_height(300.0);
            if let Some(row) = at {
                table = table.scroll_to_row(row, Some(Align::Min));
            }
            table.show_cells(ui, 40, |ui, cell| {
                cell.label(ui, "x");
            })
        };
        window.frame(Vec::new(), |ui| show(ui, None));
        // At the top: only the bottom edge has more.
        let (_, shapes) = window.frame(Vec::new(), |ui| show(ui, None));
        let at_top = meshes(&shapes);
        window.frame(Vec::new(), |ui| show(ui, Some(20)));
        window.frame(Vec::new(), |ui| show(ui, None));
        // In the middle: both.
        let (_, shapes) = window.frame(Vec::new(), |ui| show(ui, None));
        let in_middle = meshes(&shapes);
        if strength > 0.0 {
            assert_eq!((at_top, in_middle), (1, 2));
        } else {
            assert_eq!((at_top, in_middle), (0, 0));
        }
    }
}

/// A style that keeps where the rows' painter stops on the right.
#[derive(Clone, Default)]
struct RowsEdge(Arc<Mutex<f32>>);

impl TableStyle for RowsEdge {
    fn paint_row(&self, row: &TableRowConfiguration<'_>) {
        *self.0.lock().expect("not poisoned") = row.painter().clip_rect().right();
    }

    fn paint_header(&self, header: &TableHeaderConfiguration<'_>) {
        header.paint_title(None);
    }
}

/// A table sets the room its columns leave for a scrollbar at rest, and
/// how far short of the bar its rows stop.
#[test]
fn a_table_sets_its_scrollbars_gap_and_the_rows_inset() {
    let columns = [Column::new("title", "Title").width(100.0).fill()];
    let mut window = Window::new();
    // How far short of the table's inside the cell's room and the rows
    // stop.
    let measure = |window: &mut Window, rows: usize, gap: Option<f32>, inset: Option<f32>| {
        let mut state = TableState::default();
        let style = RowsEdge::default();
        let mut cell = 0.0;
        let mut right = 0.0;
        for _ in 0..2 {
            window.frame(Vec::new(), |ui| {
                let mut table = Table::new(&mut state, &columns)
                    .style(&style)
                    .max_height(300.0)
                    .scrollbar_mode(ScrollbarMode::Always);
                if let Some(gap) = gap {
                    table = table.scrollbar_gap(gap);
                }
                if let Some(inset) = inset {
                    table = table.scrollbar_inset(inset);
                }
                let shown = table.show_cells(ui, rows, |ui, _| {
                    cell = ui.max_rect().right();
                });
                right = shown.response.rect.right() - 1.0;
            });
        }
        let rows_right = *style.0.lock().expect("not poisoned");
        ((right - cell).round(), (right - rows_right).round())
    };
    let padding = crate::tokens(&window.ctx).shape.metrics.table.cell_paddings[Size::Medium].x;
    // Overflowing rows: the track's 16 points by default, the rows right
    // up to the edge.
    assert_eq!(measure(&mut window, 40, None, None), (16.0 + padding, 0.0));
    assert_eq!(
        measure(&mut window, 40, Some(10.0), Some(4.0)),
        (10.0 + padding, 4.0)
    );
    // Rows that fit leave no gap and no inset: there is no bar.
    assert_eq!(
        measure(&mut window, 3, Some(10.0), Some(4.0)),
        (padding, 0.0)
    );
}

/// A table whose columns overflow grows by its bottom inset while its
/// rows fit, as egui's scroll areas grow by their bars' room, so no row
/// is cut or faded; at its height, the rows scroll as much further, so
/// the last one shows whole at the end.
#[test]
fn a_table_grows_by_its_bottom_inset_while_its_rows_fit() {
    let columns = [
        Column::new("title", "Title").width(160.0).fixed(),
        Column::new("artist", "Artist").width(500.0),
        Column::new("time", "Time").width(400.0),
    ];
    let mut window = Window::new();
    window.ctx.global_style_mut(|style| {
        style.spacing.scroll.fade = egui::style::ScrollFadeStyle {
            strength: 0.5,
            size: 20.0,
        };
    });
    let (header, row) = window.heights();
    let fits = header + 3.0 * row + 2.0;
    // The table's height, where the rows show and run, and the fades the
    // built-in look draws, a few frames in, scrolled to the last row.
    let mut measure = |inset: f32, max_height: f32| {
        let mut state = TableState::default();
        let style = Viewed::default();
        let mut show = |ui: &mut Ui, style: Option<&Viewed>| {
            let mut table = Table::new(&mut state, &columns)
                .max_height(max_height)
                .scrollbar_inset(inset)
                .scroll_to_row(2, Some(Align::Max));
            if let Some(style) = style {
                table = table.style(style);
            }
            table
                .show_cells(ui, 3, |ui, cell| {
                    cell.label(ui, "x");
                })
                .response
                .rect
                .height()
        };
        for _ in 0..2 {
            window.frame(Vec::new(), |ui| show(ui, Some(&style)));
        }
        let (height, _) = window.frame(Vec::new(), |ui| show(ui, Some(&style)));
        let (view, _, _, rows, _) = style
            .0
            .lock()
            .expect("not poisoned")
            .viewport
            .expect("the style heard the viewport");
        let (_, shapes) = window.frame(Vec::new(), |ui| show(ui, None));
        (height, view.bottom() - rows.max, meshes(&shapes))
    };
    // No inset: as tall as the rows, the right edge faded.
    assert_eq!(measure(0.0, 300.0), (fits, 0.0, 1));
    // An inset: taller by it, the last row whole above it and unfaded.
    assert_eq!(measure(4.0, 300.0), (fits + 4.0, 0.0, 1));
    // At its height, the rows scroll by what the inset takes, and the
    // last row shows whole once they have.
    let (height, past, _) = measure(4.0, fits + 2.0);
    assert_eq!((height, past), (fits + 2.0, 0.0));
}

/// The room a table grows by for its bottom inset stays blank below the
/// last row, which keeps the height of the others, fixed cells and
/// scrolling ones alike.
#[test]
fn the_bottom_inset_goes_under_the_last_row_not_into_it() {
    let columns = [
        Column::new("title", "Title").width(160.0).fixed(),
        Column::new("artist", "Artist").width(500.0),
        Column::new("time", "Time").width(400.0),
    ];
    let mut window = Window::new();
    let (_, row) = window.heights();
    let mut state = TableState::default();
    // Each row's room, in the fixed and in a scrolling column, and the
    // table's inside.
    let mut show = |ui: &mut Ui| {
        let mut cells = Vec::new();
        let shown = Table::new(&mut state, &columns)
            .scrollbar_inset(6.0)
            .cell_padding(Vec2::ZERO)
            .show_cells(ui, 3, |ui, cell| {
                cells.push((cell.row, cell.column, ui.max_rect().y_range()));
                cell.label(ui, "x");
            });
        (cells, shown.response.rect.shrink(1.0))
    };
    window.frame(Vec::new(), &mut show);
    let ((cells, inner), _) = window.frame(Vec::new(), &mut show);
    for column in [0, 1] {
        let last = cells
            .iter()
            .find(|&&(at, col, _)| at == 2 && col == column)
            .map(|&(_, _, range)| range)
            .expect("the last row's cell was drawn");
        assert_eq!(last.max - last.min, row, "column {column}");
        assert_eq!(inner.bottom() - last.max, 6.0, "column {column}");
    }
}

/// The horizontal bar runs only under the columns that scroll, as
/// egui_table's did: the fixed columns' cells run on into the bottom
/// inset, and the fades up and down leave them whole, unless every column
/// is fixed.
#[test]
fn the_fixed_columns_run_past_the_bottom_inset_and_its_fades() {
    let mut window = Window::new();
    window.ctx.global_style_mut(|style| {
        style.spacing.scroll.fade = egui::style::ScrollFadeStyle {
            strength: 0.5,
            size: 20.0,
        };
    });
    // Where the fixed and the other cells stop at the bottom, where the
    // table's inside ends, and the left edges of the fades up and down.
    let mut measure = |columns: &[Column<'_>]| {
        let mut state = TableState::default();
        let mut show = |ui: &mut Ui, at: Option<usize>| {
            let mut bottoms = (f32::MIN, f32::MIN);
            let mut table = Table::new(&mut state, columns)
                .max_height(300.0)
                .scrollbar_inset(4.0);
            if let Some(row) = at {
                table = table.scroll_to_row(row, Some(Align::Min));
            }
            let shown = table.show_cells(ui, 40, |ui, cell| {
                let bottom = ui.clip_rect().bottom();
                if cell.column == 0 {
                    bottoms.0 = bottoms.0.max(bottom);
                } else {
                    bottoms.1 = bottoms.1.max(bottom);
                }
                cell.label(ui, "x");
            });
            (bottoms, shown.response.rect.shrink(1.0))
        };
        window.frame(Vec::new(), |ui| show(ui, Some(20)));
        window.frame(Vec::new(), |ui| show(ui, None));
        let (((fixed, other), inner), shapes) = window.frame(Vec::new(), |ui| show(ui, None));
        let mut lefts: Vec<f32> = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Mesh(mesh) => Some(mesh.calc_bounds()),
                _ => None,
            })
            .filter(|bounds| (bounds.height() - 20.0).abs() < 0.01)
            .map(|bounds| bounds.left() - inner.left())
            .collect();
        lefts.sort_by(f32::total_cmp);
        (inner.bottom() - fixed, inner.bottom() - other, lefts)
    };
    let columns = [
        Column::new("title", "Title").width(160.0).fixed(),
        Column::new("artist", "Artist").width(500.0),
        Column::new("time", "Time").width(400.0),
    ];
    // Scrolled halfway: the fixed cells to the bottom, the others 4 short
    // of it, and both fades from the fixed column's edge.
    assert_eq!(measure(&columns), (0.0, 4.0, vec![160.0, 160.0]));
    // Every column fixed: nothing scrolls sideways, and the fades run
    // across the whole table.
    let fixed = [
        Column::new("title", "Title").width(160.0).fixed(),
        Column::new("artist", "Artist").width(300.0).fixed(),
    ];
    let (_, _, lefts) = measure(&fixed);
    assert_eq!(lefts, vec![0.0, 0.0]);
}

/// A tone of the app's own, which its drops take.
#[derive(Debug, PartialEq, Eq)]
struct Tone(u64);

/// Rows that drag as the app's own payload and ghost, and take drops of
/// it only below the first row.
#[derive(Default)]
struct Tones {
    ghosts: usize,
}

impl TableDelegate for Tones {
    fn row_count(&self) -> usize {
        6
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        cell.label(ui, "x");
    }

    fn row_drag_payload(&mut self, ctx: &egui::Context, rows: &TableRows) -> bool {
        DragAndDrop::set_payload(ctx, Tone(rows.keys[0]));
        true
    }

    fn row_drag_ghost(&mut self, ui: &mut Ui, rows: &TableRows) -> bool {
        self.ghosts += 1;
        ui.label(format!("Tone {}", rows.keys[0]));
        true
    }

    fn accepts_drop(&self, ctx: &egui::Context, row: usize) -> bool {
        DragAndDrop::has_payload_of_type::<Tone>(ctx) && row > 0
    }
}

/// An app carries its own payload and draws its own ghost in a drag of
/// rows, and takes drops of it where it says.
#[test]
fn a_row_drag_carries_the_apps_payload_and_ghost() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let mut tones = Tones::default();
    let carried = std::cell::Cell::new(None);
    let mut show = |ui: &mut Ui, tones: &mut Tones| {
        let shown = Table::new(&mut state, &columns)
            .drag_rows(true)
            .drop_between_rows(true)
            .show(ui, tones);
        if DragAndDrop::has_any_payload(ui.ctx()) {
            carried.set(Some((
                DragAndDrop::payload::<Tone>(ui.ctx()).map(|tone| tone.0),
                DragAndDrop::has_payload_of_type::<TableRows>(ui.ctx()),
            )));
        }
        shown
    };
    let (shown, _) = window.frame(Vec::new(), |ui| show(ui, &mut tones));
    let rect = shown.response.rect;
    let at = |rows: f32| pos2(rect.left() + 60.0, rect.top() + 1.0 + header + rows * row);
    window.frame(
        vec![
            Event::PointerMoved(at(2.5)),
            button(at(2.5), PointerButton::Primary, true),
        ],
        |ui| show(ui, &mut tones),
    );
    for step in 1..4 {
        let to = at(2.5 + step as f32 * 0.5);
        window.frame(vec![Event::PointerMoved(to)], |ui| show(ui, &mut tones));
    }
    assert_eq!(
        carried.get(),
        Some((Some(2), false)),
        "the app's payload alone"
    );
    assert!(tones.ghosts > 0, "the app drew the ghost");
    let (dropped, _) = window.frame(vec![button(at(4.0), PointerButton::Primary, false)], |ui| {
        show(ui, &mut tones)
    });
    assert_eq!(dropped.dropped, Some(4));
}

/// The table shows no drop line and reports no drop where the delegate
/// refuses the payload.
#[test]
fn a_drop_the_delegate_refuses_shows_no_line_and_is_not_reported() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let lines = Arc::new(Mutex::new(0));
    struct Lines(Arc<Mutex<usize>>);
    impl TableStyle for Lines {
        fn paint_row(&self, _row: &TableRowConfiguration<'_>) {}
        fn paint_header(&self, _header: &TableHeaderConfiguration<'_>) {}
        fn paint_row_drop(&self, _painter: &egui::Painter, _theme: &Tokens, _rows: Rect, _y: f32) {
            *self.0.lock().expect("not poisoned") += 1;
        }
    }
    let style = Lines(Arc::clone(&lines));
    let mut show = |ui: &mut Ui, payload: &'static str| {
        DragAndDrop::set_payload(ui.ctx(), payload);
        Table::new(&mut state, &columns)
            .style(&style)
            .drop_between_rows(true)
            .show(ui, &mut Tones::default())
    };
    let (shown, _) = window.frame(Vec::new(), |ui| show(ui, "a song"));
    let rect = shown.response.rect;
    let at = pos2(
        rect.left() + 60.0,
        rect.top() + 1.0 + header + 2.0 * row + 3.0,
    );
    // Not a tone: refused.
    window.frame(
        vec![
            Event::PointerMoved(at),
            button(at, PointerButton::Primary, true),
        ],
        |ui| show(ui, "a song"),
    );
    *lines.lock().expect("not poisoned") = 0;
    let (out, _) = window.frame(vec![button(at, PointerButton::Primary, false)], |ui| {
        show(ui, "a song")
    });
    assert_eq!(out.dropped, None);
    assert_eq!(*lines.lock().expect("not poisoned"), 0);
}

/// A table can sort ascending and descending only, never going back to
/// the rows' own order, and a sort click names its column either way.
#[test]
fn a_table_sorts_in_the_cycle_it_is_given() {
    assert_eq!(
        SortCycle::AscendingDescending.next(ColumnSort::None),
        ColumnSort::Ascending
    );
    assert_eq!(
        SortCycle::AscendingDescending.next(ColumnSort::Ascending),
        ColumnSort::Descending
    );
    assert_eq!(
        SortCycle::AscendingDescending.next(ColumnSort::Descending),
        ColumnSort::Ascending
    );
    assert_eq!(
        SortCycle::ThroughUnsorted.next(ColumnSort::Descending),
        ColumnSort::None
    );
    let columns = [
        Column::new("title", "Title").width(160.0).sortable(),
        Column::new("bpm", "BPM").width(80.0).sortable(),
    ];
    let mut window = Window::new();
    let (header, _) = window.heights();
    for (cycle, after) in [
        (SortCycle::ThroughUnsorted, ColumnSort::None),
        (SortCycle::AscendingDescending, ColumnSort::Ascending),
    ] {
        let mut state = TableState::default();
        let mut show = |ui: &mut Ui| {
            Table::new(&mut state, &columns)
                .sort_cycle(cycle)
                .show_cells(ui, 3, |ui, cell| {
                    cell.label(ui, "x");
                })
        };
        let (shown, _) = window.frame(Vec::new(), &mut show);
        let bpm = pos2(
            shown.response.rect.left() + 1.0 + 160.0 + 20.0,
            shown.response.rect.top() + 1.0 + header / 2.0,
        );
        for _ in 0..3 {
            window.time += 1.0;
            let shown = window.click(bpm, PointerButton::Primary, &mut show);
            assert!(shown.sort_changed);
            assert_eq!(shown.header_clicked, Some(1));
        }
        assert_eq!(state.sort_of("bpm"), after, "{cycle:?}");
    }
}

/// A cell can ask which columns a narrow table shows.
#[test]
fn a_cell_knows_which_columns_show() {
    let columns = [
        Column::new("title", "Title").width(160.0),
        Column::new("album", "Album").width(120.0).hide_below(600.0),
        Column::new("time", "Time").width(80.0),
    ];
    let mut state = TableState::default();
    let mut window = Window::new();
    let mut heard = Vec::new();
    for width in [800.0, 400.0] {
        window.frame(Vec::new(), |ui| {
            let room = Rect::from_min_size(Pos2::ZERO, vec2(width, 400.0));
            ui.scope_builder(UiBuilder::new().max_rect(room), |ui| {
                Table::new(&mut state, &columns).show_cells(ui, 1, |ui, cell| {
                    if cell.column == 0 {
                        heard.push((cell.shown.to_vec(), cell.is_shown(1)));
                    }
                    cell.label(ui, "x");
                });
            });
        });
    }
    assert_eq!(heard, vec![(vec![0, 1, 2], true), (vec![0, 2], false)]);
}

/// An empty table shows what the app draws in its place, or nothing,
/// instead of its inbox.
#[test]
fn an_empty_table_shows_the_apps_own_state() {
    struct Empty(Option<&'static str>);
    impl TableDelegate for Empty {
        fn row_count(&self) -> usize {
            0
        }
        fn cell(&mut self, _ui: &mut Ui, _cell: &TableCell<'_>) {}
        fn empty_state(&mut self, ui: &mut Ui) -> bool {
            if let Some(text) = self.0 {
                ui.label(text);
            }
            true
        }
    }
    let columns = columns();
    let mut window = Window::new();
    let mut drawn = |delegate: &mut dyn FnMut(&mut Ui) -> TableResponse| {
        let (_, shapes) = window.frame(Vec::new(), |ui| delegate(ui));
        let texts: Vec<String> = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        (shapes.len(), texts)
    };
    let mut state = TableState::default();
    let (inbox, _) = drawn(&mut |ui| Table::new(&mut state, &columns).show_cells(ui, 0, |_, _| {}));
    let (none, _) = drawn(&mut |ui| Table::new(&mut state, &columns).show(ui, &mut Empty(None)));
    assert!(
        none < inbox,
        "the inbox is gone: {none} shapes, {inbox} with it"
    );
    let (_, texts) = drawn(&mut |ui| {
        Table::new(&mut state, &columns).show(ui, &mut Empty(Some("No tones yet")))
    });
    assert!(texts.iter().any(|text| text == "No tones yet"), "{texts:?}");
}

/// Rows a screen reader names.
struct Labelled;

impl TableDelegate for Labelled {
    fn row_count(&self) -> usize {
        5
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        cell.label(ui, "x");
    }

    fn row_label(&self, row: usize) -> Option<String> {
        Some(format!("Song {row}"))
    }
}

/// The rows carry the app's labels, and the table is a Tab stop only
/// while its keys work: a table whose app keeps the selection leaves the
/// Tab stops to its rows. Its headers, which take clicks, are Tab stops
/// either way: Tab goes on past them.
#[test]
fn rows_carry_labels_and_the_table_takes_tab_only_when_its_keys_work() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    for app in [false, true] {
        let columns = columns();
        let mut harness = Harness::builder()
            .with_size(vec2(600.0, 400.0))
            // The tests' egui bundles no fonts: the labels draw as boxes.
            .allow_missing_glyphs()
            .build_ui_state(
                |ui, focused: &mut Option<bool>| {
                    let mut state = TableState::default();
                    let shown = Table::new(&mut state, &columns)
                        .app_selection(app)
                        .show(ui, &mut Labelled);
                    *focused = Some(shown.response.has_focus());
                },
                None,
            );
        harness.run();
        assert!(harness.query_by_label("Song 3").is_some(), "app {app}");
        let (mut table, mut row) = (false, false);
        for _ in 0..8 {
            harness.key_press(egui::Key::Tab);
            harness.run();
            table |= *harness.state() == Some(true);
            row |= harness.get_by_label("Song 0").is_focused();
        }
        assert_eq!(table, !app, "the table's focus, app {app}");
        assert_eq!(row, app, "the first row's focus, app {app}");
    }
}

/// What a table that is one Tab stop for its app's keys did on a frame.
#[derive(Default)]
struct OneStop {
    focused: bool,
    /// The keys the app read while the table had the focus.
    read: Vec<Key>,
    rect: Option<Rect>,
}

/// A style that asks for a focus ring as the built-in look draws it.
struct Ringed;

impl TableStyle for Ringed {
    fn paint_row(&self, row: &TableRowConfiguration<'_>) {
        table_styles::Standard.paint_row(row);
    }

    fn paint_header(&self, header: &TableHeaderConfiguration<'_>) {
        table_styles::Standard.paint_header(header);
    }

    fn paint_focus(
        &self,
        painter: &egui::Painter,
        theme: &Tokens,
        rect: Rect,
        corners: CornerRadius,
        _app_selection: bool,
    ) {
        crate::paint::focus_ring_corners(painter, rect, corners, theme);
    }
}

/// A table whose app keeps the selection, made one Tab stop, takes the
/// focus once from Tab, none of its rows do, and a click on a row gives it
/// the focus; the up and down arrows keep it there and reach the app, as
/// every other key does, and Escape leaves it. It draws no ring, unless
/// its style asks.
#[test]
fn a_table_that_is_one_tab_stop_holds_its_apps_keys() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    for ringed in [false, true] {
        let columns = columns();
        let mut table_state = TableState::default();
        let mut harness = Harness::builder()
            .with_size(vec2(600.0, 400.0))
            // The tests' egui bundles no fonts: the labels draw as boxes.
            .allow_missing_glyphs()
            .build_ui_state(
                |ui, seen: &mut OneStop| {
                    let mut table = Table::new(&mut table_state, &columns)
                        .app_selection(true)
                        .one_tab_stop(true);
                    if ringed {
                        table = table.style(&Ringed);
                    }
                    let shown = table.show(ui, &mut Labelled);
                    seen.focused = shown.response.has_focus();
                    seen.rect = Some(shown.response.rect);
                    if seen.focused {
                        for key in [Key::ArrowDown, Key::ArrowUp, Key::Enter, Key::Space] {
                            if ui.input_mut(|input| consume_plain_key(input, key)) {
                                seen.read.push(key);
                            }
                        }
                    }
                },
                OneStop::default(),
            );
        harness.run();
        let mut stops = 0;
        for _ in 0..8 {
            harness.key_press(Key::Tab);
            harness.run();
            stops += usize::from(harness.state().focused);
            assert!(
                !harness.get_by_label("Song 0").is_focused(),
                "a row's focus"
            );
        }
        assert_eq!(stops, 1, "Tab reaches the table once");

        // A click on a row.
        harness.get_by_label("Song 2").click();
        harness.run();
        assert!(harness.state().focused, "a click gives it the focus");
        for key in [
            Key::ArrowDown,
            Key::ArrowDown,
            Key::ArrowUp,
            Key::Enter,
            Key::Space,
        ] {
            harness.key_press(key);
            harness.run();
            assert!(harness.state().focused, "{key:?} keeps the focus");
        }
        assert_eq!(
            harness.state().read,
            [
                Key::ArrowDown,
                Key::ArrowDown,
                Key::ArrowUp,
                Key::Enter,
                Key::Space
            ],
            "the app reads them"
        );
        // A ring is a stroke outside the table's edge, clear of it; its
        // border is inside.
        let rect = harness.state().rect.expect("the table drew");
        harness.run();
        let ringed_now = harness.output().shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Rect(ring)
                if ring.stroke.width > 0.0
                    && ring.stroke_kind == egui::StrokeKind::Outside
                    && ring.rect.contains_rect(rect))
        });
        assert_eq!(ringed_now, ringed, "a ring, style asking {ringed}");

        harness.key_press(Key::Escape);
        harness.run();
        assert!(!harness.state().focused, "Escape leaves it");
    }
}

/// Notes in an editable column, edited in a text field as the gallery's
/// and Solco's tags are: the draft is kept only when the field lets go of
/// the focus.
struct Notes {
    notes: Vec<String>,
    draft: String,
    focus_draft: bool,
}

impl TableDelegate for Notes {
    fn row_count(&self) -> usize {
        self.notes.len()
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        if cell.editing {
            let field = ui.add(egui::TextEdit::singleline(&mut self.draft).hint_text("Note"));
            if std::mem::take(&mut self.focus_draft) {
                field.request_focus();
            }
            if field.lost_focus() {
                self.notes[cell.row] = std::mem::take(&mut self.draft);
            }
        } else {
            cell.label(ui, &self.notes[cell.row]);
        }
    }
}

/// Escape in a cell's editor cancels the edit and keeps the value, in a
/// table whose app keeps the selection (which takes no focus of its own)
/// as in one that keeps its own.
#[test]
fn escape_in_a_cells_editor_cancels_the_edit() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    for app in [false, true] {
        let columns = [Column::new("note", "Note").width(200.0).editable()];
        let mut harness = Harness::builder()
            .with_size(vec2(600.0, 400.0))
            // A frame a sixtieth of a second, as a window's: the two
            // clicks below make a double click.
            .with_step_dt(1.0 / 60.0)
            // The tests' egui bundles no fonts: the labels draw as boxes.
            .allow_missing_glyphs()
            .build_ui_state(
                |ui, (state, notes, cancelled): &mut (TableState, Notes, bool)| {
                    let shown = Table::new(state, &columns)
                        .app_selection(app)
                        .show(ui, notes);
                    if let Some((row, _)) = shown.edit_started {
                        notes.draft = notes.notes[row].clone();
                        notes.focus_draft = true;
                    }
                    *cancelled |= shown.cancelled;
                },
                (
                    TableState::default(),
                    Notes {
                        notes: vec!["calm".into(), "bright".into()],
                        draft: String::new(),
                        focus_draft: false,
                    },
                    false,
                ),
            );
        harness.run();
        // A double click, each event a frame.
        let cell = harness.get_by_label("bright");
        cell.click();
        cell.click();
        harness.run();
        assert_eq!(harness.state().0.editing, Some((1, 0)), "app {app}");
        // Typed into the editor, which took the focus.
        harness.event(egui::Event::Text(" and loud".into()));
        harness.run();
        assert_eq!(harness.state().1.draft, "bright and loud", "app {app}");

        harness.key_press(egui::Key::Escape);
        harness.run();
        let (state, notes, cancelled) = harness.state();
        assert_eq!(state.editing, None, "the edit ended, app {app}");
        assert!(*cancelled, "the table reported the cancel, app {app}");
        assert_eq!(notes.notes, ["calm", "bright"], "app {app}");
    }
}

/// A click on a row, as an app's window delivers it, gives the table the
/// focus, and the arrow keys then move the selection.
#[test]
fn a_click_on_a_row_keeps_the_focus_it_gives_the_table() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    let columns = columns();
    let mut harness = Harness::builder()
        .with_size(vec2(600.0, 400.0))
        // The tests' egui bundles no fonts: the labels draw as boxes.
        .allow_missing_glyphs()
        .build_ui_state(
            |ui, state: &mut (TableState, bool)| {
                let shown = Table::new(&mut state.0, &columns).show(ui, &mut Labelled);
                state.1 = shown.response.has_focus();
            },
            (TableState::default(), false),
        );
    harness.run();
    harness.get_by_label("Song 2").click();
    harness.run();
    assert!(harness.state().1, "the table has the focus");
    assert_eq!(harness.state().0.selection.cursor(), Some(2));
    harness.key_press(egui::Key::ArrowDown);
    harness.run();
    assert_eq!(harness.state().0.selection.cursor(), Some(3));
}

/// A style that notes whether a header is hovered as it paints it.
#[derive(Clone, Default)]
struct HeaderHover(Arc<Mutex<Vec<bool>>>);

impl TableStyle for HeaderHover {
    fn paint_row(&self, _row: &TableRowConfiguration<'_>) {}

    fn paint_header(&self, header: &TableHeaderConfiguration<'_>) {
        if header.column == 1 {
            self.0
                .lock()
                .expect("not poisoned")
                .push(header.state.hovered);
        }
        header.paint_title(None);
    }
}

/// A header with a tooltip still paints hovered under the pointer, while
/// its tooltip shows.
#[test]
fn a_header_with_a_tooltip_stays_hovered() {
    struct Explained;
    impl TableDelegate for Explained {
        fn row_count(&self) -> usize {
            3
        }
        fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
            cell.label(ui, "x");
        }
        fn header_tooltip(&self, column: usize, _key: &str) -> Option<egui::WidgetText> {
            (column == 1).then(|| "What the artist column means".into())
        }
    }
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, _) = window.heights();
    let style = HeaderHover::default();
    let mut show = |ui: &mut Ui| {
        Table::new(&mut state, &columns)
            .style(&style)
            .show(ui, &mut Explained)
    };
    let (shown, _) = window.frame(Vec::new(), &mut show);
    let artist = pos2(
        shown.response.rect.left() + 1.0 + 160.0 + 30.0,
        shown.response.rect.top() + 1.0 + header / 2.0,
    );
    window.frame(vec![Event::PointerMoved(artist)], &mut show);
    let mut texts = Vec::new();
    for _ in 0..4 {
        window.time += 0.4;
        style.0.lock().expect("not poisoned").clear();
        let (_, shapes) = window.frame(Vec::new(), &mut show);
        texts = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        assert_eq!(*style.0.lock().expect("not poisoned"), vec![true]);
    }
    assert!(
        texts
            .iter()
            .any(|text| text == "What the artist column means"),
        "{texts:?}"
    );
}

/// A style that notes whether each row it paints is disabled.
#[derive(Clone, Default)]
struct NoteDisabled(Arc<Mutex<Vec<(usize, bool)>>>);

impl NoteDisabled {
    fn disabled(&self, row: usize) -> bool {
        let noted = self.0.lock().expect("not poisoned");
        noted
            .iter()
            .rev()
            .find(|(noted, _)| *noted == row)
            .is_some_and(|(_, disabled)| *disabled)
    }
}

impl TableStyle for NoteDisabled {
    fn paint_row(&self, row: &TableRowConfiguration<'_>) {
        self.0
            .lock()
            .expect("not poisoned")
            .push((row.row, row.state.disabled));
    }

    fn paint_header(&self, header: &TableHeaderConfiguration<'_>) {
        header.paint_title(None);
    }
}

/// Songs that play when their row is clicked, one of which cannot.
struct Playable {
    unplayable: usize,
}

impl TableDelegate for Playable {
    fn row_count(&self) -> usize {
        5
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        cell.label(ui, "x");
    }

    fn row_label(&self, row: usize) -> Option<String> {
        Some(format!("Song {row}"))
    }

    fn row_enabled(&self, row: usize) -> bool {
        row != self.unplayable
    }

    fn row_role(&self, _row: usize) -> Role {
        Role::Button
    }
}

/// A disabled row takes no click and no pick, the arrow keys and Select
/// All pass it by, its style hears it, and screen readers hear it
/// disabled, in the role the app gives its rows.
#[test]
fn a_disabled_row_picks_nothing_and_reads_disabled() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    let columns = columns();
    let style = NoteDisabled::default();
    let mut harness = Harness::builder()
        .with_size(vec2(600.0, 400.0))
        // The tests' egui bundles no fonts: the labels draw as boxes.
        .allow_missing_glyphs()
        .build_ui_state(
            |ui, state: &mut (TableState, Option<usize>)| {
                let shown = Table::new(&mut state.0, &columns)
                    .multi_select(true)
                    .style(&style)
                    .show(ui, &mut Playable { unplayable: 2 });
                if shown.clicked.is_some() {
                    state.1 = shown.clicked;
                }
            },
            (TableState::default(), None),
        );
    harness.run();
    let disabled = harness.get_by_label("Song 2");
    assert_eq!(disabled.accesskit_node().role(), Role::Button);
    assert!(disabled.accesskit_node().is_disabled());
    let enabled = harness.get_by_label("Song 1");
    assert_eq!(enabled.accesskit_node().role(), Role::Button);
    assert!(!enabled.accesskit_node().is_disabled());
    assert!(style.disabled(2) && !style.disabled(1));

    harness.get_by_label("Song 2").click();
    harness.run();
    assert_eq!(harness.state().1, None, "a click on a disabled row");
    assert!(harness.state().0.selection.is_empty());

    harness.get_by_label("Song 1").click();
    harness.run();
    assert_eq!(harness.state().0.selection.cursor(), Some(1));
    harness.key_press(egui::Key::ArrowDown);
    harness.run();
    assert_eq!(
        harness.state().0.selection.cursor(),
        Some(3),
        "Down past it"
    );
    harness.key_press(egui::Key::ArrowUp);
    harness.run();
    assert_eq!(harness.state().0.selection.cursor(), Some(1), "Up past it");
    harness.key_press_modifiers(Modifiers::SHIFT, egui::Key::ArrowDown);
    harness.run();
    let picked: Vec<u64> = harness.state().0.selection.keys().collect();
    assert_eq!(picked, vec![1, 3], "a range leaves it out");
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    harness.run();
    let all: Vec<u64> = harness.state().0.selection.keys().collect();
    assert_eq!(all, vec![0, 1, 3, 4], "Select All leaves it out");
}

/// Songs that play when their row is clicked, one of which cannot but
/// stays usable: it reads disabled and nothing more.
#[derive(Default)]
struct ReadsDisabled {
    /// How the unplayable row's response senses, as last drawn.
    sense: Option<Sense>,
}

impl ReadsDisabled {
    const UNPLAYABLE: usize = 2;
}

impl TableDelegate for ReadsDisabled {
    fn row_count(&self) -> usize {
        5
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        cell.label(ui, "x");
    }

    fn row_label(&self, row: usize) -> Option<String> {
        Some(format!("Song {row}"))
    }

    fn row_reads_disabled(&self, row: usize) -> bool {
        row == Self::UNPLAYABLE
    }

    fn row_role(&self, _row: usize) -> Role {
        Role::Button
    }

    fn row_response(&mut self, row: usize, response: &Response) {
        if row == Self::UNPLAYABLE {
            self.sense = Some(response.sense);
        }
    }
}

/// A row that only reads disabled is heard so, in the role the app gives
/// its rows, and is as usable as the rest: it is clicked and picked,
/// drags, the arrow keys stop on it and Select All takes it.
#[test]
fn a_row_that_reads_disabled_stays_usable() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    let columns = columns();
    let style = NoteDisabled::default();
    let mut harness = Harness::builder()
        .with_size(vec2(600.0, 400.0))
        // The tests' egui bundles no fonts: the labels draw as boxes.
        .allow_missing_glyphs()
        .build_ui_state(
            |ui, state: &mut (TableState, ReadsDisabled, Option<usize>)| {
                let shown = Table::new(&mut state.0, &columns)
                    .multi_select(true)
                    .drag_rows(true)
                    .style(&style)
                    .show(ui, &mut state.1);
                if shown.clicked.is_some() {
                    state.2 = shown.clicked;
                }
            },
            (TableState::default(), ReadsDisabled::default(), None),
        );
    harness.run();
    let unplayable = harness.get_by_label("Song 2");
    assert_eq!(unplayable.accesskit_node().role(), Role::Button);
    assert!(unplayable.accesskit_node().is_disabled());
    let playable = harness.get_by_label("Song 1");
    assert_eq!(playable.accesskit_node().role(), Role::Button);
    assert!(!playable.accesskit_node().is_disabled());
    assert!(!style.disabled(2), "its style hears it usable");
    let sense = harness.state().1.sense.expect("row 2 was drawn");
    assert!(sense.senses_click() && sense.senses_drag(), "{sense:?}");

    harness.get_by_label("Song 2").click();
    harness.run();
    assert_eq!(harness.state().2, Some(2), "a click on it");
    assert_eq!(harness.state().0.selection.cursor(), Some(2));
    harness.get_by_label("Song 1").click();
    harness.run();
    harness.key_press(egui::Key::ArrowDown);
    harness.run();
    assert_eq!(harness.state().0.selection.cursor(), Some(2), "Down to it");
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    harness.run();
    let all: Vec<u64> = harness.state().0.selection.keys().collect();
    assert_eq!(all, vec![0, 1, 2, 3, 4], "Select All takes it");
}

/// Records the furthest row the table asks anything of.
#[derive(Default)]
struct Asked {
    furthest: std::cell::Cell<usize>,
    labelled: std::cell::Cell<bool>,
}

impl Asked {
    fn ask(&self, row: usize) {
        self.furthest.set(self.furthest.get().max(row));
    }
}

impl TableDelegate for Asked {
    fn row_count(&self) -> usize {
        3
    }

    fn row_key(&self, row: usize) -> u64 {
        self.ask(row);
        row as u64
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        self.ask(cell.row);
        cell.label(ui, "x");
    }

    fn row_label(&self, row: usize) -> Option<String> {
        self.ask(row);
        self.labelled.set(true);
        Some(format!("Song {row}"))
    }

    fn is_selected(&self, row: usize) -> bool {
        self.ask(row);
        false
    }

    fn row_response(&mut self, row: usize, _response: &egui::Response) {
        self.ask(row);
    }

    fn prefetch(&mut self, rows: &TablePrefetch) {
        if let Some(last) = rows.visible.clone().chain(rows.rows.clone()).max() {
            self.ask(last);
        }
    }
}

/// The blank row egui_table gets for the bottom inset is no row of the
/// app's: with a fixed column, whose cells draw in the row's state kept
/// from the first pass, nothing is asked of a row past the last, and a
/// click in the inset picks nothing.
#[test]
fn the_blank_row_under_the_last_is_asked_nothing() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    let columns = [
        Column::new("title", "Title").width(160.0).fixed(),
        Column::new("artist", "Artist").width(500.0),
        Column::new("time", "Time").width(400.0),
    ];
    let mut harness = Harness::builder()
        .with_size(vec2(600.0, 400.0))
        // The tests' egui bundles no fonts: the labels draw as boxes.
        .allow_missing_glyphs()
        .build_ui_state(
            |ui, state: &mut (TableState, Asked, Option<usize>)| {
                let shown = Table::new(&mut state.0, &columns)
                    .app_selection(true)
                    .drag_rows(true)
                    .scrollbar_inset(6.0)
                    .show(ui, &mut state.1);
                if shown.clicked.is_some() {
                    state.2 = shown.clicked;
                }
            },
            (TableState::default(), Asked::default(), None),
        );
    harness.run();
    let last = harness.get_by_label("Song 2").rect();
    for event in click(pos2(last.center().x, last.bottom() + 3.0)) {
        harness.event(event);
    }
    harness.run();
    let (_, asked, clicked) = harness.state();
    assert!(asked.labelled.get(), "the rows were labelled");
    assert_eq!(asked.furthest.get(), 2, "nothing past the last row");
    assert_eq!(*clicked, None, "a click in the inset");
}
