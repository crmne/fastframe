//! Drawing shared by several components.

use egui::{Color32, CornerRadius, Painter, Rect, Stroke, StrokeKind, Ui, pos2};

use crate::Tokens;
use crate::color::with_opacity;

/// The focus ring around a focused control: two points of the theme's ring
/// colour, just outside its edge.
pub(crate) fn focus_ring(painter: &Painter, rect: Rect, radius: f32, theme: &Tokens) {
    painter.rect_stroke(
        rect.expand(1.0),
        CornerRadius::from(radius + 1.0),
        Stroke::new(2.0, with_opacity(theme.ring, 0.6)),
        StrokeKind::Outside,
    );
}

/// Frames per second a spinner repaints at. Paced rather than every
/// frame, so a spinner cannot hold a core busy on drivers that ignore
/// vsync (TonePush's paced spinner).
pub(crate) const SPINNER_FPS: f64 = 30.0;

/// gpui-kit's spinner filling `rect`, as
/// [`progress_styles::Circular`](crate::progress_styles::Circular) draws
/// it without a value: Lucide's `loader` glyph turning once every 0.8
/// seconds, repainting itself at [`SPINNER_FPS`] while visible,
/// and still when the app asks for reduced motion.
pub(crate) fn spinner(ui: &Ui, painter: &Painter, rect: Rect, color: Color32) {
    crate::progress::paint_spinner(ui, painter, rect, color);
}

/// The point on a circle at `angle` radians from three o'clock.
#[allow(
    dead_code,
    reason = "used by the circular progress and the rating stars"
)]
pub(crate) fn on_circle(center: egui::Pos2, radius: f32, angle: f32) -> egui::Pos2 {
    pos2(
        center.x + radius * angle.cos(),
        center.y + radius * angle.sin(),
    )
}

/// Where a line of text's capitals sit against the middle of the box egui
/// lays it out in, in points: positive when they sit below it.
///
/// egui centres text by that box, but it snaps the baseline to a whole
/// pixel and the box holds the font's whole ascent and descent, so at
/// some sizes the capitals land up to a pixel below the middle of a field
/// or button while the icons beside them are centred. Measured from the
/// ink of a capital "H" in `font`, so it holds for any font and size, and
/// cheap: egui caches the layout.
pub(crate) fn cap_offset(ctx: &egui::Context, font: &egui::FontId) -> f32 {
    let galley =
        ctx.fonts_mut(|fonts| fonts.layout_no_wrap("H".to_owned(), font.clone(), Color32::WHITE));
    let Some(glyph) = galley.rows.first().and_then(|row| row.glyphs.first()) else {
        return 0.0;
    };
    if glyph.uv_rect.is_nothing() {
        return 0.0;
    }
    let ink_top = glyph.pos.y + glyph.uv_rect.offset.y;
    let ink_centre = ink_top + glyph.uv_rect.size.y / 2.0;
    ink_centre - galley.size().y / 2.0
}

/// How far to move a text box up so its capitals sit centred once egui
/// rounds it to the pixel grid: [`cap_offset`], plus just under half a
/// pixel so the rounding goes up rather than to the nearest pixel.
///
/// A field an even number of pixels tall has its middle between two pixel
/// rows, and capitals an odd number of pixels tall cannot sit on it: they
/// land half a pixel high or half a pixel low. Half a pixel high reads as
/// centred; half a pixel low reads as sunk, and is where egui's own
/// rounding put them.
pub(crate) fn cap_lift(ctx: &egui::Context, font: &egui::FontId) -> f32 {
    cap_offset(ctx, font) + 0.49 / ctx.pixels_per_point()
}

/// The top at which to paint `galley` so its capitals are centred on
/// `centre_y`, as the icons and controls beside them are, rounded up to
/// the pixel grid when they cannot sit exactly on it (see [`cap_lift`]).
pub(crate) fn text_top(ctx: &egui::Context, centre_y: f32, galley: &egui::Galley) -> f32 {
    let font = galley
        .job
        .sections
        .first()
        .map_or_else(egui::FontId::default, |section| {
            section.format.font_id.clone()
        });
    let ppp = ctx.pixels_per_point();
    let ideal = centre_y - galley.size().y / 2.0 - cap_offset(ctx, &font);
    (ideal * ppp).floor() / ppp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_top_centres_the_capitals() {
        crate::test_ui(|ui| {
            for size in [12.0, 13.0, 14.0, 16.0] {
                let font = egui::FontId::proportional(size);
                let galley =
                    ui.painter()
                        .layout_no_wrap("H".to_owned(), font.clone(), Color32::WHITE);
                let top = text_top(ui.ctx(), 100.0, &galley);
                let glyph = &galley.rows[0].glyphs[0];
                let ink_centre =
                    top + glyph.pos.y + glyph.uv_rect.offset.y + glyph.uv_rect.size.y / 2.0;
                // On the middle, or up to a pixel above it, never below.
                assert!(
                    (99.0..=100.01).contains(&ink_centre),
                    "size {size}: capitals centred at {ink_centre}"
                );
                assert_eq!(top, top.round(), "size {size}: on the pixel grid");
            }
        });
    }
}
