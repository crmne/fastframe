//! Studio's badges: a square-ish count, or a lit lamp.

use egui::{CornerRadius, Stroke, StrokeKind, Ui};

use crate::color::with_opacity;
use crate::{BadgeConfiguration, BadgeMark, BadgeStyle};

/// Studio's badge, for what
/// [`badge_styles::Standard`](crate::badge_styles::Standard) asks for: a
/// count in a small block with 3-point corners, cut out of what it marks
/// by a ring of the window's colour, its figures in whichever of black or
/// white reads on its colour; a dot is a lamp, lit in its colour with a
/// soft glow round it, as a status LED.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Badge;

impl BadgeStyle for Badge {
    fn paint(&self, ui: &Ui, badge: &BadgeConfiguration<'_>) {
        let rect = badge.rect;
        let painter = badge.painter();
        // Cut out of whatever the badge sits on, not only the page.
        let backdrop = crate::environment::backdrop(ui.ctx());
        match badge.mark {
            BadgeMark::Count | BadgeMark::Icon => {
                let radius = CornerRadius::from(3.0_f32.min(rect.height() / 2.0));
                painter.rect(
                    rect.expand(crate::badge::ring_width(ui.pixels_per_point())),
                    radius + 1,
                    backdrop,
                    Stroke::NONE,
                    StrokeKind::Inside,
                );
                painter.rect_filled(rect, radius, badge.color);
            }
            BadgeMark::Dot => {
                let centre = rect.center();
                painter.circle_filled(centre, 5.5, with_opacity(badge.color, 0.18));
                painter.circle(centre, 3.5, badge.color, Stroke::new(1.0, backdrop));
            }
        }
        badge.paint_content(ui, badge.ink());
    }
}
