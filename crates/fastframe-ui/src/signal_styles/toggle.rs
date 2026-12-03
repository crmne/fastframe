//! Signal's toggles: a slide switch marked I and O, a checkbox that
//! lights, and toggle buttons that latch down like footswitches.

use egui::{Color32, CornerRadius, Rect, Role, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::{KeyColors, focus_ring, glow, key, lip, lit_bar, neutral_key, well, well_fill};
use crate::checkbox::{IndicatorColors, Part};
use crate::color::with_opacity;
use crate::{Size, ToggleConfiguration, ToggleLayout, ToggleStyle, Tokens, tokens};

/// Signal's toggles. Each variant draws what the
/// [`toggle_styles`](crate::toggle_styles) style of the same name asks
/// for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Toggle {
    /// A hardware slide switch: a sunken slot with machined corners and a
    /// small key for a thumb. On, the slot lights with the signal and
    /// shows an I; off, it shows an O, so on and off differ by mark as
    /// well as colour (WCAG 1.4.1).
    #[default]
    Switch,
    /// A 16-point well with machined corners that lights with the signal
    /// and a heavy dark check while on.
    Checkbox,
    /// A key that latches down while on, its LED lit (TonePush's
    /// footswitches).
    Button,
    /// A hairline outline; while on, held down: a neutral fill darker in
    /// light and lighter in dark, or the tint's fill when it has one.
    OutlineButton,
}

/// A switch's slot size, by control size.
fn slot(size: Size) -> Vec2 {
    match size {
        Size::XSmall => vec2(26.0, 14.0),
        Size::Small => vec2(32.0, 18.0),
        Size::Medium => vec2(38.0, 20.0),
        Size::Large => vec2(44.0, 24.0),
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
            Self::Button => paint_key(ui, toggle),
            Self::OutlineButton => paint_outline(ui, toggle),
        }
    }

    fn layout(&self, size: Size) -> ToggleLayout {
        match self {
            Self::Switch => {
                let slot = slot(size);
                ToggleLayout::Indicator {
                    size: slot,
                    line_height: Some(slot.y),
                }
            }
            Self::Checkbox => ToggleLayout::Indicator {
                size: Vec2::splat(box_side(size)),
                line_height: None,
            },
            Self::Button | Self::OutlineButton => ToggleLayout::Button {
                padding: match size {
                    Size::XSmall => 7.0,
                    Size::Small => 9.0,
                    Size::Medium => 12.0,
                    Size::Large => 14.0,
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
    if toggle.state.enabled { 1.0 } else { 0.45 }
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
    let signal = toggle.fill(&theme);
    let radius = CornerRadius::from(5.0_f32.min(rect.height() / 2.0));
    // The slot: a well, lit with the signal as the switch turns on.
    let colors = indicator_colors(&theme);
    let off = if toggle.state.hovered && toggle.state.enabled {
        super::blend(colors.track.fill, theme.foreground, 0.08)
    } else {
        colors.track.fill
    };
    if t > 0.0 && toggle.state.enabled && theme.dark {
        glow(
            painter,
            rect,
            radius,
            with_opacity(signal.background, t * super::glow_share(signal.background)),
            &theme,
        );
    }
    let fill = with_opacity(super::blend(off, signal.background, t), fade);
    well(
        painter,
        rect,
        radius,
        fill,
        with_opacity(colors.track.lines[0], 1.0 - t),
        &theme,
    );
    // The marks: an I where the thumb has left while on, an O while off.
    let mark_box = rect.height() * 0.3;
    let inset = 2.0;
    let side = rect.height() - 2.0 * inset;
    let on_mark = pos2(rect.left() + inset + side / 2.0, rect.center().y);
    let off_mark = pos2(rect.right() - inset - side / 2.0, rect.center().y);
    if t > 0.0 {
        painter.vline(
            on_mark.x,
            (on_mark.y - mark_box / 2.0)..=(on_mark.y + mark_box / 2.0),
            Stroke::new(1.5, with_opacity(signal.foreground, t * fade * 0.75)),
        );
    }
    if t < 1.0 {
        painter.circle_stroke(
            off_mark,
            mark_box / 2.0,
            Stroke::new(
                1.25,
                with_opacity(theme.muted_foreground, (1.0 - t) * fade * 0.8),
            ),
        );
    }
    // The thumb: a small key with its own lip.
    let travel = rect.width() - 2.0 * inset - side;
    let thumb = Rect::from_min_size(
        pos2(rect.left() + inset + travel * t, rect.top() + inset),
        Vec2::splat(side),
    );
    let mut thumb_colors = thumb_key(&theme);
    thumb_colors.face = with_opacity(
        thumb_colors.face,
        if toggle.state.enabled { 1.0 } else { 0.8 },
    );
    let thumb_radius = CornerRadius::from((f32::from(radius.nw) - inset).max(2.0));
    key(
        painter,
        thumb,
        thumb_radius,
        thumb_colors,
        if toggle.size == Size::XSmall {
            1.0
        } else {
            1.5
        },
        0.0,
        &theme,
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
    let signal = toggle.fill(&theme);
    let fade = fade(toggle);
    let radius = CornerRadius::from(3.0);
    if filled {
        let fill = if toggle.state.hovered && toggle.state.enabled {
            signal.hover
        } else {
            signal.background
        };
        if toggle.state.enabled && theme.dark {
            glow(
                painter,
                rect,
                radius,
                with_opacity(fill, super::glow_share(fill)),
                &theme,
            );
        }
        painter.rect_filled(rect, radius, with_opacity(fill, fade));
    } else {
        let unchecked = indicator_colors(&theme).unchecked;
        let border = if toggle.state.hovered && toggle.state.enabled {
            super::blend(theme.input, theme.foreground, 0.35)
        } else {
            unchecked.lines[0]
        };
        well(
            painter,
            rect,
            radius,
            with_opacity(unchecked.fill, fade),
            with_opacity(border, fade),
            &theme,
        );
    }
    if toggle.progress > 0.0 && filled {
        let ink = with_opacity(signal.foreground, toggle.progress * fade);
        let unit = rect.width();
        let at = |x: f32, y: f32| pos2(rect.left() + x * unit, rect.top() + y * unit);
        let stroke = Stroke::new((unit * 0.14).max(1.75), ink);
        let points = if toggle.mixed {
            vec![at(0.26, 0.5), at(0.74, 0.5)]
        } else {
            vec![at(0.25, 0.52), at(0.42, 0.69), at(0.76, 0.32)]
        };
        for point in &points {
            painter.circle_filled(*point, stroke.width / 2.0, ink);
        }
        painter.add(Shape::line(points, stroke));
    }
    toggle.paint_label(ui, label_color(ui, toggle));
    if toggle.state.keyboard_focused {
        focus_ring(painter, rect, f32::from(radius.nw), &theme);
    }
}

/// A switch's thumb: a small neutral key faced with the switch's thumb
/// colour.
fn thumb_key(theme: &Tokens) -> KeyColors {
    let mut colors = neutral_key(theme, false);
    colors.face = theme.controls.switch_thumb;
    if theme.dark {
        colors.lip = Color32::from_rgb(120, 118, 112);
    }
    colors
}

/// What Signal paints an unchecked box, an off track and a thumb with: a
/// well under a border, a switch-coloured slot with a faint edge, and a
/// key on its lip.
pub(crate) fn indicator_colors(theme: &Tokens) -> IndicatorColors {
    let thumb = thumb_key(theme);
    IndicatorColors {
        unchecked: Part::outlined(
            well_fill(theme),
            super::blend(theme.input, theme.foreground, 0.15),
        ),
        track: Part::outlined(theme.controls.switch, with_opacity(theme.foreground, 0.08)),
        thumb: Part {
            fill: thumb.face,
            lines: [thumb.lip, thumb.edge.unwrap_or(Color32::TRANSPARENT)],
        },
    }
}

fn paint_key(ui: &Ui, toggle: &ToggleConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let painter = toggle.painter();
    let rect = toggle.rect;
    let s = toggle.state;
    let fade = fade(toggle);
    let mut colors = neutral_key(&theme, s.enabled && s.hovered);
    if toggle.is_on {
        colors.face = crate::color::held(
            neutral_key(&theme, false).face,
            theme.dark,
            theme.foreground,
        );
    }
    let colors = KeyColors {
        face: with_opacity(colors.face, fade),
        lip: with_opacity(colors.lip, fade),
        edge: colors.edge.map(|edge| with_opacity(edge, fade)),
    };
    let down = if s.enabled && s.pressed {
        1.0
    } else {
        toggle.progress.clamp(0.0, 1.0)
    };
    let radius = CornerRadius::from(theme.shape.radius);
    let face = key(
        painter,
        rect,
        radius,
        colors,
        lip(toggle.size),
        down,
        &theme,
    );
    if toggle.progress > 0.0 {
        let accent = toggle.fill(&theme).background;
        let bar = super::button::under_label(face);
        lit_bar(
            painter,
            bar,
            with_opacity(accent, toggle.progress * fade),
            &theme,
        );
    }
    let offset = vec2(0.0, face.center().y - rect.center().y);
    toggle.paint_label_offset(ui, with_opacity(theme.foreground, fade), offset);
    if s.keyboard_focused {
        focus_ring(painter, rect, theme.shape.radius, &theme);
    }
}

fn paint_outline(ui: &Ui, toggle: &ToggleConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let painter = toggle.painter();
    let rect = toggle.rect;
    let s = toggle.state;
    let (background, border, ink) = if toggle.is_on {
        // Held down: the tint's fill, or a neutral one darker than the
        // hover in light and lighter in dark.
        match toggle.tint {
            Some(tint) => {
                let fill = tint.fill(&theme);
                (fill.background, fill.background, fill.foreground)
            }
            None => (
                crate::color::held(theme.secondary.background, theme.dark, theme.foreground),
                with_opacity(theme.foreground, 0.3),
                theme.foreground,
            ),
        }
    } else if s.enabled && s.pressed {
        (
            theme.secondary.active,
            with_opacity(theme.foreground, 0.3),
            theme.foreground,
        )
    } else if s.enabled && s.hovered {
        (
            theme.secondary.background,
            with_opacity(theme.foreground, 0.3),
            theme.foreground,
        )
    } else {
        (
            Color32::TRANSPARENT,
            with_opacity(theme.foreground, 0.3),
            theme.foreground,
        )
    };
    painter.rect(
        rect,
        CornerRadius::from(theme.shape.radius),
        background,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    toggle.paint_label(ui, with_opacity(ink, fade(toggle)));
    if s.keyboard_focused {
        focus_ring(painter, rect, theme.shape.radius, &theme);
    }
}
