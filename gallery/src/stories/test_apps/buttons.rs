//! No two buttons touch: every test app is laid out headless in every
//! look, light and dark, and every two buttons on one layer that stand
//! side by side or one above the other leave at least the look's smallest
//! step of space between them (its `xxsmall`). Buttons made as one joined
//! piece, a [`fastframe_ui::ButtonGroup`] or a split
//! [`fastframe_ui::DropdownButton`], are the exception: each tells screen
//! readers it is a group, and buttons inside one group's rect, which is
//! no taller (or, for a column, no wider) than they are, may touch.
//!
//! Buttons are found as screen readers find them, by their role in the
//! accessibility tree, and placed by the rect egui laid them out in,
//! clipped to what shows (a tab scrolled out of its bar is not there).

use std::collections::HashMap;

use eframe::egui;
use egui::accesskit::{NodeId, Role};

use super::APPS;
use super::harness::{self, Drawn, LOOKS};

/// A button as drawn: its name, its layer and the part of it that shows.
struct DrawnButton {
    name: String,
    layer: egui::LayerId,
    rect: egui::Rect,
}

/// The buttons and the groups' rects of one drawn frame.
fn buttons(drawn: &Drawn) -> (Vec<DrawnButton>, Vec<egui::Rect>) {
    let tree = drawn
        .accesskit
        .as_ref()
        .expect("the harness turns on the accessibility tree");
    let placed: HashMap<NodeId, (egui::LayerId, egui::Rect)> = drawn.ctx.viewport(|viewport| {
        // The pass just ended: egui moves it to `prev_pass` as it ends.
        viewport
            .prev_pass
            .widgets
            .layers()
            .flat_map(|(layer, widgets)| {
                widgets
                    .iter()
                    .map(|widget| (widget.id.accesskit_id(), (*layer, widget.interact_rect)))
            })
            .collect()
    });
    let mut buttons = Vec::new();
    let mut groups = Vec::new();
    for (id, node) in &tree.nodes {
        let Some(&(layer, rect)) = placed.get(id) else {
            assert!(
                node.role() != Role::Button,
                "a button the accessibility tree has was laid out"
            );
            continue;
        };
        if !rect.is_positive() {
            continue;
        }
        match node.role() {
            Role::Button => buttons.push(DrawnButton {
                name: node.label().unwrap_or_default().to_owned(),
                layer,
                rect,
            }),
            Role::Group => groups.push(rect),
            _ => {}
        }
    }
    (buttons, groups)
}

/// How far apart two rects stand, across or down, when they share some
/// of the other axis (side by side, or one above the other); `None` when
/// they are apart diagonally. Negative when they overlap.
fn gap(a: egui::Rect, b: egui::Rect) -> Option<f32> {
    let across = a.left().max(b.left()) - a.right().min(b.right());
    let down = a.top().max(b.top()) - a.bottom().min(b.bottom());
    match (across < 0.0, down < 0.0) {
        (true, true) => Some(across.max(down)),
        (true, false) => Some(down),
        (false, true) => Some(across),
        (false, false) => None,
    }
}

/// Every two buttons that stand closer than `min` in one drawn frame,
/// described.
fn touching(drawn: &Drawn, min: f32) -> Vec<String> {
    let (buttons, groups) = buttons(drawn);
    let mut found = Vec::new();
    for (index, a) in buttons.iter().enumerate() {
        for b in &buttons[index + 1..] {
            if a.layer != b.layer {
                continue;
            }
            let Some(gap) = gap(a.rect, b.rect) else {
                continue;
            };
            // A group made of the two: around both, and no taller (a
            // row) or wider (a column) than its buttons. A group box or a
            // settings group around a whole form is not one.
            let joined = groups.iter().any(|group| {
                let around = group.expand(0.5);
                around.contains_rect(a.rect)
                    && around.contains_rect(b.rect)
                    && (group.height() <= a.rect.height().max(b.rect.height()) + 0.5
                        || group.width() <= a.rect.width().max(b.rect.width()) + 0.5)
            });
            if gap < min - 1e-3 && !joined {
                found.push(format!("{:?} and {:?} are {gap} apart", a.name, b.name));
            }
        }
    }
    found
}

#[test]
fn no_two_buttons_touch() {
    let mut found = Vec::new();
    let mut checked = 0;
    for app in APPS {
        for look in LOOKS {
            for dark in [false, true] {
                let drawn = harness::draw(app, look, dark, 1.0, None);
                let min = fastframe_ui::tokens(&drawn.ctx).shape.spacing.xxsmall;
                checked += buttons(&drawn).0.len();
                for message in touching(&drawn, min) {
                    found.push(format!(
                        "{} in {look}, {}: {message}",
                        app.name,
                        if dark { "dark" } else { "light" }
                    ));
                }
            }
        }
    }
    assert!(checked > 0, "the apps draw buttons");
    assert!(
        found.is_empty(),
        "{} pair(s) of buttons touch:\n  {}",
        found.len(),
        found.join("\n  ")
    );
}

#[test]
fn gaps_are_measured_across_and_down() {
    let rect = |x: f32, y: f32| egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(10.0, 10.0));
    // Side by side, touching, apart and overlapping.
    assert_eq!(gap(rect(0.0, 0.0), rect(10.0, 0.0)), Some(0.0));
    assert_eq!(gap(rect(0.0, 0.0), rect(18.0, 2.0)), Some(8.0));
    assert_eq!(gap(rect(0.0, 0.0), rect(5.0, 0.0)), Some(-5.0));
    // One above the other.
    assert_eq!(gap(rect(0.0, 0.0), rect(3.0, 14.0)), Some(4.0));
    // Apart diagonally: neither beside nor above.
    assert_eq!(gap(rect(0.0, 0.0), rect(12.0, 12.0)), None);
}
