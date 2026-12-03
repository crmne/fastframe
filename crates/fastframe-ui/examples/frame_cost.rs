//! What a frame of common screens costs, headless: a settings page of 20
//! rows with switches, and a list of 50 rows with three icon buttons each,
//! scrolling, each in the light and the dark theme, beside the same
//! screens drawn with egui's own widgets. It prints the median and 90th
//! percentile of `Context::run_ui` per frame.
//!
//! ```sh
//! cargo run --release -p fastframe-ui --example frame_cost
//! ```

// A benchmark reports on standard output.
#![allow(clippy::print_stdout)]

use std::hint::black_box;
use std::time::Instant;

use egui::{Context, Event, RawInput, Rect, Sense, Ui, pos2, vec2};
use fastframe_ui::{Button, Look, SettingItem, Toggle};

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
    println!("{name:<36} median {median:.3} ms  p90 {p90:.3} ms  {shapes} shapes");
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
    egui::ScrollArea::vertical().show(ui, |ui| {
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
    });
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

fn main() {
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
