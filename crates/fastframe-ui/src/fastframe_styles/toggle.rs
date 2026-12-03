//! fastframe's toggles: a switch that says its state by shape too, a soft
//! checkbox, and pill toggle buttons.

use egui::{Color32, CornerRadius, Rect, Role, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::{focus_ring, raised};
use crate::checkbox::{IndicatorColors, Part};
use crate::color::with_opacity;
use crate::{Size, ToggleConfiguration, ToggleLayout, ToggleStyle, Tokens, theme};

/// fastframe's toggles. Each variant draws what the
/// [`toggle_styles`](crate::toggle_styles) style of the same name asks
/// for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Toggle {
    /// A 38 by 22 point track (ZapFast's, Spotifast's and Solco's) whose
    /// raised thumb grows as it slides on, so on and off differ by shape
    /// as well as colour (ZapFast's, for WCAG 1.4.1).
    #[default]
    Switch,
    /// A 16-point box with soft corners and a heavy check (Solco's and
    /// TonePush's), filled with the accent while on.
    Checkbox,
    /// A pill held down while on: a neutral fill darker than its hover in
    /// light and lighter in dark, or the tint's fill when it has one.
    Button,
    /// [`Toggle::Button`] with a hairline outline while off.
    OutlineButton,
}

/// A switch's track size, by control size.
fn track(size: Size) -> Vec2 {
    match size {
        Size::XSmall => vec2(26.0, 16.0),
        Size::Small => vec2(32.0, 18.0),
        Size::Medium => vec2(38.0, 22.0),
        Size::Large => vec2(44.0, 26.0),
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
                    Size::XSmall => 8.0,
                    Size::Small => 10.0,
                    Size::Medium => 14.0,
                    Size::Large => 16.0,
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

fn label_color(ui: &Ui, toggle: &ToggleConfiguration<'_>) -> Color32 {
    let theme = theme(ui.ctx());
    if toggle.state.enabled {
        theme.foreground
    } else {
        with_opacity(theme.foreground, 0.45)
    }
}

fn paint_switch(ui: &Ui, toggle: &ToggleConfiguration<'_>) {
    let theme = theme(ui.ctx());
    let painter = toggle.painter();
    let rect = toggle.indicator;
    let t = toggle.progress.clamp(0.0, 1.0);
    let on = toggle.fill(&theme).background;
    let colors = indicator_colors(&theme);
    let off = if toggle.state.hovered && toggle.state.enabled {
        super::blend(colors.track.fill, theme.foreground, 0.08)
    } else {
        colors.track.fill
    };
    let mut fill = super::blend(off, on, t);
    let fade = if toggle.state.enabled { 1.0 } else { 0.45 };
    fill = with_opacity(fill, fade);
    let radius = rect.height() / 2.0;
    painter.rect_filled(rect, CornerRadius::from(radius), fill);
    // A faint inner edge keeps the off track from melting into the page.
    painter.rect_stroke(
        rect,
        CornerRadius::from(radius),
        Stroke::new(1.0, with_opacity(colors.track.lines[0], 1.0 - t)),
        StrokeKind::Inside,
    );
    let inset = 2.0;
    let full = rect.height() - 2.0 * inset;
    // Off, the thumb is smaller; on, it fills the track's height.
    let side = full * (0.8 + 0.2 * t);
    let travel = rect.width() - 2.0 * inset - full;
    let centre = pos2(
        rect.left() + inset + full / 2.0 + travel * t,
        rect.center().y,
    );
    // On whole pixels: the smaller thumb of a switch that is off is a
    // fraction of a point across (11.2 on a small switch).
    let ppp = painter.pixels_per_point();
    let side = (side * ppp).round() / ppp;
    let thumb = Rect::from_min_size(
        pos2(
            ((centre.x - side / 2.0) * ppp).round() / ppp,
            ((centre.y - side / 2.0) * ppp).round() / ppp,
        ),
        Vec2::splat(side),
    );
    let centre = thumb.center();
    let thumb_fill = with_opacity(
        colors.thumb.fill,
        if toggle.state.enabled { 1.0 } else { 0.8 },
    );
    if toggle.state.enabled {
        raised(
            painter,
            thumb,
            CornerRadius::from(side / 2.0),
            thumb_fill,
            &theme,
        );
    } else {
        painter.circle_filled(centre, side / 2.0, thumb_fill);
    }
    toggle.paint_label(ui, label_color(ui, toggle));
    if toggle.state.keyboard_focused {
        focus_ring(painter, rect, radius, &theme);
    }
}

fn paint_checkbox(ui: &Ui, toggle: &ToggleConfiguration<'_>) {
    let theme = theme(ui.ctx());
    let painter = toggle.painter();
    let rect = toggle.indicator;
    let filled = toggle.is_on || toggle.mixed;
    let accent = toggle.fill(&theme);
    let fade = if toggle.state.enabled { 1.0 } else { 0.45 };
    let radius = CornerRadius::from((rect.width() / 4.0).round());
    if filled {
        let fill = if toggle.state.hovered && toggle.state.enabled {
            accent.hover
        } else {
            accent.background
        };
        painter.rect_filled(rect, radius, with_opacity(fill, fade));
    } else {
        let unchecked = indicator_colors(&theme).unchecked;
        let well = unchecked.fill;
        let border = if toggle.state.hovered && toggle.state.enabled {
            super::blend(theme.input, theme.foreground, 0.25)
        } else {
            unchecked.lines[0]
        };
        painter.rect(
            rect,
            radius,
            with_opacity(well, fade),
            Stroke::new(1.5, with_opacity(border, fade)),
            StrokeKind::Inside,
        );
    }
    if toggle.progress > 0.0 && filled {
        let ink = with_opacity(accent.foreground, toggle.progress * fade);
        let unit = rect.width();
        let at = |x: f32, y: f32| pos2(rect.left() + x * unit, rect.top() + y * unit);
        let stroke = Stroke::new((unit * 0.12).max(1.5), ink);
        let points = if toggle.mixed {
            vec![at(0.28, 0.5), at(0.72, 0.5)]
        } else {
            vec![at(0.27, 0.53), at(0.43, 0.68), at(0.74, 0.34)]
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

/// What fastframe paints an unchecked box, an off track and a thumb with:
/// a well under a soft border, a switch-coloured track with a faint inner
/// edge, and a thumb raised on a hairline (light) or a lit top (dark).
pub(crate) fn indicator_colors(theme: &Tokens) -> IndicatorColors {
    let well = if theme.dark {
        with_opacity(Color32::BLACK, 0.2)
    } else {
        theme.popover
    };
    let thumb_line = if theme.dark {
        super::blend(theme.switch_thumb, Color32::WHITE, 0.09)
    } else {
        super::edge(theme)
    };
    IndicatorColors {
        unchecked: Part::outlined(well, super::blend(theme.input, theme.foreground, 0.1)),
        track: Part::outlined(theme.switch, with_opacity(theme.foreground, 0.06)),
        thumb: Part::outlined(theme.switch_thumb, thumb_line),
    }
}

fn paint_button(ui: &Ui, toggle: &ToggleConfiguration<'_>, outline: bool) {
    let theme = theme(ui.ctx());
    let painter = toggle.painter();
    let rect = toggle.rect;
    let radius = rect.height() / 2.0;
    let s = toggle.state;
    let (background, ink) = if toggle.is_on {
        // Held down: the tint's fill, or a neutral one darker than the
        // hover in light and lighter in dark.
        match toggle.tint {
            Some(tint) => {
                let fill = tint.fill(&theme);
                (fill.background, fill.foreground)
            }
            None => (
                crate::color::held(theme.secondary.background, theme.dark, theme.foreground),
                theme.foreground,
            ),
        }
    } else if s.enabled && s.pressed {
        (theme.secondary.active, theme.foreground)
    } else if s.enabled && s.hovered {
        (theme.secondary.background, theme.foreground)
    } else {
        (Color32::TRANSPARENT, theme.foreground)
    };
    let border = if outline && !toggle.is_on {
        Stroke::new(1.0, theme.input)
    } else {
        Stroke::NONE
    };
    painter.rect(
        rect,
        CornerRadius::from(radius),
        background,
        border,
        StrokeKind::Inside,
    );
    let fade = if s.enabled { 1.0 } else { 0.45 };
    toggle.paint_label(ui, with_opacity(ink, fade));
    if s.keyboard_focused {
        focus_ring(painter, rect, radius, &theme);
    }
}

#[cfg(test)]
mod tests {
    use egui::Shape;

    use crate::{Look, Size};

    /// A switch's thumb lands on whole pixels on or off, small or
    /// medium: off, it is four fifths of the track's inner height, a
    /// fraction of a point across.
    #[test]
    fn a_switchs_thumb_lands_on_whole_pixels() {
        for ppp in [1.0, 2.0] {
            for dark in [false, true] {
                for on in [false, true] {
                    for size in [Size::Small, Size::Medium] {
                        let ctx = egui::Context::default();
                        ctx.set_pixels_per_point(ppp);
                        let look = Look::fastframe();
                        let tokens = look.tokens(dark);
                        crate::set_look(&ctx, look);
                        crate::apply(&ctx, tokens);
                        ctx.global_style_mut(|style| style.animation_time = 0.0);
                        let mut shapes = Vec::new();
                        for _ in 0..2 {
                            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                                let mut value = on;
                                ui.add(crate::Toggle::new(&mut value, "Print the map").size(size));
                            });
                            output.textures_delta.clear();
                            shapes = output.shapes;
                        }
                        let mut stack: Vec<Shape> =
                            shapes.into_iter().map(|clipped| clipped.shape).collect();
                        let mut rects = Vec::new();
                        while let Some(shape) = stack.pop() {
                            match shape {
                                Shape::Vec(shapes) => stack.extend(shapes),
                                Shape::Rect(rect)
                                    if rect.blur_width == 0.0 && rect.fill.a() > 0 =>
                                {
                                    rects.push(rect.rect);
                                }
                                _ => {}
                            }
                        }
                        assert!(rects.len() >= 2, "a track and a thumb");
                        for rect in rects {
                            for value in [rect.left(), rect.right(), rect.top(), rect.bottom()] {
                                let pixels = value * ppp;
                                assert!(
                                    (pixels - pixels.round()).abs() < 0.01,
                                    "{rect:?} at {ppp}x, {size:?}, on {on}, dark {dark}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
