//! The fastframe-ui gallery: every component in every variant, under any
//! bundled theme.
//!
//! Natively, `cargo run -p fastframe-gallery` opens the whole gallery. In
//! the browser (see `gallery/build-web.sh`) it fills the page's canvas, and
//! `?story=button` shows one component alone, as the documentation embeds
//! it; `&dark=1` or `&dark=0` picks the appearance, `&look=fastframe`
//! the look (fastframe's when absent) and `&theme=catppuccin` its theme (the
//! look's own when absent; any built-in theme or bundled preset, by name
//! in lower case with dashes, such as `signal-orange`). Natively,
//! `--look fastframe`, `--theme catppuccin` and `--dark` or `--light` do
//! the same (as do `FASTFRAME_LOOK` and `FASTFRAME_THEME`), and
//! `app mail` (or `settings`, `music`, `tracker`, `code`, `chat`) opens
//! one test app alone in a window of its own.

mod app;
// Only the browser build draws in fastframe.dev's greys; native builds
// keep it for its test.
#[cfg(test)]
mod frame_bench;
#[cfg_attr(
    all(not(target_arch = "wasm32"), not(test)),
    expect(dead_code, reason = "only the browser build on fastframe.dev uses it")
)]
mod site_theme;
mod stories;

/// The command line: an optional story or `app <name>`, and the look,
/// theme and appearance flags.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Args {
    positional: Vec<String>,
    look: Option<String>,
    theme: Option<String>,
    dark: Option<bool>,
}

#[cfg(not(target_arch = "wasm32"))]
fn args() -> Args {
    let mut args = Args {
        look: std::env::var("FASTFRAME_LOOK").ok(),
        theme: std::env::var("FASTFRAME_THEME").ok(),
        ..Args::default()
    };
    let mut words = std::env::args().skip(1);
    while let Some(word) = words.next() {
        match word.as_str() {
            "--look" => args.look = words.next(),
            "--theme" => args.theme = words.next(),
            "--dark" => args.dark = Some(true),
            "--light" => args.dark = Some(false),
            _ => args.positional.push(word),
        }
    }
    args
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    env_logger::init();
    let args = args();
    if args.positional.first().map(String::as_str) == Some("app") {
        return test_app(args);
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("fastframe-ui gallery")
            .with_inner_size([1100.0, 760.0]),
        ..Default::default()
    };
    eframe::run_native(
        "fastframe-ui gallery",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::Gallery::new(
                cc,
                args.positional.first().map(String::as_str),
                args.dark,
                args.look.as_deref(),
                args.theme.as_deref(),
            )))
        }),
    )
}

/// `app <name>`: one test app alone in a window of its own size.
#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::print_stderr, reason = "a command-line error")]
fn test_app(args: Args) -> eframe::Result {
    use stories::test_apps::{Standalone, WINDOW};

    let name = args.positional.get(1).map_or("", String::as_str);
    let Some(standalone) = Standalone::named(name) else {
        eprintln!(
            "Unknown test app {name:?}. Choose one of: {}",
            Standalone::names().join(", ")
        );
        std::process::exit(2);
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("fastframe-ui test app: {name}"))
            .with_inner_size([WINDOW.x, WINDOW.y]),
        ..Default::default()
    };
    eframe::run_native(
        "fastframe-ui test app",
        options,
        Box::new(move |cc| {
            cc.egui_ctx
                .set_fonts(fastframe_fonts::FontSetup::default().definitions());
            let theme = args.theme.as_deref().and_then(|name| {
                fastframe_ui::Theme::built_in()
                    .into_iter()
                    .chain(fastframe_ui::presets::themes().iter().cloned())
                    .find(|theme| app::slug(&theme.name) == app::slug(name))
            });
            let look = app::look_named(args.look.as_deref().unwrap_or("fastframe"), theme);
            fastframe_ui::set_look(&cc.egui_ctx, look);
            let dark = args
                .dark
                .unwrap_or_else(|| cc.egui_ctx.global_style().visuals.dark_mode);
            cc.egui_ctx.set_theme(app::appearance(dark));
            Ok(Box::new(standalone))
        }),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;

    let Some(window) = web_sys::window() else {
        return;
    };
    let query = window.location().search().unwrap_or_default();
    let param = |name: &str| {
        query
            .trim_start_matches('?')
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_owned())
    };
    let story = param("story");
    let dark = param("dark").map(|value| value == "1");
    let look = param("look");
    let theme = param("theme");
    let Some(canvas) = window
        .document()
        .and_then(|document| document.get_element_by_id("gallery"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok())
    else {
        return;
    };
    wasm_bindgen_futures::spawn_local(async move {
        let started = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(move |cc| {
                    Ok(Box::new(app::Gallery::new(
                        cc,
                        story.as_deref(),
                        dark,
                        look.as_deref(),
                        theme.as_deref(),
                    )))
                }),
            )
            .await;
        if let Err(error) = started {
            log::error!("the gallery did not start: {error:?}");
        }
    });
}

/// Frame costs of every story, for keeping components fast:
/// `cargo test --release -p fastframe-gallery -- --ignored --nocapture frame_costs`.
#[cfg(test)]
mod frame_costs {
    use std::time::{Duration, Instant};

    use crate::app;
    use crate::stories::{self, State};

    #[test]
    #[ignore = "a measurement to read, not a check; run it in release"]
    #[allow(clippy::print_stdout, reason = "the measurement is its printed table")]
    fn frame_costs() {
        let mut rows = Vec::new();
        for story in stories::ALL {
            let ctx = egui::Context::default();
            ctx.set_fonts(
                fastframe_fonts::FontSetup::default()
                    .primary(fastframe_fonts::Primary::Inter)
                    .system_fallbacks(false)
                    .definitions(),
            );
            // `FASTFRAME_LOOK=signal` (or `shadcn` or `studio`) measures the
            // stories in that look instead of fastframe's, and
            // `FASTFRAME_THEME=blue` (any theme the gallery offers) in that
            // theme.
            let look = std::env::var("FASTFRAME_LOOK").ok();
            let theme = std::env::var("FASTFRAME_THEME")
                .ok()
                .and_then(|name| fastframe_ui::Theme::named(&name));
            let look = app::look_named(look.as_deref().unwrap_or_default(), theme);
            fastframe_ui::set_look(&ctx, look);
            let mut state = State::default();
            let frame = |ctx: &egui::Context, state: &mut State| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1000.0, 900.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| (story.show)(ui, state));
                    },
                );
                let shapes = std::mem::take(&mut output.shapes);
                let _ = ctx.tessellate(shapes, output.pixels_per_point);
                output.textures_delta.clear();
            };
            for _ in 0..20 {
                frame(&ctx, &mut state);
            }
            let runs = 200;
            let start = Instant::now();
            for _ in 0..runs {
                frame(&ctx, &mut state);
            }
            rows.push((story.name, start.elapsed() / runs));
        }
        rows.sort_by_key(|(_, cost)| std::cmp::Reverse(*cost));
        let total: Duration = rows.iter().map(|(_, cost)| *cost).sum();
        for (name, cost) in &rows {
            println!("{:>8.1} µs  {name}", cost.as_secs_f64() * 1e6);
        }
        println!(
            "median {:.1} µs, mean {:.1} µs over {} stories",
            rows[rows.len() / 2].1.as_secs_f64() * 1e6,
            total.as_secs_f64() * 1e6 / rows.len() as f64,
            rows.len()
        );
    }
}
