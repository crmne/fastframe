//! Signal's badges: a count chip or an LED, cut out of what it sits on.

use egui::{CornerRadius, Stroke, StrokeKind, Ui};

use crate::{BadgeConfiguration, BadgeMark, BadgeStyle, tokens};

/// Signal's badge, for what
/// [`badge_styles::Standard`](crate::badge_styles::Standard) asks for: a
/// count chip with machined corners, or a dot lit like an LED with its
/// glow, in its colour and ringed in the window's colour so it reads as
/// cut out of the icon or avatar it marks (ZapFast's corner badge).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Badge;

impl BadgeStyle for Badge {
    fn paint(&self, ui: &Ui, badge: &BadgeConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let rect = badge.rect;
        let painter = badge.painter();
        // Cut out of whatever the badge sits on, not only the page.
        let backdrop = crate::environment::backdrop(ui.ctx());
        match badge.mark {
            BadgeMark::Count | BadgeMark::Icon => {
                let radius = CornerRadius::from((rect.height().min(rect.width()) / 2.0).min(4.0));
                painter.rect(
                    rect.expand(1.5),
                    radius + 1,
                    backdrop,
                    Stroke::NONE,
                    StrokeKind::Inside,
                );
                painter.rect_filled(rect, radius, badge.color);
            }
            BadgeMark::Dot => {
                painter.circle_filled(rect.center(), 5.0, backdrop);
                super::led(painter, rect.center(), 3.5, Some(badge.color), &theme);
            }
        }
        badge.paint_content(ui, badge.ink());
    }
}
