//! Draws a test app headless, as the checks and the contact sheets need
//! it: in a look, light or dark, at a pixel density, settled over a few
//! frames, with every shape and texture the last frame produced.

use std::collections::HashMap;

use eframe::egui;
use egui::epaint::{ClippedShape, ImageData, Shape, TextureId};

use super::{Probe, State, TestApp, WINDOW};

/// The looks the checks and sheets draw, by the gallery's names.
pub(crate) const LOOKS: [&str; 4] = ["fastframe", "Signal", "shadcn", "Studio"];

/// One settled frame of a test app.
pub(crate) struct Drawn {
    pub(crate) ctx: egui::Context,
    pub(crate) shapes: Vec<ClippedShape>,
    pub(crate) probe: Probe,
    /// Every texture as the last frame left it, by id.
    pub(crate) textures: HashMap<TextureId, egui::ColorImage>,
    /// The last frame's accessibility tree: its widgets, their roles and
    /// rects, and which holds which.
    pub(crate) accesskit: Option<egui::accesskit::TreeUpdate>,
}

impl Drawn {
    pub(crate) fn ppp(&self) -> f32 {
        self.ctx.pixels_per_point()
    }
}

/// The interface face: Inter, so the checks give the same result on every
/// machine, or the platform's own when `FASTFRAME_SHEETS_FONT=system`, for
/// contact sheets that show what people see.
fn primary() -> fastframe_fonts::Primary {
    if std::env::var("FASTFRAME_SHEETS_FONT").is_ok_and(|font| font == "system") {
        fastframe_fonts::Primary::System
    } else {
        fastframe_fonts::Primary::Inter
    }
}

/// Draws `app` in the gallery's look `look`, light or `dark`, at `ppp`
/// pixels per point, in a window [`WINDOW`] points large plus `caption`
/// points above it for `label`, when given.
pub(crate) fn draw(app: &TestApp, look: &str, dark: bool, ppp: f32, label: Option<&str>) -> Drawn {
    let ctx = egui::Context::default();
    ctx.set_fonts(
        fastframe_fonts::FontSetup::default()
            .primary(primary())
            .system_fallbacks(false)
            .definitions(),
    );
    ctx.set_pixels_per_point(ppp);
    ctx.enable_accesskit();
    fastframe_ui::set_look(&ctx, crate::app::look_named(look, None));
    ctx.set_theme(crate::app::appearance(dark));
    ctx.global_style_mut(|style| style.animation_time = 0.0);
    let caption = if label.is_some() { CAPTION } else { 0.0 };
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, WINDOW + egui::vec2(0.0, caption));
    let mut state = State::default();
    let mut probe = Probe::default();
    let mut shapes = Vec::new();
    let mut textures: HashMap<TextureId, egui::ColorImage> = HashMap::new();
    let mut accesskit = None;
    // Five frames to settle; with a click, the pointer moves onto its
    // text, presses and lets go, and five more frames settle what it
    // opened.
    let mut target: Option<egui::Pos2> = None;
    let frames = if app.click.is_some() { 10 } else { 5 };
    for frame in 0..frames {
        probe = Probe::default();
        let events = match (target, frame) {
            (Some(pos), 5) => vec![egui::Event::PointerMoved(pos)],
            (Some(pos), 6 | 7) => vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: frame == 6,
                modifiers: egui::Modifiers::NONE,
            }],
            _ => Vec::new(),
        };
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events,
            ..egui::RawInput::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let theme = fastframe_ui::tokens(ui.ctx());
            ui.painter().rect_filled(screen, 0.0, theme.background);
            if let Some(label) = label {
                let strip =
                    egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(WINDOW.x, caption));
                ui.painter().rect_filled(strip, 0.0, theme.muted);
                ui.painter().text(
                    egui::pos2(12.0, caption / 2.0),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(14.0),
                    theme.foreground,
                );
            }
            let window = egui::Rect::from_min_size(egui::pos2(0.0, caption), WINDOW);
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(app.slug)
                    .max_rect(window)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            child.set_clip_rect(window);
            (app.draw)(&mut child, &mut state, &mut probe);
        });
        let mut output = output;
        for (id, deltas) in std::mem::take(&mut output.textures_delta.set) {
            for delta in deltas {
                let ImageData::Color(image) = &delta.image;
                match delta.pos {
                    None => {
                        textures.insert(id, (**image).clone());
                    }
                    Some([x, y]) => {
                        if let Some(target) = textures.get_mut(&id) {
                            let [w, h] = image.resolution();
                            for row in 0..h {
                                for col in 0..w {
                                    target[(x + col, y + row)] = image[(col, row)];
                                }
                            }
                        }
                    }
                }
            }
        }
        output.textures_delta.clear();
        shapes = std::mem::take(&mut output.shapes);
        accesskit = output.platform_output.accesskit_update.take();
        if frame == 4
            && let Some(text) = app.click
        {
            target = find_text(&shapes, text);
            assert!(target.is_some(), "{}: no {text:?} to click", app.name);
        }
    }
    Drawn {
        ctx,
        shapes,
        probe,
        textures,
        accesskit,
    }
}

/// The centre of the first text painted that reads `text`.
fn find_text(shapes: &[ClippedShape], text: &str) -> Option<egui::Pos2> {
    fn walk(shape: &Shape, text: &str) -> Option<egui::Pos2> {
        match shape {
            Shape::Vec(shapes) => shapes.iter().find_map(|shape| walk(shape, text)),
            Shape::Text(shape) if shape.galley.job.text == text => {
                Some(shape.pos + shape.galley.rect.center().to_vec2())
            }
            _ => None,
        }
    }
    shapes.iter().find_map(|clipped| walk(&clipped.shape, text))
}

/// The height of a contact sheet tile's caption strip, in points.
pub(crate) const CAPTION: f32 = 28.0;
