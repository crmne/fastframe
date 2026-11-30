//! Drawing shared by several components.

use std::sync::Arc;

use egui::layers::ShapeIdx;
use egui::{Color32, CornerRadius, Galley, Painter, Rect, Shape, Stroke, StrokeKind, Ui, pos2};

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

/// How far inside a raised face its lit top line runs, from the face's
/// top edge to the line's middle: clear of the edge's anti-aliased row
/// (and of a one-point outline), on the face itself.
const TOP_LIGHT_DEPTH: f32 = 1.5;

/// The points of a raised face's lit top line: along the top, one and a
/// half points in, bending down into the upper half of each rounded
/// corner at the corner's own curve, so it follows the face's outline
/// rather than stopping short of it.
pub(crate) fn top_light_points(rect: Rect, radius: f32) -> Vec<egui::Pos2> {
    let radius = radius.clamp(0.0, rect.width().min(rect.height()) / 2.0);
    let y = rect.top() + TOP_LIGHT_DEPTH;
    let inner = radius - TOP_LIGHT_DEPTH;
    if inner <= 0.5 {
        let x = TOP_LIGHT_DEPTH.max(radius);
        return vec![pos2(rect.left() + x, y), pos2(rect.right() - x, y)];
    }
    let left = pos2(rect.left() + radius, rect.top() + radius);
    let right = pos2(rect.right() - radius, rect.top() + radius);
    let steps = 6;
    let quarter = std::f32::consts::FRAC_PI_4;
    let mut points = Vec::with_capacity(2 * steps + 2);
    // From halfway round the top-left corner up to the top...
    for step in 0..=steps {
        let angle = 5.0 * quarter + quarter * step as f32 / steps as f32;
        points.push(on_circle(left, inner, angle));
    }
    // ...and from the top down to halfway round the top-right corner.
    for step in 0..=steps {
        let angle = 6.0 * quarter + quarter * step as f32 / steps as f32;
        points.push(on_circle(right, inner, angle));
    }
    points
}

/// Paints a raised face's lit top line in `color`: see
/// [`top_light_points`].
pub(crate) fn top_light(painter: &Painter, rect: Rect, radius: f32, color: Color32) {
    if rect.width() <= 2.0 * TOP_LIGHT_DEPTH || rect.height() <= 2.0 * TOP_LIGHT_DEPTH {
        return;
    }
    painter.add(Shape::line(
        top_light_points(rect, radius),
        Stroke::new(1.0, color),
    ));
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

/// The box one line of `font` tall, across `x`, in which a text field's
/// text sits with its capitals centred on `centre_y`, as [`text_top`]
/// places a label's: a text edit laid out in it puts its galley at its top,
/// on the pixel grid.
pub(crate) fn line_rect(
    ctx: &egui::Context,
    centre_y: f32,
    font: &egui::FontId,
    x: egui::Rangef,
) -> Rect {
    let line =
        ctx.fonts_mut(|fonts| fonts.layout_no_wrap("H".to_owned(), font.clone(), Color32::WHITE));
    let top = text_top(ctx, centre_y, &line);
    Rect::from_x_y_ranges(x, top..=top + line.size().y)
}

/// How far below `galley`'s top the middle of its first line's capitals
/// sits, in points: measured from where egui put that line's baseline,
/// so it holds for a galley with a line height of its own.
pub(crate) fn cap_middle(ctx: &egui::Context, galley: &egui::Galley) -> f32 {
    let font = galley
        .job
        .sections
        .first()
        .map_or_else(egui::FontId::default, |section| {
            section.format.font_id.clone()
        });
    cap_middle_with(ctx, galley, cap_ink(ctx, &font))
}

/// How far below the baseline the middle of `font`'s capitals is (a
/// negative number), from the ink of a capital "H". A component painting
/// many texts in one font, such as a calendar's days, measures it once
/// and passes it to [`text_with_ink`].
pub(crate) fn cap_ink(ctx: &egui::Context, font: &egui::FontId) -> Option<f32> {
    let h =
        ctx.fonts_mut(|fonts| fonts.layout_no_wrap("H".to_owned(), font.clone(), Color32::WHITE));
    h.rows
        .first()
        .and_then(|row| row.glyphs.first())
        .filter(|glyph| !glyph.uv_rect.is_nothing())
        .map(|glyph| glyph.uv_rect.offset.y + glyph.uv_rect.size.y / 2.0)
}

/// [`cap_middle`] with the font's [`cap_ink`] already measured.
fn cap_middle_with(ctx: &egui::Context, galley: &egui::Galley, ink: Option<f32>) -> f32 {
    let baseline = galley
        .rows
        .first()
        .and_then(|row| row.glyphs.first())
        .map(|glyph| glyph.pos.y);
    match (baseline, ink) {
        (Some(baseline), Some(ink)) => baseline + ink,
        _ => {
            let font = galley
                .job
                .sections
                .first()
                .map_or_else(egui::FontId::default, |section| {
                    section.format.font_id.clone()
                });
            galley.size().y / 2.0 + cap_offset(ctx, &font)
        }
    }
}

/// The top at which to paint `galley` so its capitals are centred on
/// `centre_y`, as the icons and controls beside them are, on the pixel
/// grid: within half a pixel of the middle, half a pixel high where they
/// cannot sit on it exactly (see [`cap_lift`]).
pub(crate) fn text_top(ctx: &egui::Context, centre_y: f32, galley: &egui::Galley) -> f32 {
    top_on_grid(ctx, centre_y - cap_middle(ctx, galley))
}

/// `ideal` on the pixel grid, half a pixel up where it falls between two.
fn top_on_grid(ctx: &egui::Context, ideal: f32) -> f32 {
    let ppp = ctx.pixels_per_point();
    (ideal * ppp - 0.5).ceil() / ppp
}

/// Paints `text` as [`Painter::text`] does, but centred on its capitals
/// when `anchor` centres it vertically, as the controls' labels are (see
/// [`text_top`]). Returns where it went.
pub(crate) fn text(
    painter: &Painter,
    pos: egui::Pos2,
    anchor: egui::Align2,
    text: impl ToString,
    font: egui::FontId,
    color: Color32,
) -> Rect {
    let ink = cap_ink(painter.ctx(), &font);
    text_with_ink(painter, pos, anchor, text, font, color, ink)
}

/// [`text`] with the font's [`cap_ink`] measured once by the caller.
pub(crate) fn text_with_ink(
    painter: &Painter,
    pos: egui::Pos2,
    anchor: egui::Align2,
    text: impl ToString,
    font: egui::FontId,
    color: Color32,
    ink: Option<f32>,
) -> Rect {
    let galley = painter.layout_no_wrap(text.to_string(), font, color);
    let mut rect = anchor.anchor_size(pos, galley.size());
    if anchor.y() == egui::Align::Center {
        let ctx = painter.ctx();
        let top = top_on_grid(ctx, pos.y - cap_middle_with(ctx, &galley, ink));
        rect = rect.translate(egui::vec2(0.0, top - rect.top()));
    }
    painter.galley(rect.min, galley, color);
    rect
}

/// How many shapes `ui`'s layer holds so far: where what is painted next
/// starts, for [`centre_capitals`] and [`settle_on_capitals`].
pub(crate) fn shape_count(ui: &Ui) -> ShapeIdx {
    let layer = ui.layer_id();
    ui.ctx().graphics(|graphics| {
        graphics
            .get(layer)
            .map_or(ShapeIdx(0), egui::layers::PaintList::next_idx)
    })
}

/// The texts painted on `ui`'s layer in `range`: each one's index, galley
/// and top.
fn texts_in(ui: &Ui, range: std::ops::Range<ShapeIdx>) -> Vec<(ShapeIdx, Arc<Galley>, f32)> {
    let layer = ui.layer_id();
    ui.ctx().graphics(|graphics| {
        graphics.get(layer).map_or_else(Vec::new, |list| {
            list.all_entries()
                .enumerate()
                .skip(range.start.0)
                .take(range.end.0.saturating_sub(range.start.0))
                .filter_map(|(index, clipped)| match &clipped.shape {
                    Shape::Text(text) => Some((ShapeIdx(index), text.galley.clone(), text.pos.y)),
                    _ => None,
                })
                .collect()
        })
    })
}

/// Moves each one-line text painted on `ui`'s layer since `start` whose
/// box egui centred on `centre_y` so its capitals sit there instead, on
/// the pixel grid, as [`text_top`] places a control's label: for a row
/// whose labels its caller adds, such as a list's. A text egui put
/// elsewhere (a title over a description) stays where it is, and so does
/// the space each text was given.
pub(crate) fn centre_capitals(ui: &Ui, start: ShapeIdx, centre_y: f32) {
    let ctx = ui.ctx();
    let end = shape_count(ui);
    let moves: Vec<(ShapeIdx, f32)> = texts_in(ui, start..end)
        .into_iter()
        .filter(|(_, galley, top)| {
            galley.rows.len() == 1 && (top + galley.rect.center().y - centre_y).abs() <= 1.0
        })
        .map(|(index, galley, top)| (index, text_top(ctx, centre_y, &galley) - top))
        .filter(|(_, dy)| *dy != 0.0)
        .collect();
    if moves.is_empty() {
        return;
    }
    let layer = ui.layer_id();
    ctx.graphics_mut(|graphics| {
        let list = graphics.entry(layer);
        for (index, dy) in moves {
            list.mutate_shape(index, |clipped| {
                if let Shape::Text(text) = &mut clipped.shape {
                    text.pos.y += dy;
                }
            });
        }
    });
}

/// Moves a block of text painted on `ui`'s layer in `range` (a title over
/// a description, say) together, so its first line's capitals sit on the
/// middle of that line's box, on the pixel grid, as [`text_top`] places a
/// control's label: a one-line block's capitals then land where egui
/// centred its box, and a longer block's ink where it centred the block.
/// The space the block was given stays where it is.
pub(crate) fn settle_on_capitals(ui: &Ui, range: std::ops::Range<ShapeIdx>) {
    let ctx = ui.ctx();
    let Some((_, galley, top)) = texts_in(ui, range.clone()).into_iter().next() else {
        return;
    };
    let Some(first) = galley.rows.first() else {
        return;
    };
    let dy = text_top(ctx, top + first.rect().center().y, &galley) - top;
    if dy == 0.0 {
        return;
    }
    let layer = ui.layer_id();
    ctx.graphics_mut(|graphics| {
        graphics.entry(layer).transform_range(
            range.start,
            range.end,
            egui::emath::TSTransform::from_translation(egui::vec2(0.0, dy)),
        );
    });
}

/// Lays `add` out left to right in a row `height` points tall: the height
/// of the controls it holds, which a group knows before it draws them.
///
/// [`Ui::horizontal`] starts a row at egui's interact size (20 points)
/// and grows it downwards as taller controls arrive, so in a row of other
/// controls, which egui centres on the row, a group drawn with it sinks
/// below its neighbours by half the difference; and a group of controls
/// shorter than 20 points comes out 20 tall.
pub(crate) fn row<R>(
    ui: &mut Ui,
    height: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let width = ui.available_size_before_wrap().x;
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::left_to_right(egui::Align::Center),
        add,
    )
}

/// Lays `add` out left to right, also where the parent lays out right to
/// left: [`Ui::horizontal`] follows the parent's direction, so a
/// component built of parts (pagination's buttons, a breadcrumb's crumbs)
/// would show them in reverse at the end of a right-to-left row, as in a
/// footer's right-hand side. There the row takes the size it took on the
/// frame before, at the parent's end and on its centre line, and a frame
/// whose size changed is drawn again before it shows.
pub(crate) fn left_to_right<R>(
    ui: &mut Ui,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    if !ui.layout().prefer_right_to_left() {
        return ui.horizontal(add);
    }
    let id = ui.next_auto_id().with("fastframe-left-to-right");
    let last: Option<egui::Vec2> = ui.data(|data| data.get_temp(id));
    let shown = ui.allocate_ui_with_layout(
        last.unwrap_or(egui::Vec2::ZERO),
        egui::Layout::left_to_right(egui::Align::Center),
        add,
    );
    let size = shown.response.rect.size();
    if last.is_none_or(|last| (last - size).length() > 0.5) {
        ui.data_mut(|data| data.insert_temp(id, size));
        ui.ctx().request_discard("fastframe-ui row width changed");
        ui.ctx().request_repaint();
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lit top line of a raised face sits on the face, clear of its
    /// anti-aliased top row, and follows the rounded corners down to
    /// their middle instead of stopping a radius short of the sides.
    #[test]
    fn the_top_light_follows_the_face_inside_its_edge() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), egui::vec2(80.0, 28.0));
        let radius = 8.0;
        let points = top_light_points(rect, radius);
        for point in &points {
            assert!(
                point.y >= rect.top() + 1.0 - 1e-3,
                "{point:?} on the edge row"
            );
            // Inside the rounded outline by at least a point.
            let corner = if point.x < rect.center().x {
                pos2(rect.left() + radius, rect.top() + radius)
            } else {
                pos2(rect.right() - radius, rect.top() + radius)
            };
            if (point.x - corner.x).abs() > 1e-3 && point.y < corner.y {
                assert!(point.distance(corner) <= radius - 1.0 + 1e-3, "{point:?}");
            }
        }
        let first = points[0];
        assert!(
            first.x < rect.left() + radius - 3.0,
            "reaches into the corner: {first:?}"
        );
        assert!(first.y > rect.top() + 2.5, "bends down with it: {first:?}");
        // Square corners: a straight line across, one and a half in.
        let square = top_light_points(rect, 0.0);
        assert_eq!(square.len(), 2);
        assert!((square[0].y - (rect.top() + 1.5)).abs() < 1e-3);
    }

    #[test]
    fn a_row_keeps_its_order_at_the_end_of_a_right_to_left_parent() {
        let ctx = egui::Context::default();
        let (mut first, mut second, mut parent) = (Rect::NOTHING, Rect::NOTHING, Rect::NOTHING);
        for _ in 0..4 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    parent = ui.max_rect();
                    left_to_right(ui, |ui| {
                        first = ui.button("First").rect;
                        second = ui.button("Second").rect;
                    });
                });
            });
            output.textures_delta.clear();
        }
        assert!(first.right() <= second.left(), "{first:?} then {second:?}");
        assert!(
            (second.right() - parent.right()).abs() <= 0.5,
            "at the end: {second:?}"
        );
    }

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
                // Within half a pixel of the middle.
                assert!(
                    (99.5..=100.5).contains(&ink_centre),
                    "size {size}: capitals centred at {ink_centre}"
                );
                assert_eq!(top, top.round(), "size {size}: on the pixel grid");
            }
        });
    }
}
