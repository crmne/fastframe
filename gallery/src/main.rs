//! The fastframe-ui gallery: every component in every variant, under any
//! bundled theme.
//!
//! Natively, `cargo run -p fastframe-gallery` opens the whole gallery. In
//! the browser (see `gallery/build-web.sh`) it fills the page's canvas, and
//! `?story=button` shows one component alone, as the documentation embeds
//! it; `&dark=1` or `&dark=0` picks the appearance, `&look=fastframe`
//! the look (shadcn's when absent) and `&palette=blue` its palette (the
//! look's own when absent). Natively, `FASTFRAME_LOOK=fastframe` and
//! `FASTFRAME_PALETTE=blue` do the same.

mod app;
mod stories;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    env_logger::init();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("fastframe-ui gallery")
            .with_inner_size([1100.0, 760.0]),
        ..Default::default()
    };
    let story = std::env::args().nth(1);
    let look = std::env::var("FASTFRAME_LOOK").ok();
    let palette = std::env::var("FASTFRAME_PALETTE").ok();
    eframe::run_native(
        "fastframe-ui gallery",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::Gallery::new(
                cc,
                story.as_deref(),
                None,
                look.as_deref(),
                palette.as_deref(),
            )))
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
    let palette = param("palette");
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
                        palette.as_deref(),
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
                    .system_fallbacks(false)
                    .definitions(),
            );
            // `FASTFRAME_LOOK=fastframe` (or `signal` or `studio`) measures the stories
            // in that look, and `FASTFRAME_PALETTE=blue` (any palette the gallery
            // offers) in that palette.
            let look = std::env::var("FASTFRAME_LOOK").ok();
            let palette = std::env::var("FASTFRAME_PALETTE").ok().and_then(|name| {
                app::palettes()
                    .into_iter()
                    .find(|palette| app::slug(&palette.name) == app::slug(&name))
            });
            if look.is_some() || palette.is_some() {
                let look = app::look_named(look.as_deref().unwrap_or_default());
                let look = match palette {
                    Some(palette) => look.with_palette(palette),
                    None => look,
                };
                fastframe_ui::set_look(&ctx, look);
            }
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
