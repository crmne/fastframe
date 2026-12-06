//! The frame bench: what a frame of every test app and every story costs,
//! headless, so fastframe-ui stays fast.
//!
//! ```sh
//! cargo test --locked --release -p fastframe-gallery -- --ignored --nocapture --test-threads=1 --exact frame_bench::frame_bench
//! ```
//!
//! Each test app runs in every look, light and dark, and each story in
//! every look, light, in three scenarios: at rest (no input), hovering (the
//! pointer sweeping the window) and scrolling (the wheel over the middle of
//! the window, down then up). Every scenario starts in a fresh context,
//! settles, warms up, then measures a number of frames. For each it
//! reports:
//!
//! - `ui`: [`egui::Context::run_ui`], the UI pass (every pass of a frame
//!   that asked for a discard), mean and 95th percentile, in µs;
//! - `tess`: [`egui::Context::tessellate`] of the frame's shapes, mean µs;
//! - `pass`: passes a frame (more than one when something asked for a
//!   discard);
//! - `alloc` and `KB`: heap allocations (and reallocations) a frame, and
//!   the bytes they asked for, in the UI pass and in tessellation, from a
//!   counting allocator on this thread;
//! - `shapes`, `text` and `vtx`: shapes a frame (a [`egui::Shape::Vec`]
//!   counts its members), text shapes among them, and the vertices they
//!   tessellate to;
//! - `blank` and `culled`: shapes that draw nothing (transparent, empty)
//!   and shapes wholly outside their clip rectangle, both made for
//!   nothing;
//! - `lay`: text shapes a frame whose galley was laid out anew (a galley
//!   cache miss: egui hands out the same galley while it hits);
//! - `uis`: containers in the frame's accessibility tree, one per child
//!   [`egui::Ui`], counted on one extra frame after the measurement;
//! - `idle`: at rest, how many measured frames asked for another (should be
//!   0), and the first `cause`;
//! - `relaid`: at rest, the first texts laid out anew, each with its wrap
//!   width (should be none).
//!
//! Knobs, as environment variables: `FASTFRAME_BENCH_FRAMES` (frames
//! measured a scenario, 300), `FASTFRAME_BENCH_ONLY` (run only targets whose
//! name contains this), `FASTFRAME_BENCH_STORIES=0` (test apps only),
//! `FASTFRAME_BENCH_PPP` (pixels per point, 1), `FASTFRAME_BENCH_TSV`
//! (also write every row to this file, to compare two runs), and
//! `FASTFRAME_BENCH_ACCESSKIT=1` (measure with the accessibility tree on,
//! as under a screen reader).
//!
//! `unsafe` is allowed here because a counting [`GlobalAlloc`] is an
//! `unsafe impl`; every call forwards to [`System`] unchanged, and only
//! thread-local counters are added, so the allocator's contract is
//! [`System`]'s own. It is compiled only into the gallery's tests.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::backtrace::Backtrace;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use egui::epaint::{ClippedShape, Galley, Primitive, Shape};

use crate::stories::test_apps::{self, Probe};
use crate::stories::{self, State};

mod playlist;

use playlist::Playlist;

/// Counts this thread's allocations, so other test threads do not show,
/// and, while [`trace`] runs, records where each was made.
struct Counting;

thread_local! {
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
    static BYTES: Cell<u64> = const { Cell::new(0) };
    /// Whether to record each allocation's backtrace.
    static TRACING: Cell<bool> = const { Cell::new(false) };
    /// Set while a backtrace is captured, whose own allocations are not
    /// recorded.
    static CAPTURING: Cell<bool> = const { Cell::new(false) };
    static TRACES: RefCell<Vec<(Backtrace, usize)>> = const { RefCell::new(Vec::new()) };
}

fn count(bytes: usize) {
    // `try_with`: the allocator runs while thread locals are torn down.
    let _ = ALLOCS.try_with(|count| count.set(count.get() + 1));
    let _ = BYTES.try_with(|total| total.set(total.get() + bytes as u64));
    if TRACING.try_with(Cell::get).unwrap_or(false)
        && !CAPTURING
            .try_with(|capturing| capturing.replace(true))
            .unwrap_or(true)
    {
        let backtrace = Backtrace::force_capture();
        let _ = TRACES.try_with(|traces| traces.borrow_mut().push((backtrace, bytes)));
        let _ = CAPTURING.try_with(|capturing| capturing.set(false));
    }
}

// SAFETY: every call goes to the system allocator unchanged; the counters
// are const thread locals, and a backtrace is captured only outside a
// capture, so counting never recurses.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size());
        // SAFETY: the caller's layout, passed on.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(layout.size());
        // SAFETY: the caller's layout, passed on.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller's pointer and layout, passed on.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count(new_size);
        // SAFETY: the caller's pointer, layout and size, passed on.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// This thread's allocations and bytes so far.
fn allocated() -> (u64, u64) {
    (ALLOCS.with(Cell::get), BYTES.with(Cell::get))
}

/// Runs `run` recording every allocation it makes on this thread: each
/// one's backtrace and size.
fn trace(run: impl FnOnce()) -> Vec<(Backtrace, usize)> {
    TRACING.with(|tracing| tracing.set(true));
    run();
    TRACING.with(|tracing| tracing.set(false));
    TRACES.with(|traces| std::mem::take(&mut *traces.borrow_mut()))
}

/// A frame's length, so animations and fades run their course.
const FRAME: f64 = 1.0 / 60.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Scenario {
    Rest,
    Hover,
    Scroll,
}

impl Scenario {
    const ALL: [Self; 3] = [Self::Rest, Self::Hover, Self::Scroll];

    fn name(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Hover => "hover",
            Self::Scroll => "scroll",
        }
    }

    /// Frame `frame`'s events in a window `size` large.
    fn events(self, frame: usize, size: egui::Vec2) -> Vec<egui::Event> {
        match self {
            Self::Rest => Vec::new(),
            // A Lissajous sweep over the whole window, about 30 points a
            // frame, so the pointer crosses every widget's edges.
            Self::Hover => {
                let t = frame as f32;
                let x = size.x * (0.5 + 0.47 * (t * 0.071).sin());
                let y = size.y * (0.5 + 0.47 * (t * 0.043).sin());
                vec![egui::Event::PointerMoved(egui::pos2(x, y))]
            }
            // The wheel down for a second, then up, over the left, the
            // middle and the right of the window in turn, so a sidebar, a
            // list and a detail pane each scroll.
            Self::Scroll => {
                let down = (frame / 60).is_multiple_of(2);
                let across = [0.2, 0.5, 0.8][(frame / 120) % 3];
                vec![
                    egui::Event::PointerMoved(egui::pos2(size.x * across, size.y * 0.55)),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, if down { -30.0 } else { 30.0 }),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Wheel,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]
            }
        }
    }
}

/// Something to draw: a test app in its window, or a story in the
/// gallery's scroll area.
#[derive(Clone, Copy)]
enum Target {
    App(&'static test_apps::TestApp),
    Story(&'static stories::Story),
    /// A playlist-like table, through fastframe-ui or bare egui_table.
    Playlist(Playlist),
}

impl Target {
    fn name(self) -> String {
        match self {
            Self::App(app) => format!("app {}", app.slug.trim_start_matches("test-")),
            Self::Story(story) => format!("story {}", story.slug),
            Self::Playlist(playlist) => playlist.name().to_owned(),
        }
    }

    fn size(self) -> egui::Vec2 {
        match self {
            Self::App(_) => test_apps::WINDOW,
            Self::Story(_) => egui::vec2(1000.0, 900.0),
            Self::Playlist(_) => egui::vec2(1000.0, 700.0),
        }
    }

    fn draw(self, ui: &mut egui::Ui, state: &mut State) {
        match self {
            Self::App(app) => {
                let theme = fastframe_ui::tokens(ui.ctx());
                let window = ui.max_rect();
                ui.painter().rect_filled(window, 0.0, theme.background);
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(app.slug)
                        .max_rect(window)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                child.set_clip_rect(window);
                (app.draw)(&mut child, &mut state.test_apps, &mut Probe::default());
            }
            Self::Story(story) => {
                egui::ScrollArea::vertical().show(ui, |ui| (story.show)(ui, state));
            }
            Self::Playlist(playlist) => {
                let theme = fastframe_ui::tokens(ui.ctx());
                ui.painter()
                    .rect_filled(ui.max_rect(), 0.0, theme.background);
                playlist::draw(ui, playlist);
            }
        }
    }
}

/// What one frame cost and drew.
#[derive(Default, Clone, Copy)]
struct Sample {
    ui: Duration,
    tess: Duration,
    passes: usize,
    ui_allocs: u64,
    ui_bytes: u64,
    tess_allocs: u64,
    shapes: usize,
    texts: usize,
    blank: usize,
    culled: usize,
    laid_out: usize,
    vertices: usize,
    repaint: bool,
}

/// A headless window drawing one target.
struct Bench {
    ctx: egui::Context,
    state: State,
    target: Target,
    time: f64,
    ppp: f32,
    /// The galleys the last frame painted, by address, to tell a cache
    /// hit (the same galley) from a new layout. Held, so no new galley
    /// takes a freed one's address.
    galleys: HashMap<usize, Arc<Galley>>,
    /// The texts of the galleys the last frame laid out anew.
    new_texts: Vec<String>,
    /// Whether the accessibility tree is on in every frame
    /// (`FASTFRAME_BENCH_ACCESSKIT=1`).
    accesskit: bool,
}

impl Bench {
    fn new(target: Target, look: &str, dark: bool, ppp: f32) -> Self {
        let ctx = egui::Context::default();
        ctx.set_fonts(
            fastframe_fonts::FontSetup::default()
                .primary(fastframe_fonts::Primary::Inter)
                .system_fallbacks(false)
                .definitions(),
        );
        ctx.set_pixels_per_point(ppp);
        fastframe_ui::set_look(&ctx, crate::app::look_named(look, None));
        ctx.set_theme(crate::app::appearance(dark));
        let accesskit = std::env::var("FASTFRAME_BENCH_ACCESSKIT").is_ok_and(|value| value == "1");
        if accesskit {
            ctx.enable_accesskit();
        }
        Self {
            ctx,
            state: State::default(),
            target,
            time: 0.0,
            ppp,
            galleys: HashMap::new(),
            new_texts: Vec::new(),
            accesskit,
        }
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> Sample {
        self.time += FRAME;
        self.run(events, false).0
    }

    /// A frame at [`Self::time`], with how long after it egui is asked to
    /// repaint and, when `fingerprint`, a hash of what it drew.
    fn run(&mut self, events: Vec<egui::Event>, fingerprint: bool) -> (Sample, Duration, u64) {
        let size = self.target.size();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            time: Some(self.time),
            events,
            ..egui::RawInput::default()
        };
        let (target, state) = (self.target, &mut self.state);
        let before = allocated();
        let start = Instant::now();
        let mut output = self.ctx.run_ui(input, |ui| target.draw(ui, state));
        let ui = start.elapsed();
        let after_ui = allocated();

        let shapes = std::mem::take(&mut output.shapes);
        let drawn = if fingerprint {
            use std::hash::{Hash as _, Hasher as _};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            format!("{shapes:?}").hash(&mut hasher);
            hasher.finish()
        } else {
            0
        };
        let Tally {
            shapes: count,
            texts,
            blank,
            culled,
            galleys,
        } = walk(&shapes);
        self.new_texts = galleys
            .iter()
            .filter(|(address, _)| !self.galleys.contains_key(address))
            .map(|(_, galley)| {
                format!(
                    "{:?}@{}",
                    galley.text().chars().take(24).collect::<String>(),
                    galley.job.wrap.max_width
                )
            })
            .collect();
        let laid_out = self.new_texts.len();
        self.galleys = galleys;

        let before_tess = allocated();
        let start = Instant::now();
        let primitives = self.ctx.tessellate(shapes, self.ppp);
        let tess = start.elapsed();
        let after_tess = allocated();
        let vertices = primitives
            .iter()
            .map(|primitive| match &primitive.primitive {
                Primitive::Mesh(mesh) => mesh.vertices.len(),
                Primitive::Callback(_) | Primitive::Clear(_) => 0,
            })
            .sum();
        drop(primitives);
        output.textures_delta.clear();
        let delay = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map_or(Duration::MAX, |viewport| viewport.repaint_delay);
        let repaint = delay != Duration::MAX;
        let sample = Sample {
            ui,
            tess,
            passes: output.platform_output.num_completed_passes,
            ui_allocs: after_ui.0 - before.0,
            ui_bytes: after_ui.1 - before.1,
            tess_allocs: after_tess.0 - before_tess.0,
            shapes: count,
            texts,
            blank,
            culled,
            laid_out,
            vertices,
            repaint,
        };
        (sample, delay, drawn)
    }

    /// Frames with no input until nothing asks for another, or ten
    /// seconds pass.
    fn settle(&mut self) {
        for _ in 0..600 {
            if !self.frame(Vec::new()).repaint {
                return;
            }
        }
    }

    /// One frame with the accessibility tree on: how many containers
    /// (child `Ui`s) it holds.
    fn containers(&mut self) -> usize {
        self.ctx.enable_accesskit();
        self.time += FRAME;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                self.target.size(),
            )),
            time: Some(self.time),
            ..egui::RawInput::default()
        };
        let (target, state) = (self.target, &mut self.state);
        let output = self.ctx.run_ui(input, |ui| target.draw(ui, state));
        if !self.accesskit {
            self.ctx.disable_accesskit();
        }
        output.platform_output.accesskit_update.map_or(0, |update| {
            update
                .nodes
                .iter()
                .filter(|(_, node)| node.role() == egui::accesskit::Role::GenericContainer)
                .count()
        })
    }
}

/// What a frame's shapes hold.
#[derive(Default)]
struct Tally {
    /// Shapes, a `Vec` counting its members.
    shapes: usize,
    /// Text shapes among them.
    texts: usize,
    /// Shapes that draw nothing: no-ops, and rectangles, circles, lines
    /// and paths in transparent colours, and empty texts.
    blank: usize,
    /// Shapes wholly outside their clip rectangle, which the tessellator
    /// throws away: work the UI pass did for nothing seen.
    culled: usize,
    /// The galleys painted, by address.
    galleys: HashMap<usize, Arc<Galley>>,
}

/// Whether `shape` draws nothing at all.
fn blank(shape: &Shape) -> bool {
    use egui::Color32;
    let line = |stroke: &egui::Stroke| stroke.width <= 0.0 || stroke.color == Color32::TRANSPARENT;
    match shape {
        Shape::Noop => true,
        Shape::Rect(rect) => rect.fill == Color32::TRANSPARENT && line(&rect.stroke),
        Shape::Circle(circle) => circle.fill == Color32::TRANSPARENT && line(&circle.stroke),
        Shape::LineSegment { stroke, .. } => line(stroke),
        Shape::Path(path) => {
            path.fill == Color32::TRANSPARENT
                && (path.stroke.width <= 0.0
                    || path.stroke.color == egui::epaint::ColorMode::TRANSPARENT)
        }
        Shape::Text(text) => text.galley.is_empty(),
        _ => false,
    }
}

fn walk(shapes: &[ClippedShape]) -> Tally {
    fn visit(shape: &Shape, clip: egui::Rect, tally: &mut Tally) {
        if let Shape::Vec(shapes) = shape {
            for shape in shapes {
                visit(shape, clip, tally);
            }
            return;
        }
        tally.shapes += 1;
        if blank(shape) {
            tally.blank += 1;
        } else if !shape.visual_bounding_rect().intersects(clip) {
            tally.culled += 1;
        }
        if let Shape::Text(text) = shape {
            tally.texts += 1;
            tally
                .galleys
                .insert(Arc::as_ptr(&text.galley) as usize, Arc::clone(&text.galley));
        }
    }
    let mut tally = Tally::default();
    for clipped in shapes {
        visit(&clipped.shape, clipped.clip_rect, &mut tally);
    }
    tally
}

/// One scenario's measurement, summarised.
struct Row {
    target: String,
    look: &'static str,
    dark: bool,
    scenario: Scenario,
    ui_mean: f64,
    ui_p95: f64,
    tess_mean: f64,
    passes: f64,
    ui_allocs: f64,
    ui_kb: f64,
    tess_allocs: f64,
    shapes: f64,
    texts: f64,
    blank: f64,
    culled: f64,
    laid_out: f64,
    vertices: f64,
    containers: usize,
    idle: usize,
    cause: String,
    relaid: String,
}

fn mean(samples: &[Sample], value: impl Fn(&Sample) -> f64) -> f64 {
    samples.iter().map(value).sum::<f64>() / samples.len() as f64
}

fn measure(
    target: Target,
    look: &'static str,
    dark: bool,
    scenario: Scenario,
    frames: usize,
    ppp: f32,
) -> Row {
    let mut bench = Bench::new(target, look, dark, ppp);
    let size = target.size();
    // The pointer over the window first, as a person's would be.
    bench.frame(vec![egui::Event::PointerMoved((size / 2.0).to_pos2())]);
    bench.settle();
    for frame in 0..60 {
        bench.frame(scenario.events(frame, size));
    }
    if scenario == Scenario::Rest {
        bench.settle();
    }
    let (mut cause, mut relaid) = (String::new(), String::new());
    let samples: Vec<Sample> = (0..frames)
        .map(|frame| {
            let sample = bench.frame(scenario.events(60 + frame, size));
            if scenario == Scenario::Rest {
                if sample.repaint && cause.is_empty() {
                    cause = bench
                        .ctx
                        .repaint_causes()
                        .first()
                        .map(|cause| {
                            // From the crate's name on, not the registry's path.
                            let file = cause
                                .file
                                .rsplit_once("/src/index.crates.io-")
                                .map_or(cause.file, |(_, file)| {
                                    file.split_once('/').map_or(file, |(_, file)| file)
                                });
                            format!("{file}:{} {}", cause.line, cause.reason)
                        })
                        .unwrap_or_default();
                }
                if relaid.is_empty() && !bench.new_texts.is_empty() {
                    relaid = bench
                        .new_texts
                        .iter()
                        .take(3)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(" ");
                }
            }
            sample
        })
        .collect();
    let mut ui: Vec<f64> = samples
        .iter()
        .map(|sample| sample.ui.as_secs_f64() * 1e6)
        .collect();
    ui.sort_by(f64::total_cmp);
    let containers = if scenario == Scenario::Rest {
        bench.containers()
    } else {
        0
    };
    Row {
        target: target.name(),
        look,
        dark,
        scenario,
        ui_mean: ui.iter().sum::<f64>() / ui.len() as f64,
        ui_p95: ui[ui.len() * 95 / 100],
        tess_mean: mean(&samples, |sample| sample.tess.as_secs_f64() * 1e6),
        passes: mean(&samples, |sample| sample.passes as f64),
        ui_allocs: mean(&samples, |sample| sample.ui_allocs as f64),
        ui_kb: mean(&samples, |sample| sample.ui_bytes as f64 / 1024.0),
        tess_allocs: mean(&samples, |sample| sample.tess_allocs as f64),
        shapes: mean(&samples, |sample| sample.shapes as f64),
        texts: mean(&samples, |sample| sample.texts as f64),
        blank: mean(&samples, |sample| sample.blank as f64),
        culled: mean(&samples, |sample| sample.culled as f64),
        laid_out: mean(&samples, |sample| sample.laid_out as f64),
        vertices: mean(&samples, |sample| sample.vertices as f64),
        containers,
        idle: if scenario == Scenario::Rest {
            samples.iter().filter(|sample| sample.repaint).count()
        } else {
            0
        },
        cause,
        relaid,
    }
}

const HEADER: [&str; 21] = [
    "target", "look", "mode", "scenario", "ui", "ui95", "tess", "pass", "alloc", "KB", "tessal",
    "shapes", "text", "blank", "culled", "lay", "vtx", "uis", "idle", "cause", "relaid",
];

impl Row {
    fn cells(&self) -> [String; 21] {
        [
            self.target.clone(),
            self.look.to_lowercase(),
            (if self.dark { "dark" } else { "light" }).to_owned(),
            self.scenario.name().to_owned(),
            format!("{:.1}", self.ui_mean),
            format!("{:.1}", self.ui_p95),
            format!("{:.1}", self.tess_mean),
            format!("{:.2}", self.passes),
            format!("{:.0}", self.ui_allocs),
            format!("{:.1}", self.ui_kb),
            format!("{:.0}", self.tess_allocs),
            format!("{:.0}", self.shapes),
            format!("{:.0}", self.texts),
            format!("{:.0}", self.blank),
            format!("{:.0}", self.culled),
            format!("{:.1}", self.laid_out),
            format!("{:.0}", self.vertices),
            self.containers.to_string(),
            self.idle.to_string(),
            self.cause.clone(),
            self.relaid.clone(),
        ]
    }
}

#[test]
#[ignore = "a measurement to read, not a check; run it in release, alone"]
#[allow(clippy::print_stdout, reason = "the measurement is its printed table")]
fn frame_bench() {
    let env = |name: &str| std::env::var(name).ok();
    let frames = env("FASTFRAME_BENCH_FRAMES")
        .and_then(|value| value.parse().ok())
        .unwrap_or(300);
    let ppp = env("FASTFRAME_BENCH_PPP")
        .and_then(|value| value.parse().ok())
        .unwrap_or(1.0);
    let only = env("FASTFRAME_BENCH_ONLY");
    let with_stories = env("FASTFRAME_BENCH_STORIES").is_none_or(|value| value != "0");

    let mut targets: Vec<(Target, &[bool])> = test_apps::APPS
        .iter()
        .map(|app| (Target::App(app), &[false, true][..]))
        .collect();
    if with_stories {
        targets.extend(
            stories::ALL
                .iter()
                .map(|story| (Target::Story(story), &[false][..])),
        );
    }
    targets.retain(|(target, _)| {
        only.as_deref()
            .is_none_or(|only| target.name().contains(only))
    });

    let widths = [
        20, 9, 5, 6, 8, 8, 7, 5, 6, 7, 6, 6, 5, 5, 6, 5, 7, 5, 4, 0, 0,
    ];
    let line = |cells: &[String]| {
        let mut out = String::new();
        for (cell, width) in cells.iter().zip(widths) {
            let _ = write!(out, "{cell:>width$} ");
        }
        out.trim_end().to_owned()
    };
    println!("{}", line(&HEADER.map(str::to_owned)));
    let mut rows = Vec::new();
    for (target, modes) in targets {
        for look in crate::app::LOOKS {
            for &dark in modes {
                for scenario in Scenario::ALL {
                    let row = measure(target, look, dark, scenario, frames, ppp);
                    println!("{}", line(&row.cells()));
                    rows.push(row);
                }
            }
        }
    }

    // Each scenario's total over every app, by look: one number a look.
    println!();
    println!("test apps, mean UI pass + tessellation (µs) by look and scenario");
    for look in crate::app::LOOKS {
        let mut out = format!("{:>10}", look.to_lowercase());
        for scenario in Scenario::ALL {
            let picked: Vec<&Row> = rows
                .iter()
                .filter(|row| {
                    row.target.starts_with("app ") && row.look == look && row.scenario == scenario
                })
                .collect();
            if picked.is_empty() {
                continue;
            }
            let cost = picked
                .iter()
                .map(|row| row.ui_mean + row.tess_mean)
                .sum::<f64>()
                / picked.len() as f64;
            let _ = write!(out, "  {} {cost:>7.1}", scenario.name());
        }
        println!("{out}");
    }

    if let Some(path) = env("FASTFRAME_BENCH_TSV") {
        let mut tsv = HEADER.join("\t");
        tsv.push('\n');
        for row in &rows {
            tsv.push_str(&row.cells().join("\t"));
            tsv.push('\n');
        }
        std::fs::write(path, tsv).expect("the TSV writes");
    }
}

/// What fastframe-ui's table costs against bare egui_table drawing the
/// same playlist (see [`playlist`]), at rest, hovering and scrolling, in
/// fastframe's own look and in the shadcn look:
///
/// ```sh
/// cargo test --locked --release -p fastframe-gallery -- --ignored --nocapture --test-threads=1 --exact frame_bench::table_cost
/// ```
///
/// The ways take turns, `FASTFRAME_BENCH_ROUNDS` times (5), each in a
/// fresh context over `FASTFRAME_BENCH_FRAMES` frames (300), so a
/// machine's drift falls on all of them alike; `FASTFRAME_BENCH_ONLY`
/// picks them by name (`table`, `page`, `egui_table`), as for a
/// profiler, and `FASTFRAME_BENCH_LOOK` one look. Each line is the
/// median round's: `ui` and `tess` in µs a frame, allocations and KB a
/// frame in the UI pass, shapes and vertices a frame, and child `Ui`s;
/// then how fastframe-ui's table compares with egui_table's, in the UI
/// pass and with tessellation.
#[test]
#[ignore = "a measurement to read, not a check; run it in release, alone"]
#[allow(clippy::print_stdout, reason = "the measurement is its printed table")]
fn table_cost() {
    let env = |name: &str| std::env::var(name).ok();
    let frames = env("FASTFRAME_BENCH_FRAMES")
        .and_then(|value| value.parse().ok())
        .unwrap_or(300);
    let rounds: usize = env("FASTFRAME_BENCH_ROUNDS")
        .and_then(|value| value.parse().ok())
        .unwrap_or(5);
    let only = env("FASTFRAME_BENCH_ONLY");
    let picked = env("FASTFRAME_BENCH_LOOK");
    let looks: Vec<&'static str> = ["fastframe", "shadcn"]
        .into_iter()
        .filter(|look| {
            picked
                .as_deref()
                .is_none_or(|picked| look.eq_ignore_ascii_case(picked))
        })
        .collect();
    let playlists: Vec<Playlist> = Playlist::ALL
        .into_iter()
        .filter(|playlist| {
            only.as_deref()
                .is_none_or(|only| playlist.name().ends_with(only))
        })
        .collect();
    let scenarios = [Scenario::Rest, Scenario::Hover, Scenario::Scroll];
    let mut runs: HashMap<(&str, Playlist, usize), Vec<Row>> = HashMap::new();
    for _ in 0..rounds {
        for &look in &looks {
            for &playlist in &playlists {
                for (scenario_at, &scenario) in scenarios.iter().enumerate() {
                    let row = measure(
                        Target::Playlist(playlist),
                        look,
                        false,
                        scenario,
                        frames,
                        1.0,
                    );
                    runs.entry((look, playlist, scenario_at))
                        .or_default()
                        .push(row);
                }
            }
        }
    }
    let median = |look: &'static str, playlist: Playlist, scenario_at: usize| -> &Row {
        let rows = &runs[&(look, playlist, scenario_at)];
        let mut order: Vec<&Row> = rows.iter().collect();
        order.sort_by(|a, b| a.ui_mean.total_cmp(&b.ui_mean));
        order[order.len() / 2]
    };
    println!(
        "{:>9} {:>20} {:>6} {:>7} {:>7} {:>6} {:>7} {:>6} {:>6} {:>6} {:>4}",
        "look", "target", "scen", "ui", "ui95", "tess", "alloc", "KB", "shapes", "vtx", "uis"
    );
    for &look in &looks {
        for &playlist in &playlists {
            for (scenario_at, scenario) in scenarios.iter().enumerate() {
                let row = median(look, playlist, scenario_at);
                let containers = runs[&(look, playlist, 0)][0].containers;
                println!(
                    "{:>9} {:>20} {:>6} {:>7.1} {:>7.1} {:>6.1} {:>7.0} {:>6.1} {:>6.0} {:>6.0} {:>4}",
                    look,
                    playlist.name(),
                    scenario.name(),
                    row.ui_mean,
                    row.ui_p95,
                    row.tess_mean,
                    row.ui_allocs,
                    row.ui_kb,
                    row.shapes,
                    row.vertices,
                    containers,
                );
            }
        }
    }
    if !playlists.contains(&Playlist::Bare) {
        return;
    }
    println!();
    for &look in &looks {
        for &playlist in &playlists {
            if playlist == Playlist::Bare {
                continue;
            }
            let mut out = format!(
                "{look:>9} {:>15} against egui_table, ui (ui + tess):",
                playlist.name()
            );
            for (scenario_at, scenario) in scenarios.iter().enumerate() {
                let ours = median(look, playlist, scenario_at);
                let theirs = median(look, Playlist::Bare, scenario_at);
                let ui = ours.ui_mean / theirs.ui_mean - 1.0;
                let both =
                    (ours.ui_mean + ours.tess_mean) / (theirs.ui_mean + theirs.tess_mean) - 1.0;
                let _ = write!(
                    out,
                    "  {} {:+.0}% ({:+.0}%)",
                    scenario.name(),
                    ui * 100.0,
                    both * 100.0
                );
            }
            println!("{out}");
        }
    }
}

/// What each story and test app costs while it sits idle but animating (a
/// spinner, a shimmer, typing dots): no input, each frame drawn when the
/// last one asked for it, as eframe drives a window, and at most one a
/// 60 Hz display refresh, over ten simulated seconds after a second to
/// settle.
///
/// ```sh
/// cargo test --locked --release -p fastframe-gallery -- --ignored --nocapture --test-threads=1 --exact frame_bench::frame_rate
/// ```
///
/// For every target and look that keeps asking for frames it prints the
/// frames a second (`fps`), how many of them drew something different from
/// the frame before (`changed`; the rest were drawn for nothing), and the
/// UI pass plus tessellation time a second in ms (`cpu`; 10 ms a second is
/// 1% of a core, before the GPU's share). `FASTFRAME_BENCH_ONLY` picks the
/// targets, `FASTFRAME_BENCH_LOOK` one look (every look by default).
#[test]
#[ignore = "a measurement to read, not a check; run it in release, alone"]
#[allow(clippy::print_stdout, reason = "the measurement is its printed table")]
fn frame_rate() {
    const SECONDS: f64 = 10.0;
    let env = |name: &str| std::env::var(name).ok();
    let only = env("FASTFRAME_BENCH_ONLY");
    let picked = env("FASTFRAME_BENCH_LOOK");
    let mut targets: Vec<Target> = stories::ALL.iter().map(Target::Story).collect();
    targets.extend(test_apps::APPS.iter().map(Target::App));
    targets.retain(|target| {
        only.as_deref()
            .is_none_or(|only| target.name().contains(only))
    });
    println!(
        "{:>28} {:>10} {:>6} {:>8} {:>8}",
        "target", "look", "fps", "changed", "cpu"
    );
    let (mut total_frames, mut total_cpu) = (0.0, 0.0);
    for target in targets {
        for look in crate::app::LOOKS {
            if picked
                .as_deref()
                .is_some_and(|picked| !look.eq_ignore_ascii_case(picked))
            {
                continue;
            }
            let mut bench = Bench::new(target, look, false, 1.0);
            for _ in 0..60 {
                bench.frame(Vec::new());
            }
            let end = bench.time + SECONDS;
            let (mut frames, mut changed, mut cpu) = (0_u32, 0_u32, Duration::ZERO);
            let mut last = None;
            loop {
                let (sample, delay, drawn) = bench.run(Vec::new(), true);
                frames += 1;
                cpu += sample.ui + sample.tess;
                if last.is_some_and(|last| last != drawn) {
                    changed += 1;
                }
                last = Some(drawn);
                if delay == Duration::MAX {
                    break;
                }
                bench.time += delay.as_secs_f64().max(FRAME);
                if bench.time >= end {
                    break;
                }
            }
            if frames <= 1 {
                continue;
            }
            let fps = f64::from(frames) / SECONDS;
            let cpu = cpu.as_secs_f64() * 1e3 / SECONDS;
            total_frames += fps;
            total_cpu += cpu;
            println!(
                "{:>28} {:>10} {:>6.1} {:>8.1} {:>8.2}",
                target.name(),
                look.to_lowercase(),
                fps,
                f64::from(changed) / SECONDS,
                cpu
            );
        }
    }
    println!(
        "\nanimating targets, summed: {total_frames:.1} frames a second, {total_cpu:.2} ms of CPU a second"
    );
}

/// A frame's symbol, less its hash.
fn symbol(line: &str) -> Option<&str> {
    let (number, name) = line.trim_start().split_once(": ")?;
    number.parse::<usize>().ok()?;
    let name = name.trim();
    Some(match name.rfind("::h") {
        Some(at) if name[at + 3..].chars().all(|c| c.is_ascii_hexdigit()) => &name[..at],
        _ => name,
    })
}

/// Whether a frame belongs to the standard library, the allocator or this
/// bench: not where an allocation was asked for.
fn plumbing(symbol: &str) -> bool {
    let symbol = symbol.trim_start_matches('<');
    [
        "std::",
        "alloc::",
        "core::",
        "hashbrown::",
        "__rust",
        "__rdl",
        "rust_begin",
        "fastframe_gallery::frame_bench",
        "smallvec::",
        "nohash_hasher",
        "ahash::",
    ]
    .iter()
    .any(|prefix| symbol.starts_with(prefix))
}

/// Where each allocation came from: the first frame that is not plumbing,
/// and the innermost fastframe frame that led there.
fn sites(traces: &[(Backtrace, usize)]) -> HashMap<(String, String), (usize, usize)> {
    let mut sites: HashMap<(String, String), (usize, usize)> = HashMap::new();
    for (backtrace, bytes) in traces {
        let text = backtrace.to_string();
        let symbols: Vec<&str> = text.lines().filter_map(symbol).collect();
        let first = symbols
            .iter()
            .find(|symbol| !plumbing(symbol))
            .copied()
            .unwrap_or("?");
        let ours = symbols
            .iter()
            .find(|symbol| {
                let symbol = symbol.trim_start_matches('<');
                (symbol.starts_with("fastframe_") && !symbol.starts_with("fastframe_gallery"))
                    || symbol.contains(" as fastframe_ui")
            })
            .or_else(|| {
                symbols
                    .iter()
                    .find(|symbol| symbol.contains("fastframe_gallery") && !plumbing(symbol))
            })
            .copied()
            .unwrap_or("-");
        let entry = sites
            .entry((first.to_owned(), ours.to_owned()))
            .or_default();
        entry.0 += 1;
        entry.1 += bytes;
    }
    sites
}

/// Where a frame's allocations come from, for each test app at rest and
/// hovering, in one look:
/// `cargo test --release -p fastframe-gallery -- --ignored --nocapture --test-threads=1 --exact frame_bench::allocation_sites`.
/// `FASTFRAME_BENCH_ONLY` and `FASTFRAME_BENCH_LOOK` (fastframe) pick what
/// runs, `FASTFRAME_BENCH_TOP` how many sites each lists (25).
#[test]
#[ignore = "a measurement to read, not a check; run it in release, alone"]
#[allow(clippy::print_stdout, reason = "the measurement is its printed table")]
fn allocation_sites() {
    let env = |name: &str| std::env::var(name).ok();
    let only = env("FASTFRAME_BENCH_ONLY");
    let look = env("FASTFRAME_BENCH_LOOK")
        .and_then(|name| {
            crate::app::LOOKS
                .iter()
                .find(|look| look.eq_ignore_ascii_case(&name))
                .copied()
        })
        .unwrap_or("fastframe");
    let top = env("FASTFRAME_BENCH_TOP")
        .and_then(|value| value.parse().ok())
        .unwrap_or(25);
    let with_stories = env("FASTFRAME_BENCH_STORIES").is_some_and(|value| value == "1");
    let mut targets: Vec<Target> = test_apps::APPS.iter().map(Target::App).collect();
    if with_stories {
        targets.extend(stories::ALL.iter().map(Target::Story));
    }
    targets.extend(Playlist::ALL.map(Target::Playlist));
    targets.retain(|target| {
        only.as_deref()
            .is_none_or(|only| target.name().contains(only))
    });
    let mut overall: HashMap<String, (usize, usize)> = HashMap::new();
    for target in targets {
        for scenario in [Scenario::Rest, Scenario::Hover] {
            let mut bench = Bench::new(target, look, false, 1.0);
            let size = target.size();
            bench.frame(vec![egui::Event::PointerMoved((size / 2.0).to_pos2())]);
            bench.settle();
            for frame in 0..60 {
                bench.frame(scenario.events(frame, size));
            }
            bench.time += FRAME;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                time: Some(bench.time),
                events: scenario.events(60, size),
                ..egui::RawInput::default()
            };
            let (ctx, state) = (bench.ctx.clone(), &mut bench.state);
            let mut output = None;
            let traces = trace(|| output = Some(ctx.run_ui(input, |ui| target.draw(ui, state))));
            drop(output);
            let mut sites: Vec<_> = sites(&traces).into_iter().collect();
            sites.sort_by_key(|site| std::cmp::Reverse(site.1.0));
            println!(
                "\n{} ({look}, {}): {} allocations, {:.1} KB in the UI pass",
                target.name(),
                scenario.name(),
                traces.len(),
                traces.iter().map(|(_, bytes)| *bytes).sum::<usize>() as f64 / 1024.0
            );
            for ((first, ours), (count, bytes)) in sites.iter().take(top) {
                println!(
                    "{count:>6} {:>8.1} KB  {first}  <=  {ours}",
                    *bytes as f64 / 1024.0
                );
            }
            for ((_, ours), (count, bytes)) in &sites {
                let entry = overall.entry(ours.clone()).or_default();
                entry.0 += count;
                entry.1 += bytes;
            }
        }
    }
    let mut overall: Vec<_> = overall.into_iter().collect();
    overall.sort_by_key(|site| std::cmp::Reverse(site.1.0));
    println!("\nevery target, by the innermost fastframe frame:");
    for (ours, (count, bytes)) in overall.iter().take(top * 2) {
        println!("{count:>7} {:>9.1} KB  {ours}", *bytes as f64 / 1024.0);
    }
}
