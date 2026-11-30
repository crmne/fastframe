//! Bubble outlines with tails, as ZapFast draws them: a WhatsApp-style
//! corner tail at the top, and Apple's Messages balloon with its tail curled
//! out of the bottom corner. Both are filled as one anti-aliased mesh, so no
//! seam opens between the tail and the body at any scale.

use egui::{Color32, Rect, Vec2, pos2, vec2};

/// The side a bubble's tail points to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// Out of the left side: a message received, left to right.
    Left,
    /// Out of the right side: a message sent, left to right.
    Right,
}

/// How far the top tail reaches out from its side (ZapFast's 8 points).
pub(super) const TOP_TAIL_WIDTH: f32 = 8.0;
/// How far down the side the top tail reaches (ZapFast's 11 points).
const TOP_TAIL_HEIGHT: f32 = 11.0;

/// The text size Messages lays its balloons out for on the Mac (ChatKit's
/// 13-point balloon font). A balloon around other text scales by its size
/// over this one, keeping Apple's proportions: the `scale` of
/// [`messages_balloon`] is the text size over this.
pub const MESSAGES_TEXT_SIZE: f32 = 13.0;

/// The room Messages keeps beside every balloon for its tail, tailless ones
/// too, so a run's bodies line up: its images are 43 points wide, a 38-point
/// body and 5 points for the tail.
pub(super) const MESSAGES_TAIL_ROOM: f32 = 5.0;

/// The outline of a rounded rectangle, clockwise on screen, its corners
/// (top left, top right, bottom right, bottom left) flattened to chords
/// about two points long. With `tail`, the top corner on that side is square
/// and a tail reaches [`TOP_TAIL_WIDTH`] out of it, its underside running
/// back to the side [`TOP_TAIL_HEIGHT`] down, as WhatsApp draws the first
/// bubble of a run.
pub(super) fn top_tail_outline(rect: Rect, radii: [f32; 4], tail: Option<Side>) -> Vec<egui::Pos2> {
    let limit = rect.width().min(rect.height()) / 2.0;
    let mut radii = radii.map(|radius| radius.clamp(0.0, limit));
    match tail {
        Some(Side::Left) => radii[0] = 0.0,
        Some(Side::Right) => radii[1] = 0.0,
        None => {}
    }
    let (left, top, right, bottom) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let reach = TOP_TAIL_HEIGHT.min(rect.height() - radii[3].max(radii[2]));
    let mut points = Vec::new();
    // Each corner: its centre and the angle its arc starts at, sweeping a
    // quarter turn clockwise on screen.
    let corners = [
        (
            pos2(left + radii[0], top + radii[0]),
            radii[0],
            std::f32::consts::PI,
        ),
        (
            pos2(right - radii[1], top + radii[1]),
            radii[1],
            -std::f32::consts::FRAC_PI_2,
        ),
        (pos2(right - radii[2], bottom - radii[2]), radii[2], 0.0),
        (
            pos2(left + radii[3], bottom - radii[3]),
            radii[3],
            std::f32::consts::FRAC_PI_2,
        ),
    ];
    for (index, (centre, radius, start)) in corners.into_iter().enumerate() {
        if index == 0 && tail == Some(Side::Left) {
            points.push(pos2(left, top + reach));
            points.push(pos2(left - TOP_TAIL_WIDTH, top));
            continue;
        }
        if index == 1 && tail == Some(Side::Right) {
            points.push(pos2(right + TOP_TAIL_WIDTH, top));
            points.push(pos2(right, top + reach));
            continue;
        }
        if radius <= 0.0 {
            points.push(centre);
            continue;
        }
        let steps = ((radius * std::f32::consts::FRAC_PI_2 / 2.0).ceil() as usize).clamp(2, 16);
        points.extend((0..=steps).map(|step| {
            let angle = start + std::f32::consts::FRAC_PI_2 * step as f32 / steps as f32;
            centre + vec2(angle.cos(), angle.sin()) * radius
        }));
    }
    points.dedup_by(|b, a| a.distance(*b) < 1e-4);
    if points.len() > 1 && points[0].distance(points[points.len() - 1]) < 1e-4 {
        points.pop();
    }
    points
}

pub(super) mod balloon {
    /// One step of an outline: a straight line or a cubic Bézier curve to a
    /// point, its control points before it.
    #[derive(Clone, Copy, Debug)]
    pub(super) enum Step {
        Line([f32; 2]),
        Cubic([f32; 2], [f32; 2], [f32; 2]),
    }

    /// A single line's corner radius (`mac-bubble.pdf`: `0 13.5 m` to
    /// `13.5 27`).
    pub(super) const PILL_RADIUS: f32 = 13.5;
    /// How far a multi-line balloon's continuous corner reaches along each
    /// edge (`mac-bubble-multiline.pdf`: `14 0` to `0 14`).
    pub(super) const CORNER: f32 = 14.0;
    /// Where a circular corner's control points sit, as a share of its
    /// radius from the corner: Apple's own `6.044156` of `13.5`.
    pub(super) const ARC_HANDLE: f32 = 6.044_156 / 13.5;
    /// A continuous corner from the point [`CORNER`] along one edge to the
    /// point as far along the other, `[along the first, along the second]`
    /// from the corner itself. Three cubics, symmetric about the diagonal.
    pub(super) const CONTINUOUS: [Step; 3] = [
        Step::Cubic(
            [11.29805, 0.0],
            [8.841_847, 0.654_906_2],
            [6.767_773, 1.828_331],
        ),
        Step::Cubic(
            [4.693_699, 3.001_756],
            [3.001_756, 4.693_699],
            [1.828_331, 6.767_773],
        ),
        Step::Cubic([0.654_906_2, 8.841_847], [0.0, 11.29805], [0.0, 14.0]),
    ];
    /// How high above the bottom edge the side leaves its straight line and
    /// curls into the tail.
    pub(super) const TAIL_RISE: f32 = 7.5;
    /// The tail, from [`TAIL_RISE`] up the side to its tip and back along
    /// its underside to the bottom edge, 2 points out: identical in the
    /// single- and multi-line images. The 0.9314 line is Apple's.
    pub(super) const TAIL: [Step; 5] = [
        Step::Cubic([0.0, 6.097_317], [0.27846, 4.847_764], [0.79683, 3.789_906]),
        Step::Line([0.9314, 3.529_458]),
        Step::Cubic(
            [1.53598, 2.418_347],
            [2.41835, 1.535_982],
            [3.52946, 0.931_395_6],
        ),
        Step::Cubic(
            [3.92285, 0.717_337_5],
            [4.34493, 0.538_100_6],
            [TIP[0], TIP[1]],
        ),
        Step::Cubic([3.9079, 0.138_131_4], [2.97008, 0.0], [2.0, 0.0]),
    ];
    /// The tail's tip: how far past the body's side it reaches, and how
    /// high above the bottom edge.
    pub(super) const TIP: [f32; 2] = [4.7935, 0.395_861_1];
    /// Under a single line's tail, the notch back up into the body and its
    /// rounded corner down to the bottom edge, [`PILL_RADIUS`] in.
    pub(super) const PILL_NOTCH: [Step; 2] = [
        Step::Cubic(
            [-0.76855, 0.0],
            [-3.27432, 1.125_069],
            [-5.08506, 2.942_948],
        ),
        Step::Cubic([-7.39191, 1.101_345], [-10.31734, 0.0], [-PILL_RADIUS, 0.0]),
    ];
    /// The same notch under several lines, which joins the continuous
    /// corner's last two curves, [`CORNER`] in.
    pub(super) const MULTILINE_NOTCH: [Step; 3] = [
        Step::Cubic(
            [-0.77363, 0.0],
            [-3.28353, 1.129_208],
            [-5.09503, 2.952_977],
        ),
        Step::Cubic(
            [-5.61882, 2.537_802],
            [-6.17784, 2.162_092],
            [-6.76777, 1.828_331],
        ),
        Step::Cubic([-8.84185, 0.654_906_2], [-11.29805, 0.0], [-CORNER, 0.0]),
    ];
    /// The body of the single-line image: 38 by 27 points.
    pub(super) const PILL_SIZE: [f32; 2] = [38.0, 27.0];
    /// The tallest balloon still drawn as a single line. Messages picks the
    /// image by its line count: one line of its 13 pt text is 29.3 points
    /// high with the 7 point insets above and below it
    /// (`CKUIBehaviorMac.textBalloonPillContentInsets`), two are 44.6; ZapFast
    /// splits the difference.
    pub(super) const SINGLE_LINE_MAX: f32 = 37.0;
}

/// The outline of a Messages balloon whose body fills `rect`, clockwise on
/// screen, flattened to chords about two points long: Apple's corners
/// (a single line's round ones up to 37 points times `scale` tall, the
/// continuous corners of several lines above that), and with `tail` its
/// curl out of the bottom corner on that side, reaching 4.8 points times
/// `scale` past it. All lengths are Apple's times `scale` (the text size
/// over [`MESSAGES_TEXT_SIZE`]), shrunk together for a balloon too small
/// for them, so the outline never crosses itself. Fill it with
/// [`fill_outline`].
///
/// ```
/// use fastframe_ui::paint::{self, Side};
///
/// let body = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(120.0, 30.0));
/// let scale = 14.5 / paint::MESSAGES_TEXT_SIZE;
/// let outline = paint::messages_balloon(body, Some(Side::Right), scale);
/// let mesh = paint::fill_outline(&outline, |_| egui::Color32::LIGHT_BLUE, 1.0);
/// # let _ = egui::Shape::mesh(mesh);
/// ```
pub fn messages_balloon(rect: Rect, tail: Option<Side>, scale: f32) -> Vec<egui::Pos2> {
    use balloon::Step;
    let multiline = rect.height() > balloon::SINGLE_LINE_MAX * scale;
    // A single line is at least the image's own height; anything smaller,
    // or narrower than two corners, takes all of Apple's lengths down
    // together.
    let fit = if multiline {
        2.0 * balloon::CORNER
    } else {
        balloon::PILL_SIZE[1]
    };
    let scale = scale
        .min(rect.height() / fit)
        .min(rect.width() / fit)
        .max(0.0);
    let (left, top, right, bottom) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let mut points = Vec::new();
    // A corner from the point `reach` along `first` from `corner` to the
    // point as far along `second`.
    let corner = |points: &mut Vec<egui::Pos2>, at: egui::Pos2, first: Vec2, second: Vec2| {
        let place = |[a, b]: [f32; 2]| at + first * (a * scale) + second * (b * scale);
        if multiline {
            let start = place([balloon::CORNER, 0.0]);
            trace(points, start, &balloon::CONTINUOUS, place);
        } else {
            let r = balloon::PILL_RADIUS;
            let h = r * balloon::ARC_HANDLE;
            let start = place([r, 0.0]);
            trace(
                points,
                start,
                &[Step::Cubic([h, 0.0], [0.0, h], [0.0, r])],
                place,
            );
        }
    };
    // Drawn with the tail on the right, then mirrored for the left.
    let side = tail.unwrap_or(Side::Right);
    // Top left, from the left side to the top edge, then top right.
    corner(&mut points, pos2(left, top), vec2(0.0, 1.0), vec2(1.0, 0.0));
    corner(
        &mut points,
        pos2(right, top),
        vec2(-1.0, 0.0),
        vec2(0.0, 1.0),
    );
    if tail.is_some() {
        // Down the side into the tail, and under it back to the bottom
        // edge. Apple's y runs up from the bottom edge.
        let place = |[x, y]: [f32; 2]| pos2(right + x * scale, bottom - y * scale);
        let start = place([0.0, balloon::TAIL_RISE]);
        points.push(start);
        trace(&mut points, start, &balloon::TAIL, place);
        let notch: &[Step] = if multiline {
            &balloon::MULTILINE_NOTCH
        } else {
            &balloon::PILL_NOTCH
        };
        trace(&mut points, place([2.0, 0.0]), notch, place);
    } else {
        corner(
            &mut points,
            pos2(right, bottom),
            vec2(0.0, -1.0),
            vec2(-1.0, 0.0),
        );
    }
    corner(
        &mut points,
        pos2(left, bottom),
        vec2(1.0, 0.0),
        vec2(0.0, -1.0),
    );
    // Straight edges join the corners; drop the points that repeat where
    // one curve ends and the next begins, the last one included.
    points.dedup_by(|b, a| a.distance(*b) < 1e-4);
    if points
        .last()
        .is_some_and(|last| last.distance(points[0]) < 1e-4)
    {
        points.pop();
    }
    if side == Side::Left {
        for point in &mut points {
            point.x = left + right - point.x;
        }
        // Clockwise either way.
        points.reverse();
    }
    points
}

/// Appends `steps` from `start`, placed by `place`, as points: each curve
/// cut into chords about two points long.
fn trace(
    points: &mut Vec<egui::Pos2>,
    start: egui::Pos2,
    steps: &[balloon::Step],
    place: impl Fn([f32; 2]) -> egui::Pos2,
) {
    let mut from = start;
    if points.last().is_none_or(|last| last.distance(start) > 1e-4) {
        points.push(start);
    }
    for step in steps {
        match *step {
            balloon::Step::Line(to) => {
                from = place(to);
                points.push(from);
            }
            balloon::Step::Cubic(b, c, d) => {
                let (b, c, d) = (place(b), place(c), place(d));
                let length = from.distance(b) + b.distance(c) + c.distance(d);
                let count = ((length / 2.0).ceil() as usize).clamp(1, 16);
                points.extend((1..=count).map(|i| {
                    let t = i as f32 / count as f32;
                    let u = 1.0 - t;
                    (from.to_vec2() * (u * u * u)
                        + b.to_vec2() * (3.0 * u * u * t)
                        + c.to_vec2() * (3.0 * u * t * t)
                        + d.to_vec2() * (t * t * t))
                        .to_pos2()
                }));
                from = d;
            }
        }
    }
}

/// Fills a simple polygon, convex or not, in the colour `color` gives each
/// point: triangulated by ear clipping, with a strip `feather` points wide
/// around it that fades to clear, as egui anti-aliases its own shapes. The
/// fill and its edge are one mesh, so no seam can open between them at any
/// scale. A colour that changes linearly over the polygon, such as a
/// vertical gradient, comes out exact, whatever the triangles. A feather
/// of one physical pixel (`1.0 / pixels_per_point`) matches egui's own
/// anti-aliasing. Fewer than three points give an empty mesh.
pub fn fill_outline(
    points: &[egui::Pos2],
    color: impl Fn(egui::Pos2) -> Color32,
    feather: f32,
) -> egui::Mesh {
    let count = points.len();
    let mut mesh = egui::Mesh::default();
    if count < 3 {
        return mesh;
    }
    let area: f32 = (0..count)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % count]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    // Positive on screen, where y grows down, for a clockwise outline.
    let winding = area.signum();
    for i in 0..count {
        let (previous, point, next) = (
            points[(i + count - 1) % count],
            points[i],
            points[(i + 1) % count],
        );
        let outward = |from: egui::Pos2, to: egui::Pos2| {
            let along = (to - from).normalized();
            vec2(along.y, -along.x) * winding
        };
        let (before, after) = (outward(previous, point), outward(point, next));
        let normal = (before + after).normalized();
        // Keep the strip's width along both edges at a corner.
        let scale = 1.0 / normal.dot(before).max(0.5);
        let offset = normal * (feather / 2.0) * scale;
        mesh.colored_vertex(point - offset, color(point));
        mesh.colored_vertex(point + offset, Color32::TRANSPARENT);
    }
    // The edge strip: inner vertices are even, their faded partners odd.
    for i in 0..count as u32 {
        let next = (i + 1) % count as u32;
        mesh.add_triangle(2 * i, 2 * next, 2 * next + 1);
        mesh.add_triangle(2 * i, 2 * next + 1, 2 * i + 1);
    }
    for [a, b, c] in ear_clip(points, winding) {
        mesh.add_triangle(2 * a, 2 * b, 2 * c);
    }
    mesh
}

/// Triangles covering a simple polygon whose vertices wind as `winding`
/// says, by clipping its ears one at a time.
fn ear_clip(points: &[egui::Pos2], winding: f32) -> Vec<[u32; 3]> {
    let cross =
        |a: egui::Pos2, b: egui::Pos2, c: egui::Pos2| (b - a).x * (c - b).y - (b - a).y * (c - b).x;
    let inside = |p: egui::Pos2, a: egui::Pos2, b: egui::Pos2, c: egui::Pos2| {
        let (d1, d2, d3) = (cross(a, b, p), cross(b, c, p), cross(c, a, p));
        d1 * winding > 0.0 && d2 * winding > 0.0 && d3 * winding > 0.0
    };
    let mut left: Vec<usize> = (0..points.len()).collect();
    let mut triangles = Vec::with_capacity(points.len().saturating_sub(2));
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (left[(i + n - 1) % n], left[i], left[(i + 1) % n]);
            cross(points[a], points[b], points[c]) * winding >= 0.0
                && !left
                    .iter()
                    .filter(|&&j| j != a && j != b && j != c)
                    .any(|&j| inside(points[j], points[a], points[b], points[c]))
        });
        // A polygon always has an ear; rounding could hide it, and a fan
        // then covers what is left rather than looping.
        let Some(i) = ear else {
            triangles.extend((1..n - 1).map(|k| [left[0], left[k], left[k + 1]].map(|v| v as u32)));
            return triangles;
        };
        let (a, b, c) = (left[(i + n - 1) % n], left[i], left[(i + 1) % n]);
        triangles.push([a, b, c].map(|v| v as u32));
        left.remove(i);
    }
    triangles.push([left[0], left[1], left[2]].map(|v| v as u32));
    triangles
}

#[cfg(test)]
mod tests {
    use super::*;

    fn twice_area(points: &[egui::Pos2]) -> f32 {
        let n = points.len();
        (0..n)
            .map(|i| {
                let (a, b) = (points[i], points[(i + 1) % n]);
                a.x * b.y - b.x * a.y
            })
            .sum()
    }

    fn assert_simple(outline: &[egui::Pos2], what: &str) {
        let crosses = |a: egui::Pos2, b: egui::Pos2, c: egui::Pos2, d: egui::Pos2| {
            let turn = |p: egui::Pos2, q: egui::Pos2, r: egui::Pos2| {
                (q - p).x * (r - p).y - (q - p).y * (r - p).x
            };
            let (d1, d2) = (turn(a, b, c), turn(a, b, d));
            let (d3, d4) = (turn(c, d, a), turn(c, d, b));
            d1 * d2 < 0.0 && d3 * d4 < 0.0
        };
        let n = outline.len();
        assert!(n >= 4, "{what}: {n} points");
        assert!(twice_area(outline) > 0.0, "{what}: not clockwise");
        for i in 0..n {
            assert!(
                outline[i].distance(outline[(i + 1) % n]) > 1e-5,
                "{what}: a point repeats at {i}"
            );
            for j in i + 2..n {
                if (j + 1) % n == i {
                    continue;
                }
                assert!(
                    !crosses(
                        outline[i],
                        outline[(i + 1) % n],
                        outline[j],
                        outline[(j + 1) % n]
                    ),
                    "{what}: edges {i} and {j} cross"
                );
            }
        }
    }

    const SIZES: [Vec2; 5] = [
        vec2(10.0, 10.0),
        vec2(30.0, 20.0),
        vec2(36.0, 32.7),
        vec2(400.0, 32.7),
        vec2(420.0, 240.0),
    ];

    #[test]
    fn every_outline_is_simple_closed_and_clockwise() {
        for size in SIZES {
            let rect = Rect::from_min_size(pos2(12.5, 40.25), size);
            for tail in [None, Some(Side::Left), Some(Side::Right)] {
                assert_simple(
                    &messages_balloon(rect, tail, 14.0 / MESSAGES_TEXT_SIZE),
                    &format!("balloon {size:?} {tail:?}"),
                );
                assert_simple(
                    &top_tail_outline(rect, [15.0, 15.0, 4.0, 15.0], tail),
                    &format!("top tail {size:?} {tail:?}"),
                );
            }
        }
    }

    #[test]
    fn the_messages_tail_reaches_as_far_as_apples() {
        let scale = 14.0 / MESSAGES_TEXT_SIZE;
        let rect = Rect::from_min_size(pos2(100.0, 100.0), vec2(180.0, 30.0));
        let outline = messages_balloon(rect, Some(Side::Right), scale);
        let tip = outline
            .iter()
            .copied()
            .max_by(|a, b| a.x.total_cmp(&b.x))
            .expect("an outline has points");
        let expected = pos2(
            rect.right() + balloon::TIP[0] * scale,
            rect.bottom() - balloon::TIP[1] * scale,
        );
        assert!(tip.distance(expected) < 1e-3, "{tip:?} {expected:?}");
        const { assert!(balloon::TIP[0] < MESSAGES_TAIL_ROOM) };
        // Mirrored for the left, nothing past the other side.
        let left = messages_balloon(rect, Some(Side::Left), scale);
        let reach = left.iter().map(|p| p.x).fold(f32::MAX, f32::min);
        assert!((reach - (rect.left() - balloon::TIP[0] * scale)).abs() < 1e-3);
        assert!(left.iter().all(|p| p.x <= rect.right() + 1e-3));
    }

    /// ZapFast's scale: its 14.5-point message text over Messages' 13.
    const ZAPFAST_SCALE: f32 = 14.5 / MESSAGES_TEXT_SIZE;

    /// A one-line and a two-line balloon at `scale`, as Messages sizes them.
    fn balloons(scale: f32) -> [Rect; 2] {
        [29.3, 44.6]
            .map(|height| Rect::from_min_size(pos2(100.0, 100.0), vec2(180.0, height) * scale))
    }

    /// A single line has circular corners of 13.5 points; several lines
    /// Apple's continuous corner, which meets its edges 14 points from the
    /// corner and passes through the joins of its three curves (ZapFast's
    /// `messages_corners_are_apples`).
    #[test]
    fn the_messages_corners_are_apples_at_any_scale() {
        for scale in [1.0, ZAPFAST_SCALE, 2.0] {
            let [single, multiple] = balloons(scale);
            let radius = balloon::PILL_RADIUS * scale;
            let centre = single.left_top() + vec2(radius, radius);
            let corner: Vec<_> = messages_balloon(single, None, scale)
                .into_iter()
                .filter(|point| point.x <= centre.x && point.y <= centre.y)
                .collect();
            assert!(corner.len() > 4, "the corner is a curve");
            for point in &corner {
                // Apple's arc is a cubic, a few thousandths off the circle.
                assert!(
                    (point.distance(centre) - radius).abs() < 0.01 * scale,
                    "{point:?} is off the {radius} point corner"
                );
            }
            let outline = messages_balloon(multiple, None, scale);
            let reach = balloon::CORNER * scale;
            for expected in [
                multiple.left_top() + vec2(0.0, reach),
                multiple.left_top() + vec2(reach, 0.0),
                multiple.right_top() + vec2(-6.767_773, 1.828_331) * scale,
                multiple.right_top() + vec2(-1.828_331, 6.767_773) * scale,
                multiple.left_bottom() + vec2(6.767_773, -1.828_331) * scale,
            ] {
                assert!(
                    outline.iter().any(|point| point.distance(expected) < 1e-3),
                    "the continuous corner misses {expected:?} at {scale}"
                );
            }
            // A taller balloon of several lines keeps the same corners.
            let tall = Rect::from_min_size(multiple.min, vec2(multiple.width(), 300.0));
            assert!(
                messages_balloon(tall, Some(Side::Right), scale)
                    .iter()
                    .any(|point| point.distance(tall.right_top() + vec2(-reach, 0.0)) < 1e-3)
            );
            for rect in [single, multiple, tall] {
                for tail in [None, Some(Side::Left), Some(Side::Right)] {
                    assert_simple(
                        &messages_balloon(rect, tail, scale),
                        &format!("{rect:?} {tail:?} at {scale}"),
                    );
                }
            }
        }
    }

    /// The balloon grows with the text it holds: at twice the scale, a body
    /// twice the size has a tail reaching twice as far and four times the
    /// area (ZapFast's `messages_balloons_scale_with_text_size`).
    #[test]
    fn a_balloon_scales_with_its_text_size() {
        for (rect, tail) in balloons(1.0).into_iter().zip([Some(Side::Right), None]) {
            let small = messages_balloon(rect, tail, 1.0);
            let big = messages_balloon(Rect::from_min_size(rect.min, rect.size() * 2.0), tail, 2.0);
            let ratio = twice_area(&big) / twice_area(&small);
            assert!((ratio - 4.0).abs() < 0.02, "{ratio}");
            let reach = |outline: &[egui::Pos2]| {
                outline.iter().map(|p| p.x).fold(f32::MIN, f32::max) - rect.left()
            };
            assert!((reach(&big) - 2.0 * reach(&small)).abs() < 1e-3);
        }
    }

    #[test]
    fn the_top_tail_leaves_its_corner_square() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 40.0));
        let outline = top_tail_outline(rect, [10.0; 4], Some(Side::Left));
        assert!(outline.contains(&pos2(-TOP_TAIL_WIDTH, 0.0)));
        assert!(outline.contains(&pos2(0.0, TOP_TAIL_HEIGHT)));
        let right = top_tail_outline(rect, [10.0; 4], Some(Side::Right));
        assert!(right.contains(&pos2(100.0 + TOP_TAIL_WIDTH, 0.0)));
        // Without a tail the outline stays inside the rectangle.
        let plain = top_tail_outline(rect, [10.0; 4], None);
        assert!(plain.iter().all(|p| rect.expand(1e-3).contains(*p)));
    }

    #[test]
    fn a_filled_outline_is_one_mesh_with_a_feather() {
        let rect = Rect::from_min_size(pos2(100.0, 100.0), vec2(200.0, 34.0));
        let outline = messages_balloon(rect, Some(Side::Right), 1.0);
        let mesh = fill_outline(&outline, |_| Color32::RED, 1.0);
        assert_eq!(mesh.vertices.len(), outline.len() * 2);
        let triangles = ear_clip(&outline, 1.0);
        assert_eq!(triangles.len(), outline.len() - 2);
        for pair in mesh.vertices.chunks(2) {
            assert_eq!(pair[0].color, Color32::RED);
            assert_eq!(pair[1].color, Color32::TRANSPARENT);
        }
    }
}
