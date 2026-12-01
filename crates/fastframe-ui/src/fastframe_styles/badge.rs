//! fastframe's badges: a count pill cut out of what it sits on.

use egui::{CornerRadius, Stroke, StrokeKind, Ui};

use crate::{BadgeConfiguration, BadgeMark, BadgeStyle, theme};

/// fastframe's badge, for what
/// [`badge_styles::Standard`](crate::badge_styles::Standard) asks for: a
/// count pill or dot in its colour, ringed in the window's colour so it
/// reads as cut out of the icon or avatar it marks (ZapFast's corner
/// badge).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Badge;

impl BadgeStyle for Badge {
    fn paint(&self, ui: &Ui, badge: &BadgeConfiguration<'_>) {
        let theme = theme(ui.ctx());
        let rect = badge.rect;
        let painter = badge.painter();
        let ring = Stroke::new(1.5, theme.background);
        match badge.mark {
            BadgeMark::Count | BadgeMark::Icon => {
                let radius = CornerRadius::from(rect.height().min(rect.width()) / 2.0);
                painter.rect(
                    rect.expand(crate::badge::ring_width(ui.pixels_per_point())),
                    radius + 1,
                    theme.background,
                    Stroke::NONE,
                    StrokeKind::Inside,
                );
                painter.rect_filled(rect, radius, badge.color);
            }
            BadgeMark::Dot => {
                painter.circle(rect.center(), 3.5, badge.color, ring);
            }
        }
        badge.paint_content(ui, badge.ink());
    }
}
