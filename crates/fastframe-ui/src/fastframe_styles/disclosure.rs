//! fastframe's disclosures: a quiet row with a turning chevron.

use std::f32::consts::FRAC_PI_2;

use egui::{Context, CornerRadius, FontId, Margin, Rect, TextWrapMode, Ui, Vec2, pos2, vec2};

use super::font;
use crate::color::with_opacity;
use crate::typography::Weight;
use crate::{
    DisclosureBody, DisclosureConfiguration, DisclosureHeader, DisclosureStyle, Size, tokens,
};

/// fastframe's disclosures, for what the
/// [`disclosure_styles`](crate::disclosure_styles) style of the same name
/// asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Disclosure {
    /// A 28-point row: a chevron that turns from right to down as it opens, then
    /// the title in medium weight, a soft neutral fill under the pointer.
    #[default]
    Row,
    /// A group's item: the title in medium weight with the chevron at its
    /// end, turning half a turn, the items split by hairlines.
    Accordion,
}

const CHEVRON: f32 = 12.0;

fn header_font(ctx: &Context, size: Size) -> FontId {
    font(
        ctx,
        tokens(ctx).shape.controls.text_sizes[size],
        Weight::Medium,
    )
}

fn padding(size: Size) -> Vec2 {
    match size {
        Size::XSmall => vec2(6.0, 4.0),
        Size::Small => vec2(8.0, 6.0),
        Size::Medium => vec2(10.0, 8.0),
        Size::Large => vec2(12.0, 10.0),
    }
}

impl DisclosureStyle for Disclosure {
    fn paint(&self, ui: &Ui, disclosure: &DisclosureConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let rect = disclosure.rect;
        let painter = disclosure.painter();
        let s = disclosure.state;
        let ink = if s.enabled {
            theme.foreground
        } else {
            with_opacity(theme.foreground, 0.45)
        };
        let chevron_ink = with_opacity(theme.muted_foreground, if s.enabled { 1.0 } else { 0.5 });
        match self {
            Self::Row => {
                if s.enabled && (s.hovered || s.pressed) {
                    let fill = if s.pressed {
                        theme.secondary.active
                    } else {
                        theme.secondary.background
                    };
                    painter.rect_filled(rect, CornerRadius::from(6.0), fill);
                }
                let centre = pos2(rect.left() + 8.0 + CHEVRON / 2.0, rect.center().y);
                disclosure.paint_chevron(
                    Rect::from_center_size(centre, Vec2::splat(CHEVRON)),
                    chevron_ink,
                    -(1.0 - disclosure.openness) * FRAC_PI_2,
                );
                disclosure.paint_title(ui, ink);
                if s.keyboard_focused {
                    super::focus_ring(painter, rect, 6.0, &theme);
                }
            }
            Self::Accordion => {
                if s.enabled && s.hovered {
                    painter.rect_filled(
                        rect.shrink2(vec2(0.0, 2.0)),
                        CornerRadius::from(6.0),
                        with_opacity(theme.foreground, 0.04),
                    );
                }
                disclosure.paint_title(ui, ink);
                if s.enabled {
                    let pad = padding(disclosure.size);
                    let centre = pos2(rect.right() - pad.x - CHEVRON / 2.0, rect.center().y);
                    disclosure.paint_chevron(
                        Rect::from_center_size(centre, Vec2::splat(CHEVRON)),
                        chevron_ink,
                        disclosure.openness * std::f32::consts::PI,
                    );
                }
                if s.keyboard_focused {
                    super::focus_ring(painter, rect.shrink(3.0), 6.0, &theme);
                }
            }
        }
    }

    fn header(&self, ctx: &Context, size: Size) -> DisclosureHeader {
        match self {
            Self::Row => DisclosureHeader {
                padding: vec2(8.0, 0.0),
                min_height: super::height(size),
                wrap: TextWrapMode::Truncate,
                leading: CHEVRON + 8.0,
                ..DisclosureHeader::new(header_font(ctx, size))
            },
            Self::Accordion => {
                let pad = padding(size);
                DisclosureHeader {
                    padding: pad,
                    min_height: super::height(size),
                    wrap: TextWrapMode::Wrap,
                    leading: 0.0,
                    trailing: CHEVRON + 8.0,
                    icon_gap: 8.0,
                    ..DisclosureHeader::new(header_font(ctx, size))
                }
            }
        }
    }

    fn body(&self, size: Size) -> DisclosureBody {
        match self {
            Self::Row => DisclosureBody {
                margin: Margin {
                    left: 28,
                    right: 0,
                    top: 2,
                    bottom: 6,
                },
                text_size: None,
            },
            Self::Accordion => {
                let pad = padding(size);
                DisclosureBody {
                    margin: Margin {
                        left: pad.x as i8,
                        right: pad.x as i8,
                        top: 0,
                        bottom: pad.y as i8 + 4,
                    },
                    text_size: Some(match size {
                        Size::XSmall => 11.0,
                        Size::Small => 12.0,
                        Size::Medium => 13.0,
                        Size::Large => 14.0,
                    }),
                }
            }
        }
    }
}
