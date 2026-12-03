//! Signal's buttons: keys that stand on a lip and sink when pressed.

use egui::{Color32, FontId, Rect, Ui, vec2};

use super::{
    KeyColors, edge, focus_ring, font, key, lip, lit_bar, neutral_key, signal_ink, tinted_key,
};
use crate::color::with_opacity;
use crate::typography::Weight;
use crate::{ButtonConfiguration, ButtonStyle, ControlSizes, Size, Tint, Tokens, tokens};

/// Signal's buttons. Each variant draws what the
/// [`button_styles`](crate::button_styles) style of the same name asks
/// for.
///
/// A standard button is a key: a face standing on a two-point lip, with
/// machined corners (the look's radius, 5 points). Neutral keys are
/// white on bone in light and graphite on black in dark; a tinted key (a
/// primary or destructive role) is filled with its tint, the primary one
/// the signal orange with dark ink on it. Pressing one sinks its face
/// onto its lip and the label sinks with it; a selected key stays down,
/// its face held darker in light and lighter in dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Button {
    /// A neutral key, or one filled with its tint.
    #[default]
    Standard,
    /// A hairline outline with no lip, in its tint's colour when it has
    /// one.
    Outline,
    /// Nothing until hovered; while selected, a neutral fill with the lit
    /// bar at its leading edge, as a sidebar marks the current row.
    Ghost,
    /// Signal-coloured text, underlined while hovered.
    Link,
    /// Plain text that dims while pressed.
    Plain,
}

impl ButtonStyle for Button {
    fn paint(&self, ui: &Ui, button: &ButtonConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let radius = radius(&theme, button);
        if button.paint_colors(ui, &theme, radius) {
            return;
        }
        match self {
            Self::Standard => paint_key(ui, &theme, button, radius),
            Self::Outline => paint_outline(ui, &theme, button, radius),
            Self::Ghost => paint_ghost(ui, &theme, button, radius),
            Self::Link | Self::Plain => paint_text(ui, &theme, button, *self == Self::Link),
        }
    }

    fn padding(&self, controls: &ControlSizes, size: Size, compact: bool) -> f32 {
        if matches!(self, Self::Link | Self::Plain) {
            return 0.0;
        }
        crate::button::compact_padding(controls.paddings[size], compact)
    }

    fn seamless_split(&self) -> bool {
        matches!(self, Self::Ghost | Self::Link | Self::Plain)
    }

    fn cursor(&self) -> Option<egui::CursorIcon> {
        matches!(self, Self::Link | Self::Plain).then_some(egui::CursorIcon::PointingHand)
    }

    fn font(&self, ctx: &egui::Context, theme: &Tokens, size: Size, tint: Option<Tint>) -> FontId {
        let prominent = *self == Self::Standard && tint.is_some_and(|tint| tint != Tint::Secondary);
        let weight = if prominent {
            Weight::SemiBold
        } else {
            Weight::Medium
        };
        font(ctx, theme.shape.controls.text_sizes[size], weight)
    }

    fn split_divider(&self, theme: &Tokens, button: &ButtonConfiguration<'_>) -> Option<Color32> {
        match (self, button.tint) {
            (Self::Standard, Some(tint)) if tint != Tint::Secondary => {
                Some(with_opacity(tint.fill(theme).foreground, 0.25))
            }
            (Self::Standard, _) => Some(edge(theme)),
            _ => None,
        }
    }
}

/// The look's radius, unless the button names corners of its own.
fn radius(theme: &Tokens, button: &ButtonConfiguration<'_>) -> f32 {
    if (button.corner_radius - theme.shape.radius).abs() >= f32::EPSILON {
        // A pill asked for by name keeps its round ends.
        return button.corner_radius.min(button.rect.height() / 2.0);
    }
    theme.shape.radius
}

/// How much a disabled or busy button fades.
fn fade(button: &ButtonConfiguration<'_>) -> f32 {
    if !button.state.enabled {
        0.45
    } else if button.loading {
        0.7
    } else {
        1.0
    }
}

fn paint_key(ui: &Ui, theme: &Tokens, button: &ButtonConfiguration<'_>, radius: f32) {
    let s = button.state;
    let live = s.enabled && !button.loading;
    let tint = button.tint.filter(|tint| *tint != Tint::Secondary);
    let opacity = fade(button);
    let (colors, ink) = match tint {
        Some(tint) => {
            let fill = tint.fill(theme);
            let face = if s.selected {
                fill.selected(theme.dark)
            } else if live && s.hovered && !s.pressed {
                fill.hover
            } else {
                fill.background
            };
            (tinted_key(theme, face), fill.foreground)
        }
        None => {
            let mut colors = neutral_key(theme, live && s.hovered);
            if s.selected {
                colors.face = crate::color::held(
                    neutral_key(theme, false).face,
                    theme.dark,
                    theme.foreground,
                );
            }
            (colors, theme.foreground)
        }
    };
    let colors = KeyColors {
        face: with_opacity(colors.face, opacity),
        lip: with_opacity(colors.lip, opacity),
        edge: colors.edge.map(|edge| with_opacity(edge, opacity)),
    };
    let depth = lip(button.size);
    let down = s.selected || (live && s.pressed);
    let corners = button.corners(radius);
    let face = key(
        button.painter(),
        button.rect,
        corners,
        colors,
        depth,
        if down { 1.0 } else { 0.0 },
        theme,
    );
    if s.selected && tint.is_none() {
        // A key held down lights its signal along the bottom of its face.
        lit_bar(
            button.painter(),
            under_label(face),
            theme.primary.background,
            theme,
        );
    }
    focus(theme, button, radius);
    let offset = vec2(0.0, face.center().y - button.rect.center().y);
    button.paint_content_offset(ui, with_opacity(ink, opacity), false, offset);
}

fn paint_outline(ui: &Ui, theme: &Tokens, button: &ButtonConfiguration<'_>, radius: f32) {
    let s = button.state;
    let live = s.enabled && !button.loading;
    let tint = button.tint.filter(|tint| *tint != Tint::Secondary);
    let ink = tint.map_or(theme.foreground, |tint| {
        signal_ink(theme, tint.fill(theme).background)
    });
    let border = match tint {
        Some(_) => with_opacity(ink, 0.6),
        None => with_opacity(theme.foreground, if theme.dark { 0.28 } else { 0.3 }),
    };
    let wash = if s.selected || (live && s.pressed) {
        with_opacity(ink, 0.12)
    } else if live && s.hovered {
        with_opacity(ink, 0.06)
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
    let live = s.enabled && !button.loading;
    let tint = button.tint.filter(|tint| *tint != Tint::Secondary);
    let ink = tint.map_or(theme.foreground, |tint| {
        signal_ink(theme, tint.fill(theme).background)
    });
    let background = if s.selected || (live && s.pressed) {
        theme.secondary.background
    } else if live && s.hovered {
        with_opacity(theme.secondary.background, 0.7)
    } else {
        Color32::TRANSPARENT
    };
    let opacity = fade(button);
    button.paint_frame(radius, background, None);
    if s.selected {
        let rect = button.rect;
        // A row-wide button (a sidebar's) is lit at its leading edge; a
        // small one under its label, as a latched key is.
        let bar = if rect.width() >= ROW_WIDTH {
            Rect::from_min_max(
                egui::pos2(rect.left() + 3.0, rect.top() + 7.0),
                egui::pos2(rect.left() + 6.0, rect.bottom() - 7.0),
            )
        } else {
            under_label(rect)
        };
        lit_bar(button.painter(), bar, theme.primary.background, theme);
    }
    focus(theme, button, radius);
    button.paint_content(ui, with_opacity(ink, opacity), false);
}

fn paint_text(ui: &Ui, theme: &Tokens, button: &ButtonConfiguration<'_>, link: bool) {
    let s = button.state;
    let tint = button.tint.filter(|tint| *tint != Tint::Secondary);
    let mut ink = match (tint, link) {
        (Some(tint), _) => signal_ink(theme, tint.fill(theme).background),
        (None, true) => theme.link.rest,
        (None, false) => theme.foreground,
    };
    if link && s.hovered && tint.is_none() {
        ink = theme.link.hover;
    }
    if s.pressed {
        ink = with_opacity(ink, 0.7);
    }
    let ink = with_opacity(ink, fade(button));
    focus(theme, button, 3.0);
    button.paint_content(ui, ink, link && s.hovered && s.enabled);
}

fn focus(theme: &Tokens, button: &ButtonConfiguration<'_>, radius: f32) {
    if button.state.keyboard_focused {
        focus_ring(button.painter(), button.rect, radius, theme);
    }
}

/// How wide a ghost button must be to count as a row, lit at its leading
/// edge rather than under its label.
const ROW_WIDTH: f32 = 120.0;

/// The lit bar under a key's or a small button's label: short, two
/// points tall, just above the bottom of the face.
pub(crate) fn under_label(face: Rect) -> Rect {
    Rect::from_center_size(
        egui::pos2(face.center().x, face.bottom() - 2.5),
        vec2((face.width() * 0.3).clamp(8.0, 16.0), 2.0),
    )
}
