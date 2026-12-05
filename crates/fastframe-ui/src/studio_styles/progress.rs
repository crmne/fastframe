//! Studio's progress: a slim meter and a gauge.

use egui::{CornerRadius, Rect, Stroke, StrokeKind, Ui, Vec2, vec2};

use crate::color::with_opacity;
use crate::progress::{LOADING_SECONDS, STILL_LOADING, arc, sliding_segment};
use crate::{ProgressConfiguration, ProgressStyle, Size, Tokens, tokens};

/// Studio's progress indicators, for what the
/// [`progress_styles`](crate::progress_styles) style of the same name asks
/// for. Orbit, dots and bars keep their built-in drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Progress {
    /// A meter with a value, the spinning arc without one.
    #[default]
    Automatic,
    /// A slim meter: the signal colour in a sunken track with square-ish
    /// ends, three points tall at the default size.
    Linear,
    /// A thin arc turning over a faint full track; with a value, a
    /// [`Progress::Ring`]. The look draws it for [`Progress::Automatic`]
    /// without a value, and leaves
    /// [`progress_styles::Circular`](crate::progress_styles::Circular),
    /// the default spinner, to an app that names it; name this one to draw
    /// the arc in any look.
    Circular,
    /// A gauge: three quarters of a turn from seven to five o'clock, as a
    /// knob's travel is drawn, filled to the value.
    Ring,
}

/// Where a gauge starts, in turns from twelve o'clock (seven thirty).
const GAUGE_START: f32 = -0.375;
/// How much of a turn a gauge sweeps.
const GAUGE_SWEEP: f32 = 0.75;

fn bar_height(size: Size) -> f32 {
    match size {
        Size::XSmall => 2.0,
        Size::Small => 3.0,
        Size::Medium => 4.0,
        Size::Large => 6.0,
    }
}

fn spinner_side(size: Size) -> f32 {
    match size {
        Size::XSmall => 10.0,
        Size::Small => 12.0,
        Size::Medium => 14.0,
        Size::Large => 18.0,
    }
}

fn ring_side(size: Size) -> f32 {
    match size {
        Size::XSmall => 18.0,
        Size::Small => 24.0,
        Size::Medium => 32.0,
        Size::Large => 44.0,
    }
}

/// A meter's sunken track.
fn track(theme: &Tokens) -> egui::Color32 {
    if theme.dark {
        super::well(theme)
    } else {
        with_opacity(theme.foreground, 0.1)
    }
}

/// A gauge's track: thin enough that a well would vanish, so a faint
/// line of the ink instead.
fn gauge_track(theme: &Tokens) -> egui::Color32 {
    with_opacity(theme.foreground, if theme.dark { 0.13 } else { 0.11 })
}

impl ProgressStyle for Progress {
    fn paint(&self, ui: &Ui, progress: &ProgressConfiguration<'_>) {
        let determinate = progress.fraction.is_some();
        match self {
            Self::Automatic if determinate => paint_linear(ui, progress),
            Self::Linear => paint_linear(ui, progress),
            Self::Circular | Self::Automatic if !determinate => paint_spinner(ui, progress),
            _ => paint_gauge(ui, progress),
        }
    }

    fn size(&self, size: Size, determinate: bool, width: Option<f32>) -> Vec2 {
        match self {
            Self::Linear => vec2(width.unwrap_or(f32::INFINITY), bar_height(size)),
            Self::Automatic if determinate => {
                vec2(width.unwrap_or(f32::INFINITY), bar_height(size))
            }
            Self::Ring => Vec2::splat(width.unwrap_or_else(|| ring_side(size)).round()),
            Self::Circular | Self::Automatic if determinate => {
                Vec2::splat(width.unwrap_or_else(|| ring_side(size)).round())
            }
            _ => Vec2::splat(width.unwrap_or_else(|| spinner_side(size)).round()),
        }
    }
}

fn paint_linear(ui: &Ui, progress: &ProgressConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let rect = progress.rect;
    let color = progress.color_or(theme.controls.progress_bar);
    let radius = CornerRadius::from(1.0_f32.min(rect.height() / 2.0));
    let painter = progress.painter();
    painter.rect_filled(rect, radius, track(&theme));
    let (from, to) = match progress.fraction {
        Some(fraction) => (0.0, fraction.clamp(0.0, 1.0)),
        None if progress.still => STILL_LOADING,
        None => sliding_segment(progress.phase(LOADING_SECONDS)),
    };
    if to > from {
        let left = rect.left() + from * rect.width();
        let right = (rect.left() + to * rect.width()).max(left + 2.0);
        let fill = Rect::from_x_y_ranges(left..=right.min(rect.right()), rect.y_range());
        painter.rect_filled(fill, radius, color);
    }
    if theme.dark && rect.height() >= 4.0 {
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, super::edge(&theme)),
            StrokeKind::Outside,
        );
    }
}

fn paint_spinner(ui: &Ui, progress: &ProgressConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let rect = progress.rect;
    let side = rect.width().min(rect.height());
    let thickness = (side * 0.12).clamp(1.25, 2.5);
    let radius = (side - thickness) / 2.0;
    let color = progress.color_or(theme.foreground);
    let painter = progress.painter();
    arc(
        painter,
        rect.center(),
        radius,
        0.0,
        1.0,
        Stroke::new(thickness, with_opacity(color, 0.15)),
    );
    // A quarter turn, once round every 0.7 seconds.
    let start = progress.phase(0.7);
    arc(
        painter,
        rect.center(),
        radius,
        start,
        start + 0.28,
        Stroke::new(thickness, with_opacity(color, 0.85)),
    );
}

fn paint_gauge(ui: &Ui, progress: &ProgressConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let side = progress.rect.width();
    let color = progress.color_or(theme.controls.progress_bar);
    let thickness = (side * 0.09).clamp(2.0, 4.0);
    let radius = (side - thickness) / 2.0 - 0.5;
    let centre = progress.rect.center();
    let painter = progress.painter();
    arc(
        painter,
        centre,
        radius,
        GAUGE_START,
        GAUGE_START + GAUGE_SWEEP,
        Stroke::new(thickness, gauge_track(&theme)),
    );
    let (from, to) = match progress.fraction {
        Some(fraction) => (0.0, fraction.clamp(0.0, 1.0)),
        None if progress.still => STILL_LOADING,
        // An open gauge has ends, so its segment steps along it as a bar's
        // does rather than round.
        None => sliding_segment(progress.phase(LOADING_SECONDS)),
    };
    if to > from {
        arc(
            painter,
            centre,
            radius,
            GAUGE_START + GAUGE_SWEEP * from,
            GAUGE_START + GAUGE_SWEEP * to,
            Stroke::new(thickness, color),
        );
    }
    // The pointer: a short tick at the value, as a knob's line.
    if progress.fraction.is_some() {
        let angle =
            (GAUGE_START + GAUGE_SWEEP * to) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let direction = vec2(angle.cos(), angle.sin());
        painter.line_segment(
            [
                centre + direction * (radius - thickness * 1.8),
                centre + direction * (radius + thickness * 0.5),
            ],
            Stroke::new(1.5, theme.foreground),
        );
    }
    progress.paint_text(centre, theme.foreground);
}
