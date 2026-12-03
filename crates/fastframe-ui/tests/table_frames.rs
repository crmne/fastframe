//! What a [`Table`] costs a frame, headless, and whether it asks for
//! frames while nothing happens.
//!
//! `an_idle_table_asks_for_no_frames` runs with the other tests. The
//! measurement is a report to read, in release:
//! `cargo test --release -p fastframe-ui --test table_frames -- --ignored --nocapture`.

use std::time::{Duration, Instant};

use egui::{Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, RawInput, TouchPhase};
use fastframe_ui::{Column, Table, TableState};

/// The window: room for the table and a little around it.
const WINDOW: egui::Vec2 = egui::vec2(1000.0, 700.0);
/// A frame's length, so animations and scrollbar fades run their course.
const FRAME: f64 = 1.0 / 60.0;

/// A table of `rows` rows and eight columns, in a headless window.
struct Bench {
    ctx: egui::Context,
    state: TableState,
    columns: Vec<Column<'static>>,
    rows: usize,
    time: f64,
    /// Whether the last frame asked for another.
    repaint: Option<Duration>,
    /// Whether the pointer has been put over the table: once, as any
    /// event asks egui for another frame.
    pointer: bool,
}

impl Bench {
    fn new(rows: usize) -> Self {
        let ctx = egui::Context::default();
        ctx.set_fonts(
            fastframe_fonts::FontSetup::default()
                .primary(fastframe_fonts::Primary::Inter)
                .system_fallbacks(false)
                .definitions(),
        );
        let mut columns = vec![Column::new("name", "Name").width(180.0).fixed()];
        for index in 1..8 {
            let column = Column::new(format!("c{index}"), format!("Column {index}")).sortable();
            columns.push(if index % 3 == 0 {
                column.text_right()
            } else {
                column
            });
        }
        Self {
            ctx,
            state: TableState::default(),
            columns,
            rows,
            time: 0.0,
            repaint: None,
            pointer: false,
        }
    }

    /// One frame with `events`, the pointer over the table; returns its
    /// cost, layout and tessellation.
    fn frame(&mut self, events: Vec<Event>) -> Duration {
        self.time += FRAME;
        let mut all = Vec::new();
        if !std::mem::replace(&mut self.pointer, true) {
            all.push(Event::PointerMoved(egui::pos2(500.0, 300.0)));
        }
        all.extend(events);
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, WINDOW)),
            time: Some(self.time),
            events: all,
            ..RawInput::default()
        };
        let (columns, rows, state) = (&self.columns, self.rows, &mut self.state);
        let start = Instant::now();
        let mut output = self.ctx.run_ui(input, |ui| {
            let shown = Table::new(state, columns)
                .stripe(true)
                .max_height(600.0)
                .show_cells(ui, rows, |ui, cell| {
                    if cell.column == 0 {
                        cell.label(ui, format!("Track {}", cell.row));
                    } else {
                        cell.label(ui, format!("{} · {}", cell.row, cell.column));
                    }
                });
            if !shown.response.has_focus() {
                ui.memory_mut(|memory| memory.request_focus(shown.response.id));
            }
        });
        let shapes = std::mem::take(&mut output.shapes);
        let _ = self.ctx.tessellate(shapes, output.pixels_per_point);
        let cost = start.elapsed();
        output.textures_delta.clear();
        self.repaint = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map(|viewport| viewport.repaint_delay)
            .filter(|delay| *delay != Duration::MAX);
        cost
    }

    /// Frames with no input until the table stops asking for them, or
    /// ten seconds pass.
    fn settle(&mut self) {
        for _ in 0..600 {
            self.frame(Vec::new());
            if self.repaint.is_none() {
                return;
            }
        }
    }

    /// Selects row `row` with the keys, which scrolls it into view.
    fn go_to(&mut self, row: usize) {
        self.settle();
        self.state.selection.select(row.saturating_sub(1) as u64);
        self.frame(vec![press(Key::ArrowDown)]);
        self.settle();
    }
}

fn press(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn wheel(points: f32) -> Event {
    Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: egui::vec2(0.0, points),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    }
}

/// The mean and the 95th percentile of `costs`, in microseconds.
fn summary(mut costs: Vec<Duration>) -> (f64, f64) {
    costs.sort();
    let mean = costs.iter().sum::<Duration>().as_secs_f64() / costs.len() as f64;
    let p95 = costs[costs.len() * 95 / 100].as_secs_f64();
    (mean * 1e6, p95 * 1e6)
}

/// A table at rest, scrolled anywhere, asks for no frames once its
/// scrollbar has faded.
#[test]
fn an_idle_table_asks_for_no_frames() {
    let mut bench = Bench::new(500);
    bench.go_to(250);
    for _ in 0..3 {
        bench.frame(Vec::new());
        assert_eq!(bench.repaint, None, "an idle table asked for a frame");
    }
}

#[test]
#[ignore = "a measurement to read, not a check; run it in release"]
#[allow(clippy::print_stdout, reason = "the measurement is its printed table")]
fn table_frame_costs() {
    const FRAMES: usize = 300;
    println!("{:<34} {:>10} {:>10}", "case", "mean µs", "p95 µs");
    for (name, rows, at) in [
        ("100,000 rows x 8, middle", 100_000, 50_000),
        ("500 rows x 8, top", 500, 0),
        ("500 rows x 8, middle", 500, 250),
    ] {
        let mut bench = Bench::new(rows);
        bench.go_to(at);
        let rest: Vec<Duration> = (0..FRAMES).map(|_| bench.frame(Vec::new())).collect();
        let (mean, p95) = summary(rest);
        println!(
            "{:<34} {mean:>10.1} {p95:>10.1}",
            format!("{name}, at rest")
        );
        // Down then back up, a row a frame, so the view stays near `at`.
        let scrolling: Vec<Duration> = (0..FRAMES)
            .map(|frame| {
                let delta = if frame < FRAMES / 2 { -36.0 } else { 36.0 };
                bench.frame(vec![wheel(delta)])
            })
            .collect();
        let (mean, p95) = summary(scrolling);
        println!(
            "{:<34} {mean:>10.1} {p95:>10.1}",
            format!("{name}, scrolling")
        );
        bench.settle();
        bench.frame(Vec::new());
        println!(
            "{:<34} {}",
            format!("{name}, idle"),
            bench
                .repaint
                .map_or("asks for no frames".to_owned(), |delay| format!(
                    "asks for a frame in {delay:?}"
                ))
        );
    }
}
