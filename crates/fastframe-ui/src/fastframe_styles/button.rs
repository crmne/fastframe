//! fastframe's buttons: pills, raised when they are the thing to press.

use egui::{Color32, CornerRadius, FontId, Stroke, Ui};

use super::{edge, focus_ring, font, raised, selection_wash};
use crate::color::with_opacity;
use crate::typography::Weight;
use crate::{ButtonConfiguration, ButtonStyle, Size, Tint, Tokens, theme};

/// fastframe's buttons. Each variant draws what the
/// [`button_styles`](crate::button_styles) style of the same name asks
/// for.
///
/// Labelled buttons are pills (ZapFast's and Spotifast's), 28 points tall
/// at the default size. A plain button is a raised neutral surface; a
/// tinted one (a primary or destructive role) is filled with its tint,
/// lit along its top edge and set in semibold. Pressing one sinks it: the
/// shadow goes and the fill darkens. A selected one, or one whose menu is
/// open, stays sunk, its fill held darker in light and lighter in dark.
/// A button that names its own corners
/// with [`Button::rounded`](crate::Button::rounded) keeps them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Button {
    /// Raised neutral, or filled with its tint.
    #[default]
    Standard,
    /// A hairline outline, in its tint's colour when it has one.
    Outline,
    /// Nothing until hovered; the accent wash while selected.
    Ghost,
    /// Accent text, underlined while hovered.
    Link,
    /// Plain text that dims while pressed.
    Plain,
}

impl ButtonStyle for Button {
    fn paint(&self, ui: &Ui, button: &ButtonConfiguration<'_>) {
        let theme = theme(ui.ctx());
        let radius = radius(&theme, button);
        match self {
            Self::Standard => match button.tint.filter(|tint| *tint != Tint::Secondary) {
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
        // About half the height, so the pill's ends stay round around the
        // label rather than crowding it.
        let padding = match size {
            Size::XSmall => 8.0,
            Size::Small => 10.0,
            Size::Medium => 14.0,
            Size::Large => 16.0,
        };
        if compact { padding * 0.7 } else { padding }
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
        font(ctx, theme.shape.controls.text_size(size), weight)
    }

    fn split_divider(&self, theme: &Tokens, button: &ButtonConfiguration<'_>) -> Option<Color32> {
        match (self, button.tint) {
            (Self::Standard, Some(tint)) if tint != Tint::Secondary => {
                Some(with_opacity(tint.fill(theme).foreground, 0.3))
            }
            (Self::Standard, _) => Some(edge(theme)),
            _ => None,
        }
    }
}

/// A pill, unless the button names corners of its own.
fn radius(theme: &Tokens, button: &ButtonConfiguration<'_>) -> f32 {
    if (button.corner_radius - theme.shape.radius).abs() >= f32::EPSILON {
        return button.corner_radius;
    }
    // In a vertical group the outer corners are a top or a bottom edge's,
    // where a pill's would bulge: they take the large radius instead.
    let c = button.corners(1.0);
    let vertical = (c.nw > 0 && c.ne > 0 && c.sw == 0) || (c.sw > 0 && c.se > 0 && c.nw == 0);
    if vertical {
        theme.shape.radius_lg
    } else {
        button.rect.height() / 2.0
    }
}

/// Whether the button stands alone, with all its corners round: one in a
/// [`ButtonGroup`](crate::ButtonGroup) is drawn flat, as part of the
/// group's one surface.
fn alone(button: &ButtonConfiguration<'_>, radius: f32) -> bool {
    button.corners(radius) == CornerRadius::from(radius)
}

/// How much a disabled or busy button fades.
fn fade(button: &ButtonConfiguration<'_>) -> f32 {
    if !button.state.enabled {
        0.45
    } else if button.state.loading {
        0.7
    } else {
        1.0
    }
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
    let live = s.enabled && !s.loading;
    let background = if live && s.pressed {
        fill.active
    } else if s.selected {
        fill.selected(theme.dark)
    } else if live && s.hovered {
        fill.hover
    } else {
        fill.background
    };
    let opacity = fade(button);
    let background = with_opacity(background, opacity);
    let corners = button.corners(radius);
    if alone(button, radius) && live && !s.pressed && !s.selected {
        raised(button.painter(), button.rect, corners, background, theme);
        // Light from above: a faint white line along the top, inset by
        // the radius so it follows the pill (TonePush's primary button).
        let top = button.rect.top() + 0.5;
        let inset = radius.min(button.rect.width() / 2.0);
        button.painter().hline(
            (button.rect.left() + inset)..=(button.rect.right() - inset),
            top,
            Stroke::new(
                1.0,
                Color32::from_white_alpha(if theme.dark { 40 } else { 56 }),
            ),
        );
    } else {
        button.paint_frame(radius, background, None);
    }
    paint_selected_edge(theme, button, radius);
    focus(theme, button, radius);
    button.paint_content(ui, with_opacity(fill.foreground, opacity), false);
}

fn paint_neutral(ui: &Ui, theme: &Tokens, button: &ButtonConfiguration<'_>, radius: f32) {
    let s = button.state;
    let live = s.enabled && !s.loading;
    let surface = if theme.dark {
        theme.secondary.background
    } else {
        theme.popover
    };
    let background = if live && s.pressed {
        theme.secondary.active
    } else if s.selected {
        crate::color::held(surface, theme.dark, theme.foreground)
    } else if live && s.hovered {
        if theme.dark {
            theme.secondary.hover
        } else {
            theme.secondary.background
        }
    } else {
        surface
    };
    let opacity = fade(button);
    let corners = button.corners(radius);
    if alone(button, radius) && live && !s.pressed && !s.selected {
        raised(button.painter(), button.rect, corners, background, theme);
    } else {
        button.paint_frame(radius, with_opacity(background, opacity), Some(edge(theme)));
    }
    focus(theme, button, radius);
    button.paint_content(ui, with_opacity(theme.foreground, opacity), false);
}

fn paint_outline(ui: &Ui, theme: &Tokens, button: &ButtonConfiguration<'_>, radius: f32) {
    let s = button.state;
    let live = s.enabled && !s.loading;
    let tint = button.tint.filter(|tint| *tint != Tint::Secondary);
    let ink = tint.map_or(theme.foreground, |tint| tint.fill(theme).background);
    let border = match tint {
        Some(_) => with_opacity(ink, 0.55),
        None => theme.input,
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
    let live = s.enabled && !s.loading;
    let tint = button.tint.filter(|tint| *tint != Tint::Secondary);
    let ink = tint.map_or(theme.foreground, |tint| tint.fill(theme).background);
    let background = if s.selected {
        selection_wash(theme, theme.primary.background)
    } else if live && s.pressed {
        theme.secondary.active
    } else if live && s.hovered {
        theme.secondary.background
    } else {
        Color32::TRANSPARENT
    };
    let opacity = fade(button);
    button.paint_frame(radius, background, None);
    focus(theme, button, radius);
    button.paint_content(ui, with_opacity(ink, opacity), false);
}

fn paint_text(ui: &Ui, theme: &Tokens, button: &ButtonConfiguration<'_>, link: bool) {
    let s = button.state;
    let tint = button.tint.filter(|tint| *tint != Tint::Secondary);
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
    let ink = with_opacity(ink, fade(button));
    focus(theme, button, 4.0);
    button.paint_content(ui, ink, link && s.hovered && s.enabled);
}

/// A selected filled button keeps its fill, held down, with a ring of its
/// own ink inside, so the state reads by shape as well as colour.
fn paint_selected_edge(theme: &Tokens, button: &ButtonConfiguration<'_>, radius: f32) {
    if button.state.selected {
        let ink = with_opacity(theme.background, 0.6);
        button.painter().rect_stroke(
            button.rect.shrink(2.0),
            button.corners((radius - 2.0).max(0.0)),
            Stroke::new(1.0, ink),
            egui::StrokeKind::Inside,
        );
    }
}

fn focus(theme: &Tokens, button: &ButtonConfiguration<'_>, radius: f32) {
    if button.state.focused {
        focus_ring(button.painter(), button.rect, radius, theme);
    }
}
