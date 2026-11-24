//! The fastframe-ui gallery: every component in every variant, under any
//! bundled theme.
//!
//! Natively, `cargo run -p fastframe-gallery` opens the whole gallery. In
//! the browser (see `gallery/build-web.sh`) it fills the page's canvas, and
//! `?story=button` shows one component alone, as the documentation embeds
//! it; `&dark=1` or `&dark=0` picks the appearance.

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
    eframe::run_native(
        "fastframe-ui gallery",
        options,
        Box::new(move |cc| Ok(Box::new(app::Gallery::new(cc, story.as_deref(), None)))),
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
                Box::new(move |cc| Ok(Box::new(app::Gallery::new(cc, story.as_deref(), dark)))),
            )
            .await;
        if let Err(error) = started {
            log::error!("the gallery did not start: {error:?}");
        }
    });
}
