use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use eframe::egui;
use egui::load::{ImageLoadResult, ImageLoader, ImagePoll, LoadError, SizeHint};
use fastframe_ui::{Button, Icon, Image, ObjectFit};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Image",
    slug: "image",
    description: "An image fitted to its box, with rounded corners, a placeholder while it loads, a fallback, and a sticky mode that never flashes.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    cover: usize,
    reloads: usize,
}

/// How long the story's pretend network takes, in seconds.
const LOAD_SECONDS: f64 = 1.5;

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.image;
    install_loader(ui.ctx());
    let wide = artwork(ui.ctx(), 0);

    section(ui, "Object fit", |ui| {
        // docs:begin fit
        for fit in [
            ObjectFit::Cover,
            ObjectFit::Contain,
            ObjectFit::Fill,
            ObjectFit::ScaleDown,
        ] {
            ui.vertical(|ui| {
                ui.add(Image::new(wide).size([120.0, 120.0]).fit(fit).rounded(8.0));
                ui.label(format!("{fit:?}"));
            });
        }
        // docs:end
    });

    section(ui, "Rounded", |ui| {
        // docs:begin rounded
        for radius in [0.0, 6.0, 16.0, 48.0] {
            ui.add(
                Image::new(artwork(ui.ctx(), 1))
                    .size([96.0, 96.0])
                    .rounded(radius),
            );
        }
        // docs:end
    });

    section(ui, "Loading and fallback", |ui| {
        // docs:begin loading
        let uri = format!("gallery-slow://{}", 10 + state.reloads);
        ui.add(Image::new(uri).size([160.0, 90.0]).rounded(8.0));
        ui.add(
            Image::new("gallery-broken://cover")
                .size([160.0, 90.0])
                .rounded(8.0)
                .fallback(Icon::Image)
                .alt("A cover that failed to load"),
        );
        if ui.add(Button::new("Reload")).clicked() {
            state.reloads += 1;
        }
        // docs:end
    });

    section(ui, "Sticky", |ui| {
        // docs:begin sticky
        let uri = format!("gallery-slow://{}", state.cover);
        ui.vertical(|ui| {
            ui.add(
                Image::new(uri.clone())
                    .size([120.0, 120.0])
                    .rounded(8.0)
                    .sticky(true)
                    .id_salt("cover"),
            );
            ui.label("Sticky");
        });
        ui.vertical(|ui| {
            ui.add(Image::new(uri).size([120.0, 120.0]).rounded(8.0));
            ui.label("Plain");
        });
        if ui.add(Button::new("Next cover")).clicked() {
            state.cover += 1;
        }
        // docs:end
    });
}

/// The story's pretend network: `gallery-slow://N` takes a moment and then
/// shows artwork N; `gallery-broken://` always fails.
struct SlowLoader {
    requested: Mutex<HashMap<String, f64>>,
}

impl ImageLoader for SlowLoader {
    fn id(&self) -> &str {
        concat!(module_path!(), "::SlowLoader")
    }

    fn load(&self, ctx: &egui::Context, uri: &str, _: SizeHint) -> ImageLoadResult {
        if uri.starts_with("gallery-broken://") {
            return Err(LoadError::Loading(
                "the story's pretend network failed".into(),
            ));
        }
        let Some(index) = uri.strip_prefix("gallery-slow://") else {
            return Err(LoadError::NotSupported);
        };
        let now = ctx.input(|input| input.time);
        let since = {
            let mut requested = self.requested.lock().unwrap_or_else(|e| e.into_inner());
            now - *requested.entry(uri.to_owned()).or_insert(now)
        };
        if since < LOAD_SECONDS {
            ctx.request_repaint_after_secs((LOAD_SECONDS - since) as f32);
            return Ok(ImagePoll::Pending { size: None });
        }
        let index = index.parse().unwrap_or(0);
        Ok(ImagePoll::Ready {
            image: Arc::new(paint_artwork(index, 160, 160)),
        })
    }

    fn forget(&self, uri: &str) {
        self.requested
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(uri);
    }

    fn forget_all(&self) {
        self.requested
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    fn byte_size(&self) -> usize {
        0
    }
}

fn install_loader(ctx: &egui::Context) {
    let id = concat!(module_path!(), "::SlowLoader");
    let installed = ctx
        .loaders()
        .image
        .lock()
        .iter()
        .any(|loader| loader.id() == id);
    if !installed {
        ctx.add_image_loader(Arc::new(SlowLoader {
            requested: Mutex::default(),
        }));
    }
}

/// A made-up landscape: a sky, a sun and hills, in one of a few palettes.
fn paint_artwork(index: usize, width: usize, height: usize) -> egui::ColorImage {
    const SKIES: [([u8; 3], [u8; 3], [u8; 3]); 4] = [
        ([253, 186, 116], [244, 63, 94], [88, 28, 135]),
        ([125, 211, 252], [37, 99, 235], [15, 23, 42]),
        ([190, 242, 100], [22, 163, 74], [20, 83, 45]),
        ([216, 180, 254], [147, 51, 234], [59, 7, 100]),
    ];
    let (top, bottom, hill) = SKIES[index % SKIES.len()];
    let mut pixels = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let u = (x as f32 + 0.5) / width as f32;
            let v = (y as f32 + 0.5) / height as f32;
            let ridge = 0.72 + 0.08 * (u * 9.0 + index as f32).sin();
            let sun = ((u - 0.68).powi(2) + (v - 0.38).powi(2) * 0.6).sqrt() < 0.12;
            let color = if v > ridge {
                hill
            } else if sun {
                [255, 247, 237]
            } else {
                let mix = |a: u8, b: u8| (f32::from(a) * (1.0 - v) + f32::from(b) * v) as u8;
                [
                    mix(top[0], bottom[0]),
                    mix(top[1], bottom[1]),
                    mix(top[2], bottom[2]),
                ]
            };
            pixels.extend_from_slice(&[color[0], color[1], color[2], 255]);
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([width, height], &pixels)
}

/// Artwork `index` as a texture, 2:1 for index 0 and square otherwise.
fn artwork(ctx: &egui::Context, index: usize) -> egui::load::SizedTexture {
    let key = egui::Id::unique(("fastframe-gallery-artwork", index));
    let texture = ctx.data_mut(|data| data.get_temp::<egui::TextureHandle>(key));
    let texture = texture.unwrap_or_else(|| {
        let (width, height) = if index == 0 { (240, 120) } else { (160, 160) };
        let texture = ctx.load_texture(
            format!("artwork-{index}"),
            paint_artwork(index, width, height),
            egui::TextureOptions::LINEAR,
        );
        ctx.data_mut(|data| data.insert_temp(key, texture.clone()));
        texture
    });
    egui::load::SizedTexture::from_handle(&texture)
}
