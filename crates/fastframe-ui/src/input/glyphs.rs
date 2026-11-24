//! Lucide icons the text inputs draw, painted on Lucide's 24-unit grid with
//! a 2-unit stroke and scaled to the square they are given, like
//! `crate::alert::icons`.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2};

fn at(rect: Rect, x: f32, y: f32) -> Pos2 {
    pos2(
        rect.left() + x / 24.0 * rect.width(),
        rect.top() + y / 24.0 * rect.height(),
    )
}

fn stroke(rect: Rect, color: Color32) -> Stroke {
    Stroke::new((rect.width() / 12.0).max(1.0), color)
}

fn line(painter: &Painter, rect: Rect, color: Color32, points: &[(f32, f32)]) {
    let points = points.iter().map(|&(x, y)| at(rect, x, y)).collect();
    painter.add(Shape::line(points, stroke(rect, color)));
}

/// Points along an arc of the circle at (`cx`, `cy`) with radius `r`, from
/// `from` to `to` radians, on the 24-unit grid.
fn arc(cx: f32, cy: f32, r: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
    const STEPS: usize = 12;
    (0..=STEPS)
        .map(|i| {
            let angle = from + (to - from) * i as f32 / STEPS as f32;
            (cx + r * angle.cos(), cy + r * angle.sin())
        })
        .collect()
}

/// Lucide's `search`: a magnifier.
pub(crate) fn search(painter: &Painter, rect: Rect, color: Color32) {
    painter.circle_stroke(
        at(rect, 11.0, 11.0),
        rect.width() * 7.0 / 24.0,
        stroke(rect, color),
    );
    line(painter, rect, color, &[(20.0, 20.0), (16.2, 16.2)]);
}

/// The almond outline of Lucide's `eye`.
fn eye_outline(painter: &Painter, rect: Rect, color: Color32) {
    // Two arcs meeting at the corners of the eye, (2, 12) and (22, 12).
    let r = 13.0;
    let half = (10.0_f32 / r).asin();
    let mut points = arc(
        12.0,
        12.0 + r * half.cos(),
        r,
        -std::f32::consts::FRAC_PI_2 - half,
        -std::f32::consts::FRAC_PI_2 + half,
    );
    points.extend(arc(
        12.0,
        12.0 - r * half.cos(),
        r,
        std::f32::consts::FRAC_PI_2 - half,
        std::f32::consts::FRAC_PI_2 + half,
    ));
    let points = points.iter().map(|&(x, y)| at(rect, x, y)).collect();
    painter.add(Shape::closed_line(points, stroke(rect, color)));
}

/// Lucide's `eye`: shown on a masked field, to reveal it.
pub(crate) fn eye(painter: &Painter, rect: Rect, color: Color32) {
    eye_outline(painter, rect, color);
    painter.circle_stroke(
        at(rect, 12.0, 12.0),
        rect.width() * 3.0 / 24.0,
        stroke(rect, color),
    );
}

/// Lucide's `eye-off`: shown on a revealed field, to mask it again.
pub(crate) fn eye_off(painter: &Painter, rect: Rect, color: Color32) {
    eye_outline(painter, rect, color);
    painter.circle_stroke(
        at(rect, 12.0, 12.0),
        rect.width() * 3.0 / 24.0,
        stroke(rect, color),
    );
    line(painter, rect, color, &[(2.0, 2.0), (22.0, 22.0)]);
}

/// Lucide's `minus`.
pub(crate) fn minus(painter: &Painter, rect: Rect, color: Color32) {
    line(painter, rect, color, &[(5.0, 12.0), (19.0, 12.0)]);
}

/// Lucide's `plus`.
pub(crate) fn plus(painter: &Painter, rect: Rect, color: Color32) {
    line(painter, rect, color, &[(5.0, 12.0), (19.0, 12.0)]);
    line(painter, rect, color, &[(12.0, 5.0), (12.0, 19.0)]);
}

/// Lucide's `copy`: two overlapping rounded squares.
pub(crate) fn copy(painter: &Painter, rect: Rect, color: Color32) {
    let front = Rect::from_min_max(at(rect, 8.0, 8.0), at(rect, 22.0, 22.0));
    painter.rect_stroke(
        front,
        rect.width() * 2.0 / 24.0,
        stroke(rect, color),
        egui::StrokeKind::Middle,
    );
    // The back square shows only on its top and left.
    line(
        painter,
        rect,
        color,
        &[
            (4.0, 16.0),
            (2.0, 14.0),
            (2.0, 4.0),
            (4.0, 2.0),
            (14.0, 2.0),
            (16.0, 4.0),
        ],
    );
}

/// Lucide's `asterisk`: a masked character in a code cell.
pub(crate) fn asterisk(painter: &Painter, rect: Rect, color: Color32) {
    line(painter, rect, color, &[(12.0, 6.0), (12.0, 18.0)]);
    line(painter, rect, color, &[(17.2, 9.0), (6.8, 15.0)]);
    line(painter, rect, color, &[(6.8, 9.0), (17.2, 15.0)]);
}
