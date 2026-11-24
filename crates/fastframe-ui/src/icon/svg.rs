//! A small reader for the SVG that Lucide's icons use: `path` (every
//! command, absolute and relative), `circle`, `ellipse`, `rect` with
//! rounded corners, `line`, `polyline` and `polygon`, all stroked on a
//! 24-unit grid. Curves are flattened into polylines once, in grid units.

use std::f32::consts::{PI, TAU};

use egui::{Pos2, Vec2, pos2, vec2};

/// How far a flattened curve may stray from the true curve, in grid units.
/// A 24-unit icon drawn at 48 points strays at most a tenth of a point.
const TOLERANCE: f32 = 0.05;

/// One stroked run of points, in grid units.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Polyline {
    pub(crate) points: Vec<Pos2>,
    pub(crate) closed: bool,
}

/// Why an icon's source could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ParseError {
    /// An element this reader does not draw.
    Element(String),
    /// A missing or malformed attribute on an element.
    Attribute(&'static str),
    /// Path data that is not well formed, with the byte offset.
    PathData(usize),
}

/// Reads every drawable element of `svg` into polylines.
pub(crate) fn parse(svg: &str) -> Result<Vec<Polyline>, ParseError> {
    let mut out = Vec::new();
    for element in elements(svg) {
        let (name, attrs) = element;
        let get = |key: &'static str| -> Result<f32, ParseError> {
            attr(&attrs, key)
                .and_then(|value| value.trim().parse::<f32>().ok())
                .ok_or(ParseError::Attribute(key))
        };
        let opt = |key: &'static str| -> Option<f32> {
            attr(&attrs, key).and_then(|value| value.trim().parse::<f32>().ok())
        };
        match name {
            "svg" | "g" | "title" | "desc" => {}
            "path" => {
                let data = attr(&attrs, "d").ok_or(ParseError::Attribute("d"))?;
                out.extend(path(data)?);
            }
            "circle" => {
                let r = get("r")?;
                out.push(ellipse(pos2(get("cx")?, get("cy")?), vec2(r, r)));
            }
            "ellipse" => {
                out.push(ellipse(
                    pos2(get("cx")?, get("cy")?),
                    vec2(get("rx")?, get("ry")?),
                ));
            }
            "rect" => {
                let (x, y) = (opt("x").unwrap_or(0.0), opt("y").unwrap_or(0.0));
                let (w, h) = (get("width")?, get("height")?);
                let (rx, ry) = match (opt("rx"), opt("ry")) {
                    (Some(rx), Some(ry)) => (rx, ry),
                    (Some(r), None) | (None, Some(r)) => (r, r),
                    (None, None) => (0.0, 0.0),
                };
                out.push(rect(pos2(x, y), vec2(w, h), vec2(rx, ry)));
            }
            "line" => out.push(Polyline {
                points: vec![
                    pos2(opt("x1").unwrap_or(0.0), opt("y1").unwrap_or(0.0)),
                    pos2(opt("x2").unwrap_or(0.0), opt("y2").unwrap_or(0.0)),
                ],
                closed: false,
            }),
            "polyline" | "polygon" => {
                let data = attr(&attrs, "points").ok_or(ParseError::Attribute("points"))?;
                let mut numbers = Numbers::new(data);
                let mut points = Vec::new();
                while numbers.more() {
                    let x = numbers.number()?;
                    let y = numbers.number()?;
                    points.push(pos2(x, y));
                }
                out.push(Polyline {
                    points,
                    closed: name == "polygon",
                });
            }
            other => return Err(ParseError::Element(other.to_owned())),
        }
    }
    Ok(out)
}

/// The elements of `svg` in order: each tag's name and its attributes.
fn elements(svg: &str) -> Vec<(&str, Vec<(&str, &str)>)> {
    let mut out = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find('<') {
        rest = &rest[start + 1..];
        if rest.starts_with('/') || rest.starts_with('!') || rest.starts_with('?') {
            continue;
        }
        let end = rest.find('>').unwrap_or(rest.len());
        let tag = &rest[..end];
        let name_end = tag
            .find(|c: char| c.is_whitespace() || c == '/')
            .unwrap_or(tag.len());
        let name = &tag[..name_end];
        let mut attrs = Vec::new();
        let mut body = &tag[name_end..];
        while let Some(eq) = body.find('=') {
            let key = body[..eq].trim().trim_start_matches('/').trim();
            let after = body[eq + 1..].trim_start();
            let Some(quote) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
                break;
            };
            let value_rest = &after[1..];
            let Some(close) = value_rest.find(quote) else {
                break;
            };
            attrs.push((key, &value_rest[..close]));
            body = &value_rest[close + 1..];
        }
        out.push((name, attrs));
        rest = &rest[end..];
    }
    out
}

fn attr<'a>(attrs: &[(&str, &'a str)], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, value)| *value)
}

/// Reads numbers and arc flags out of path data.
struct Numbers<'a> {
    text: &'a [u8],
    at: usize,
}

impl<'a> Numbers<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text: text.as_bytes(),
            at: 0,
        }
    }

    fn skip_separators(&mut self) {
        while self
            .text
            .get(self.at)
            .is_some_and(|c| c.is_ascii_whitespace() || *c == b',')
        {
            self.at += 1;
        }
    }

    /// Whether a number comes next, rather than a command or the end.
    fn more(&mut self) -> bool {
        self.skip_separators();
        self.text
            .get(self.at)
            .is_some_and(|c| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.'))
    }

    /// The next command letter, if one comes next.
    fn command(&mut self) -> Option<u8> {
        self.skip_separators();
        let c = *self.text.get(self.at)?;
        if c.is_ascii_alphabetic() && c != b'e' && c != b'E' {
            self.at += 1;
            Some(c)
        } else {
            None
        }
    }

    fn number(&mut self) -> Result<f32, ParseError> {
        self.skip_separators();
        let start = self.at;
        let text = self.text;
        let mut i = start;
        if matches!(text.get(i), Some(b'-' | b'+')) {
            i += 1;
        }
        let mut digits = false;
        while text.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
            digits = true;
        }
        if text.get(i) == Some(&b'.') {
            i += 1;
            while text.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
                digits = true;
            }
        }
        if digits && matches!(text.get(i), Some(b'e' | b'E')) {
            let mut j = i + 1;
            if matches!(text.get(j), Some(b'-' | b'+')) {
                j += 1;
            }
            if text.get(j).is_some_and(u8::is_ascii_digit) {
                while text.get(j).is_some_and(u8::is_ascii_digit) {
                    j += 1;
                }
                i = j;
            }
        }
        if !digits {
            return Err(ParseError::PathData(start));
        }
        self.at = i;
        std::str::from_utf8(&text[start..i])
            .ok()
            .and_then(|s| s.parse().ok())
            .ok_or(ParseError::PathData(start))
    }

    /// An arc flag: a single `0` or `1`, which may run into what follows.
    fn flag(&mut self) -> Result<bool, ParseError> {
        self.skip_separators();
        match self.text.get(self.at) {
            Some(b'0') => {
                self.at += 1;
                Ok(false)
            }
            Some(b'1') => {
                self.at += 1;
                Ok(true)
            }
            _ => Err(ParseError::PathData(self.at)),
        }
    }

    fn point(&mut self) -> Result<Vec2, ParseError> {
        Ok(vec2(self.number()?, self.number()?))
    }
}

/// Reads path data into polylines.
pub(crate) fn path(data: &str) -> Result<Vec<Polyline>, ParseError> {
    let mut numbers = Numbers::new(data);
    let mut out: Vec<Polyline> = Vec::new();
    let mut current: Vec<Pos2> = Vec::new();
    let mut pen = Pos2::ZERO;
    let mut start = Pos2::ZERO;
    // The last control point, for the smooth curve commands to reflect.
    let mut last_cubic: Option<Pos2> = None;
    let mut last_quad: Option<Pos2> = None;
    let mut command: Option<u8> = None;

    let finish = |current: &mut Vec<Pos2>, out: &mut Vec<Polyline>, closed: bool| {
        if current.len() > 1 || (current.len() == 1 && !closed) {
            out.push(Polyline {
                points: std::mem::take(current),
                closed,
            });
        } else {
            current.clear();
        }
    };

    loop {
        if let Some(next) = numbers.command() {
            command = Some(next);
        } else if !numbers.more() {
            if numbers.at < numbers.text.len() {
                return Err(ParseError::PathData(numbers.at));
            }
            break;
        }
        let Some(cmd) = command else {
            return Err(ParseError::PathData(numbers.at));
        };
        let relative = cmd.is_ascii_lowercase();
        let base = if relative { pen.to_vec2() } else { Vec2::ZERO };
        let mut cubic = None;
        let mut quad = None;
        match cmd.to_ascii_uppercase() {
            b'M' => {
                finish(&mut current, &mut out, false);
                pen = (base + numbers.point()?).to_pos2();
                start = pen;
                current.push(pen);
                // Further pairs are line-tos.
                command = Some(if relative { b'l' } else { b'L' });
            }
            b'Z' => {
                finish(&mut current, &mut out, true);
                pen = start;
                command = None;
            }
            b'L' => {
                begin(&mut current, pen);
                pen = (base + numbers.point()?).to_pos2();
                current.push(pen);
            }
            b'H' => {
                begin(&mut current, pen);
                let x = numbers.number()? + base.x;
                pen = pos2(x, pen.y);
                current.push(pen);
            }
            b'V' => {
                begin(&mut current, pen);
                let y = numbers.number()? + base.y;
                pen = pos2(pen.x, y);
                current.push(pen);
            }
            b'C' | b'S' => {
                begin(&mut current, pen);
                let c1 = if cmd.eq_ignore_ascii_case(&b'C') {
                    (base + numbers.point()?).to_pos2()
                } else {
                    last_cubic.map_or(pen, |c| pen + (pen - c))
                };
                let c2 = (base + numbers.point()?).to_pos2();
                let end = (base + numbers.point()?).to_pos2();
                flatten_cubic(&mut current, pen, c1, c2, end);
                pen = end;
                cubic = Some(c2);
            }
            b'Q' | b'T' => {
                begin(&mut current, pen);
                let c = if cmd.eq_ignore_ascii_case(&b'Q') {
                    (base + numbers.point()?).to_pos2()
                } else {
                    last_quad.map_or(pen, |c| pen + (pen - c))
                };
                let end = (base + numbers.point()?).to_pos2();
                // A quadratic is a cubic with its controls two thirds along.
                let c1 = pen + (c - pen) * (2.0 / 3.0);
                let c2 = end + (c - end) * (2.0 / 3.0);
                flatten_cubic(&mut current, pen, c1, c2, end);
                pen = end;
                quad = Some(c);
            }
            b'A' => {
                begin(&mut current, pen);
                let radii = vec2(numbers.number()?, numbers.number()?);
                let rotation = numbers.number()?;
                let large = numbers.flag()?;
                let sweep = numbers.flag()?;
                let end = (base + numbers.point()?).to_pos2();
                flatten_arc(&mut current, pen, radii, rotation, large, sweep, end);
                pen = end;
            }
            _ => return Err(ParseError::PathData(numbers.at.saturating_sub(1))),
        }
        last_cubic = cubic;
        last_quad = quad;
    }
    finish(&mut current, &mut out, false);
    Ok(out)
}

/// Starts a run at `pen` after a close path, which leaves none open.
fn begin(current: &mut Vec<Pos2>, pen: Pos2) {
    if current.is_empty() {
        current.push(pen);
    }
}

fn flatten_cubic(out: &mut Vec<Pos2>, p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2) {
    // The control polygon's length bounds the curve's, and the second
    // differences bound how far a chord strays.
    let dd = ((p0 - p1 * 2.0 + p2.to_vec2()).length()).max((p1 - p2 * 2.0 + p3.to_vec2()).length());
    let steps = ((0.75 * dd / TOLERANCE).sqrt().ceil() as usize).clamp(1, 64);
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let point = p0.to_vec2() * (u * u * u)
            + p1.to_vec2() * (3.0 * u * u * t)
            + p2.to_vec2() * (3.0 * u * t * t)
            + p3.to_vec2() * (t * t * t);
        out.push(point.to_pos2());
    }
}

/// Steps for an arc of `sweep` radians on a circle of `radius`.
fn arc_steps(radius: f32, sweep: f32) -> usize {
    // A chord of angle `a` strays r * (1 - cos(a / 2)) from the circle.
    let max_angle = if radius > TOLERANCE {
        2.0 * (1.0 - TOLERANCE / radius).acos()
    } else {
        PI
    };
    ((sweep.abs() / max_angle).ceil() as usize).clamp(1, 128)
}

/// SVG's endpoint arc, converted to its centre (the SVG spec's F.6.5).
fn flatten_arc(
    out: &mut Vec<Pos2>,
    from: Pos2,
    radii: Vec2,
    rotation: f32,
    large: bool,
    sweep: bool,
    to: Pos2,
) {
    let (mut rx, mut ry) = (radii.x.abs(), radii.y.abs());
    if from == to {
        return;
    }
    if rx == 0.0 || ry == 0.0 {
        out.push(to);
        return;
    }
    let (sin, cos) = rotation.to_radians().sin_cos();
    let half = (from - to) / 2.0;
    let x1 = cos * half.x + sin * half.y;
    let y1 = -sin * half.x + cos * half.y;
    let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lambda > 1.0 {
        let scale = lambda.sqrt();
        rx *= scale;
        ry *= scale;
    }
    let numerator = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let denominator = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut coefficient = (numerator / denominator).max(0.0).sqrt();
    if large == sweep {
        coefficient = -coefficient;
    }
    let cxp = coefficient * rx * y1 / ry;
    let cyp = -coefficient * ry * x1 / rx;
    let mid = (from.to_vec2() + to.to_vec2()) / 2.0;
    let center = vec2(cos * cxp - sin * cyp, sin * cxp + cos * cyp) + mid;
    let angle = |u: Vec2, v: Vec2| (u.x * v.y - u.y * v.x).atan2(u.dot(v));
    let u = vec2((x1 - cxp) / rx, (y1 - cyp) / ry);
    let v = vec2((-x1 - cxp) / rx, (-y1 - cyp) / ry);
    let theta = angle(Vec2::X, u);
    let mut delta = angle(u, v);
    if !sweep && delta > 0.0 {
        delta -= TAU;
    } else if sweep && delta < 0.0 {
        delta += TAU;
    }
    let steps = arc_steps(rx.max(ry), delta);
    for i in 1..steps {
        let t = theta + delta * i as f32 / steps as f32;
        let (s, c) = t.sin_cos();
        out.push(
            (center + vec2(rx * c * cos - ry * s * sin, rx * c * sin + ry * s * cos)).to_pos2(),
        );
    }
    // End exactly where the path says, so joins meet.
    out.push(to);
}

fn ellipse(center: Pos2, radii: Vec2) -> Polyline {
    let steps = arc_steps(radii.x.max(radii.y), TAU).max(8);
    let points = (0..steps)
        .map(|i| {
            let (s, c) = (TAU * i as f32 / steps as f32).sin_cos();
            center + vec2(radii.x * c, radii.y * s)
        })
        .collect();
    Polyline {
        points,
        closed: true,
    }
}

fn rect(min: Pos2, size: Vec2, radii: Vec2) -> Polyline {
    let rx = radii.x.clamp(0.0, size.x / 2.0);
    let ry = radii.y.clamp(0.0, size.y / 2.0);
    let max = min + size;
    if rx == 0.0 || ry == 0.0 {
        return Polyline {
            points: vec![min, pos2(max.x, min.y), max, pos2(min.x, max.y)],
            closed: true,
        };
    }
    let steps = arc_steps(rx.max(ry), PI / 2.0).max(2);
    let mut points = Vec::new();
    // Corners clockwise from the top right, each a quarter turn.
    let corners = [
        (pos2(max.x - rx, min.y + ry), -PI / 2.0),
        (pos2(max.x - rx, max.y - ry), 0.0),
        (pos2(min.x + rx, max.y - ry), PI / 2.0),
        (pos2(min.x + rx, min.y + ry), PI),
    ];
    for (center, start) in corners {
        for i in 0..=steps {
            let (s, c) = (start + PI / 2.0 * i as f32 / steps as f32).sin_cos();
            points.push(center + vec2(rx * c, ry * s));
        }
    }
    Polyline {
        points,
        closed: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Pos2, b: Pos2) -> bool {
        (a - b).length() < 1e-3
    }

    #[test]
    fn relative_moves_and_implicit_lines() {
        let lines = path("m6 9 6 6 6-6").expect("path data parses");
        assert_eq!(lines.len(), 1);
        assert_eq!(
            lines[0].points,
            vec![pos2(6.0, 9.0), pos2(12.0, 15.0), pos2(18.0, 9.0)]
        );
        assert!(!lines[0].closed);
    }

    #[test]
    fn horizontal_vertical_and_close() {
        let lines = path("M3 3h18V21H3z").expect("path data parses");
        assert_eq!(lines.len(), 1);
        assert!(lines[0].closed);
        assert_eq!(
            lines[0].points,
            vec![
                pos2(3.0, 3.0),
                pos2(21.0, 3.0),
                pos2(21.0, 21.0),
                pos2(3.0, 21.0)
            ]
        );
    }

    #[test]
    fn numbers_run_together() {
        // ".53.53" is two numbers, "1-2" two more, and "2e1" twenty.
        let lines = path("M0 0l.53.53 1-2L2e1 0").expect("path data parses");
        let points = &lines[0].points;
        assert!(close(points[1], pos2(0.53, 0.53)));
        assert!(close(points[2], pos2(1.53, -1.47)));
        assert!(close(points[3], pos2(20.0, 0.0)));
    }

    #[test]
    fn arc_flags_may_touch_the_next_number() {
        let packed = path("M2 12a10 10 0 0120 0").expect("path data parses");
        let spaced = path("M2 12a10 10 0 0 1 20 0").expect("path data parses");
        assert_eq!(packed, spaced);
    }

    #[test]
    fn an_arc_ends_on_its_endpoint_and_bulges_the_right_way() {
        let lines = path("M2 12A10 10 0 0 1 22 12").expect("path data parses");
        let points = &lines[0].points;
        assert!(close(*points.last().expect("a point"), pos2(22.0, 12.0)));
        // Sweeping clockwise from the left goes over the top.
        let top = points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        assert!((top - 2.0).abs() < 0.05, "top {top}");
        for p in points {
            assert!(((*p - pos2(12.0, 12.0)).length() - 10.0).abs() < 0.01);
        }
    }

    #[test]
    fn a_too_small_arc_radius_grows_to_fit() {
        let lines = path("M0 0A1 1 0 0 0 10 0").expect("path data parses");
        let points = &lines[0].points;
        assert!(close(*points.last().expect("a point"), pos2(10.0, 0.0)));
        for p in points {
            assert!(((*p - pos2(5.0, 0.0)).length() - 5.0).abs() < 0.01);
        }
    }

    #[test]
    fn curves_end_on_their_endpoints() {
        let lines =
            path("M0 0C0 10 10 10 10 0S20 -10 20 0Q25 5 30 0T40 0").expect("path data parses");
        let points = &lines[0].points;
        assert!(points.len() > 8);
        assert!(points.iter().any(|p| close(*p, pos2(10.0, 0.0))));
        assert!(points.iter().any(|p| close(*p, pos2(20.0, 0.0))));
        assert!(points.iter().any(|p| close(*p, pos2(30.0, 0.0))));
        assert!(close(*points.last().expect("a point"), pos2(40.0, 0.0)));
        // The smooth cubic reflects (10, 10) through (10, 0), dipping below.
        assert!(
            points
                .iter()
                .any(|p| p.x > 10.0 && p.x < 20.0 && p.y < -1.0)
        );
    }

    #[test]
    fn a_new_move_starts_a_new_polyline() {
        let lines = path("M8 2v3M16 2v3").expect("path data parses");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1].points, vec![pos2(16.0, 2.0), pos2(16.0, 5.0)]);
    }

    #[test]
    fn bad_data_is_an_error() {
        assert!(path("M0 0 L").is_err());
        assert!(path("M0 0 A1 1 0 2 1 3 3").is_err());
        assert!(path("10 10").is_err());
        assert!(path("M0 0 X3").is_err());
    }

    #[test]
    fn shapes_and_unknown_elements() {
        let shapes = parse(
            r#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" />
            <rect x="3" y="3" width="18" height="18" rx="2" />
            <line x1="1" y1="2" x2="3" y2="4"/><polyline points="1 2, 3 4 5 6" /></svg>"#,
        )
        .expect("parses");
        assert_eq!(shapes.len(), 4);
        assert!(shapes[0].closed);
        for p in &shapes[0].points {
            assert!(((*p - pos2(12.0, 12.0)).length() - 10.0).abs() < 1e-3);
        }
        for p in &shapes[1].points {
            assert!(p.x >= 3.0 - 1e-3 && p.x <= 21.0 + 1e-3);
        }
        assert_eq!(shapes[2].points, vec![pos2(1.0, 2.0), pos2(3.0, 4.0)]);
        assert_eq!(shapes[3].points.len(), 3);
        assert_eq!(
            parse("<text x=\"1\">a</text>"),
            Err(ParseError::Element("text".to_owned()))
        );
        assert_eq!(
            parse("<circle cx=\"1\" />"),
            Err(ParseError::Attribute("r"))
        );
    }
}
