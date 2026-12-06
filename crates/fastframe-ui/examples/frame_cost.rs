//! What a frame of common screens costs, headless: a settings page of 20
//! rows with switches, and a list of 50 rows with three icon buttons each,
//! scrolling, each in the light and the dark theme, beside the same
//! screens drawn with egui's own widgets. It prints the median and 90th
//! percentile of `Context::run_ui` per frame.
//!
//! With `--dialog`, an alert dialog opening over the list instead: each of
//! its first frames, the passes they take and whether they ask for the
//! next, beside a frame with it closed and one with it open at rest; then
//! the same over the rows in a Hover-mode `Scrollable`, the pointer
//! resting on them where the dialog opens.
//!
//! With `--buttons`, a screen of nothing but buttons at rest, as a music
//! app's home page has: a toolbar of 16 bare icon buttons with tooltips,
//! a sidebar of 16 ghost buttons with an icon and a label, and a row of
//! 12 small labelled toggles, 44 buttons in all.
//!
//! ```sh
//! cargo run --release -p fastframe-ui --example frame_cost
//! cargo run --release -p fastframe-ui --example frame_cost -- --dialog
//! cargo run --release -p fastframe-ui --example frame_cost -- --buttons
//! ```

// A benchmark reports on standard output.
#![allow(clippy::print_stdout)]

use std::hint::black_box;
use std::time::Instant;

use egui::{Context, Event, RawInput, Rect, Sense, Ui, pos2, vec2};
use fastframe_ui::{
    Button, Look, Scrollable, ScrollbarMode, SettingItem, Size, Toggle, UiExt as _, button_styles,
};

const WARM_UP: usize = 200;
const FRAMES: usize = 2000;

/// A 16-point icon that needs no loader: the font atlas, as a texture an
/// app's image loader has already uploaded.
fn icon() -> egui::Image<'static> {
    egui::Image::new(egui::load::SizedTexture::new(
        egui::TextureId::default(),
        vec2(16.0, 16.0),
    ))
}

/// The frame's input: a window 900 by 700, the pointer over it, and a
/// wheel turn when `scroll`, so a list moves every frame.
fn input(frame: usize, scroll: bool) -> RawInput {
    let mut events = vec![Event::PointerMoved(pos2(450.0, 300.0))];
    if scroll {
        let down = (frame / 60).is_multiple_of(2);
        events.push(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, if down { -12.0 } else { 12.0 }),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        });
    }
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 700.0))),
        events,
        ..Default::default()
    }
}

/// Runs `screen` for warm-up and measured frames, `dark` or light: the
/// median and 90th percentile of a frame in milliseconds, and how many
/// shapes the last frame drew.
fn measure(dark: bool, scroll: bool, mut screen: impl FnMut(&mut Ui)) -> (f64, f64, usize) {
    let ctx = Context::default();
    fastframe_ui::set_look(&ctx, Look::fastframe().egui_visuals(true));
    ctx.set_theme(if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    let mut times = Vec::with_capacity(FRAMES);
    let mut shapes = 0;
    for frame in 0..WARM_UP + FRAMES {
        let raw = input(frame, scroll);
        let start = Instant::now();
        let output = ctx.run_ui(raw, |ui| {
            egui::CentralPanel::default().show(ui, |ui| screen(ui));
        });
        let took = start.elapsed();
        shapes = black_box(output).shapes.len();
        if frame >= WARM_UP {
            times.push(took.as_secs_f64() * 1000.0);
        }
    }
    times.sort_by(f64::total_cmp);
    (times[FRAMES / 2], times[FRAMES * 9 / 10], shapes)
}

fn report(name: &str, (median, p90, shapes): (f64, f64, usize)) {
    println!("{name:<36} median {median:.4} ms  p90 {p90:.4} ms  {shapes} shapes");
}

fn settings(ui: &mut Ui, values: &mut [bool; 20]) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        for (index, on) in values.iter_mut().enumerate() {
            SettingItem::new(format!("Setting {index}"))
                .description("What this setting changes, in a sentence.")
                .show(ui, |ui| {
                    ui.add(Toggle::without_label(on));
                });
        }
    });
}

fn settings_egui(ui: &mut Ui, values: &mut [bool; 20]) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        for (index, on) in values.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(format!("Setting {index}"));
                    ui.label("What this setting changes, in a sentence.");
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.checkbox(on, "");
                });
            });
        }
    });
}

fn rows(ui: &mut Ui) {
    egui::ScrollArea::vertical().show(ui, track_rows);
}

/// The rows in a `Scrollable` whose bar shows while the pointer is over
/// it, as Solco's library table's does.
fn rows_hover(ui: &mut Ui) {
    Scrollable::vertical()
        .mode(ScrollbarMode::Hover)
        .show(ui, track_rows);
}

fn track_rows(ui: &mut Ui) {
    for index in 0..50 {
        ui.horizontal(|ui| {
            ui.label(format!("Track {index}"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(Button::icon_only(icon()).tooltip("More"));
                ui.add(Button::icon_only(icon()).tooltip("Add to queue"));
                ui.add(Button::icon_only(icon()).tooltip("Like"));
            });
        });
    }
}

fn rows_egui(ui: &mut Ui) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        for index in 0..50 {
            ui.horizontal(|ui| {
                ui.label(format!("Track {index}"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for tip in ["More", "Add to queue", "Like"] {
                        ui.add(egui::Button::image(icon()).sense(Sense::click()))
                            .on_hover_text(tip);
                    }
                });
            });
        }
    });
}

/// The bare icon style of [`buttons`]' toolbar.
static BARE: button_styles::FramelessIcon = button_styles::FramelessIcon {
    color: egui::Color32::GRAY,
    hover: egui::Color32::WHITE,
};

/// The sidebar's entries and the toggles' labels.
const NAMES: [&str; 16] = [
    "Home",
    "Search",
    "Your Library",
    "Liked Songs",
    "Recently Played",
    "Made For You",
    "New Releases",
    "Podcasts",
    "Audiobooks",
    "Charts",
    "Radio",
    "Concerts",
    "Downloads",
    "Settings",
    "Friends",
    "Queue",
];

/// A screen of 44 buttons at rest: a toolbar, a sidebar and a row of
/// toggles.
fn buttons(ui: &mut Ui) {
    ui.horizontal(|ui| {
        for name in NAMES {
            ui.add(
                Button::icon_only(icon())
                    .icon_size(18.0)
                    .height(30.0)
                    .tooltip(name)
                    .style(&BARE),
            );
        }
    });
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.button_style(button_styles::Ghost, |ui| {
                for (index, name) in NAMES.into_iter().enumerate() {
                    ui.add(Button::new(name).icon(icon()).selected(index == 0));
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            for (index, name) in NAMES.into_iter().take(12).enumerate() {
                ui.add(Button::new(name).size(Size::Small).selected(index % 3 == 0));
            }
        });
    });
}

/// How many frames of an alert dialog's opening [`dialog_opening`] follows.
const OPENING: usize = 45;

/// What an alert dialog's opening costs ([`dialog_opening`]).
struct Opening {
    /// Each of the first [`OPENING`] frames after it opens: the median
    /// cost over many openings in milliseconds, the most passes it took,
    /// and whether it asked for the next frame at once.
    frames: Vec<(f64, usize, bool)>,
    /// The first opening's first frames, with nothing laid out before.
    first: Vec<f64>,
    /// A frame with the dialog closed, and open at rest.
    closed: f64,
    at_rest: f64,
}

/// An alert dialog opening over the list of rows, `dark` or light, with
/// nothing but the clock moving. With `hover`, the rows are in a
/// Hover-mode `Scrollable` and the pointer, moved onto them before each
/// opening, rests where the dialog opens.
fn dialog_opening(dark: bool, hover: bool) -> Opening {
    const OPENINGS: usize = 200;
    let ctx = Context::default();
    fastframe_ui::set_look(&ctx, Look::fastframe().egui_visuals(true));
    ctx.set_theme(if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    let mut times: Vec<Vec<f64>> = (0..OPENING).map(|_| Vec::with_capacity(OPENINGS)).collect();
    let mut passes = vec![0; OPENING];
    let mut asked = vec![false; OPENING];
    let mut first = Vec::new();
    let mut closed = Vec::new();
    let mut at_rest = Vec::new();
    let mut time = 0.0;
    for opening in 0..OPENINGS + 5 {
        // Closed long enough to have animated out, then open.
        for frame in 0..OPENING + 40 {
            let mut open = frame >= 20;
            time += 1.0 / 60.0;
            // No input but the clock: what asks for frames is the dialog.
            let events = match frame {
                0 if hover => vec![Event::PointerMoved(pos2(440.0, 340.0))],
                1 if hover => vec![Event::PointerMoved(pos2(450.0, 350.0))],
                _ => Vec::new(),
            };
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 700.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let start = Instant::now();
            let output = ctx.run_ui(raw, |ui| {
                egui::CentralPanel::default().show(ui, if hover { rows_hover } else { rows });
                fastframe_ui::AlertDialog::new("cleanup")
                    .title("Remove 12 missing tracks?")
                    .description("Their cues and tags go with them. This cannot be undone.")
                    .ok_text("Remove")
                    .destructive()
                    .show(ui.ctx(), &mut open);
            });
            let took = start.elapsed().as_secs_f64() * 1000.0;
            let output = black_box(output);
            if opening == 0 && (20..24).contains(&frame) {
                first.push(took);
            }
            // The first openings warm up.
            if opening < 5 {
                continue;
            }
            if (10..20).contains(&frame) {
                closed.push(took);
            } else if let Some(index) = frame.checked_sub(20).filter(|index| *index < OPENING) {
                times[index].push(took);
                passes[index] = passes[index].max(output.platform_output.num_completed_passes);
                asked[index] |= output.viewport_output[&egui::ViewportId::ROOT]
                    .repaint_delay
                    .is_zero();
            } else if frame >= 20 + OPENING {
                at_rest.push(took);
            }
        }
    }
    let median = |times: &mut Vec<f64>| {
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    };
    let frames = times
        .iter_mut()
        .zip(passes)
        .zip(asked)
        .map(|((times, passes), asked)| (median(times), passes, asked))
        .collect();
    Opening {
        frames,
        first,
        closed: median(&mut closed),
        at_rest: median(&mut at_rest),
    }
}

fn main() {
    if std::env::args().any(|arg| arg == "--dialog") {
        for (theme, dark, hover) in [
            ("light", false, false),
            ("dark", true, false),
            (
                "dark, over a Hover-mode list under a resting pointer",
                true,
                true,
            ),
        ] {
            let opening = dialog_opening(dark, hover);
            let asking = opening
                .frames
                .iter()
                .take_while(|(_, _, asked)| *asked)
                .count();
            println!(
                "alert dialog over rows, {theme}: closed {:.3} ms, open at rest {:.3} ms, \
                 {asking} frames asked for at once after it opens",
                opening.closed, opening.at_rest
            );
            let first: Vec<String> = opening
                .first
                .iter()
                .map(|took| format!("{took:.3}"))
                .collect();
            println!("  first opening's frames: {} ms", first.join(", "));
            for (index, (median, passes, asked)) in opening.frames.iter().enumerate() {
                println!(
                    "  frame {index:>2}: median {median:.3} ms, {passes} pass(es){}",
                    if *asked { ", asks for the next" } else { "" }
                );
            }
        }
        return;
    }
    if std::env::args().any(|arg| arg == "--buttons") {
        for (theme, dark) in [("light", false), ("dark", true)] {
            report(
                &format!("buttons at rest, {theme}"),
                measure(dark, false, buttons),
            );
        }
        return;
    }
    let mut values = [false; 20];
    for (theme, dark) in [("light", false), ("dark", true)] {
        report(
            &format!("settings, fastframe-ui, {theme}"),
            measure(dark, false, |ui| settings(ui, &mut values)),
        );
        report(
            &format!("settings, egui, {theme}"),
            measure(dark, false, |ui| settings_egui(ui, &mut values)),
        );
        report(
            &format!("rows scrolling, fastframe-ui, {theme}"),
            measure(dark, true, rows),
        );
        report(
            &format!("rows scrolling, egui, {theme}"),
            measure(dark, true, rows_egui),
        );
    }
}
