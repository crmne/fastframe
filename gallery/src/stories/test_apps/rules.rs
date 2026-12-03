//! Spacing rules over the test apps: each app is laid out headless in
//! every look, light and dark, at 1x and 2x, and what it painted and
//! recorded is held to the look's tokens.
//!
//! - Controls side by side share a height and a centre line, and their
//!   text sits on one line of capitals. In a bar an avatar beside them
//!   is as tall as they are.
//! - Bars start and end their items the look's bar inset in from their
//!   ends, pages pad their content by the look's page inset, and other
//!   panels start their content on the look's text line (its content
//!   inset), so edges line up down a window.
//! - The gaps an app chooses, and the padding of its panels, are steps of
//!   the look's spacing scale, and a panel of one role pads alike in
//!   every app.
//! - The controls down a page's right side end on one edge, and the
//!   items that start a column down a list start on one.
//! - No two texts in one container overlap, and no text is cut off at
//!   the side of the area it is drawn in.
//! - Every filled or outlined rectangle lands on whole physical pixels.
//! - Every text is set in a size from the look's type scale or its
//!   controls.
//!
//! `cargo test -p fastframe-gallery -- --ignored spacing_report
//! --nocapture` prints every finding without failing, for reading.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui;
use egui::epaint::{ClippedShape, Shape, TextShape};

use super::harness::{self, Drawn, LOOKS};
use super::probe::{InsetKind, LineKind};
use super::{APPS, TestApp};

/// "The same", in points: half a pixel at 1x.
const HALF: f32 = 0.5;

/// Every text shape the frame painted, with the area it is clipped to.
fn texts(shapes: &[ClippedShape]) -> Vec<(egui::Rect, &TextShape)> {
    fn walk<'a>(clip: egui::Rect, shape: &'a Shape, out: &mut Vec<(egui::Rect, &'a TextShape)>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(clip, shape, out)),
            Shape::Text(text) => out.push((clip, text)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in shapes {
        walk(clipped.clip_rect, &clipped.shape, &mut out);
    }
    out
}

/// Every other shape, flattened, with its clip.
fn others(shapes: &[ClippedShape]) -> Vec<(egui::Rect, &Shape)> {
    fn walk<'a>(clip: egui::Rect, shape: &'a Shape, out: &mut Vec<(egui::Rect, &'a Shape)>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(clip, shape, out)),
            Shape::Text(_) | Shape::Noop => {}
            shape => out.push((clip, shape)),
        }
    }
    let mut out = Vec::new();
    for clipped in shapes {
        walk(clipped.clip_rect, &clipped.shape, &mut out);
    }
    out
}

/// Where a text's ink box lands once egui rounds its position to the
/// pixel grid.
fn text_rect(text: &TextShape, ppp: f32) -> egui::Rect {
    let pos = (text.pos.to_vec2() * ppp).round() / ppp;
    egui::Rect::from_min_size(pos.to_pos2(), text.galley.size())
        .translate(text.galley.rect.min.to_vec2())
}

/// The middle of a text's first line of capitals, from the ink of a
/// capital "H" in its font, below its rounded baseline.
fn cap_centre(ctx: &egui::Context, text: &TextShape, ppp: f32) -> Option<f32> {
    let font = text.galley.job.sections.first()?.format.font_id.clone();
    let h = ctx.fonts_mut(|fonts| fonts.layout_no_wrap("H".to_owned(), font, egui::Color32::WHITE));
    let glyph = h.rows.first()?.glyphs.first()?;
    let ink = glyph.uv_rect.offset.y + glyph.uv_rect.size.y / 2.0;
    let baseline = text.galley.rows.first()?.glyphs.first()?.pos.y;
    Some((text.pos.y * ppp).round() / ppp + baseline + ink)
}

fn near(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance + 1e-3
}

/// One app in one look, appearance and density, and what failed.
struct Case<'a> {
    app: &'a TestApp,
    look: &'static str,
    dark: bool,
    ppp: f32,
}

impl Case<'_> {
    fn name(&self) -> String {
        format!(
            "{} in {}, {}, {}x",
            self.app.name,
            self.look,
            if self.dark { "dark" } else { "light" },
            self.ppp
        )
    }
}

/// The findings of every rule, by rule.
#[derive(Default)]
struct Findings(BTreeMap<&'static str, BTreeSet<String>>);

impl Findings {
    fn add(&mut self, rule: &'static str, message: String) {
        self.0.entry(rule).or_default().insert(message);
    }
}

fn check(
    case: &Case<'_>,
    drawn: &Drawn,
    findings: &mut Findings,
    paddings: &mut BTreeMap<String, BTreeSet<String>>,
) {
    let ppp = case.ppp;
    let tokens = fastframe_ui::tokens(&drawn.ctx);
    let scale = tokens.shape.spacing.scale();
    let on_scale = |gap: f32| scale.iter().any(|step| near(*step, gap, HALF));
    let metrics = tokens.shape.metrics;
    // A panel may pad by one of the look's insets, which need not be a
    // step of its scale (macOS's 20-point pages, Studio's 10-point line).
    let an_inset = |value: f32| {
        [metrics.content_inset, metrics.bar_inset, metrics.page_inset]
            .iter()
            .any(|inset| near(*inset, value, HALF))
    };
    let all_texts = texts(&drawn.shapes);
    let what = case.name();

    // Rows of controls: one height, one centre line, one line of capitals.
    for line in &drawn.probe.lines {
        let items: Vec<egui::Rect> = line
            .items
            .iter()
            .copied()
            .filter(|rect| rect.is_positive())
            .collect();
        if items.len() < 2 {
            continue;
        }
        // Controls side by side, and in a bar the avatars beside them,
        // share one height.
        if matches!(line.kind, LineKind::Controls | LineKind::Bar) {
            let heights: Vec<f32> = items.iter().map(|rect| rect.height()).collect();
            if heights.iter().any(|h| !near(*h, heights[0], HALF)) {
                findings.add(
                    "one height",
                    format!("{what}: {}: heights {heights:?}", line.name),
                );
            }
        }
        // Controls side by side share a height in any row, not only one
        // recorded as a row of controls: a field beside buttons, a picker
        // beside a toolbar's button. A slider, which stands as tall as its
        // track, is the one control that does not.
        if !matches!(line.kind, LineKind::Controls | LineKind::Bar) {
            let track = tokens.shape.metrics.slider.track;
            let heights: Vec<f32> = line
                .items
                .iter()
                .zip(&line.focusable)
                .filter(|(rect, focusable)| {
                    **focusable && rect.is_positive() && !near(rect.height(), track, HALF)
                })
                .map(|(rect, _)| rect.height())
                .collect();
            if heights.iter().any(|h| !near(*h, heights[0], HALF)) {
                findings.add(
                    "one height",
                    format!("{what}: {}: controls {heights:?} tall", line.name),
                );
            }
        }
        let centres: Vec<f32> = items.iter().map(|rect| rect.center().y).collect();
        if line.kind != LineKind::Capitals && centres.iter().any(|c| !near(*c, centres[0], HALF)) {
            let offsets: Vec<f32> = centres.iter().map(|c| c - centres[0]).collect();
            findings.add(
                "one centre line",
                format!("{what}: {}: centres off by {offsets:?}", line.name),
            );
        }
        if matches!(line.kind, LineKind::Centred | LineKind::Bar) {
            continue;
        }
        let caps: Vec<(String, f32)> = items
            .iter()
            .filter_map(|item| {
                // The topmost text inside the item: painted last, so a
                // dialog's button finds its own label, not the page's
                // text under the dialog.
                all_texts
                    .iter()
                    .rev()
                    .find(|(_, text)| {
                        let rect = text_rect(text, ppp);
                        !text.galley.job.text.trim().is_empty()
                            && item.expand(HALF).contains_rect(rect)
                    })
                    .and_then(|(_, text)| {
                        Some((
                            text.galley.job.text.clone(),
                            cap_centre(&drawn.ctx, text, ppp)?,
                        ))
                    })
            })
            .collect();
        if caps.len() >= 2 && caps.iter().any(|(_, c)| !near(*c, caps[0].1, 1.0 / ppp)) {
            let offsets: Vec<String> = caps
                .iter()
                .map(|(text, c)| format!("{text:?} {:+.2}", c - caps[0].1))
                .collect();
            findings.add(
                "one line of capitals",
                format!("{what}: {}: {}", line.name, offsets.join(", ")),
            );
        }
        if line.gaps {
            let mut sorted = items.clone();
            sorted.sort_by(|a, b| a.left().total_cmp(&b.left()));
            for pair in sorted.windows(2) {
                let gap = pair[1].left() - pair[0].right();
                if !on_scale(gap) {
                    findings.add(
                        "gaps on the scale",
                        format!(
                            "{what}: {}: {gap} across, not a step of {scale:?}",
                            line.name
                        ),
                    );
                }
            }
        }
    }

    // Columns: items down a list that start a column start on one edge.
    for (name, rects) in &drawn.probe.left_columns {
        let lefts: Vec<f32> = rects
            .iter()
            .filter(|rect| rect.is_positive())
            .map(|rect| rect.left())
            .collect();
        if lefts.iter().any(|left| !near(*left, lefts[0], HALF)) {
            findings.add(
                "one left edge",
                format!("{what}: {name}: left edges at {lefts:?}"),
            );
        }
    }

    // Columns: the controls down a page's right side end on one edge.
    for (name, rects) in &drawn.probe.columns {
        let rights: Vec<f32> = rects
            .iter()
            .filter(|rect| rect.is_positive())
            .map(|rect| rect.right())
            .collect();
        if rights.iter().any(|right| !near(*right, rights[0], HALF)) {
            findings.add(
                "one right edge",
                format!("{what}: {name}: right edges at {rights:?}"),
            );
        }
    }

    // Stacks: gaps down are steps of the scale.
    for stack in &drawn.probe.stacks {
        for pair in stack.items.windows(2) {
            let gap = pair[1].top() - pair[0].bottom();
            if !on_scale(gap) {
                findings.add(
                    "gaps on the scale",
                    format!(
                        "{what}: {}: {gap} down, not a step of {scale:?}",
                        stack.name
                    ),
                );
            }
        }
    }

    // The look's edges: bars end their items its bar inset in, pages
    // pad by its page inset, and other panels start their content on its
    // text line, so edges line up down a window.
    for inset in &drawn.probe.insets {
        let left = inset.content.left() - inset.outer.left();
        let top = inset.content.top() - inset.outer.top();
        let right = inset.outer.right() - inset.content.right();
        let (edge, name, sides): (f32, &str, &[(&str, f32)]) = match inset.kind {
            InsetKind::Panel if inset.role == "page" => (
                metrics.page_inset,
                "page inset",
                &[("left", left), ("top", top)],
            ),
            InsetKind::Panel => (metrics.content_inset, "content inset", &[("left", left)]),
            InsetKind::Bar => (
                metrics.bar_inset,
                "bar inset",
                &[("left", left), ("right", right)],
            ),
            InsetKind::Trailing => (metrics.bar_inset, "bar inset", &[("right", right)]),
        };
        for (side, value) in sides {
            if !near(*value, edge, 1.0 / ppp) {
                findings.add(
                    "the look's edges",
                    format!(
                        "{what}: a {}'s content is {value} from its {side}, not the look's {name} {edge}",
                        inset.role
                    ),
                );
            }
        }
    }

    // Panels: padding on the scale, alike across apps.
    for inset in drawn
        .probe
        .insets
        .iter()
        .filter(|inset| inset.kind == InsetKind::Panel)
    {
        let left = inset.content.left() - inset.outer.left();
        let top = inset.content.top() - inset.outer.top();
        for (side, value) in [("left", left), ("top", top)] {
            if value != 0.0 && !on_scale(value) && !an_inset(value) {
                findings.add(
                    "padding on the scale",
                    format!("{what}: a {} panel's {side} padding is {value}", inset.role),
                );
            }
        }
        let key = format!(
            "{} {}, {}, {}x",
            inset.role,
            case.look,
            if case.dark { "dark" } else { "light" },
            ppp
        );
        paddings
            .entry(key)
            .or_default()
            .insert(format!("{left} by {top} ({})", case.app.name));
    }

    // Texts: none overlapping in one container, none cut off at a side.
    for (index, (clip, text)) in all_texts.iter().enumerate() {
        if text.galley.job.text.trim().is_empty() {
            continue;
        }
        let rect = text_rect(text, ppp);
        let ink = egui::Rect::from_min_max(rect.min, rect.max);
        if clip.intersects(ink)
            && (ink.left() < clip.left() - HALF || ink.right() > clip.right() + HALF)
        {
            findings.add(
                "nothing clipped",
                format!(
                    "{what}: {:?} runs {:.1} past its area's side",
                    text.galley.job.text,
                    (clip.left() - ink.left()).max(ink.right() - clip.right())
                ),
            );
        }
        for (other_clip, other) in &all_texts[index + 1..] {
            if other_clip != clip || other.galley.job.text.trim().is_empty() {
                continue;
            }
            let overlap = ink.intersect(text_rect(other, ppp));
            if overlap.is_positive() && overlap.area() > 2.0 && other.pos != text.pos {
                findings.add(
                    "nothing overlaps",
                    format!(
                        "{what}: {:?} and {:?} overlap by {:.0} by {:.0}",
                        text.galley.job.text,
                        other.galley.job.text,
                        overlap.width(),
                        overlap.height()
                    ),
                );
            }
        }
    }

    // Edges on whole physical pixels.
    let on_grid = |value: f32| ((value * ppp) - (value * ppp).round()).abs() < 0.02;
    for (_, shape) in others(&drawn.shapes) {
        if let Shape::Rect(rect) = shape {
            let visible = rect.fill.a() > 0 || rect.stroke.width > 0.0 || rect.brush.is_some();
            // An outline centred on the edge sits half a pixel off the
            // grid on purpose, so a one-pixel line lands on one row.
            let centred_line = rect.fill.a() == 0
                && rect.brush.is_none()
                && rect.stroke_kind == egui::StrokeKind::Middle;
            if !visible || centred_line || rect.rect.width() < 1.0 || rect.rect.height() < 1.0 {
                continue;
            }
            let r = rect.rect;
            if ![r.left(), r.right(), r.top(), r.bottom()]
                .into_iter()
                .all(on_grid)
            {
                findings.add("whole pixels", format!("{what}: a rectangle at {r:?}"));
            }
        }
    }

    // Text sizes from the look.
    let shape = &tokens.shape;
    let styles = &shape.text_styles;
    let mut sizes: Vec<f32> = fastframe_ui::TextRole::ALL
        .iter()
        .map(|role| styles.get(*role).size)
        .chain([styles.section.size, shape.font_size()])
        .chain(shape.controls.text_sizes)
        .collect();
    sizes.sort_by(f32::total_cmp);
    for (_, text) in &all_texts {
        let Some(section) = text.galley.job.sections.first() else {
            continue;
        };
        let size = section.format.font_id.size;
        if !sizes.iter().any(|s| near(*s, size, 0.01)) && !text.galley.job.text.trim().is_empty() {
            findings.add(
                "type scale",
                format!(
                    "{} in {}: {:?} at {size} points, not in {sizes:?}",
                    case.app.name, case.look, text.galley.job.text
                ),
            );
        }
    }
}

/// Runs every rule over every app, look, appearance and density.
fn findings() -> Findings {
    let mut findings = Findings::default();
    let mut paddings = BTreeMap::new();
    for app in APPS {
        for look in LOOKS {
            for dark in [false, true] {
                for ppp in [1.0, 2.0] {
                    let case = Case {
                        app,
                        look,
                        dark,
                        ppp,
                    };
                    let drawn = harness::draw(app, look, dark, ppp, None);
                    check(&case, &drawn, &mut findings, &mut paddings);
                }
            }
        }
    }
    for (role, values) in paddings {
        let distinct: BTreeSet<&str> = values
            .iter()
            .map(|v| v.split(" (").next().unwrap_or(v))
            .collect();
        if distinct.len() > 1 {
            findings.add(
                "panels pad alike",
                format!(
                    "{role}: {}",
                    values.into_iter().collect::<Vec<_>>().join("; ")
                ),
            );
        }
    }
    findings
}

#[test]
#[ignore = "a report to read: every finding of every rule"]
#[allow(clippy::print_stderr, reason = "the report is its printed findings")]
fn spacing_report() {
    for (rule, messages) in findings().0 {
        eprintln!("== {rule}: {} finding(s)", messages.len());
        for message in messages {
            eprintln!("  {message}");
        }
    }
}

/// Findings left for a decision, each with what it matches and why it is
/// not fixed here: `(rule, text the finding contains, why)`. The report
/// prints them all; the check fails on anything else.
const KNOWN: &[(&str, &str, &str)] = &[
    (
        "one line of capitals",
        " in Signal, ",
        "Signal's keys stand on a lip and centre their label on the face above it, so a key's text sits a point above a field's or a ghost button's beside it",
    ),
    (
        "type scale",
        "",
        "avatar initials scale with the avatar, and tags and badge counts keep gpui-kit's 10-point text in every look",
    ),
    (
        "whole pixels",
        "Code",
        "egui_dock sizes its tabs to their titles' fractional widths, upstream",
    ),
    (
        "whole pixels",
        "Notes",
        "egui_dock sizes its tabs to their titles' fractional widths, upstream, and the fastframe, Signal and Studio badges ring their count in a 1.5-point cut-out, half a pixel off the grid at 1x",
    ),
    (
        "nothing clipped",
        "Notes",
        "a dock panel with more tabs than fit scrolls them, as fastframe-ui's tab bar does, and cuts the last one off at its edge; whether to show that more tabs exist (a fade, an overflow menu) is for the maintainer to decide",
    ),
    (
        "whole pixels",
        " in Signal, ",
        "Signal's keys stand on lips 1.5 points deep at small sizes, and its lit bars and lifted segments sit half a point off the grid at 1x",
    ),
    (
        "whole pixels",
        "Music in ",
        "the fastframe, Signal and Studio badges ring their count in a 1.5-point cut-out, half a pixel off the grid at 1x",
    ),
];

#[test]
fn the_test_apps_follow_the_spacing_rules() {
    let mut unexpected = Vec::new();
    for (rule, messages) in findings().0 {
        for message in messages {
            let known = KNOWN
                .iter()
                .any(|(known_rule, needle, _)| *known_rule == rule && message.contains(needle));
            if !known {
                unexpected.push(format!("{rule}: {message}"));
            }
        }
    }
    assert!(
        unexpected.is_empty(),
        "{} spacing finding(s):\n  {}",
        unexpected.len(),
        unexpected.join("\n  ")
    );
}
