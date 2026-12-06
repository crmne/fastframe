//! Studio's disclosures: a solid triangle that turns, on a plain row or a
//! panel header.

use std::f32::consts::FRAC_PI_2;

use egui::{
    Context, CornerRadius, FontId, Margin, Rect, Stroke, TextWrapMode, Ui, Vec2, pos2, vec2,
};

use super::{font, triangle};
use crate::color::with_opacity;
use crate::typography::Weight;
use crate::{
    DisclosureBody, DisclosureConfiguration, DisclosureHeader, DisclosureStyle, Size, tokens,
};

/// Studio's disclosures, for what the
/// [`disclosure_styles`](crate::disclosure_styles) style of the same name
/// asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Disclosure {
    /// A 22-point row: a small solid triangle that turns from right to
    /// down as it opens, then the title, a faint fill under the pointer.
    #[default]
    Row,
    /// A panel's header, as an inspector stacks them: a band a step off
    /// the page with the triangle at its start and the title in semibold,
    /// a seam under it.
    Accordion,
}

const MARK: f32 = 10.0;

fn header_font(ctx: &Context, size: Size, weight: Weight) -> FontId {
    font(ctx, tokens(ctx).shape.controls.text_sizes[size], weight)
}

impl DisclosureStyle for Disclosure {
    fn paint(&self, ui: &Ui, disclosure: &DisclosureConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let rect = disclosure.rect;
        let painter = disclosure.painter();
        let s = disclosure.state;
        let ink = with_opacity(theme.foreground, if s.enabled { 1.0 } else { 0.4 });
        let mark_ink = with_opacity(
            if s.hovered && s.enabled {
                theme.foreground
            } else {
                theme.muted_foreground
            },
            if s.enabled { 1.0 } else { 0.5 },
        );
        let angle = disclosure.openness * FRAC_PI_2;
        match self {
            Self::Row => {
                if s.enabled && (s.hovered || s.pressed) {
                    let fill = if s.pressed {
                        theme.secondary.active
                    } else {
                        theme.secondary.hover
                    };
                    painter.rect_filled(rect, CornerRadius::from(2.0), fill);
                }
                let centre = pos2(rect.left() + 4.0 + MARK / 2.0, rect.center().y);
                triangle(
                    painter,
                    Rect::from_center_size(centre, Vec2::splat(MARK)),
                    mark_ink,
                    angle,
                );
                disclosure.paint_title(ui, ink);
                if s.keyboard_focused {
                    super::focus_ring(painter, rect, 2.0, &theme);
                }
            }
            Self::Accordion => {
                let band = if s.enabled && s.hovered {
                    theme.secondary.hover
                } else {
                    theme.muted
                };
                painter.rect_filled(rect, CornerRadius::ZERO, band);
                let seam = super::snap(painter, rect);
                let width = super::hairline(painter);
                painter.hline(
                    seam.x_range(),
                    seam.bottom() - width / 2.0,
                    Stroke::new(width, theme.border),
                );
                if s.enabled {
                    let centre = pos2(rect.left() + 6.0 + MARK / 2.0, rect.center().y);
                    triangle(
                        painter,
                        Rect::from_center_size(centre, Vec2::splat(MARK)),
                        mark_ink,
                        angle,
                    );
                }
                disclosure.paint_title(ui, ink);
                if s.keyboard_focused {
                    super::focus_ring(painter, rect.shrink(2.0), 2.0, &theme);
                }
            }
        }
    }

    fn header(&self, ctx: &Context, size: Size) -> DisclosureHeader {
        match self {
            Self::Row => DisclosureHeader {
                padding: vec2(4.0, 0.0),
                min_height: super::height(size),
                wrap: TextWrapMode::Truncate,
                leading: MARK + 6.0,
                ..DisclosureHeader::new(header_font(ctx, size, Weight::Medium))
            },
            Self::Accordion => DisclosureHeader {
                padding: vec2(6.0, 4.0),
                min_height: super::height(size),
                wrap: TextWrapMode::Wrap,
                leading: MARK + 6.0,
                trailing: 0.0,
                icon_gap: 6.0,
                ..DisclosureHeader::new(header_font(ctx, size, Weight::SemiBold))
            },
        }
    }

    fn body(&self, size: Size) -> DisclosureBody {
        match self {
            Self::Row => DisclosureBody {
                margin: Margin {
                    left: 20,
                    right: 0,
                    top: 2,
                    bottom: 4,
                },
                text_size: None,
            },
            Self::Accordion => DisclosureBody {
                margin: Margin {
                    left: 22,
                    right: 8,
                    top: 6,
                    bottom: 8,
                },
                text_size: Some(match size {
                    Size::XSmall => 10.0,
                    Size::Small => 11.0,
                    Size::Medium => 12.0,
                    Size::Large => 13.0,
                }),
            },
        }
    }
}
