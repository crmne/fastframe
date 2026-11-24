//! Drawing shared by several components.

use egui::{Color32, CornerRadius, Painter, Rect, Stroke, StrokeKind, Ui, pos2};

use crate::Theme;
use crate::color::with_opacity;

/// The focus ring around a focused control: two points of the theme's ring
/// colour, just outside its edge.
pub(crate) fn focus_ring(painter: &Painter, rect: Rect, radius: f32, theme: &Theme) {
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

/// gpui-kit's spinner filling `rect`: Lucide's `loader` glyph turning once
/// every 0.8 seconds, repainting itself at [`SPINNER_FPS`] while visible,
/// and still when the app asks for reduced motion.
pub(crate) fn spinner(ui: &Ui, painter: &Painter, rect: Rect, color: Color32) {
    crate::spinner::paint_turning(ui, painter, rect, color, crate::spinner::ease_in_out, None);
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
