//! Studio's buttons: flat keys cut into the panel, lit when they are on.

use egui::{Color32, FontId, Stroke, StrokeKind, Ui};

use super::{edge, face, focus_ring, font, wash, wash_ink};
use crate::color::with_opacity;
use crate::typography::Weight;
use crate::{ButtonConfiguration, ButtonStyle, Size, Tint, Tokens, theme};

/// Studio's buttons. Each variant draws what the
/// [`button_styles`](crate::button_styles) style of the same name asks
/// for.
///
/// Buttons are 22 points tall at the default size with 3-point corners. A
/// plain button is a flat face edged by a seam; pressing it sinks it a
/// step darker, and a selected one is lit in the signal colour, as a
/// mute or solo key is. A tinted one (a primary or destructive role) is
/// filled with its tint. Labels are medium weight; a filled button's are
/// semibold. A button that names its own corners with
/// [`Button::rounded`](crate::Button::rounded) keeps them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Button {
    /// A flat face, or filled with its tint.
    #[default]
    Standard,
    /// A seam outline, in its tint's colour when it has one.
    Outline,
    /// Nothing until hovered; lit while selected.
    Ghost,
    /// Signal-coloured text, underlined while hovered.
    Link,
    /// Plain text that dims while pressed.
    Plain,
}

impl ButtonStyle for Button {
    fn paint(&self, ui: &Ui, button: &ButtonConfiguration<'_>) {
        let theme = theme(ui.ctx());
        let radius = radius(button);
        match self {
            Self::Standard => match tinted(button.tint) {
                Some(tint) => paint_filled(ui, &theme, button, tint, radius),
                None => paint_neutral(ui, &theme, button, radius),
            },
            Self::Outline => paint_outline(ui, &theme, button, radius),
            Self::Ghost => paint_ghost(ui, &theme, button, radius),
            Self::Link | Self::Plain => paint_text(ui, &theme, button, *self == Self::Link),
        }
    }

    fn padding(&self, size: Size, compact: bool) -> f32 {
        if matches!(self, Self::Link | Self::Plain) {
            return 0.0;
        }
        let padding = match size {
            Size::XSmall => 5.0,
            Size::Small => 6.0,
            Size::Medium => 8.0,
            Size::Large => 10.0,
        };
        if compact { padding * 0.75 } else { padding }
    }

    fn cursor(&self) -> Option<egui::CursorIcon> {
        matches!(self, Self::Link | Self::Plain).then_some(egui::CursorIcon::PointingHand)
    }

    fn font(&self, ctx: &egui::Context, theme: &Tokens, size: Size, tint: Option<Tint>) -> FontId {
        let weight = if *self == Self::Standard && tinted(tint).is_some() {
            Weight::SemiBold
        } else {
            Weight::Medium
        };
        font(ctx, theme.shape.controls.text_size(size), weight)
    }

    fn split_divider(&self, theme: &Tokens, button: &ButtonConfiguration<'_>) -> Option<Color32> {
        match (self, tinted(button.tint)) {
            (Self::Standard, Some(tint)) => Some(with_opacity(tint.fill(theme).foreground, 0.3)),
            (Self::Standard, None) => Some(edge(theme)),
            _ => None,
        }
    }
}

fn tinted(tint: Option<Tint>) -> Option<Tint> {
    tint.filter(|tint| *tint != Tint::Secondary)
}

/// The button's own corners: the look's small radius unless it names
/// others with [`Button::rounded`](crate::Button::rounded).
fn radius(button: &ButtonConfiguration<'_>) -> f32 {
    button.corner_radius
}

/// How much a disabled or busy button fades.
fn fade(button: &ButtonConfiguration<'_>) -> f32 {
    if !button.state.enabled {
        0.4
    } else if button.state.loading {
        0.7
    } else {
        1.0
    }
}

fn live(button: &ButtonConfiguration<'_>) -> bool {
    button.state.enabled && !button.state.loading
}

/// Whether the button stands alone: one in a
/// [`ButtonGroup`](crate::ButtonGroup) shares the group's seams.
fn alone(button: &ButtonConfiguration<'_>, radius: f32) -> bool {
    button.corners(radius) == egui::CornerRadius::from(radius)
}

fn paint_filled(
    ui: &Ui,
    theme: &Tokens,
    button: &ButtonConfiguration<'_>,
    tint: Tint,
    radius: f32,
) {
    let fill = tint.fill(theme);
    let s = button.state;
    let background = if live(button) && s.pressed {
        fill.active
    } else if live(button) && s.hovered {
        fill.hover
    } else {
        fill.background
    };
    let opacity = fade(button);
    button.paint_frame(
        radius,
        with_opacity(background, opacity),
        Some(with_opacity(fill.active, opacity)),
    );
    if s.selected {
        // Selected and filled: a ring of the ink inside, so the state
        // reads by shape as well as colour.
        button.painter().rect_stroke(
            button.rect.shrink(2.0),
            button.corners((radius - 2.0).max(0.0)),
            Stroke::new(1.0, with_opacity(fill.foreground, 0.55)),
            StrokeKind::Inside,
        );
    }
    focus(theme, button, radius);
    button.paint_content(ui, with_opacity(fill.foreground, opacity), false);
}

fn paint_neutral(ui: &Ui, theme: &Tokens, button: &ButtonConfiguration<'_>, radius: f32) {
    let s = button.state;
    let opacity = fade(button);
    if s.selected {
        // Lit: the signal wash over a sunk face, edged in the signal.
        let accent = theme.primary.background;
        button.paint_frame(radius, theme.secondary.active, None);
        button.paint_frame(radius, wash(theme, accent), Some(with_opacity(accent, 0.7)));
        focus(theme, button, radius);
        button.paint_content(ui, with_opacity(wash_ink(theme, accent), opacity), false);
        return;
    }
    let background = if live(button) && s.pressed {
        theme.secondary.active
    } else if live(button) && s.hovered {
        theme.secondary.hover
    } else {
        theme.secondary.background
    };
    let background = with_opacity(background, opacity);
    if alone(button, radius) && !(live(button) && s.pressed) {
        face(
            button.painter(),
            button.rect,
            button.corners(radius),
            background,
            theme,
        );
    } else {
        button.paint_frame(radius, background, Some(edge(theme)));
    }
    focus(theme, button, radius);
    button.paint_content(ui, with_opacity(theme.foreground, opacity), false);
}

fn paint_outline(ui: &Ui, theme: &Tokens, button: &ButtonConfiguration<'_>, radius: f32) {
    let s = button.state;
    let tint = tinted(button.tint);
    let ink = tint.map_or(theme.foreground, |tint| tint.fill(theme).background);
    let border = match tint {
        Some(_) => with_opacity(ink, 0.6),
        None => super::blend(edge(theme), theme.foreground, 0.12),
    };
    let wash = if s.selected || (live(button) && s.pressed) {
        with_opacity(ink, 0.14)
    } else if live(button) && s.hovered {
        with_opacity(ink, 0.07)
    } else {
        Color32::TRANSPARENT
    };
    let opacity = fade(button);
    button.paint_frame(radius, wash, Some(with_opacity(border, opacity)));
    focus(theme, button, radius);
    button.paint_content(ui, with_opacity(ink, opacity), false);
}

fn paint_ghost(ui: &Ui, theme: &Tokens, button: &ButtonConfiguration<'_>, radius: f32) {
    let s = button.state;
    let tint = tinted(button.tint);
    let accent = theme.primary.background;
    let mut ink = tint.map_or(theme.foreground, |tint| tint.fill(theme).background);
    let background = if s.selected {
        if tint.is_none() {
            ink = wash_ink(theme, accent);
        }
        wash(theme, accent)
    } else if live(button) && s.pressed {
        theme.secondary.active
    } else if live(button) && s.hovered {
        theme.secondary.hover
    } else {
        Color32::TRANSPARENT
    };
    button.paint_frame(radius, background, None);
    focus(theme, button, radius);
    button.paint_content(ui, with_opacity(ink, fade(button)), false);
}

fn paint_text(ui: &Ui, theme: &Tokens, button: &ButtonConfiguration<'_>, link: bool) {
    let s = button.state;
    let tint = tinted(button.tint);
    let mut ink = match (tint, link) {
        (Some(tint), _) => tint.fill(theme).background,
        (None, true) => theme.link,
        (None, false) => theme.foreground,
    };
    if link && s.hovered && tint.is_none() {
        ink = theme.link_hover;
    }
    if s.pressed {
        ink = with_opacity(ink, 0.7);
    }
    focus(theme, button, 2.0);
    button.paint_content(
        ui,
        with_opacity(ink, fade(button)),
        link && s.hovered && s.enabled,
    );
}

fn focus(theme: &Tokens, button: &ButtonConfiguration<'_>, radius: f32) {
    if button.state.focused {
        focus_ring(button.painter(), button.rect, radius, theme);
    }
}
