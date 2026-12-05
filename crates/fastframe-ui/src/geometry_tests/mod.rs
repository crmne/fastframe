//! Geometry checks: every control, row and surface measured in every look
//! and size, from what a frame actually paints.
//!
//! Each check draws a component headless in a fresh context, reads the
//! shapes the frame produced and compares them with the look's tokens.
//! The components are listed in tables, so adding one is one line; a
//! failure names the component, the look, the size and what was measured.

mod capitals;
mod controls;
mod pixels;
mod rows;
mod segments;
mod spacing;
mod surfaces;

use egui::epaint::{ClippedShape, TextShape};
use egui::{Context, Pos2, RawInput, Rect, Shape, Ui, vec2};

use crate::{Look, Size};

/// A look by the name a failure gives, and how to make it.
pub(crate) type NamedLook = (&'static str, fn() -> Look);

/// The four looks, by the name a failure gives.
pub(crate) const LOOKS: [NamedLook; 4] = [
    ("shadcn", Look::shadcn),
    ("fastframe", Look::fastframe),
    ("Signal", Look::signal),
    ("Studio", Look::studio),
];

/// Every control size.
pub(crate) const SIZES: [Size; 4] = [Size::XSmall, Size::Small, Size::Medium, Size::Large];

/// The tolerance for "the same", in points: half a pixel at 1x.
pub(crate) const HALF: f32 = 0.5;

/// What one frame painted, flattened.
pub(crate) struct Frame {
    pub(crate) ctx: Context,
    pub(crate) shapes: Vec<Shape>,
}

/// Where the frame's ui starts, away from the screen's edge so nothing
/// is clipped.
pub(crate) const ORIGIN: Pos2 = Pos2::new(40.0, 40.0);

/// Draws `add` in `look` at `ppp` pixels per point, settling for a few
/// frames (fields learn their size from the frame before), and returns
/// what the last frame gave and painted.
pub(crate) fn draw<R>(look: &Look, ppp: f32, mut add: impl FnMut(&mut Ui) -> R) -> (R, Frame) {
    let ctx = Context::default();
    ctx.set_pixels_per_point(ppp);
    crate::set_look(&ctx, look.clone());
    // Still, so dialogs and popovers are where they settle.
    ctx.global_style_mut(|style| style.animation_time = 0.0);
    let mut result = None;
    let mut shapes = Vec::new();
    for _ in 0..3 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 900.0))),
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let rect = Rect::from_min_size(ORIGIN, vec2(1000.0, 800.0));
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            result = Some(add(&mut child));
        });
        output.textures_delta.clear();
        shapes = output.shapes;
    }
    let mut flat = Vec::new();
    for ClippedShape { shape, .. } in shapes {
        flatten(shape, &mut flat);
    }
    (
        result.unwrap_or_else(|| unreachable!("the frame ran")),
        Frame { ctx, shapes: flat },
    )
}

fn flatten(shape: Shape, into: &mut Vec<Shape>) {
    match shape {
        Shape::Vec(shapes) => {
            for shape in shapes {
                flatten(shape, into);
            }
        }
        Shape::Noop => {}
        shape => into.push(shape),
    }
}

impl Frame {
    /// The pixels per point the frame was drawn at.
    pub(crate) fn ppp(&self) -> f32 {
        self.ctx.pixels_per_point()
    }

    /// Every text the frame painted.
    pub(crate) fn texts(&self) -> impl Iterator<Item = &TextShape> {
        self.shapes.iter().filter_map(|shape| match shape {
            Shape::Text(text) => Some(text),
            _ => None,
        })
    }

    /// The text reading exactly `needle`, else the first containing it.
    pub(crate) fn text(&self, needle: &str) -> Option<&TextShape> {
        self.texts()
            .find(|text| text.galley.job.text == needle)
            .or_else(|| {
                self.texts()
                    .find(|text| text.galley.job.text.contains(needle))
            })
    }

    /// Where `text`'s ink lands: its box after egui rounds its position to
    /// the pixel grid, as the tessellator does.
    pub(crate) fn text_rect(&self, text: &TextShape) -> Rect {
        let ppp = self.ppp();
        let pos = (text.pos.to_vec2() * ppp).round() / ppp;
        Rect::from_min_size(pos.to_pos2(), text.galley.size())
            .translate(text.galley.rect.min.to_vec2())
    }

    /// The middle of `text`'s capitals once egui rounds its position to the
    /// pixel grid, measured from its first line's baseline: what every
    /// control centres on its own middle.
    pub(crate) fn cap_centre(&self, text: &TextShape) -> f32 {
        let ppp = self.ppp();
        (text.pos.y * ppp).round() / ppp + crate::paint::cap_middle(&self.ctx, &text.galley)
    }

    /// The bounds of the ink painted inside `area` that is not text and
    /// does not fill `area` itself: icons, chevrons, marks.
    pub(crate) fn marks_in(&self, area: Rect) -> Vec<Rect> {
        self.shapes
            .iter()
            .filter(|shape| match shape {
                Shape::Text(_) => false,
                // An image is a rectangle with a texture.
                Shape::Rect(rect) => rect.brush.is_some(),
                _ => true,
            })
            .map(Shape::visual_bounding_rect)
            .filter(|rect| rect.is_positive() && area.expand(0.5).contains_rect(*rect))
            .collect()
    }
}

/// `a` and `b` within half a point.
pub(crate) fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= HALF + 1e-3
}

/// Collects failures, so one run reports every one of them.
#[derive(Default)]
pub(crate) struct Failures(Vec<String>);

impl Failures {
    /// Records `message` unless `ok`.
    pub(crate) fn check(&mut self, ok: bool, message: impl FnOnce() -> String) {
        if !ok {
            self.0.push(message());
        }
    }

    /// Fails the test with every recorded failure.
    pub(crate) fn finish(self, what: &str) {
        assert!(
            self.0.is_empty(),
            "{} {what} failure(s):\n  {}",
            self.0.len(),
            self.0.join("\n  ")
        );
    }

    /// How many checks failed.
    #[allow(dead_code, reason = "for a test that reports counts")]
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }
}
