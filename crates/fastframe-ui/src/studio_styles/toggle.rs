//! Studio's toggles: a square-ish switch marked with the power symbol's
//! line and circle, a small checkbox, and keys that light when on.

use egui::{Color32, CornerRadius, Rect, Role, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::{edge, face, focus_ring, well};
use crate::checkbox::{IndicatorColors, Part};
use crate::color::with_opacity;
use crate::{Size, ToggleConfiguration, ToggleLayout, ToggleStyle, Tokens, tokens};

/// Studio's toggles. Each variant draws what the
/// [`toggle_styles`](crate::toggle_styles) style of the same name asks
/// for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Toggle {
    /// A 30 by 16 point sunken track with 3-point corners and a square
    /// cap that slides along it. On, the track lights in the signal colour
    /// and shows a line where the cap was; off, a small circle where it
    /// will go (IEC 60417's on and off marks), so the state reads by shape
    /// as well as colour.
    #[default]
    Switch,
    /// A 12-point sunken box with 2-point corners that fills with the
    /// signal colour and a check while on.
    Checkbox,
    /// A key that lights while on: filled with the signal colour, its
    /// label in the colour's ink, as a mute, solo or arm key does.
    Button,
    /// [`Toggle::Button`] with only a seam outline while off.
    OutlineButton,
}

/// A switch's track size, by control size.
fn track(size: Size) -> Vec2 {
    match size {
        Size::XSmall => vec2(26.0, 14.0),
        Size::Small => vec2(30.0, 16.0),
        Size::Medium => vec2(34.0, 18.0),
        Size::Large => vec2(40.0, 22.0),
    }
}

/// A checkbox's side, by control size.
fn box_side(size: Size) -> f32 {
    match size {
        Size::XSmall => 12.0,
        Size::Small => 14.0,
        Size::Medium => 16.0,
        Size::Large => 18.0,
    }
}

impl ToggleStyle for Toggle {
    fn paint(&self, ui: &Ui, toggle: &ToggleConfiguration<'_>) {
        match self {
            Self::Switch => paint_switch(ui, toggle),
            Self::Checkbox => paint_checkbox(ui, toggle),
            Self::Button => paint_button(ui, toggle, false),
            Self::OutlineButton => paint_button(ui, toggle, true),
        }
    }

    fn layout(&self, size: Size) -> ToggleLayout {
        match self {
            Self::Switch => {
                let track = track(size);
                ToggleLayout::Indicator {
                    size: track,
                    line_height: Some(track.y),
                }
            }
            Self::Checkbox => ToggleLayout::Indicator {
                size: Vec2::splat(box_side(size)),
                line_height: None,
            },
            Self::Button | Self::OutlineButton => ToggleLayout::Button {
                padding: match size {
                    Size::XSmall => 5.0,
                    Size::Small => 6.0,
                    Size::Medium => 8.0,
                    Size::Large => 10.0,
                },
            },
        }
    }

    fn role(&self) -> Role {
        match self {
            Self::Switch => Role::Switch,
            Self::Checkbox => Role::CheckBox,
            Self::Button | Self::OutlineButton => Role::Button,
        }
    }
}

fn fade(toggle: &ToggleConfiguration<'_>) -> f32 {
    if toggle.state.enabled { 1.0 } else { 0.4 }
}

fn label_color(ui: &Ui, toggle: &ToggleConfiguration<'_>) -> Color32 {
    with_opacity(tokens(ui.ctx()).foreground, fade(toggle))
}

fn paint_switch(ui: &Ui, toggle: &ToggleConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let painter = toggle.painter();
    let rect = toggle.indicator;
    let t = toggle.progress.clamp(0.0, 1.0);
    let fade = fade(toggle);
    let hovered = toggle.state.hovered && toggle.state.enabled;
    let accent = toggle.fill(&theme);
    let radius = CornerRadius::from(3.0_f32.min(rect.height() / 2.0));
    let lit = if hovered {
        accent.hover
    } else {
        accent.background
    };
    let colors = indicator_colors(&theme);
    let rim = if hovered {
        super::well_rim(&theme, true)
    } else {
        colors.track.lines[0]
    };
    let fill = super::blend(colors.track.fill, lit, t);
    let border = super::blend(rim, accent.active, t);
    painter.rect(
        rect,
        radius,
        with_opacity(fill, fade),
        Stroke::new(1.0, with_opacity(border, fade)),
        StrokeKind::Inside,
    );
    // The cap: a square key the height of the track less its inset.
    let inset = 2.0;
    let side = rect.height() - 2.0 * inset;
    let travel = rect.width() - 2.0 * inset - side;
    let cap = Rect::from_min_size(
        pos2(rect.left() + inset + travel * t, rect.top() + inset),
        Vec2::splat(side),
    );
    // The mark in the free half: a line when on, a circle when off.
    let free = if t > 0.5 {
        Rect::from_min_max(
            pos2(rect.left() + inset, rect.top()),
            pos2(cap.left(), rect.bottom()),
        )
    } else {
        Rect::from_min_max(
            pos2(cap.right(), rect.top()),
            pos2(rect.right() - inset, rect.bottom()),
        )
    };
    let mark_size = (rect.height() * 0.36).max(4.0);
    let mark = (2.0 * t - 1.0).abs();
    if t > 0.5 {
        painter.vline(
            free.center().x,
            (free.center().y - mark_size / 2.0)..=(free.center().y + mark_size / 2.0),
            Stroke::new(1.5, with_opacity(accent.foreground, mark * fade)),
        );
    } else {
        painter.circle_stroke(
            free.center(),
            mark_size / 2.0,
            Stroke::new(1.0, with_opacity(theme.muted_foreground, mark * fade)),
        );
    }
    let cap_radius = CornerRadius::from(2.0_f32.min(side / 2.0));
    let cap_fill = with_opacity(colors.thumb.fill, fade);
    face(painter, cap, cap_radius, cap_fill, &theme);
    // A grip line down the cap's middle, as a fader cap has.
    painter.vline(
        cap.center().x,
        (cap.top() + side * 0.28)..=(cap.bottom() - side * 0.28),
        Stroke::new(1.0, with_opacity(theme.muted_foreground, 0.7 * fade)),
    );
    toggle.paint_label(ui, label_color(ui, toggle));
    if toggle.state.keyboard_focused {
        focus_ring(painter, rect, f32::from(radius.nw), &theme);
    }
}

fn paint_checkbox(ui: &Ui, toggle: &ToggleConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let painter = toggle.painter();
    let rect = toggle.indicator;
    let filled = toggle.is_on || toggle.mixed;
    let accent = toggle.fill(&theme);
    let fade = fade(toggle);
    let hovered = toggle.state.hovered && toggle.state.enabled;
    let radius = CornerRadius::from(2.0);
    if filled {
        let fill = if hovered {
            accent.hover
        } else {
            accent.background
        };
        painter.rect(
            rect,
            radius,
            with_opacity(fill, fade),
            Stroke::new(1.0, with_opacity(accent.active, fade)),
            StrokeKind::Inside,
        );
    } else {
        let unchecked = indicator_colors(&theme).unchecked;
        let rim = if hovered {
            super::well_rim(&theme, true)
        } else {
            unchecked.lines[0]
        };
        painter.rect(
            rect,
            radius,
            with_opacity(unchecked.fill, fade),
            Stroke::new(1.0, with_opacity(rim, fade)),
            StrokeKind::Inside,
        );
    }
    if toggle.progress > 0.0 && filled {
        let ink = with_opacity(accent.foreground, toggle.progress * fade);
        let unit = rect.width();
        let at = |x: f32, y: f32| pos2(rect.left() + x * unit, rect.top() + y * unit);
        let stroke = Stroke::new((unit * 0.14).max(1.5), ink);
        let points = if toggle.mixed {
            vec![at(0.25, 0.5), at(0.75, 0.5)]
        } else {
            vec![at(0.24, 0.52), at(0.42, 0.7), at(0.77, 0.32)]
        };
        painter.add(Shape::line(points, stroke));
    }
    toggle.paint_label(ui, label_color(ui, toggle));
    if toggle.state.keyboard_focused {
        focus_ring(painter, rect, 2.0, &theme);
    }
}

/// What Studio paints an unchecked box, an off track and a thumb with: a
/// sunken well inside its rim, and a cap edged by a seam.
pub(crate) fn indicator_colors(theme: &Tokens) -> IndicatorColors {
    let sunken = Part::outlined(well(theme), super::well_rim(theme, false));
    IndicatorColors {
        unchecked: sunken,
        track: sunken,
        thumb: Part::outlined(theme.controls.switch_thumb, edge(theme)),
    }
}

fn paint_button(ui: &Ui, toggle: &ToggleConfiguration<'_>, outline: bool) {
    let theme = tokens(ui.ctx());
    let painter = toggle.painter();
    let rect = toggle.rect;
    let radius = CornerRadius::from(theme.shape.radius);
    let accent = toggle.fill(&theme);
    let s = toggle.state;
    let live = s.enabled;
    let fade = fade(toggle);
    let ink = if toggle.is_on {
        let fill = if live && s.pressed {
            accent.active
        } else if live && s.hovered {
            accent.hover
        } else {
            accent.background
        };
        painter.rect(
            rect,
            radius,
            with_opacity(fill, fade),
            Stroke::new(1.0, with_opacity(accent.active, fade)),
            StrokeKind::Inside,
        );
        accent.foreground
    } else {
        let fill = if live && s.pressed {
            theme.secondary.active
        } else if live && s.hovered {
            theme.secondary.hover
        } else if outline {
            Color32::TRANSPARENT
        } else {
            theme.secondary.background
        };
        if outline {
            painter.rect(
                rect,
                radius,
                fill,
                Stroke::new(
                    1.0,
                    with_opacity(super::blend(edge(&theme), theme.foreground, 0.12), fade),
                ),
                StrokeKind::Inside,
            );
        } else {
            face(painter, rect, radius, with_opacity(fill, fade), &theme);
        }
        theme.foreground
    };
    toggle.paint_label(ui, with_opacity(ink, fade));
    if s.keyboard_focused {
        focus_ring(painter, rect, theme.shape.radius, &theme);
    }
}
