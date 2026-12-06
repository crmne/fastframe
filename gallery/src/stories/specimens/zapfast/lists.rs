//! Edge fades, painted as gradient quads, for the specimens that fade
//! (the scrolling edge fade itself is `Scrollable::edge_fade` now).

use eframe::egui;
use egui::{Color32, Rect, pos2};

/// Fades the rightmost `width` points of `rect` into `color`: one gradient
/// quad (`widgets.rs:1334`).
pub(super) fn fade_right(ui: &egui::Ui, rect: Rect, width: f32, color: Color32) {
    let fade = Rect::from_min_max(pos2(rect.right() - width, rect.top()), rect.max);
    quad(
        ui,
        fade,
        [Color32::TRANSPARENT, color, color, Color32::TRANSPARENT],
    );
}

/// The mirror of [`fade_right`].
pub(super) fn fade_left(ui: &egui::Ui, rect: Rect, width: f32, color: Color32) {
    let fade = Rect::from_min_max(rect.min, pos2(rect.left() + width, rect.bottom()));
    quad(
        ui,
        fade,
        [color, Color32::TRANSPARENT, Color32::TRANSPARENT, color],
    );
}

/// Fades the topmost `height` points of `rect` into `color`.
pub(super) fn fade_top(ui: &egui::Ui, rect: Rect, height: f32, color: Color32) {
    let fade = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + height));
    quad(
        ui,
        fade,
        [color, color, Color32::TRANSPARENT, Color32::TRANSPARENT],
    );
}

/// The mirror of [`fade_top`].
pub(super) fn fade_bottom(ui: &egui::Ui, rect: Rect, height: f32, color: Color32) {
    let fade = Rect::from_min_max(pos2(rect.left(), rect.bottom() - height), rect.max);
    quad(
        ui,
        fade,
        [Color32::TRANSPARENT, Color32::TRANSPARENT, color, color],
    );
}

/// One quad over `rect`, its corners (left top, right top, right bottom,
/// left bottom) in `colors`.
pub(super) fn quad(ui: &egui::Ui, rect: Rect, colors: [Color32; 4]) {
    let mut mesh = egui::Mesh::default();
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    for (corner, color) in corners.into_iter().zip(colors) {
        mesh.colored_vertex(corner, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
}
