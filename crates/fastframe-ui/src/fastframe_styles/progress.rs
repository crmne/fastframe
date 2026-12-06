//! fastframe's progress: a slim pill and the four apps' turning arc.

use egui::{CornerRadius, Pos2, Rect, Stroke, Ui, Vec2, vec2};

use crate::color::with_opacity;
use crate::progress::{LOADING_SECONDS, STILL_LOADING, arc, chasing_arc, sliding_segment};
use crate::{ProgressConfiguration, ProgressStyle, Size, Tokens, progress_styles, tokens};

/// fastframe's progress indicators, for what the
/// [`progress_styles`](crate::progress_styles) style of the same name asks
/// for. Orbit, dots and bars came from the apps already and keep their
/// built-in drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Progress {
    /// A bar with a value, the arc without one.
    #[default]
    Automatic,
    /// A slim pill: the accent over a faint track, four points tall at the
    /// default size.
    Linear,
    /// The arc all four apps spin, three quarters of a turn with round
    /// ends, in the secondary colour; with a value, a [`Progress::Ring`].
    /// The look draws it for [`Progress::Automatic`] without a value, and
    /// leaves [`progress_styles::Circular`], the default spinner, to an app
    /// that names it; name this one to draw the arc in any look.
    Circular,
    /// A round track with the value's arc over it, round ended.
    Ring,
}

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
        Size::XSmall => 12.0,
        Size::Small => 14.0,
        Size::Medium => 16.0,
        Size::Large => 22.0,
    }
}

fn track(theme: &Tokens) -> egui::Color32 {
    with_opacity(theme.foreground, if theme.dark { 0.12 } else { 0.09 })
}

impl ProgressStyle for Progress {
    fn paint(&self, ui: &Ui, progress: &ProgressConfiguration<'_>) {
        let determinate = progress.fraction.is_some();
        match self {
            Self::Automatic if determinate => paint_linear(ui, progress),
            Self::Linear => paint_linear(ui, progress),
            Self::Circular | Self::Automatic if !determinate => paint_spinner(ui, progress),
            _ => paint_ring(ui, progress),
        }
    }

    fn size(&self, size: Size, determinate: bool, width: Option<f32>) -> Vec2 {
        match self {
            Self::Linear => vec2(width.unwrap_or(f32::INFINITY), bar_height(size)),
            Self::Automatic if determinate => {
                vec2(width.unwrap_or(f32::INFINITY), bar_height(size))
            }
            Self::Ring => progress_styles::Ring.size(size, determinate, width),
            Self::Circular | Self::Automatic if determinate => {
                progress_styles::Ring.size(size, determinate, width)
            }
            _ => Vec2::splat(width.unwrap_or_else(|| spinner_side(size)).round()),
        }
    }
}

fn paint_linear(ui: &Ui, progress: &ProgressConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let rect = progress.rect;
    let color = progress.color_or(theme.controls.progress_bar);
    let radius = CornerRadius::from(rect.height() / 2.0);
    let painter = progress.painter();
    painter.rect_filled(rect, radius, track(&theme));
    let (from, to) = match progress.fraction {
        Some(fraction) => (0.0, fraction.clamp(0.0, 1.0)),
        None if progress.still => STILL_LOADING,
        None => sliding_segment(progress.phase(LOADING_SECONDS)),
    };
    if to > from {
        let left = rect.left() + from * rect.width();
        // Never thinner than the bar is tall, so a sliver stays a dot.
        let right = (rect.left() + to * rect.width()).max(left + rect.height());
        let fill = Rect::from_x_y_ranges(left..=right.min(rect.right()), rect.y_range());
        painter.rect_filled(fill, radius, color);
    }
}

/// An arc from `from` to `to` (fractions of a turn from twelve o'clock)
/// with round ends.
fn round_arc(
    painter: &egui::Painter,
    centre: Pos2,
    radius: f32,
    from: f32,
    to: f32,
    stroke: Stroke,
) {
    if to - from <= 0.0 {
        return;
    }
    arc(painter, centre, radius, from, to, stroke);
    if to - from < 1.0 {
        for turn in [from, to] {
            let angle = turn * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            let end = centre + radius * vec2(angle.cos(), angle.sin());
            painter.circle_filled(end, stroke.width / 2.0, stroke.color);
        }
    }
}

fn paint_spinner(ui: &Ui, progress: &ProgressConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let rect = progress.rect;
    let side = rect.width().min(rect.height());
    let thickness = (side * 0.13).clamp(1.5, 3.0);
    let radius = (side - thickness) / 2.0;
    let color = progress.color_or(theme.muted_foreground);
    // One turn every 0.8 seconds, as the apps' spinners do: an eighth
    // of a turn a step, ten steps a second.
    let start = progress.phase(0.8);
    round_arc(
        progress.painter(),
        rect.center(),
        radius,
        start,
        start + 0.72,
        Stroke::new(thickness, color),
    );
}

fn paint_ring(ui: &Ui, progress: &ProgressConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let side = progress.rect.width();
    let color = progress.color_or(theme.controls.progress_bar);
    let thickness = (side * 0.14).clamp(1.5, 4.0);
    let radius = (side - thickness) / 2.0;
    let centre = progress.rect.center();
    let painter = progress.painter();
    arc(
        painter,
        centre,
        radius,
        0.0,
        1.0,
        Stroke::new(thickness, track(&theme)),
    );
    let (from, to) = match progress.fraction {
        Some(fraction) => (0.0, fraction.clamp(0.0, 1.0)),
        None if progress.still => STILL_LOADING,
        None => chasing_arc(progress.phase(LOADING_SECONDS)),
    };
    round_arc(
        painter,
        centre,
        radius,
        from,
        to,
        Stroke::new(thickness, color),
    );
    progress.paint_text(centre, theme.foreground);
}
