//! What the apps' libraries ask of a table: scrollbars at rest, scrolling
//! to a row, a selection the app keeps, and painting under the header's
//! content, under the header and across whole rows. Headless.

use std::sync::{Arc, Mutex};

use egui::epaint::ClippedShape;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Shape, pos2};

use super::*;

const MARK: Color32 = Color32::from_rgb(255, 0, 255);

/// A headless window that runs frames of a table.
struct Window {
    ctx: egui::Context,
    time: f64,
    /// The keys held in the next frame.
    modifiers: Modifiers,
}

impl Window {
    fn new() -> Self {
        Self {
            ctx: egui::Context::default(),
            time: 0.0,
            modifiers: Modifiers::NONE,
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
            events: [vec![Event::ModifiersChanged(self.modifiers)], events].concat(),
            ..RawInput::default()
        };
        let mut out = None;
        let mut output = self.ctx.run_ui(input, |ui| out = Some(add(ui)));
        output.textures_delta.clear();
        (out.expect("the frame ran"), output.shapes)
    }

    fn heights(&self) -> (f32, f32) {
        let table = crate::tokens(&self.ctx).shape.metrics.table;
        (
            table.header_heights[Size::Medium],
            table.row_heights[Size::Medium],
        )
    }
}

fn click(pos: Pos2, modifiers: Modifiers) -> Vec<Event> {
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers,
    };
    vec![Event::PointerMoved(pos), button(true), button(false)]
}

fn columns() -> [Column<'static>; 2] {
    [
        Column::new("name", "Name").width(160.0).fill(),
        Column::new("amp", "Amp").width(120.0).sortable(),
    ]
}

/// A library of `rows` rows, some selected by the app, and what the table
/// asked of it.
#[derive(Default)]
struct Library {
    rows: usize,
    selected: Vec<usize>,
    /// Cells drawn: their row, whether selected, and their rect.
    cells: Vec<(usize, bool, Rect)>,
    prefetched: Vec<Range<usize>>,
    captions: Vec<(usize, Rect, Rect)>,
}

impl TableDelegate for Library {
    fn row_count(&self) -> usize {
        self.rows
    }

    fn row_key(&self, row: usize) -> u64 {
        row as u64 + 100
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        self.cells.push((cell.row, cell.selected, ui.max_rect()));
        cell.label(ui, "Tone");
    }

    fn is_selected(&self, row: usize) -> bool {
        self.selected.contains(&row)
    }

    fn prefetch(&mut self, rows: &crate::TablePrefetch) {
        self.prefetched.push(rows.visible.clone());
    }

    fn row_overlay(&mut self, overlay: &TableRowOverlay<'_>) {
        let (row, rect, painter) = (overlay.row, overlay.rect, overlay.painter());
        if row == 2 {
            self.captions.push((row, rect, painter.clip_rect()));
            painter.text(
                rect.left_center(),
                egui::Align2::LEFT_CENTER,
                "SETLISTS 2",
                egui::FontId::proportional(11.0),
                MARK,
            );
        }
    }
}

/// What a style was asked to paint.
#[derive(Default)]
struct Seen {
    rows: Vec<(usize, RowState)>,
    bars: Vec<(bool, Rect, Rect)>,
    texts: Vec<String>,
}

/// A style that notes what it paints, washes every header cell and gives
/// the header a line of its own.
#[derive(Clone, Default)]
struct Noting(Arc<Mutex<Seen>>);

impl TableStyle for Noting {
    fn paint_row(&self, row: &TableRowConfiguration<'_>) {
        if !row.fixed {
            self.0
                .lock()
                .expect("not poisoned")
                .rows
                .push((row.row, row.state));
        }
        table_styles::Standard.paint_row(row);
    }

    fn paint_header(&self, header: &TableHeaderConfiguration<'_>) {
        self.0
            .lock()
            .expect("not poisoned")
            .texts
            .push(header.text.to_owned());
        header.painter().rect_filled(header.rect, 0.0, MARK);
        header.paint_title(None);
    }

    fn paint_header_divider(&self, painter: &egui::Painter, _theme: &Tokens, rect: Rect) {
        painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, MARK));
    }

    fn paint_scrollbar(&self, bar: &TableScrollbar<'_>) {
        self.0
            .lock()
            .expect("not poisoned")
            .bars
            .push((bar.vertical, bar.track, bar.thumb));
        table_styles::Standard.paint_scrollbar(bar);
    }
}

/// By default the bars hide at rest; shown at rest, the vertical one
/// shows with no scrolling, and the columns leave it its room.
#[test]
fn scrollbars_can_show_at_rest_beside_the_columns() {
    let columns = columns();
    let style = Noting::default();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let right_edge = |mode: ScrollbarMode, window: &mut Window, state: &mut TableState| {
        let mut library = Library {
            rows: 40,
            ..Library::default()
        };
        // Long enough for a bar to fade in.
        let mut table = Rect::NOTHING;
        for _ in 0..40 {
            library.cells.clear();
            style.0.lock().expect("not poisoned").bars.clear();
            (table, _) = window.frame(Vec::new(), |ui| {
                Table::new(state, &columns)
                    .style(&style)
                    .scrollbar_mode(mode)
                    .max_height(header + 6.0 * row)
                    .show(ui, &mut library)
                    .response
                    .rect
            });
        }
        let right = library
            .cells
            .iter()
            .map(|(_, _, rect)| rect.right())
            .fold(f32::MIN, f32::max);
        (table, right)
    };
    let (table, at_rest_hidden) = right_edge(ScrollbarMode::Scrolling, &mut window, &mut state);
    assert!(style.0.lock().expect("not poisoned").bars.is_empty());

    let (_, beside_bar) = right_edge(ScrollbarMode::Always, &mut window, &mut state);
    let bars = std::mem::take(&mut style.0.lock().expect("not poisoned").bars);
    assert_eq!(bars.len(), 1, "only the rows overflow: {bars:?}");
    let (vertical, track, thumb) = bars[0];
    assert!(vertical);
    assert_eq!(track.right(), table.right() - 1.0);
    assert_eq!(track.width(), TRACK_WIDTH);
    assert!(track.contains_rect(thumb));
    assert_eq!(at_rest_hidden - beside_bar, TRACK_WIDTH);

    // No room kept when the rows fit.
    let mut library = Library {
        rows: 2,
        ..Library::default()
    };
    window.frame(Vec::new(), |ui| {
        Table::new(&mut state, &columns)
            .style(&style)
            .scrollbar_mode(ScrollbarMode::Always)
            .show(ui, &mut library);
    });
    assert!(style.0.lock().expect("not poisoned").bars.is_empty());
    let right = library
        .cells
        .iter()
        .map(|(_, _, rect)| rect.right())
        .fold(f32::MIN, f32::max);
    assert_eq!(right, at_rest_hidden);
}

/// A bar's thumb is as long against its track as the part that scrolls
/// against what it scrolls through: the columns past the fixed ones
/// sideways, the rows under the header up and down. With both bars, the
/// sideways one runs into the corner, as egui's floating bars do.
#[test]
fn a_thumb_measures_only_what_scrolls() {
    let columns = [
        Column::new("name", "Name").width(160.0).fixed(),
        Column::new("amp", "Amp").width(500.0),
        Column::new("cab", "Cab").width(400.0),
    ];
    let style = Noting::default();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let mut library = Library {
        rows: 10,
        ..Library::default()
    };
    let mut table = Rect::NOTHING;
    // Long enough for the bars to fade in.
    for _ in 0..40 {
        style.0.lock().expect("not poisoned").bars.clear();
        (table, _) = window.frame(Vec::new(), |ui| {
            Table::new(&mut state, &columns)
                .style(&style)
                .scrollbar_mode(ScrollbarMode::Always)
                .max_height(header + 6.0 * row + 2.0)
                .show(ui, &mut library)
                .response
                .rect
        });
    }
    let inner = table.shrink(1.0);
    let bars = std::mem::take(&mut style.0.lock().expect("not poisoned").bars);
    let bar = |vertical: bool| {
        bars.iter()
            .find(|bar| bar.0 == vertical)
            .map(|&(_, track, thumb)| (track, thumb))
            .expect("the bar shows")
    };
    // The thumb is drawn 4 points short of each end of its length.
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    let (track, thumb) = bar(false);
    assert_eq!(
        (track.left(), track.right()),
        (inner.left() + 160.0, inner.right())
    );
    let view = inner.width() - 160.0;
    let expected = view / 900.0 * track.width() - 8.0;
    assert!(
        near(thumb.width(), expected),
        "{} against {expected}",
        thumb.width()
    );
    let (track, thumb) = bar(true);
    let expected = 6.0 / 10.0 * track.height() - 8.0;
    assert!(
        near(thumb.height(), expected),
        "{} against {expected}",
        thumb.height()
    );
}

/// The sideways thumb, pressed past the fixed column and dragged 120
/// points in steps of 10 a frame, as a hand drags, moves 120 points with
/// the pointer, and the columns scroll as far as that is of what scrolls:
/// the first points, before egui knows it is a drag, count as well.
#[test]
fn a_sideways_thumb_follows_the_pointer_past_the_fixed_columns() {
    let columns = [
        Column::new("name", "Name").width(160.0).fixed(),
        Column::new("amp", "Amp").width(500.0),
        Column::new("cab", "Cab").width(400.0),
    ];
    let style = Noting::default();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let mut library = Library {
        rows: 10,
        ..Library::default()
    };
    let mut frame = |events: Vec<Event>| {
        style.0.lock().expect("not poisoned").bars.clear();
        let (table, _) = window.frame(events, |ui| {
            Table::new(&mut state, &columns)
                .style(&style)
                .scrollbar_mode(ScrollbarMode::Always)
                .max_height(header + 6.0 * row + 2.0)
                .show(ui, &mut library)
                .response
                .rect
        });
        let thumb = style
            .0
            .lock()
            .expect("not poisoned")
            .bars
            .iter()
            .find(|bar| !bar.0)
            .map(|&(_, track, thumb)| (track, thumb));
        (table, thumb)
    };
    let mut shown = (Rect::NOTHING, None);
    for _ in 0..40 {
        shown = frame(Vec::new());
    }
    let (_, Some((track, before))) = shown else {
        panic!("the sideways bar shows");
    };
    let press = pos2(before.left() + 20.0, before.center().y);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(vec![Event::PointerMoved(press)]);
    frame(vec![button(press, true)]);
    // Under the pointer on every frame of the drag.
    for step in 1..=12u8 {
        let moved = 10.0 * f32::from(step);
        let (_, thumb) = frame(vec![Event::PointerMoved(press + vec2(moved, 0.0))]);
        let left = thumb.expect("the sideways bar shows").1.left();
        assert!(
            (left - before.left() - moved).abs() < 0.5,
            "{moved} points into the drag, the thumb moved {}",
            left - before.left()
        );
    }
    frame(vec![button(press + vec2(120.0, 0.0), false)]);
    for _ in 0..4 {
        shown = frame(Vec::new());
    }
    // Once the rows have landed, the thumb is drawn where they are, so
    // there it measures how far they scrolled.
    let (_, Some((_, after))) = shown else {
        panic!("the sideways bar shows");
    };
    assert!(
        (after.left() - before.left() - 120.0).abs() < 0.5,
        "the rows scrolled as far as the thumb moving {} on a track {} long",
        after.left() - before.left(),
        track.width()
    );
}

/// A bar over the rows is a thumb floating over them: its track, the
/// page's own colour in most looks, shows only where the rows leave the
/// bar room of its own (the gap of a bar at rest, the bottom inset), so
/// it never covers a row.
#[test]
fn a_bars_track_shows_only_where_the_rows_leave_it_room() {
    let columns = [
        Column::new("name", "Name").width(160.0).fixed(),
        Column::new("amp", "Amp").width(500.0),
        Column::new("cab", "Cab").width(400.0),
    ];
    for room in [0.0, TRACK_WIDTH] {
        let style = Noting::default();
        let mut state = TableState::default();
        let mut window = Window::new();
        let (header, row) = window.heights();
        // A look whose track is the page's own colour, opaque.
        let mut tokens = (*crate::tokens(&window.ctx)).clone();
        tokens.scrollbar.track = tokens.background;
        let track = tokens.scrollbar.track;
        assert_eq!(track.a(), 255);
        crate::theme::set_tokens(&window.ctx, tokens);
        let mut library = Library {
            rows: 10,
            ..Library::default()
        };
        let mut shapes = Vec::new();
        // Long enough for the bars to fade in.
        for _ in 0..40 {
            style.0.lock().expect("not poisoned").bars.clear();
            (_, shapes) = window.frame(Vec::new(), |ui| {
                Table::new(&mut state, &columns)
                    .style(&style)
                    .scrollbar_mode(ScrollbarMode::Always)
                    .scrollbar_gap(room)
                    .scrollbar_inset(room)
                    .max_height(header + 6.0 * row + 2.0)
                    .show(ui, &mut library);
            });
        }
        let bars = std::mem::take(&mut style.0.lock().expect("not poisoned").bars);
        assert_eq!(bars.len(), 2, "room {room}: {bars:?}");
        for (vertical, bar, _) in bars {
            let tracks = shapes
                .iter()
                .filter(|shape| {
                    matches!(&shape.shape, Shape::Rect(rect)
                        if rect.rect == bar && rect.fill == track)
                })
                .count();
            assert_eq!(
                tracks,
                usize::from(room > 0.0),
                "room {room}, vertical {vertical}"
            );
        }
    }
}

#[test]
fn the_gap_for_a_scrollbar_is_kept_only_at_rest_and_when_rows_overflow() {
    assert_eq!(
        scrollbar_gap(ScrollbarMode::Always, 500.0, 300.0, TRACK_WIDTH),
        TRACK_WIDTH
    );
    assert_eq!(
        scrollbar_gap(ScrollbarMode::Always, 300.0, 300.0, TRACK_WIDTH),
        0.0
    );
    for mode in [
        ScrollbarMode::Scrolling,
        ScrollbarMode::Hover,
        ScrollbarMode::Hidden,
    ] {
        assert_eq!(
            scrollbar_gap(mode, 500.0, 300.0, TRACK_WIDTH),
            0.0,
            "{mode:?}"
        );
    }
}

/// A row asked for scrolls into view, aligned as asked, two frames on
/// (as egui scrolls to a rect, and as the table reveals the row the keys
/// move to), and stays when no longer asked for.
#[test]
fn a_table_scrolls_to_the_row_asked_for() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let first_shown = |asked: Option<(RangeInclusive<usize>, Option<Align>)>,
                       window: &mut Window,
                       state: &mut TableState| {
        let mut library = Library {
            rows: 200,
            ..Library::default()
        };
        let (rows_top, _) = window.frame(Vec::new(), |ui| {
            let mut table = Table::new(state, &columns).max_height(header + 10.0 * row + 2.0);
            if let Some((rows, align)) = asked.clone() {
                table = table.scroll_to_rows(rows, align);
            }
            table.show(ui, &mut library).response.rect.top() + 1.0 + header
        });
        if asked.is_some() {
            for _ in 0..2 {
                library.cells.clear();
                window.frame(Vec::new(), |ui| {
                    Table::new(state, &columns)
                        .max_height(header + 10.0 * row + 2.0)
                        .show(ui, &mut library);
                });
            }
        }
        // The first row whose top is in view.
        library
            .cells
            .iter()
            .filter(|(_, _, rect)| rect.top() + 0.5 >= rows_top)
            .map(|(row, ..)| *row)
            .min()
            .expect("rows were drawn")
    };
    first_shown(None, &mut window, &mut state);
    assert_eq!(first_shown(None, &mut window, &mut state), 0);
    // Two rows above it at the top.
    assert_eq!(
        first_shown(Some((48..=50, Some(Align::Min))), &mut window, &mut state),
        48
    );
    assert_eq!(first_shown(None, &mut window, &mut state), 48);
    // In view already: nothing moves.
    assert_eq!(
        first_shown(Some((52..=52, None)), &mut window, &mut state),
        48
    );
    // At the bottom: nine rows above it show whole.
    assert_eq!(
        first_shown(Some((120..=120, Some(Align::Max))), &mut window, &mut state),
        111
    );
    // The single-row call is the same.
    let mut library = Library {
        rows: 200,
        ..Library::default()
    };
    window.frame(Vec::new(), |ui| {
        Table::new(&mut state, &columns)
            .max_height(header + 10.0 * row + 2.0)
            .scroll_to_row(10, Some(Align::Min))
            .show(ui, &mut library);
    });
    let mut top = 0.0;
    for _ in 0..2 {
        library.cells.clear();
        (top, _) = window.frame(Vec::new(), |ui| {
            Table::new(&mut state, &columns)
                .max_height(header + 10.0 * row + 2.0)
                .show(ui, &mut library)
                .response
                .rect
                .top()
        });
    }
    let tenth = library
        .cells
        .iter()
        .find(|(shown, ..)| *shown == 10)
        .expect("row 10 shows");
    // Its cell starts its padding below the header.
    let padding = crate::tokens(&window.ctx).shape.metrics.table.cell_paddings[Size::Medium];
    assert_eq!(tenth.2.top(), top + 1.0 + header + padding.y);
}

/// The app keeps the selection: the table shows the rows it names, and
/// reports clicks without changing its own selection or taking focus.
#[test]
fn an_app_can_keep_the_selection() {
    let columns = columns();
    let style = Noting::default();
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let show = |ui: &mut Ui, state: &mut TableState, library: &mut Library| {
        Table::new(state, &columns)
            .style(&style)
            .multi_select(true)
            .app_selection(true)
            .show(ui, library)
    };
    let mut library = Library {
        rows: 6,
        selected: vec![1, 3],
        ..Library::default()
    };
    let (rect, _) = window.frame(Vec::new(), |ui| {
        show(ui, &mut state, &mut library).response.rect
    });
    let row_at = |at: usize| {
        pos2(
            rect.left() + 40.0,
            rect.top() + 1.0 + header + (at as f32 + 0.5) * row,
        )
    };

    style.0.lock().expect("not poisoned").rows.clear();
    library.cells.clear();
    window.modifiers = Modifiers::SHIFT;
    let (shown, _) = window.frame(click(row_at(4), Modifiers::SHIFT), |ui| {
        show(ui, &mut state, &mut library)
    });
    assert_eq!(shown.clicked, Some(4));
    assert_eq!(shown.picked, Some((4, Pick::Range)));
    assert!(!shown.selection_changed);
    assert!(state.selection.is_empty());
    assert!(!shown.response.has_focus());
    let selected: Vec<usize> = style
        .0
        .lock()
        .expect("not poisoned")
        .rows
        .iter()
        .filter(|(_, state)| state.selected)
        .map(|(row, _)| *row)
        .collect();
    assert_eq!(selected, vec![1, 3]);
    assert!(
        library
            .cells
            .iter()
            .all(|(row, selected, _)| *selected == (*row == 1 || *row == 3))
    );

    // Ctrl or Cmd toggles; the app applies it to a selection of its own.
    window.modifiers = Modifiers::COMMAND;
    let (shown, _) = window.frame(click(row_at(2), Modifiers::COMMAND), |ui| {
        show(ui, &mut state, &mut library)
    });
    assert_eq!(shown.picked, Some((2, Pick::Toggle)));
    let mut own = Selection::default();
    own.set([101, 103]);
    let (row, pick) = shown.picked.expect("picked");
    own.pick(row, pick, 6, |row| row as u64 + 100);
    assert_eq!(own.keys().collect::<Vec<_>>(), vec![101, 102, 103]);

    // A table that keeps its own selects and takes focus as before.
    window.modifiers = Modifiers::NONE;
    let (shown, _) = window.frame(click(row_at(2), Modifiers::NONE), |ui| {
        Table::new(&mut state, &columns).show(ui, &mut library)
    });
    assert_eq!(shown.picked, Some((2, Pick::Only)));
    assert!(state.selection.contains(102));
}

/// With the app keeping the selection, the keys that move it are the
/// app's: the table leaves them alone even with focus.
#[test]
fn a_table_whose_app_keeps_the_selection_leaves_the_keys_alone() {
    let columns = columns();
    let mut state = TableState::default();
    let mut window = Window::new();
    let mut library = Library {
        rows: 6,
        ..Library::default()
    };
    let press = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    for events in [
        Vec::new(),
        Vec::new(),
        vec![press(Key::ArrowDown)],
        vec![press(Key::Enter)],
    ] {
        let (shown, _) = window.frame(events, |ui| {
            let shown = Table::new(&mut state, &columns)
                .app_selection(true)
                .show(ui, &mut library);
            if !shown.response.has_focus() {
                ui.memory_mut(|memory| memory.request_focus(shown.response.id));
            }
            shown
        });
        assert!(!shown.selection_changed);
        assert_eq!(shown.activated, None);
    }
    assert!(state.selection.is_empty());
    // The app still hears the arrow.
    let (down, _) = window.frame(vec![press(Key::ArrowDown)], |ui| {
        Table::new(&mut state, &columns)
            .app_selection(true)
            .show(ui, &mut library);
        ui.input(|input| input.key_pressed(Key::ArrowDown))
    });
    assert!(down);
}

#[test]
fn a_selection_can_be_set_and_toggled() {
    let mut selection = Selection::default();
    selection.set([7, 3, 5]);
    assert_eq!(selection.keys().collect::<Vec<_>>(), vec![3, 5, 7]);
    assert_eq!(selection.cursor(), Some(7));
    selection.toggle(5);
    assert_eq!(selection.keys().collect::<Vec<_>>(), vec![3, 7]);
    assert_eq!(selection.cursor(), Some(5));
    selection.toggle(9);
    assert_eq!(selection.keys().collect::<Vec<_>>(), vec![3, 7, 9]);
    // A range runs from the row toggled last.
    let key_of = |row: usize| row as u64;
    selection.pick(11, Pick::Range, 20, key_of);
    assert_eq!(selection.keys().collect::<Vec<_>>(), vec![9, 10, 11]);
    selection.set([]);
    assert!(selection.is_empty());
    assert_eq!(selection.cursor(), None);
}

/// The index of the first shape filled with `color`, and of the first
/// text reading `text`.
fn first_fill(shapes: &[ClippedShape], color: Color32) -> Option<usize> {
    shapes
        .iter()
        .position(|clipped| matches!(&clipped.shape, Shape::Rect(rect) if rect.fill == color))
}

fn first_text(shapes: &[ClippedShape], text: &str) -> Option<usize> {
    shapes.iter().position(
        |clipped| matches!(&clipped.shape, Shape::Text(shown) if shown.galley.text() == text),
    )
}

/// A delegate's header content shows over what the style paints in the
/// cell, and the style hears the column's title as given.
#[test]
fn the_style_paints_under_the_delegates_header() {
    struct Custom;
    impl TableDelegate for Custom {
        fn row_count(&self) -> usize {
            2
        }
        fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
            cell.label(ui, "x");
        }
        fn header(&mut self, ui: &mut Ui, _column: usize, key: &str) -> bool {
            ui.label(format!("custom {key}"));
            true
        }
    }
    let columns = columns();
    let style = Noting::default();
    let mut state = TableState::default();
    let mut window = Window::new();
    let mut shapes = Vec::new();
    for _ in 0..2 {
        style.0.lock().expect("not poisoned").texts.clear();
        (_, shapes) = window.frame(Vec::new(), |ui| {
            Table::new(&mut state, &columns)
                .style(&style)
                .show(ui, &mut Custom);
        });
    }
    let wash = first_fill(&shapes, MARK).expect("the style washed the header");
    let content = first_text(&shapes, "custom name").expect("the delegate drew");
    assert!(wash < content, "{wash} < {content}");
    assert_eq!(
        style.0.lock().expect("not poisoned").texts,
        vec!["Name", "Amp"]
    );
}

/// The style draws the header's line, across the whole header, past the
/// last column.
#[test]
fn a_style_draws_the_headers_line_across_the_table() {
    let columns = [Column::new("name", "Name").width(120.0)];
    let style = Noting::default();
    let mut state = TableState::default();
    let mut window = Window::new();
    let mut library = Library {
        rows: 3,
        ..Library::default()
    };
    let mut shapes = Vec::new();
    let mut rect = Rect::NOTHING;
    for _ in 0..2 {
        (rect, shapes) = window.frame(Vec::new(), |ui| {
            Table::new(&mut state, &columns)
                .style(&style)
                .show(ui, &mut library)
                .response
                .rect
        });
    }
    let lines: Vec<[Pos2; 2]> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::LineSegment { points, stroke } if stroke.color == MARK => Some(*points),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0][0].x, rect.left() + 1.0);
    assert_eq!(lines[0][1].x, rect.right() - 1.0);
}

/// A delegate paints across a whole row after its cells, clipped to the
/// rows rather than a cell.
#[test]
fn a_delegate_paints_across_a_whole_row() {
    let columns = [
        Column::new("number", "#").width(40.0).fixed(),
        Column::new("name", "Name").width(160.0).fill(),
    ];
    let mut state = TableState::default();
    let mut window = Window::new();
    let (header, row) = window.heights();
    let mut library = Library {
        rows: 5,
        ..Library::default()
    };
    let mut shapes = Vec::new();
    let mut rect = Rect::NOTHING;
    for _ in 0..2 {
        library.captions.clear();
        (rect, shapes) = window.frame(Vec::new(), |ui| {
            Table::new(&mut state, &columns)
                .show(ui, &mut library)
                .response
                .rect
        });
    }
    assert_eq!(library.captions.len(), 1);
    let (_, row_rect, clip) = library.captions[0];
    let rows_top = rect.top() + 1.0 + header;
    assert_eq!(row_rect.x_range(), rect.shrink(1.0).x_range());
    assert_eq!(row_rect.top(), rows_top + 2.0 * row);
    assert_eq!(row_rect.height(), row);
    assert_eq!(clip.x_range(), rect.shrink(1.0).x_range());
    assert_eq!(clip.top(), rows_top);
    let caption = first_text(&shapes, "SETLISTS 2").expect("the caption shows");
    let last_cell = shapes
        .iter()
        .rposition(
            |clipped| matches!(&clipped.shape, Shape::Text(text) if text.galley.text() == "Tone"),
        )
        .expect("cells drew");
    assert!(caption > last_cell);
    assert_eq!(
        shapes[caption].clip_rect.x_range(),
        rect.shrink(1.0).x_range()
    );
}

/// A row asked for on several frames in a row scrolls into view once and
/// stays there once no longer asked for, as when it is asked for on one
/// frame: an app that keeps its current row in view by asking each frame
/// does not end up at the bottom.
#[test]
fn a_row_asked_for_again_and_again_scrolls_once() {
    let columns = columns();
    let (header, row) = Window::new().heights();
    for asks in [1, 3, 6] {
        let mut state = TableState::default();
        let mut window = Window::new();
        let mut library = Library {
            rows: 1000,
            ..Library::default()
        };
        let mut shown = Vec::new();
        for frame in 0..asks + 3 {
            library.cells.clear();
            let (rows_top, _) = window.frame(Vec::new(), |ui| {
                let mut table =
                    Table::new(&mut state, &columns).max_height(header + 4.0 * row + 2.0);
                if frame < asks {
                    table = table.scroll_to_row(500, Some(Align::Min));
                }
                table.show(ui, &mut library).response.rect.top() + 1.0 + header
            });
            let first = library
                .cells
                .iter()
                .filter(|(_, _, rect)| rect.top() + 0.5 >= rows_top)
                .map(|(row, ..)| *row)
                .min()
                .expect("rows were drawn");
            shown.push(first);
        }
        // Two frames on from the first ask (as egui scrolls to a rect)
        // row 500 is at the top, and every frame after shows it there.
        assert!(
            shown[2..].iter().all(|&first| first == 500),
            "asked {asks} times: {shown:?}"
        );
    }
}

/// A widget in a cell keeps its id while the table scrolls, so its focus,
/// its animations and what assistive technology knows of it stay with
/// the row: with the cells padded or not, and in a painted cell a button
/// named by the cell's id.
#[test]
fn a_cells_widgets_keep_their_ids_through_a_scroll() {
    #[derive(Default)]
    struct Links {
        painted: bool,
        ids: std::collections::HashMap<usize, egui::Id>,
    }
    impl TableDelegate for Links {
        fn row_count(&self) -> usize {
            200
        }
        fn row_key(&self, row: usize) -> u64 {
            row as u64 + 7
        }
        fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
            let link = if self.painted {
                crate::Button::new("Artist").show_at(ui, cell.id, cell.rect)
            } else {
                ui.add(egui::Label::new("Artist").sense(Sense::click()))
            };
            if cell.column == 0 {
                self.ids.insert(cell.row, link.id);
            }
        }
    }
    for (padding, painted) in [
        (Vec2::ZERO, false),
        (vec2(8.0, 0.0), false),
        (Vec2::ZERO, true),
    ] {
        let columns = columns().map(|column| if painted { column.painted() } else { column });
        let mut state = TableState::default();
        let mut window = Window::new();
        let (header, row) = window.heights();
        let mut links = Links {
            painted,
            ..Links::default()
        };
        let mut ids_at = |scroll: Option<usize>, window: &mut Window, links: &mut Links| {
            for _ in 0..3 {
                links.ids.clear();
                window.frame(Vec::new(), |ui| {
                    let mut table = Table::new(&mut state, &columns)
                        .cell_padding(padding)
                        .max_height(header + 10.0 * row + 2.0);
                    if let Some(to) = scroll {
                        table = table.scroll_to_rows(to..=to, Some(Align::Min));
                    }
                    table.show(ui, links);
                });
            }
            links.ids.clone()
        };
        let before = ids_at(None, &mut window, &mut links);
        let after = ids_at(Some(3), &mut window, &mut links);
        assert!(!after.contains_key(&0), "the table scrolled");
        assert_eq!(
            before.get(&5),
            after.get(&5),
            "padding {padding:?}, painted {painted}"
        );
        assert!(before.contains_key(&5), "row 5 was drawn");
    }
}

/// A painted column's cells draw into the row's Ui, without one of their
/// own: clipped to the cell, which `TableCell::rect` gives whole, padding
/// and all. The other columns' cells have their Ui, named by the cell's
/// id, and a painted cell gets its Ui back while it is edited.
#[test]
fn a_painted_cell_draws_into_the_rows_ui_at_its_rect() {
    /// Each cell drawn: its row and column, its rect, the clip it got,
    /// and whether its Ui was its own.
    #[derive(Default)]
    struct Seen {
        cells: Vec<(usize, usize, Rect, Rect, bool)>,
    }
    impl TableDelegate for Seen {
        fn row_count(&self) -> usize {
            3
        }
        fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
            let own = ui.scope_id() == cell.id;
            self.cells
                .push((cell.row, cell.column, cell.rect, ui.clip_rect(), own));
        }
    }
    let columns = [
        Column::new("name", "Name").width(160.0).painted(),
        Column::new("amp", "Amp").width(120.0),
    ];
    let mut state = TableState::default();
    let mut window = Window::new();
    let mut seen = Seen::default();
    let mut frame = |state: &mut TableState, seen: &mut Seen| {
        seen.cells.clear();
        window.frame(Vec::new(), |ui| {
            Table::new(state, &columns)
                .cell_padding(vec2(8.0, 3.0))
                .show(ui, seen);
        });
    };
    frame(&mut state, &mut seen);
    frame(&mut state, &mut seen);
    assert_eq!(seen.cells.len(), 6);
    for &(row, column, rect, clip, own) in &seen.cells {
        assert_eq!(own, column == 1, "row {row}, column {column}");
        let width = if column == 0 { 160.0 } else { 120.0 };
        assert!((rect.width() - width).abs() < 0.01, "{rect:?}");
        assert!(rect.contains_rect(clip) && clip.is_positive(), "{clip:?}");
    }
    state.editing = Some((1, 0));
    frame(&mut state, &mut seen);
    let edited = seen
        .cells
        .iter()
        .find(|&&(row, column, ..)| (row, column) == (1, 0))
        .expect("the edited cell is drawn");
    assert!(edited.4, "the edited cell has its Ui");
}

/// A delegate that draws a sortable heading itself, under a style that
/// paints no arrow (Spotifast's # and clock), can draw its own arrow in
/// the room kept for the built-in one, and lays out from the column's
/// left edge, which that room does not move.
#[test]
fn a_delegate_can_draw_its_own_arrow_in_a_sortable_heading() {
    struct Plain;
    impl TableStyle for Plain {
        fn paint_row(&self, row: &TableRowConfiguration<'_>) {
            table_styles::Standard.paint_row(row);
        }
        fn paint_header(&self, header: &TableHeaderConfiguration<'_>) {
            header.paint_title(None);
        }
    }
    #[derive(Default)]
    struct Numbered {
        content: Option<Rect>,
    }
    impl TableDelegate for Numbered {
        fn row_count(&self) -> usize {
            3
        }
        fn row_key(&self, row: usize) -> u64 {
            row as u64
        }
        fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
            cell.label(ui, "1");
        }
        fn header(&mut self, ui: &mut Ui, _column: usize, key: &str) -> bool {
            if key != "number" {
                return false;
            }
            let content = ui.max_rect();
            self.content = Some(content);
            let arrow = Rect::from_center_size(
                pos2(content.left() + 42.0, content.center().y),
                vec2(6.0, 6.0),
            );
            ui.painter().rect_filled(arrow, 0.0, MARK);
            true
        }
    }
    let columns = [
        Column::new("number", "#").width(52.0).sortable(),
        Column::new("title", "Title").width(200.0).fill(),
    ];
    let mut state = TableState::default();
    let mut window = Window::new();
    let mut delegate = Numbered::default();
    let mut shapes = Vec::new();
    for _ in 0..2 {
        (_, shapes) = window.frame(Vec::new(), |ui| {
            Table::new(&mut state, &columns)
                .style(&Plain)
                .cell_padding(Vec2::ZERO)
                .show(ui, &mut delegate);
        });
    }
    let content = delegate.content.expect("the delegate drew the heading");
    let at = first_fill(&shapes, MARK).expect("the arrow was painted");
    let arrow = shapes[at].shape.visual_bounding_rect();
    let clip = shapes[at].clip_rect;
    assert!(
        clip.contains_rect(arrow),
        "the arrow {arrow:?} is cut by {clip:?}"
    );
    // The heading's content starts where the column does, and the column
    // keeps its whole width.
    assert_eq!(content.left(), clip.left(), "{content:?} in {clip:?}");
    assert_eq!(clip.width(), 52.0, "{clip:?}");
}

/// The pointer coming onto a table at rest, or leaving it, asks for no
/// more frames than the row's hover takes: egui's own bars in the
/// table's scroll area, which never show, fade nothing in or out.
#[test]
fn a_pointer_crossing_a_table_at_rest_asks_for_few_frames() {
    let columns = columns();
    let mut state = TableState::default();
    let ctx = egui::Context::default();
    let mut library = Library {
        rows: 200,
        ..Library::default()
    };
    let mut time = 0.0;
    let mut frames = |pos: Pos2| {
        let mut asked = 0;
        for frame in 0..60 {
            time += 1.0 / 60.0;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                time: Some(time),
                events: if frame == 0 {
                    vec![Event::PointerMoved(pos)]
                } else {
                    Vec::new()
                },
                ..RawInput::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                Table::new(&mut state, &columns)
                    .scrollbar_mode(ScrollbarMode::Scrolling)
                    .max_height(300.0)
                    .show(ui, &mut library);
            });
            output.textures_delta.clear();
            if output.viewport_output[&egui::ViewportId::ROOT]
                .repaint_delay
                .is_zero()
            {
                asked += 1;
            }
        }
        asked
    };
    // Settled first, away from the table.
    frames(pos2(700.0, 590.0));
    let onto = frames(pos2(100.0, 100.0));
    let off = frames(pos2(700.0, 590.0));
    assert!(onto <= 3, "{onto} frames asked for on the way in");
    assert!(off <= 3, "{off} frames asked for on the way out");
}
