//! Contact sheets: every test app in every look, light and dark, painted
//! headless and laid out in one PNG per app, to look over by eye.
//!
//! `cargo test --release -p fastframe-gallery -- --ignored contact_sheets`
//! writes them to `.cache/test-apps/` at the workspace root, or to the
//! directory `FASTFRAME_SHEETS` names. `FASTFRAME_SHEETS_PPP=2` paints at
//! 2x, and `FASTFRAME_SHEETS_FONT=system` draws with the platform's
//! interface face rather than Inter.

use std::path::{Path, PathBuf};

use super::harness::{self, CAPTION, LOOKS};
use super::{APPS, WINDOW, raster};

fn out_dir() -> PathBuf {
    std::env::var_os("FASTFRAME_SHEETS").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../.cache/test-apps"),
        PathBuf::from,
    )
}

fn write_png(path: &Path, width: usize, height: usize, rgba: &[u8]) {
    let file = std::fs::File::create(path).expect("the sheet's file opens");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("the PNG header writes");
    writer.write_image_data(rgba).expect("the PNG writes");
}

#[test]
#[ignore = "writes PNGs to look at; run it in release"]
fn contact_sheets() {
    let dir = out_dir();
    std::fs::create_dir_all(dir.join("tiles")).expect("the sheets' directory is made");
    let ppp: f32 = std::env::var("FASTFRAME_SHEETS_PPP")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(1.0);
    let only = std::env::var("FASTFRAME_SHEETS_APP").ok();
    let tile = WINDOW + eframe::egui::vec2(0.0, CAPTION);
    let (tile_w, tile_h) = ((tile.x * ppp) as usize, (tile.y * ppp) as usize);
    let gap = (8.0 * ppp) as usize;
    for app in APPS {
        if only.as_deref().is_some_and(|only| !app.slug.contains(only)) {
            continue;
        }
        let (cols, rows) = (2, LOOKS.len());
        let (width, height) = (
            cols * tile_w + (cols + 1) * gap,
            rows * tile_h + (rows + 1) * gap,
        );
        let mut sheet = vec![96_u8; width * height * 4];
        for (row, look) in LOOKS.iter().enumerate() {
            for (col, dark) in [false, true].into_iter().enumerate() {
                let label = format!(
                    "{}: {look}, {}",
                    app.name,
                    if dark { "dark" } else { "light" }
                );
                let drawn = harness::draw(app, look, dark, ppp, Some(&label));
                let canvas = raster::paint(&drawn, tile);
                let rgba = canvas.rgba();
                let name = format!(
                    "{}-{}-{}.png",
                    app.slug.trim_start_matches("test-"),
                    look.to_lowercase(),
                    if dark { "dark" } else { "light" }
                );
                write_png(
                    &dir.join("tiles").join(name),
                    canvas.width,
                    canvas.height,
                    &rgba,
                );
                let (x0, y0) = (gap + col * (tile_w + gap), gap + row * (tile_h + gap));
                for y in 0..canvas.height.min(tile_h) {
                    let from = y * canvas.width * 4;
                    let to = ((y0 + y) * width + x0) * 4;
                    let len = canvas.width.min(tile_w) * 4;
                    sheet[to..to + len].copy_from_slice(&rgba[from..from + len]);
                }
            }
        }
        let name = format!("{}.png", app.slug.trim_start_matches("test-"));
        write_png(&dir.join(name), width, height, &sheet);
    }
}
