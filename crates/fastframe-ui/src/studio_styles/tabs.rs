//! Studio's tab bars: tabs over a seam with a signal underline, a lit
//! segment, square-ish chips.

use egui::{Color32, CornerRadius, Rect, Stroke, StrokeKind, Ui, pos2};

use super::{edge, face, focus_ring, wash, wash_ink, well};
use crate::color::with_opacity;
use crate::{Size, TabBarConfiguration, TabBarStyle, TabConfiguration, TabMetrics, Tokens, tokens};

/// Studio's tab bars, for what the [`tab_bar_styles`](crate::tab_bar_styles)
/// style of the same name asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabBar {
    /// Tabs over a seam: the chosen one in the ink over a two-point bar of
    /// the signal colour that slides, the rest in the secondary colour.
    #[default]
    Standard,
    /// Keys edged by a seam; the chosen one a flat face in the ink.
    Outline,
    /// Chips; the chosen one lit with the signal wash.
    Pill,
    /// A sunken strip whose chosen segment is lit, as the segmented
    /// [`Picker`](super::Picker) is.
    Segmented,
    /// The same as [`TabBar::Standard`].
    Underline,
}

impl TabBar {
    fn underlined(self) -> bool {
        matches!(self, Self::Standard | Self::Underline)
    }
}

/// The gap between the well's edge and the lit segment, as the segmented
/// picker leaves.
const SEGMENT_INSET: f32 = 2.0;

impl TabBarStyle for TabBar {
    fn metrics(&self, size: Size) -> TabMetrics {
        let control = super::height(size);
        let padding = match size {
            Size::XSmall => 6.0,
            Size::Small => 8.0,
            Size::Medium => 10.0,
            Size::Large => 12.0,
        };
        match self {
            // As tall as a control, so the line sits about ten points
            // under the labels' baseline, as shadcn's does, rather than a
            // gap away from them.
            Self::Standard | Self::Underline => TabMetrics {
                height: control,
                inner_height: control,
                padding: 0.0,
                gap: match size {
                    Size::XSmall => 10.0,
                    Size::Small => 12.0,
                    Size::Medium => 14.0,
                    Size::Large => 18.0,
                },
                bar_padding: 0.0,
            },
            Self::Segmented => TabMetrics {
                height: control,
                inner_height: control - 2.0 * SEGMENT_INSET,
                padding,
                gap: 0.0,
                bar_padding: SEGMENT_INSET,
            },
            Self::Pill | Self::Outline => TabMetrics {
                height: control,
                inner_height: control,
                padding,
                gap: if *self == Self::Pill { 2.0 } else { 4.0 },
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
            Self::Segmented => (theme.shape.radius - SEGMENT_INSET).max(1.0),
            Self::Pill | Self::Outline => theme.shape.radius,
            Self::Standard | Self::Underline => 2.0,
        };
        let shape = if *self == Self::Segmented {
            Rect::from_center_size(rect.center(), egui::vec2(rect.width(), tab.inner_height))
        } else {
            rect
        };
        match self {
            Self::Outline => {
                if s.selected {
                    face(
                        painter,
                        shape,
                        CornerRadius::from(radius),
                        theme.secondary.background,
                        &theme,
                    );
                } else {
                    let fill = if s.hovered && s.enabled {
                        theme.secondary.hover
                    } else {
                        Color32::TRANSPARENT
                    };
                    painter.rect(
                        shape,
                        CornerRadius::from(radius),
                        fill,
                        Stroke::new(1.0, super::blend(edge(&theme), theme.foreground, 0.1)),
                        StrokeKind::Inside,
                    );
                }
            }
            // A segment under the pointer only brightens its label, so
            // nothing but the lit one stands in the well.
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
            with_opacity(ink, 0.4)
        };
        tab.paint_content(ui, &theme, ink);
        if s.keyboard_focused {
            let ring = if self.underlined() {
                shape.shrink2(egui::vec2(-3.0, 4.0))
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
                painter.rect(
                    bar.rect,
                    CornerRadius::from(theme.shape.radius),
                    well(&theme),
                    Stroke::new(1.0, edge(&theme)),
                    StrokeKind::Inside,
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
        let accent = theme.primary.background;
        match self {
            Self::Standard | Self::Underline => {
                painter.rect_filled(
                    Rect::from_min_max(pos2(rect.left(), rect.bottom() - 2.0), rect.max),
                    CornerRadius::ZERO,
                    accent,
                );
            }
            Self::Segmented => {
                let inner = Rect::from_center_size(
                    rect.center(),
                    egui::vec2(rect.width(), bar.metrics.inner_height),
                );
                painter.rect(
                    inner,
                    CornerRadius::from((theme.shape.radius - SEGMENT_INSET).max(1.0)),
                    wash(&theme, accent),
                    Stroke::new(1.0, with_opacity(accent, 0.5)),
                    StrokeKind::Inside,
                );
            }
            Self::Pill => {
                painter.rect_filled(
                    rect,
                    CornerRadius::from(theme.shape.radius),
                    wash(&theme, accent),
                );
            }
            Self::Outline => {}
        }
    }
}

/// A tab's text colour: the ink when chosen (the signal's for a lit one),
/// the secondary colour otherwise, brightening under the pointer.
fn ink(theme: &Tokens, bar: TabBar, selected: bool, hovered: bool) -> Color32 {
    match (bar, selected) {
        (TabBar::Pill | TabBar::Segmented, true) => wash_ink(theme, theme.primary.background),
        (_, true) => theme.foreground,
        (_, false) if hovered => theme.foreground,
        (_, false) => theme.muted_foreground,
    }
}
