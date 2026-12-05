//! Signal's tab bars: a lit bar under the chosen tab, a tray whose chosen
//! key is lit, keys and outlines.

use egui::{Color32, CornerRadius, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

use super::{focus_ring, key, lit_bar, neutral_key, selection_wash, signal_ink, tinted_key, well};
use crate::color::with_opacity;
use crate::{Size, TabBarConfiguration, TabBarStyle, TabConfiguration, TabMetrics, Tokens, tokens};

/// Signal's tab bars, for what the
/// [`tab_bar_styles`](crate::tab_bar_styles) style of the same name asks
/// for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabBar {
    /// The chosen tab in the ink over a lit bar of the signal that
    /// slides between tabs, the rest in the secondary colour, all over a
    /// hairline.
    #[default]
    Standard,
    /// Outlined tabs with machined corners; the chosen one's outline and
    /// wash in the signal.
    Outline,
    /// Tabs that are keys when chosen: a raised neutral key behind the
    /// chosen one, nothing behind the rest.
    Pill,
    /// A sunken tray whose chosen key is lit with the signal, as the
    /// segmented [`Picker`](super::Picker) is.
    Segmented,
    /// The same as [`TabBar::Standard`].
    Underline,
}

impl TabBar {
    fn underlined(self) -> bool {
        matches!(self, Self::Standard | Self::Underline)
    }
}

const TRACK_RADIUS: f32 = 6.0;
const INSET: f32 = 3.0;

impl TabBarStyle for TabBar {
    fn metrics(&self, size: Size) -> TabMetrics {
        let control = super::height(size);
        let padding = match size {
            Size::XSmall => 8.0,
            Size::Small => 10.0,
            Size::Medium => 12.0,
            Size::Large => 14.0,
        };
        match self {
            // As tall as a control, as shadcn's underlined tabs are at the
            // medium size, so the lit bar sits about ten points under the
            // labels' baseline rather than a gap away from them.
            Self::Standard | Self::Underline => TabMetrics {
                height: control,
                inner_height: control,
                padding: 0.0,
                gap: match size {
                    Size::XSmall => 12.0,
                    Size::Small => 14.0,
                    Size::Medium => 18.0,
                    Size::Large => 22.0,
                },
                bar_padding: 0.0,
            },
            Self::Segmented => TabMetrics {
                height: control,
                inner_height: control - 2.0 * INSET,
                padding,
                gap: 0.0,
                bar_padding: INSET,
            },
            Self::Pill | Self::Outline => TabMetrics {
                height: control,
                inner_height: control,
                padding,
                gap: if *self == Self::Pill { 2.0 } else { 6.0 },
                bar_padding: 0.0,
            },
        }
    }

    fn paint(&self, ui: &Ui, tab: &TabConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let s = tab.state;
        let rect = tab.rect;
        let painter = tab.painter();
        let radius = match self {
            Self::Segmented => TRACK_RADIUS - INSET,
            Self::Standard | Self::Underline => 4.0,
            Self::Pill | Self::Outline => theme.shape.radius,
        };
        let shape = if *self == Self::Segmented {
            Rect::from_center_size(rect.center(), vec2(rect.width(), tab.inner_height))
        } else {
            rect
        };
        match self {
            Self::Outline => {
                let accent = theme.primary.background;
                let (fill, edge) = if s.selected {
                    (selection_wash(&theme, accent), with_opacity(accent, 0.7))
                } else if s.hovered && s.enabled {
                    (
                        theme.secondary.background,
                        with_opacity(theme.foreground, 0.3),
                    )
                } else {
                    (Color32::TRANSPARENT, with_opacity(theme.foreground, 0.22))
                };
                painter.rect(
                    shape,
                    CornerRadius::from(radius),
                    fill,
                    Stroke::new(1.0, edge),
                    StrokeKind::Inside,
                );
            }
            // A segment under the pointer only brightens its label, so
            // nothing but the lit key stands in the tray.
            Self::Pill if !s.selected && s.hovered && s.enabled => {
                painter.rect_filled(
                    shape,
                    CornerRadius::from(radius),
                    with_opacity(theme.foreground, 0.06),
                );
            }
            _ => {}
        }
        let ink = ink(&theme, *self, s.selected, s.hovered && s.enabled);
        let ink = if s.enabled {
            ink
        } else {
            with_opacity(ink, 0.45)
        };
        tab.paint_content(ui, &theme, ink);
        if s.keyboard_focused {
            let ring = if self.underlined() {
                shape.shrink2(vec2(-4.0, 6.0))
            } else {
                shape
            };
            focus_ring(painter, ring, radius, &theme);
        }
    }

    fn spans_width(&self) -> bool {
        self.underlined()
    }

    fn paint_bar(&self, ui: &Ui, bar: &TabBarConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let painter = bar.painter();
        match self {
            Self::Standard | Self::Underline => {
                let rect = super::snap(painter, bar.rect);
                let width = super::hairline(painter);
                painter.hline(
                    rect.x_range(),
                    rect.bottom() - width / 2.0,
                    Stroke::new(width, theme.border),
                );
            }
            Self::Segmented => {
                well(
                    painter,
                    bar.rect,
                    CornerRadius::from(TRACK_RADIUS),
                    theme.tab.bar_segmented,
                    with_opacity(theme.foreground, 0.07),
                    &theme,
                );
            }
            Self::Pill | Self::Outline => {}
        }
    }

    fn slides(&self) -> bool {
        !matches!(self, Self::Outline)
    }

    fn paint_indicator(&self, ui: &Ui, bar: &TabBarConfiguration<'_>, rect: Rect) {
        let theme = tokens(ui.ctx());
        let painter = bar.strip_painter();
        match self {
            Self::Standard | Self::Underline => {
                let lit = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 2.0), rect.max);
                lit_bar(painter, lit, theme.primary.background, &theme);
            }
            Self::Segmented => {
                let inner = Rect::from_center_size(
                    rect.center(),
                    vec2(rect.width(), bar.metrics.inner_height),
                );
                key(
                    painter,
                    inner,
                    CornerRadius::from(TRACK_RADIUS - INSET),
                    tinted_key(&theme, theme.primary.background),
                    1.5,
                    0.0,
                    &theme,
                );
            }
            Self::Pill => {
                key(
                    painter,
                    rect,
                    CornerRadius::from(theme.shape.radius),
                    neutral_key(&theme, false),
                    super::lip(bar.size),
                    0.0,
                    &theme,
                );
            }
            Self::Outline => {}
        }
    }
}

/// A tab's text colour: the ink when chosen (dark ink on the lit key of
/// a segmented bar, the signal on an outlined one), the secondary colour
/// otherwise, brightening under the pointer.
fn ink(theme: &Tokens, bar: TabBar, selected: bool, hovered: bool) -> Color32 {
    match (bar, selected) {
        (TabBar::Segmented, true) => theme.primary.foreground,
        (TabBar::Outline, true) => signal_ink(theme, theme.primary.background),
        (_, true) => theme.foreground,
        (_, false) if hovered => super::blend(theme.muted_foreground, theme.foreground, 0.6),
        (_, false) => theme.muted_foreground,
    }
}
