//! What a library with views of its own asks of a table, as Solco's
//! does: rows and padding of the view's own, column widths the app
//! decides, drags that tell one track twice in a playlist apart, the
//! primary row marked whether or not the table has focus, tints from the
//! rows' data, and headers the app hears and explains. Headless.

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

    fn header_height(&self) -> f32 {
        crate::tokens(&self.ctx).shape.metrics.table.header_heights[Size::Medium]
    }
}

/// A click at `pos`: moving there, pressing and letting go.
fn click(pos: Pos2) -> Vec<Event> {
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    vec![Event::PointerMoved(pos), button(true), button(false)]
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

/// What a width hook was told: the room, and each column's key, width and
/// whether the person set it.
type Told = (f32, Vec<(String, f32, bool)>);

/// Widths an app decides: the spare room to the title, and BPM pinned.
#[derive(Default)]
struct Fitted {
    /// What the hook was told, each frame.
    seen: Vec<Told>,
    cells: Vec<(usize, Rect)>,
}

impl TableDelegate for Fitted {
    fn row_count(&self) -> usize {
        2
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        self.cells.push((cell.column, ui.max_rect()));
        // As wide as the title says, to fit to.
        let width = if cell.column == 0 { 137.0 } else { 20.0 };
        ui.allocate_exact_size(vec2(width, 10.0), egui::Sense::hover());
    }

    fn column_widths(&mut self, widths: &mut ColumnWidths<'_>) {
        let columns = (0..widths.len())
            .map(|at| {
                (
                    widths.key(at).to_owned(),
                    widths.width(at),
                    widths.set_by_person(at),
                )
            })
            .collect();
        self.seen.push((widths.available(), columns));
        let bpm = (0..widths.len())
            .find(|&at| widths.key(at) == "bpm")
            .expect("BPM shows");
        widths.set(bpm, 70.0);
        if !widths.set_by_person(0) {
            widths.set(0, widths.available() - 70.0);
        }
    }
}

/// An app decides the widths each frame: the table lays the columns out
/// at them, tells it the room they share and which the person set, and
/// keeps each within its column's limits.
#[test]
fn an_app_decides_the_column_widths() {
    let columns = [
        Column::new("title", "Title").width(160.0),
        Column::new("bpm", "BPM").width(80.0).min_width(75.0),
    ];
    let mut state = TableState::default();
    let mut window = Window::new();
    let mut fitted = Fitted::default();
    let mut rect = Rect::NOTHING;
    for _ in 0..2 {
        fitted.cells.clear();
        (rect, _) = window.frame(Vec::new(), |ui| {
            Table::new(&mut state, &columns)
                .show(ui, &mut fitted)
                .response
                .rect
        });
    }
    let room = rect.width() - 2.0;
    let (available, seen) = &fitted.seen[0];
    assert_eq!(*available, room);
    assert_eq!(
        seen,
        &vec![
            ("title".to_owned(), 160.0, false),
            ("bpm".to_owned(), 80.0, false)
        ]
    );
    // BPM asked for 70 and keeps its minimum of 75; the title takes the
    // rest it was given.
    let left = rect.left() + 1.0;
    let padding = crate::tokens(&window.ctx).shape.metrics.table.cell_paddings[Size::Medium];
    for &(column, cell) in &fitted.cells {
        if column == 0 {
            assert_eq!(cell.left(), left + padding.x);
            assert_eq!(cell.width(), room - 70.0 - 2.0 * padding.x);
        } else {
            assert_eq!(cell.left(), left + room - 70.0 + padding.x);
            assert_eq!(cell.width(), 75.0 - 2.0 * padding.x);
        }
    }

    // A width the person set is said to be theirs.
    state.widths.insert("title".to_owned(), 200.0);
    fitted.seen.clear();
    window.frame(Vec::new(), |ui| {
        Table::new(&mut state, &columns).show(ui, &mut fitted);
    });
    assert_eq!(fitted.seen[0].1[0], ("title".to_owned(), 200.0, true));
}

/// A double click on a column's edge fits it to its widest cell in view
/// and keeps that width as the person's.
#[test]
fn a_double_click_on_a_columns_edge_fits_it_to_its_content() {
    let columns = [
        Column::new("title", "Title").width(100.0),
        Column::new("bpm", "BPM").width(80.0),
    ];
    let mut state = TableState::default();
    let mut window = Window::new();
    let header = window.header_height();
    let padding = crate::tokens(&window.ctx).shape.metrics.table.cell_paddings[Size::Medium];
    let mut fitted = Fitted::default();
    // No hook here: the plain layout.
    struct Plain<'a>(&'a mut Fitted);
    impl TableDelegate for Plain<'_> {
        fn row_count(&self) -> usize {
            self.0.row_count()
        }
        fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
            self.0.cell(ui, cell);
        }
    }
    let mut show = |ui: &mut Ui| {
        Table::new(&mut state, &columns)
            .show(ui, &mut Plain(&mut fitted))
            .response
            .rect
    };
    let (rect, _) = window.frame(Vec::new(), &mut show);
    window.frame(Vec::new(), &mut show);
    let edge = pos2(rect.left() + 1.0 + 98.0, rect.top() + 1.0 + header / 2.0);
    window.frame(click(edge), &mut show);
    window.frame(click(edge), &mut show);
    assert_eq!(
        state.widths.get("title").copied(),
        Some(137.0 + 2.0 * padding.x)
    );
    assert!(!state.widths.contains_key("bpm"));
}

/// A playlist with one track twice, its selection kept by the app: each
/// entry has a key of its own, and a track.
struct Playlist {
    entries: Vec<(u64, u64)>,
    selected: Vec<usize>,
}

impl TableDelegate for Playlist {
    fn row_count(&self) -> usize {
        self.entries.len()
    }

    fn row_key(&self, row: usize) -> u64 {
        self.entries[row].0
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        cell.label(ui, format!("Track {}", self.entries[cell.row].1));
    }

    fn is_selected(&self, row: usize) -> bool {
        self.selected.contains(&row)
    }
}

/// A drag of rows carries where they are as well as their keys, so two
/// rows of one track stay two, and the app's tag to tell a stale drag.
#[test]
fn a_row_drag_carries_its_rows_and_the_apps_tag() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let header = window.header_height();
    let row = crate::tokens(&window.ctx).shape.metrics.table.row_heights[Size::Medium];
    let mut playlist = Playlist {
        entries: vec![(50, 5), (51, 7), (52, 9), (53, 7)],
        selected: vec![1, 3],
    };
    let mut payload = None;
    let mut show = |ui: &mut Ui| {
        let shown = Table::new(&mut state, &columns)
            .multi_select(true)
            .app_selection(true)
            .drag_rows(true)
            .drag_tag(42)
            .show(ui, &mut playlist);
        if let Some(rows) = DragAndDrop::payload::<TableRows>(ui.ctx()) {
            payload = Some(rows);
        }
        shown.response.rect
    };
    let (rect, _) = window.frame(Vec::new(), &mut show);
    let from = pos2(rect.left() + 60.0, rect.top() + 1.0 + header + 1.5 * row);
    let press = Event::PointerButton {
        pos: from,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    };
    window.frame(vec![Event::PointerMoved(from), press], &mut show);
    for step in 1..4 {
        let at = from + vec2(0.0, 15.0 * step as f32);
        window.frame(vec![Event::PointerMoved(at)], &mut show);
    }
    let payload = payload.expect("the drag carries the rows");
    assert_eq!(payload.rows, vec![1, 3]);
    assert_eq!(payload.keys, vec![51, 53]);
    assert_eq!(payload.tag, 42);
}

/// A playlist whose app draws its own ghost elsewhere: it says it drew
/// one, and paints nothing.
struct OwnGhost(Playlist);

impl TableDelegate for OwnGhost {
    fn row_count(&self) -> usize {
        self.0.row_count()
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        self.0.cell(ui, cell);
    }

    fn row_drag_ghost(&mut self, _ui: &mut Ui, _rows: &TableRows) -> bool {
        true
    }
}

/// A row drag whose app paints no ghost shows no empty frame beside the
/// pointer.
#[test]
fn a_ghost_with_nothing_in_it_draws_no_frame() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let header = window.header_height();
    let row = crate::tokens(&window.ctx).shape.metrics.table.row_heights[Size::Medium];
    let mut playlist = OwnGhost(Playlist {
        entries: vec![(50, 5), (51, 7), (52, 9)],
        selected: Vec::new(),
    });
    let mut show = |ui: &mut Ui| {
        Table::new(&mut state, &columns)
            .drag_rows(true)
            .show(ui, &mut playlist)
            .response
            .rect
    };
    let (rect, _) = window.frame(Vec::new(), &mut show);
    let from = pos2(rect.left() + 60.0, rect.top() + 1.0 + header + 0.5 * row);
    let press = Event::PointerButton {
        pos: from,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    };
    window.frame(vec![Event::PointerMoved(from), press], &mut show);
    let mut at = from;
    let mut shapes = Vec::new();
    for step in 1..4 {
        at = from + vec2(0.0, 15.0 * step as f32);
        shapes = window.frame(vec![Event::PointerMoved(at)], &mut show).1;
    }
    assert!(DragAndDrop::has_payload_of_type::<TableRows>(&window.ctx));
    // The ghost's frame would start just right of and below the pointer.
    let beside = Rect::from_min_size(at, vec2(40.0, 40.0));
    fn framed(shape: &egui::Shape, beside: Rect) -> bool {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().any(|shape| framed(shape, beside)),
            egui::Shape::Rect(rect) => beside.contains(rect.rect.min),
            _ => false,
        }
    }
    let framed = shapes.iter().any(|clipped| framed(&clipped.shape, beside));
    assert!(!framed, "an empty ghost drew a frame");
}

/// A style that notes each row's state as it paints the whole row.
#[derive(Clone, Default)]
struct Noting(Arc<Mutex<Vec<(usize, RowState)>>>);

impl Noting {
    /// The state row `row` was last painted in.
    fn state(&self, row: usize) -> RowState {
        let seen = self.0.lock().expect("the style's notes");
        seen.iter()
            .rev()
            .find(|(seen, _)| *seen == row)
            .map(|(_, state)| *state)
            .expect("the row was painted")
    }
}

impl TableStyle for Noting {
    fn paint_row(&self, row: &TableRowConfiguration<'_>) {
        if !row.fixed {
            let mut seen = self.0.lock().expect("the style's notes");
            seen.push((row.row, row.state));
        }
    }

    fn paint_header(&self, header: &TableHeaderConfiguration<'_>) {
        header.paint_title(None);
    }
}

/// The row clicked last is the selection's primary row whether or not
/// the table has the focus, which the row state says apart.
#[test]
fn the_primary_row_stays_marked_without_the_focus() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let style = Noting::default();
    let mut focus = true;
    let mut show = |ui: &mut Ui| {
        let shown = Table::new(&mut state, &columns)
            .style(&style)
            .multi_select(true)
            .show_cells(ui, 4, |ui, cell| {
                cell.label(ui, "x");
            });
        // Once: asking again would drop the filter that keeps the arrows
        // with it.
        if std::mem::take(&mut focus) {
            ui.memory_mut(|memory| memory.request_focus(shown.response.id));
        }
    };
    let down = || Event::Key {
        key: Key::ArrowDown,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    window.frame(Vec::new(), &mut show);
    window.frame(Vec::new(), &mut show);
    // Down to the third row.
    for _ in 0..3 {
        window.frame(vec![down()], &mut show);
    }
    window.frame(Vec::new(), &mut show);
    let primary = style.state(2);
    assert!(primary.selected && primary.primary && primary.focused);
    assert!(primary.cursor);
    assert!(!style.state(1).primary && style.state(1).focused);

    // Focus elsewhere: still the primary row, no longer focused.
    window.frame(Vec::new(), |ui| {
        ui.memory_mut(|memory| memory.request_focus(egui::Id::unique("elsewhere")));
    });
    window.frame(Vec::new(), &mut show);
    let primary = style.state(2);
    assert!(primary.selected && primary.primary);
    assert!(!primary.focused && !primary.cursor);
}

/// A selection the app keeps names its primary row; a row it names that
/// is not selected is not one.
#[test]
fn an_app_names_its_selections_primary_row() {
    struct Picked;
    impl TableDelegate for Picked {
        fn row_count(&self) -> usize {
            4
        }
        fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
            cell.label(ui, "x");
        }
        fn is_selected(&self, row: usize) -> bool {
            row == 1 || row == 3
        }
        fn is_primary(&self, row: usize) -> bool {
            row == 3 || row == 0
        }
    }
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let style = Noting::default();
    for _ in 0..2 {
        window.frame(Vec::new(), |ui| {
            Table::new(&mut state, &columns)
                .style(&style)
                .app_selection(true)
                .show(ui, &mut Picked);
        });
    }
    let primary: Vec<bool> = (0..4).map(|row| style.state(row).primary).collect();
    assert_eq!(primary, vec![false, false, false, true]);
    assert!((0..4).all(|row| !style.state(row).focused));
}

/// A track's colour, from the app's data: rows 1 and 2 are red, and row
/// 2 is selected.
struct Coloured;

/// The colour the coloured rows are tinted with.
const RED: Color32 = Color32::from_rgba_premultiplied(60, 0, 0, 60);

impl TableDelegate for Coloured {
    fn row_count(&self) -> usize {
        4
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        cell.label(ui, "x");
    }

    fn is_selected(&self, row: usize) -> bool {
        row == 2
    }

    fn row_tint(&self, row: usize) -> Option<Color32> {
        (row == 1 || row == 2).then_some(RED)
    }
}

/// The app tints rows from their data: the style hears the tint, and
/// the built-in one washes it over the row, a third as strong on a
/// selected row.
#[test]
fn an_app_tints_rows_from_their_data() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let style = Noting::default();
    for _ in 0..2 {
        window.frame(Vec::new(), |ui| {
            Table::new(&mut state, &columns)
                .style(&style)
                .app_selection(true)
                .show(ui, &mut Coloured);
        });
    }
    let tints: Vec<Option<Color32>> = (0..4).map(|row| style.state(row).tint).collect();
    assert_eq!(tints, vec![None, Some(RED), Some(RED), None]);

    let mut shapes = Vec::new();
    let mut rect = Rect::NOTHING;
    for _ in 0..2 {
        (rect, shapes) = window.frame(Vec::new(), |ui| {
            Table::new(&mut state, &columns)
                .app_selection(true)
                .show(ui, &mut Coloured)
                .response
                .rect
        });
    }
    let fills = |color: Color32| -> Vec<Rect> {
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) if shape.fill == color => Some(shape.rect),
                _ => None,
            })
            .collect()
    };
    let header = window.header_height();
    let row = crate::tokens(&window.ctx).shape.metrics.table.row_heights[Size::Medium];
    let top = |index: f32| rect.top() + 1.0 + header + index * row;
    let full = fills(RED);
    assert_eq!(full.len(), 1, "{full:?}");
    assert_eq!(full[0].top(), top(1.0));
    let faint = fills(RED.gamma_multiply(1.0 / 3.0));
    assert_eq!(faint.len(), 1, "{faint:?}");
    assert_eq!(faint[0].top(), top(2.0));
}

/// Headers that explain themselves.
struct Explained;

impl TableDelegate for Explained {
    fn row_count(&self) -> usize {
        3
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        cell.label(ui, "x");
    }

    fn header_tooltip(&self, _column: usize, key: &str) -> Option<egui::WidgetText> {
        (key == "bpm").then(|| "Beats per minute".into())
    }
}

/// The app hears the header the pointer is over and the one clicked,
/// sortable or not, and a header shows the tooltip the app gives it.
#[test]
fn an_app_hears_its_headers_and_gives_them_tooltips() {
    let columns = [
        Column::new("title", "Title").width(160.0),
        Column::new("bpm", "BPM").width(80.0).sortable(),
    ];
    let mut state = TableState::default();
    let mut window = Window::new();
    let header = window.header_height();
    let mut show = |ui: &mut Ui| Table::new(&mut state, &columns).show(ui, &mut Explained);
    let (shown, _) = window.frame(Vec::new(), &mut show);
    let rect = shown.response.rect;
    let y = rect.top() + 1.0 + header / 2.0;
    let title = pos2(rect.left() + 40.0, y);
    let bpm = pos2(rect.left() + 1.0 + 160.0 + 20.0, y);

    // A click on a header that does not sort is heard, and sorts nothing.
    window.frame(click(title), &mut show);
    let (clicked, _) = window.frame(Vec::new(), &mut show);
    assert_eq!(clicked.header_hovered, Some(0));
    let (shown, _) = window.frame(click(title), &mut show);
    assert_eq!(shown.header_clicked, Some(0));
    assert!(!shown.sort_changed);

    // Over BPM, its tooltip shows; a click sorts and is heard. egui shows
    // no tooltip to a pointer that clicked more recently than it moved.
    window.time += 1.0;
    window.frame(vec![Event::PointerMoved(bpm)], &mut show);
    let mut texts = Vec::new();
    for _ in 0..4 {
        // Past the look's tooltip delay, with the pointer still.
        window.time += 0.4;
        let (shown, shapes) = window.frame(Vec::new(), &mut show);
        assert_eq!(shown.header_hovered, Some(1));
        texts = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect();
    }
    assert!(
        texts.iter().any(|text| text == "Beats per minute"),
        "{texts:?}"
    );
    let (shown, _) = window.frame(click(bpm), &mut show);
    assert_eq!(shown.header_clicked, Some(1));
    assert!(shown.sort_changed);
    assert_eq!(state.sort_of("bpm"), ColumnSort::Ascending);
}

/// A right click on any header is heard, sortable or not, for a menu.
#[test]
fn a_right_click_on_any_header_is_heard() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let header = window.header_height();
    let mut show = |ui: &mut Ui| {
        Table::new(&mut state, &columns).show_cells(ui, 2, |ui, cell| {
            cell.label(ui, "x");
        })
    };
    let (shown, _) = window.frame(Vec::new(), &mut show);
    let at = pos2(
        shown.response.rect.left() + 40.0,
        shown.response.rect.top() + 1.0 + header / 2.0,
    );
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let (shown, _) = window.frame(
        vec![Event::PointerMoved(at), button(true), button(false)],
        &mut show,
    );
    assert_eq!(shown.header_secondary_clicked, Some(0));
}

/// Fitting a column whose cells fill the room they are given, as a
/// waveform or a bar does, fits it to the column's own width, not to the
/// widest it may grow; text beside it still takes what it needs.
#[test]
fn fitting_a_column_of_filling_cells_keeps_its_own_width() {
    struct Bars;
    impl TableDelegate for Bars {
        fn row_count(&self) -> usize {
            3
        }
        fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
            if cell.key == "wave" {
                ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
            } else {
                cell.label(ui, "x");
            }
        }
    }
    let columns = [
        Column::new("wave", "W").width(100.0).max_width(1200.0),
        Column::new("bpm", "BPM").width(80.0),
    ];
    let mut state = TableState::default();
    let mut window = Window::new();
    let header = window.header_height();
    let mut show = |ui: &mut Ui| {
        Table::new(&mut state, &columns)
            .cell_padding(Vec2::ZERO)
            .show(ui, &mut Bars)
            .response
            .rect
    };
    let (rect, _) = window.frame(Vec::new(), &mut show);
    window.frame(Vec::new(), &mut show);
    let edge = pos2(rect.left() + 1.0 + 98.0, rect.top() + 1.0 + header / 2.0);
    window.frame(click(edge), &mut show);
    window.frame(click(edge), &mut show);
    assert_eq!(state.widths.get("wave").copied(), Some(100.0));
}

/// A font the app sets around the table is the cells' and the titles',
/// in place of the table's size's.
#[test]
fn cells_take_the_font_the_app_sets_around_the_table() {
    struct Named;
    impl TableDelegate for Named {
        fn row_count(&self) -> usize {
            1
        }
        fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
            cell.label(ui, format!("cell {}", cell.key));
        }
    }
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let font = egui::FontId::monospace(19.0);
    let fonts_of = |shapes: &[ClippedShape], text: &str| {
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shown) if shown.galley.text() == text => {
                    Some(shown.galley.job.sections[0].format.font_id.clone())
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let mut shapes = Vec::new();
    for _ in 0..2 {
        (_, shapes) = window.frame(Vec::new(), |ui| {
            ui.style_mut().override_font_id = Some(font.clone());
            Table::new(&mut state, &columns).show(ui, &mut Named);
        });
    }
    assert_eq!(fonts_of(&shapes, "cell title"), vec![font.clone()]);
    assert_eq!(fonts_of(&shapes, "Title"), vec![font]);
}

/// A style draws lines down the resizable columns' edges through the
/// rows, as Solco's library does, each line where it shows, the one on
/// the fixed columns' edge too, and brighter while its handle is hovered.
#[test]
fn a_style_draws_lines_down_the_columns_edges() {
    /// The lines asked for: where, the painter's clip, the table, and
    /// whether the handle was hovered.
    #[derive(Default)]
    struct Lines(Mutex<Vec<(f32, Rect, Rect, bool)>>);
    impl TableStyle for Lines {
        fn paint_row(&self, row: &TableRowConfiguration<'_>) {
            table_styles::Standard.paint_row(row);
        }
        fn paint_header(&self, header: &TableHeaderConfiguration<'_>) {
            table_styles::Standard.paint_header(header);
        }
        fn paint_column_line(
            &self,
            painter: &egui::Painter,
            _theme: &Tokens,
            table: Rect,
            x: f32,
            state: crate::ControlState,
        ) {
            self.0.lock().expect("not poisoned").push((
                x,
                painter.clip_rect(),
                table,
                state.hovered,
            ));
        }
    }
    struct Rows;
    impl TableDelegate for Rows {
        fn row_count(&self) -> usize {
            40
        }
        fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
            cell.label(ui, "x");
        }
    }
    let columns = [
        Column::new("wave", "Wave").width(100.0).fixed(),
        Column::new("title", "Title").width(120.0),
        Column::new("bpm", "BPM").width(80.0).resizable(false),
    ];
    let style = Lines::default();
    let mut state = TableState::default();
    let mut window = Window::new();
    let header = window.header_height();
    let mut show = |ui: &mut Ui| {
        Table::new(&mut state, &columns)
            .style(&style)
            .max_height(200.0)
            .show(ui, &mut Rows)
            .response
            .rect
    };
    let (rect, _) = window.frame(Vec::new(), &mut show);
    style.0.lock().expect("not poisoned").clear();
    // The pointer on the title's handle.
    let handle = pos2(rect.left() + 1.0 + 218.0, rect.top() + 1.0 + header / 2.0);
    window.frame(vec![Event::PointerMoved(handle)], &mut show);
    let lines = std::mem::take(&mut *style.0.lock().expect("not poisoned"));
    let left = rect.left() + 1.0;
    let xs: Vec<f32> = lines.iter().map(|(x, ..)| *x).collect();
    assert_eq!(xs, vec![left + 100.0, left + 220.0], "{lines:?}");
    for (x, clip, table, _) in &lines {
        assert!(clip.x_range().contains(*x), "{x} in {clip:?}");
        assert_eq!(*table, rect.shrink(1.0));
        assert!(clip.bottom() >= table.bottom(), "{clip:?} {table:?}");
    }
    let hovered: Vec<bool> = lines.iter().map(|(.., hovered)| *hovered).collect();
    assert_eq!(hovered, vec![false, true]);
}
