//! Painters the components draw with, for an app drawing its own surfaces
//! the same way: Apple's Messages balloon ([`messages_balloon`], filled
//! with [`fill_outline`]), a raised surface ([`raised`],
//! [`raised_rect`]), a message's delivery mark ([`message_status`]),
//! where a line's capitals sit ([`cap_middle`]) and the look's keyboard
//! focus ring ([`focus_ring`]).
//!
//! They take explicit colours and shadows rather than reading the theme,
//! so an app with its own palette draws them in its colours.

use std::sync::Arc;

use egui::layers::ShapeIdx;
use egui::{
    Color32, CornerRadius, Frame, Galley, InnerResponse, Painter, Rect, Shape, Stroke, StrokeKind,
    Ui, pos2, vec2,
};

pub use crate::bubble::shape::{MESSAGES_TEXT_SIZE, Side, fill_outline, messages_balloon};
pub use crate::message::paint_status as message_status;

use crate::Tokens;
use crate::color::with_opacity;

/// How far above a raised surface its lit edge sits: one point, so only
/// its top shows above the fill.
const RAISED_EDGE: f32 = 1.0;

/// Shows `frame` raised off what is under it, as ZapFast raises its
/// composer and the strips over a chat: the frame with its own shadow, and
/// under its fill a copy of its outline one point higher in `edge`, so a
/// lit line shows along its top and thins out down the rounded corners.
/// `edge` is usually the fill lightened a little.
///
/// ```
/// fn composer(ui: &mut egui::Ui) {
///     let shadow = egui::Shadow {
///         offset: [0, 2],
///         blur: 6,
///         spread: 0,
///         color: egui::Color32::from_black_alpha(60),
///     };
///     let frame = egui::Frame::new()
///         .fill(egui::Color32::from_gray(40))
///         .corner_radius(10)
///         .inner_margin(8)
///         .shadow(shadow);
///     let edge = egui::Color32::from_gray(52);
///     fastframe_ui::paint::raised(ui, frame, edge, |ui| ui.label("Raised"));
/// }
/// ```
pub fn raised<R>(
    ui: &mut Ui,
    frame: Frame,
    edge: Color32,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    // Reserved before the frame paints, so the edge lies under its fill.
    let edge_at = ui.painter().add(Shape::Noop);
    let radius = frame.corner_radius;
    let shown = frame.show(ui, add);
    ui.painter().set(
        edge_at,
        Shape::rect_filled(
            shown.response.rect.translate(vec2(0.0, -RAISED_EDGE)),
            radius,
            edge,
        ),
    );
    shown
}

/// Paints a surface raised off what is under it in `rect`: `shadow`, then
/// a copy of the surface one point higher in `edge`, then the surface in
/// `fill`, so a lit line shows along its top, as [`raised`] draws a frame.
pub fn raised_rect(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    fill: Color32,
    shadow: egui::Shadow,
    edge: Color32,
) {
    painter.add(shadow.as_shape(rect, radius));
    painter.rect_filled(rect.translate(vec2(0.0, -RAISED_EDGE)), radius, edge);
    painter.rect_filled(rect, radius, fill);
}

/// The look's keyboard focus ring round a control in `rect` whose corners
/// are `radius` points round: the look's [`FocusRing`](crate::FocusRing)
/// in the theme's ring colour, just outside the edge, its corners grown
/// with it so they stay concentric. The components draw theirs with it,
/// so a widget of the app's own that paints it looks the same; draw it
/// only while [`keyboard_focused`](crate::keyboard_focused) says so.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// let response = ui.allocate_response(egui::vec2(32.0, 32.0), egui::Sense::click());
/// if fastframe_ui::keyboard_focused(&response) {
///     let theme = fastframe_ui::tokens(ui.ctx());
///     fastframe_ui::paint::focus_ring(ui.painter(), response.rect, 16.0, &theme);
/// }
/// # }
/// ```
pub fn focus_ring(painter: &Painter, rect: Rect, radius: f32, theme: &Tokens) {
    let ring = theme.shape.focus_ring;
    painter.rect_stroke(
        rect.expand(ring.offset),
        CornerRadius::from(radius + ring.offset),
        Stroke::new(ring.width, with_opacity(theme.ring, ring.opacity)),
        StrokeKind::Outside,
    );
}

/// [`focus_ring`] round a control whose corners differ, such as a table
/// with a toolbar on its top: each rounded corner grown with the ring,
/// each square one square.
pub(crate) fn focus_ring_corners(
    painter: &Painter,
    rect: Rect,
    corners: CornerRadius,
    theme: &Tokens,
) {
    let ring = theme.shape.focus_ring;
    let grow = |radius: u8| {
        if radius == 0 {
            0
        } else {
            (f32::from(radius) + ring.offset).round().clamp(0.0, 255.0) as u8
        }
    };
    painter.rect_stroke(
        rect.expand(ring.offset),
        CornerRadius {
            nw: grow(corners.nw),
            ne: grow(corners.ne),
            sw: grow(corners.sw),
            se: grow(corners.se),
        },
        Stroke::new(ring.width, with_opacity(theme.ring, ring.opacity)),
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

/// The default spinner filling `rect`, as
/// [`progress_styles::Circular`](crate::progress_styles::Circular) draws
/// it without a value: Lucide's `loader` glyph, its lit spoke stepping
/// round once every 0.8 seconds, repainting itself at
/// [`motion::STEPPED_FPS`](crate::motion::STEPPED_FPS) while visible and
/// the window in front, and still when the app asks for reduced motion.
/// Paced rather than every frame, so a spinner cannot hold a core busy on
/// drivers that ignore vsync (TonePush's paced spinner).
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
    let galley = capital(ctx, font);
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
/// sits, in points: where egui put that line's baseline, less half the
/// height of a capital "H" in the galley's first font. It holds for a
/// galley with a line height of its own and whatever letters the line
/// starts with, so text centres on its capitals, as the icons beside it
/// are: paint the galley at `centre_y - cap_middle(ctx, &galley)`. A
/// galley with no ink falls back to the middle of its box.
///
/// ```
/// # let ctx = egui::Context::default();
/// # let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
/// let galley = ui.painter().layout_no_wrap(
///     "Search".to_owned(),
///     egui::FontId::proportional(14.0),
///     egui::Color32::WHITE,
/// );
/// let middle = fastframe_ui::paint::cap_middle(ui.ctx(), &galley);
/// assert!(middle > 0.0 && middle < galley.size().y);
/// # });
/// # output.textures_delta.clear();
/// ```
pub fn cap_middle(ctx: &egui::Context, galley: &egui::Galley) -> f32 {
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
    capital(ctx, font)
        .rows
        .first()
        .and_then(|row| row.glyphs.first())
        .filter(|glyph| !glyph.uv_rect.is_nothing())
        .map(|glyph| glyph.uv_rect.offset.y + glyph.uv_rect.size.y / 2.0)
}

/// A capital "H" laid out in `font`, which [`cap_ink`] and [`cap_offset`]
/// measure for every label a component centres. Kept for the pass, so a
/// screen of buttons lays it out once per font rather than once a label;
/// the next pass lays it out again, in case the fonts or the scale
/// changed.
fn capital(ctx: &egui::Context, font: &egui::FontId) -> Arc<Galley> {
    #[derive(Clone, Default)]
    struct Capitals {
        pass: u64,
        laid_out: Vec<(egui::FontId, Arc<Galley>)>,
    }
    static ID: std::sync::LazyLock<egui::Id> =
        std::sync::LazyLock::new(|| egui::Id::unique("fastframe_ui::paint::capitals"));
    let id = *ID;
    let pass = ctx.cumulative_pass_nr();
    let kept = ctx.data(|data| {
        let capitals = data.get_temp::<Arc<Capitals>>(id)?;
        if capitals.pass != pass {
            return None;
        }
        capitals
            .laid_out
            .iter()
            .find(|(laid, _)| laid == font)
            .map(|(_, galley)| Arc::clone(galley))
    });
    if let Some(galley) = kept {
        return galley;
    }
    let galley =
        ctx.fonts_mut(|fonts| fonts.layout_no_wrap("H".to_owned(), font.clone(), Color32::WHITE));
    ctx.data_mut(|data| {
        let capitals = data.get_temp_mut_or_default::<Arc<Capitals>>(id);
        let capitals = Arc::make_mut(capitals);
        if capitals.pass != pass {
            capitals.pass = pass;
            capitals.laid_out.clear();
        }
        capitals.laid_out.push((font.clone(), Arc::clone(&galley)));
    });
    galley
}

/// [`cap_middle`] with the font's [`cap_ink`] already measured.
fn cap_middle_with(ctx: &egui::Context, galley: &egui::Galley, ink: Option<f32>) -> f32 {
    let baseline = galley
        .rows
        .first()
        .and_then(|row| Some(row.pos.y + row.glyphs.first()?.pos.y));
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

/// Where to paint `galley`, one short line such as a count, so it sits in
/// the middle of `rect`: across on whole pixels, and up and down on its
/// capitals, as [`text_top`] places a label. Digits stand as tall as
/// capitals, so a count looks centred in a badge in any font, not only in
/// one whose line box happens to sit evenly around its ink.
pub(crate) fn centred_text_pos(ctx: &egui::Context, rect: Rect, galley: &Galley) -> egui::Pos2 {
    let ppp = ctx.pixels_per_point();
    let x = ((rect.center().x - galley.size().x / 2.0) * ppp).round() / ppp;
    pos2(x, text_top(ctx, rect.center().y, galley))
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
    text_with_ink(painter, pos, anchor, text.to_string(), font, color, ink)
}

/// [`text`] with the font's [`cap_ink`] measured once by the caller.
pub(crate) fn text_with_ink(
    painter: &Painter,
    pos: egui::Pos2,
    anchor: egui::Align2,
    text: impl Into<String>,
    font: egui::FontId,
    color: Color32,
    ink: Option<f32>,
) -> Rect {
    let galley = crate::bidi::reorder(painter.layout_no_wrap(text.into(), font, color));
    galley_with_ink(painter, pos, anchor, galley, color, ink)
}

/// [`text_with_ink`] for text already laid out, such as a caller's rich
/// text: `galley` anchored at `pos`, centred on its capitals when `anchor`
/// centres it vertically.
pub(crate) fn galley_with_ink(
    painter: &Painter,
    pos: egui::Pos2,
    anchor: egui::Align2,
    galley: Arc<Galley>,
    color: Color32,
    ink: Option<f32>,
) -> Rect {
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
    let layer = ui.layer_id();
    let first = ctx.graphics(|graphics| {
        let list = graphics.get(layer)?;
        list.all_entries()
            .skip(range.start.0)
            .take(range.end.0.saturating_sub(range.start.0))
            .find_map(|clipped| match &clipped.shape {
                Shape::Text(text) => Some((text.galley.clone(), text.pos.y)),
                _ => None,
            })
    });
    let Some((galley, top)) = first else {
        return;
    };
    let Some(first) = galley.rows.first() else {
        return;
    };
    let dy = text_top(ctx, top + first.rect().center().y, &galley) - top;
    if dy == 0.0 {
        return;
    }
    ctx.graphics_mut(|graphics| {
        translate_range(graphics.entry(layer), range, egui::vec2(0.0, dy));
    });
}

/// Moves the shapes of `list` in `range`, and their clip rectangles, by
/// `delta`: what [`egui::layers::PaintList::transform_range`] does with a
/// translation, without copying each text's galley (a transform copies it
/// to scale it, even by one), so text moved every frame stays the galley
/// the cache handed out.
pub(crate) fn translate_range(
    list: &mut egui::layers::PaintList,
    range: std::ops::Range<ShapeIdx>,
    delta: egui::Vec2,
) {
    fn translate(shape: &mut Shape, delta: egui::Vec2) {
        match shape {
            Shape::Text(text) => text.pos += delta,
            Shape::Vec(shapes) => {
                for shape in shapes {
                    translate(shape, delta);
                }
            }
            shape => shape.translate(delta),
        }
    }
    for index in range.start.0..range.end.0 {
        list.mutate_shape(ShapeIdx(index), |clipped| {
            clipped.clip_rect = clipped.clip_rect.translate(delta);
            translate(&mut clipped.shape, delta);
        });
    }
}

/// Fills `rect` with `base`, then `over` on top, as two square fills: only
/// the top one when it is opaque (it hides the base), only the base when
/// the top is transparent. Tables paint a cell's surface and its row's
/// tint this way on every row, every frame.
pub(crate) fn fill_layers(painter: &egui::Painter, rect: egui::Rect, base: Color32, over: Color32) {
    if !over.is_opaque() && base != Color32::TRANSPARENT {
        painter.rect_filled(rect, egui::CornerRadius::ZERO, base);
    }
    if over != Color32::TRANSPARENT {
        painter.rect_filled(rect, egui::CornerRadius::ZERO, over);
    }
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

/// Fonts and measurements for tests of where text sits.
#[cfg(test)]
pub(crate) mod testing {
    use egui::epaint::ClippedShape;
    use egui::{Pos2, Rect, Shape};

    /// A context at `pixels_per_point` whose proportional glyphs sit
    /// `shift` of their size lower in their line box than the bundled
    /// font's do (higher for a negative `shift`). Where the ink sits in
    /// the line box is what differs between Inter, Segoe UI, San Francisco
    /// and Liberation Sans, so a test can pin centring for all of them
    /// without shipping or finding those fonts.
    pub(crate) fn context_with_ink_shifted(shift: f32, pixels_per_point: f32) -> egui::Context {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        for name in &fonts.families[&egui::FontFamily::Proportional] {
            if let Some(data) = fonts.font_data.get_mut(name) {
                let tweak = egui::FontTweak {
                    y_offset_factor: data.tweak.y_offset_factor + shift,
                    ..data.tweak.clone()
                };
                *data = std::sync::Arc::new((**data).clone().tweak(tweak));
            }
        }
        ctx.set_fonts(fonts);
        ctx.set_pixels_per_point(pixels_per_point);
        for _ in 0..2 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
            output.textures_delta.clear();
        }
        ctx
    }

    /// Every text painted in `shapes`: where it went and the box around
    /// its glyphs' ink.
    pub(crate) fn text_ink(shapes: &[ClippedShape]) -> Vec<(Pos2, Rect)> {
        let mut found = Vec::new();
        let mut pending: Vec<&Shape> = shapes.iter().rev().map(|clipped| &clipped.shape).collect();
        while let Some(shape) = pending.pop() {
            match shape {
                Shape::Vec(shapes) => pending.extend(shapes.iter().rev()),
                Shape::Text(text) => {
                    let mut ink = Rect::NOTHING;
                    for row in &text.galley.rows {
                        for glyph in &row.glyphs {
                            if glyph.uv_rect.is_nothing() {
                                continue;
                            }
                            let min = text.pos
                                + row.pos.to_vec2()
                                + glyph.pos.to_vec2()
                                + glyph.uv_rect.offset;
                            ink = ink.union(Rect::from_min_size(min, glyph.uv_rect.size));
                        }
                    }
                    found.push((text.pos, ink));
                }
                _ => {}
            }
        }
        found
    }

    /// Asserts a count painted at `pos`, its digits inking `ink`, sits in
    /// the middle of `rect` as the eye reads it at `pixels_per_point`: on
    /// whole pixels, its ink centred up and down within half a pixel (a
    /// font whose digits are an odd number of pixels tall cannot do better
    /// on the grid), and across within a pixel.
    pub(crate) fn assert_count_centred(
        pos: Pos2,
        ink: Rect,
        rect: Rect,
        pixels_per_point: f32,
        what: &str,
    ) {
        let pixel = 1.0 / pixels_per_point;
        let off_grid = |v: f32| (v * pixels_per_point - (v * pixels_per_point).round()).abs();
        assert!(
            off_grid(pos.x) < 1e-3 && off_grid(pos.y) < 1e-3,
            "{what}: painted on whole pixels, at {pos:?}"
        );
        let off = ink.center() - rect.center();
        assert!(
            off.y.abs() <= pixel / 2.0 + 1e-3,
            "{what}: digits {ink:?} centred up and down in {rect:?}, {} off",
            off.y
        );
        assert!(
            off.x.abs() <= pixel + 1e-3,
            "{what}: digits {ink:?} centred across in {rect:?}, {} off",
            off.x
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The capital a label is centred by is laid out once a pass per font,
    /// and again in the next pass, which sees a change of scale.
    #[test]
    fn a_capital_is_laid_out_once_a_pass() {
        let ctx = egui::Context::default();
        let font = egui::FontId::proportional(14.0);
        let mut seen = Vec::new();
        for ppp in [1.0, 2.0] {
            let input = egui::RawInput {
                viewports: std::iter::once((
                    egui::ViewportId::ROOT,
                    egui::ViewportInfo {
                        native_pixels_per_point: Some(ppp),
                        ..Default::default()
                    },
                ))
                .collect(),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let first = capital(ui.ctx(), &font);
                assert!(Arc::ptr_eq(&first, &capital(ui.ctx(), &font)));
                let other = capital(ui.ctx(), &egui::FontId::proportional(20.0));
                assert!(!Arc::ptr_eq(&first, &other));
                seen.push((first, cap_offset(ui.ctx(), &font)));
            });
            output.textures_delta.clear();
        }
        assert!(!Arc::ptr_eq(&seen[0].0, &seen[1].0));
    }

    /// Every filled rectangle painted, in paint order, looking inside
    /// grouped shapes (a frame groups its shadow with its fill).
    fn filled_rects(shapes: &[egui::epaint::ClippedShape]) -> Vec<(Rect, Color32)> {
        let mut fills = Vec::new();
        let mut pending: Vec<&Shape> = shapes.iter().rev().map(|clipped| &clipped.shape).collect();
        while let Some(shape) = pending.pop() {
            match shape {
                Shape::Vec(shapes) => pending.extend(shapes.iter().rev()),
                Shape::Rect(shape) => fills.push((shape.rect, shape.fill)),
                _ => {}
            }
        }
        fills
    }

    /// A raised frame lies on its edge: one point higher, under its fill,
    /// in the edge colour, with the frame's own shadow (ZapFast's
    /// `a_raised_frame_draws_its_edge_under_its_fill`).
    #[test]
    fn a_raised_frame_draws_its_edge_under_its_fill() {
        let fill = Color32::from_gray(40);
        let edge = Color32::from_gray(60);
        let shadow = egui::Shadow {
            offset: [0, 2],
            blur: 6,
            spread: 0,
            color: Color32::from_black_alpha(80),
        };
        let ctx = egui::Context::default();
        let mut rect = Rect::NOTHING;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let frame = Frame::new().fill(fill).inner_margin(8).shadow(shadow);
            rect = raised(ui, frame, edge, |ui| ui.label("x")).response.rect;
        });
        output.textures_delta.clear();
        let fills = filled_rects(&output.shapes);
        let lit = fills
            .iter()
            .position(|&(at, color)| at == rect.translate(vec2(0.0, -1.0)) && color == edge)
            .expect("the edge is drawn");
        let body = fills
            .iter()
            .position(|&(at, color)| at == rect && color == fill)
            .expect("the frame is drawn");
        assert!(lit < body, "the edge lies under the fill");
        assert!(
            fills.iter().any(|(_, color)| *color == shadow.color),
            "the frame keeps its shadow"
        );
    }

    /// A raised rectangle paints its shadow, then its edge a point up,
    /// then its fill.
    #[test]
    fn a_raised_rect_paints_shadow_edge_then_fill() {
        let rect = Rect::from_min_size(pos2(10.0, 10.0), egui::vec2(100.0, 30.0));
        let (fill, edge) = (Color32::from_gray(40), Color32::from_gray(60));
        let shadow = egui::Shadow {
            offset: [0, 2],
            blur: 6,
            spread: 0,
            color: Color32::from_black_alpha(80),
        };
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            raised_rect(
                ui.painter(),
                rect,
                CornerRadius::same(8),
                fill,
                shadow,
                edge,
            );
        });
        output.textures_delta.clear();
        let fills = filled_rects(&output.shapes);
        let at = |wanted: (Rect, Color32)| {
            fills
                .iter()
                .position(|&found| found == wanted)
                .unwrap_or_else(|| panic!("{wanted:?} is painted: {fills:?}"))
        };
        let shadow_at = fills
            .iter()
            .position(|(_, color)| *color == shadow.color)
            .expect("the shadow is painted");
        let edge_at = at((rect.translate(vec2(0.0, -1.0)), edge));
        let fill_at = at((rect, fill));
        assert!(shadow_at < edge_at && edge_at < fill_at, "{fills:?}");
    }

    /// The middle of a line's capitals is measured from where egui put
    /// the line's baseline, so in a galley whose first row is taller than
    /// its text (a minimum first-row height), where egui sets the text
    /// lower, it still finds the capitals.
    #[test]
    fn cap_middle_follows_the_baseline_down() {
        crate::test_ui(|ui| {
            let font = egui::FontId::proportional(14.0);
            let plain =
                ui.painter()
                    .layout_no_wrap("Hello".to_owned(), font.clone(), Color32::WHITE);
            let mut job =
                egui::text::LayoutJob::simple_singleline("Hello".to_owned(), font, Color32::WHITE);
            job.first_row_min_height = 40.0;
            let tall = ui.painter().layout_job(job);
            let lowered = tall.rows[0].pos.y - plain.rows[0].pos.y + tall.rows[0].glyphs[0].pos.y
                - plain.rows[0].glyphs[0].pos.y;
            assert!(lowered > 10.0, "egui sets the text lower: {lowered}");
            let middle = cap_middle(ui.ctx(), &plain);
            assert!(middle > 0.0 && middle < plain.size().y, "{middle}");
            assert!(
                (cap_middle(ui.ctx(), &tall) - (middle + lowered)).abs() < 1e-3,
                "moved down with its row by {lowered}"
            );
        });
    }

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

    /// A count centres on its digits' ink, not its line box, so it sits in
    /// the middle of a badge in fonts whose ink sits high or low in that
    /// box (Segoe UI's sits differently from Inter's), at one and two
    /// pixels per point.
    #[test]
    fn counts_centre_on_their_digits_in_any_font() {
        let counts = ["3", "12", "99+"];
        for shift in [-0.12, 0.0, 0.12] {
            for ppp in [1.0, 2.0] {
                let ctx = testing::context_with_ink_shifted(shift, ppp);
                let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(16.0, 16.0));
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    for text in counts {
                        let galley = ui.painter().layout_no_wrap(
                            text.to_owned(),
                            egui::FontId::proportional(10.0),
                            Color32::WHITE,
                        );
                        let position = centred_text_pos(ui.ctx(), rect, &galley);
                        ui.painter().galley(position, galley, Color32::WHITE);
                    }
                });
                output.textures_delta.clear();
                let texts = testing::text_ink(&output.shapes);
                assert_eq!(texts.len(), counts.len());
                for (text, (pos, ink)) in counts.iter().zip(texts) {
                    testing::assert_count_centred(
                        pos,
                        ink,
                        rect,
                        ppp,
                        &format!("{text:?}, ink shifted {shift}, {ppp}x"),
                    );
                }
            }
        }
    }

    /// The ring a look sets is the one drawn: its width, its gap from the
    /// control and its strength, with corners grown to stay concentric.
    #[test]
    fn the_focus_ring_follows_the_look() {
        let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(40.0, 20.0));
        let mut theme = crate::Look::shadcn().tokens(false);
        let ring_with = |theme: &crate::Tokens| {
            let ctx = egui::Context::default();
            let mut stroke = None;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                focus_ring(ui.painter(), rect, 4.0, theme);
            });
            output.textures_delta.clear();
            for clipped in &output.shapes {
                if let Shape::Rect(shape) = &clipped.shape {
                    stroke = Some((shape.rect, shape.corner_radius, shape.stroke));
                }
            }
            stroke.expect("the ring is drawn")
        };
        let (at, corners, stroke) = ring_with(&theme);
        assert_eq!(at, rect.expand(1.0));
        assert_eq!(corners, CornerRadius::same(5));
        assert_eq!(stroke, Stroke::new(2.0, with_opacity(theme.ring, 0.6)));
        theme.shape.focus_ring = crate::FocusRing {
            width: 3.0,
            offset: 2.0,
            opacity: 1.0,
        };
        let (at, corners, stroke) = ring_with(&theme);
        assert_eq!(at, rect.expand(2.0));
        assert_eq!(corners, CornerRadius::same(6));
        assert_eq!(stroke, Stroke::new(3.0, with_opacity(theme.ring, 1.0)));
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
