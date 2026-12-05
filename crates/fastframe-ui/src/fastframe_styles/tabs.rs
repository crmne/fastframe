//! fastframe's tab bars: underlined tabs, a lifted segment, pills.

use egui::{Color32, CornerRadius, Rect, Stroke, StrokeKind, Ui, pos2};

use super::{focus_ring, raised, selection_wash};
use crate::color::with_opacity;
use crate::{Size, TabBarConfiguration, TabBarStyle, TabConfiguration, TabMetrics, Tokens, tokens};

/// fastframe's tab bars, for what the
/// [`tab_bar_styles`](crate::tab_bar_styles) style of the same name asks
/// for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabBar {
    /// Underlined tabs (TonePush's): the chosen one in the ink over a
    /// two-point bar of it that slides, the rest in the secondary colour,
    /// all over a hairline.
    #[default]
    Standard,
    /// Pills with a hairline outline; the chosen one raised.
    Outline,
    /// Pills; the chosen one washed with the accent.
    Pill,
    /// A sunken track whose chosen segment is lifted off it, as the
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

const TRACK_RADIUS: f32 = 8.0;

/// The gap between the track's edge and the lifted segment, as the
/// segmented picker leaves.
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
            // medium size, so the line sits about ten points under the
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
                gap: if *self == Self::Pill { 4.0 } else { 6.0 },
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
            Self::Pill | Self::Outline => rect.height() / 2.0,
            Self::Standard | Self::Underline => 4.0,
        };
        let shape = if *self == Self::Segmented {
            Rect::from_center_size(rect.center(), egui::vec2(rect.width(), tab.inner_height))
        } else {
            rect
        };
        match self {
            Self::Outline => {
                if s.selected {
                    let fill = if theme.dark {
                        theme.secondary.background
                    } else {
                        theme.popover
                    };
                    raised(painter, shape, CornerRadius::from(radius), fill, &theme);
                } else {
                    let fill = if s.hovered && s.enabled {
                        theme.secondary.background
                    } else {
                        Color32::TRANSPARENT
                    };
                    painter.rect(
                        shape,
                        CornerRadius::from(radius),
                        fill,
                        Stroke::new(1.0, theme.input),
                        StrokeKind::Inside,
                    );
                }
            }
            // A segment under the pointer only brightens its label, so
            // nothing but the chosen one stands on the track.
            Self::Pill if !s.selected && s.hovered && s.enabled => {
                painter.rect_filled(
                    shape,
                    CornerRadius::from(radius),
                    with_opacity(theme.foreground, 0.05),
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
                shape.shrink2(egui::vec2(-4.0, 6.0))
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
                    CornerRadius::from(TRACK_RADIUS),
                    theme.tab.bar_segmented,
                    Stroke::new(1.0, with_opacity(theme.foreground, 0.07)),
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
        match self {
            Self::Standard | Self::Underline => {
                painter.rect_filled(
                    Rect::from_min_max(pos2(rect.left(), rect.bottom() - 2.0), rect.max),
                    CornerRadius::same(1),
                    theme.foreground,
                );
            }
            Self::Segmented => {
                let inner = Rect::from_center_size(
                    rect.center(),
                    egui::vec2(rect.width(), bar.metrics.inner_height),
                );
                let fill = if theme.dark {
                    theme.tab.active
                } else {
                    theme.popover
                };
                raised(
                    painter,
                    inner,
                    CornerRadius::from(TRACK_RADIUS - INSET),
                    fill,
                    &theme,
                );
            }
            Self::Pill => {
                painter.rect_filled(
                    rect,
                    CornerRadius::from(rect.height() / 2.0),
                    selection_wash(&theme, theme.primary.background),
                );
            }
            Self::Outline => {}
        }
    }
}

/// A tab's text colour: the ink when chosen (the accent's for a pill),
/// the secondary colour otherwise, brightening under the pointer.
fn ink(theme: &Tokens, bar: TabBar, selected: bool, hovered: bool) -> Color32 {
    match (bar, selected) {
        (TabBar::Pill, true) => {
            if theme.dark {
                theme.primary.background
            } else {
                super::blend(theme.primary.background, theme.foreground, 0.2)
            }
        }
        (_, true) => theme.foreground,
        (_, false) if hovered => super::blend(theme.muted_foreground, theme.foreground, 0.6),
        (_, false) => theme.muted_foreground,
    }
}
