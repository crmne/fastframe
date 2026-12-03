//! Signal's progress: segment meters, like the level meters on a mixer.

use egui::{CornerRadius, Rect, Stroke, Ui, Vec2, pos2, vec2};

use crate::color::with_opacity;
use crate::progress::{LOADING_SECONDS, STILL_LOADING, chasing_arc, sliding_segment};
use crate::{ProgressConfiguration, ProgressStyle, Size, Tokens, progress_styles, tokens};

/// Signal's progress indicators, for what the
/// [`progress_styles`](crate::progress_styles) style of the same name asks
/// for. Every one is drawn in segments that light up, as a level meter
/// on Solco's and TonePush's hardware does. Orbit, dots and bars came
/// from the apps already and keep their built-in drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Progress {
    /// A meter with a value, the dial without one.
    #[default]
    Automatic,
    /// A row of small segments that light with the signal up to the
    /// value, the rest dark.
    Linear,
    /// A dial of eight ticks, one lit and the ones behind it fading, a
    /// step at a time; with a value, a [`Progress::Ring`].
    Circular,
    /// A ring of ticks lit with the signal up to the value.
    Ring,
}

fn bar_height(size: Size) -> f32 {
    match size {
        Size::XSmall => 3.0,
        Size::Small => 4.0,
        Size::Medium => 6.0,
        Size::Large => 8.0,
    }
}

fn segment_width(height: f32) -> f32 {
    (height * 0.5).clamp(2.0, 4.0)
}

const GAP: f32 = 2.0;

fn spinner_side(size: Size) -> f32 {
    match size {
        Size::XSmall => 12.0,
        Size::Small => 14.0,
        Size::Medium => 16.0,
        Size::Large => 22.0,
    }
}

fn track(theme: &Tokens) -> egui::Color32 {
    with_opacity(theme.foreground, if theme.dark { 0.13 } else { 0.11 })
}

impl ProgressStyle for Progress {
    fn paint(&self, ui: &Ui, progress: &ProgressConfiguration<'_>) {
        let determinate = progress.fraction.is_some();
        match self {
            Self::Automatic if determinate => paint_meter(ui, progress),
            Self::Linear => paint_meter(ui, progress),
            Self::Circular | Self::Automatic if !determinate => paint_dial(ui, progress),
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

    fn frame_rate(&self) -> f64 {
        match self {
            // The dial's lit tick steps round a tick a tenth of a second.
            Self::Circular | Self::Automatic => crate::motion::STEPPED_FPS,
            Self::Linear | Self::Ring => crate::motion::SMOOTH_FPS,
        }
    }
}

fn paint_meter(ui: &Ui, progress: &ProgressConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let rect = progress.rect;
    let color = progress.color_or(theme.controls.progress_bar);
    let painter = progress.painter();
    let width = segment_width(rect.height());
    let pitch = width + GAP;
    // Whole segments only, the row centred in the rect, so the meter
    // ends on a segment at both sides.
    let count = (((rect.width() + GAP) / pitch).floor() as usize).max(1);
    let used = count as f32 * pitch - GAP;
    let left = rect.left() + ((rect.width() - used) / 2.0).round();
    let (from, to) = match progress.fraction {
        Some(fraction) => (0.0, fraction.clamp(0.0, 1.0)),
        None if progress.still => STILL_LOADING,
        None => sliding_segment(progress.phase(LOADING_SECONDS)),
    };
    let radius = CornerRadius::from((width / 2.0).min(1.0));
    let off = track(&theme);
    for index in 0..count {
        let x = left + index as f32 * pitch;
        let segment = Rect::from_min_size(pos2(x, rect.top()), vec2(width, rect.height()));
        // A segment lights once the value passes its middle.
        let middle = (index as f32 + 0.5) / count as f32;
        let lit = middle > from && middle <= to;
        painter.rect_filled(segment, radius, if lit { color } else { off });
    }
    if theme.dark && to > from {
        // The lit run glows as one.
        let start = left + (from * count as f32).floor() * pitch;
        let end = left + (to * count as f32).round() * pitch - GAP;
        if end > start {
            super::glow(
                painter,
                Rect::from_x_y_ranges(start..=end, rect.y_range()),
                radius,
                with_opacity(color, 0.45),
                &theme,
            );
        }
    }
}

fn paint_dial(ui: &Ui, progress: &ProgressConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let rect = progress.rect;
    let side = rect.width().min(rect.height());
    let thickness = (side * 0.13).clamp(1.5, 2.5);
    let outer = side / 2.0 - thickness / 2.0;
    let inner = outer * 0.5;
    let color = progress.color_or(theme.muted_foreground);
    // Eight ticks, the lit one stepping round once every 0.8 seconds.
    const TICKS: usize = 8;
    let head = (progress.phase(0.8) * TICKS as f32).floor() as usize % TICKS;
    let centre = rect.center();
    let painter = progress.painter();
    for tick in 0..TICKS {
        let behind = (head + TICKS - tick) % TICKS;
        let alpha = 1.0 - behind as f32 / TICKS as f32 * 0.85;
        let angle =
            tick as f32 / TICKS as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let direction = vec2(angle.cos(), angle.sin());
        let from = centre + direction * inner;
        let to = centre + direction * outer;
        let ink = with_opacity(color, alpha);
        painter.line_segment([from, to], Stroke::new(thickness, ink));
        painter.circle_filled(from, thickness / 2.0, ink);
        painter.circle_filled(to, thickness / 2.0, ink);
    }
}

fn paint_ring(ui: &Ui, progress: &ProgressConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let side = progress.rect.width();
    let color = progress.color_or(theme.controls.progress_bar);
    let length = (side * 0.16).clamp(3.0, 7.0);
    let thickness = (side * 0.05).clamp(1.5, 2.5);
    let outer = side / 2.0 - thickness / 2.0;
    let inner = outer - length;
    let centre = progress.rect.center();
    let painter = progress.painter();
    let (from, to) = match progress.fraction {
        Some(fraction) => (0.0, fraction.clamp(0.0, 1.0)),
        None if progress.still => STILL_LOADING,
        None => chasing_arc(progress.phase(LOADING_SECONDS)),
    };
    let ticks = if side < 24.0 { 16 } else { 32 };
    let off = track(&theme);
    for tick in 0..ticks {
        let at = (tick as f32 + 0.5) / ticks as f32;
        let wrapped = if to > 1.0 && at < to - 1.0 {
            at + 1.0
        } else {
            at
        };
        let lit = wrapped > from && wrapped <= to;
        let angle =
            tick as f32 / ticks as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let direction = vec2(angle.cos(), angle.sin());
        painter.line_segment(
            [centre + direction * inner, centre + direction * outer],
            Stroke::new(thickness, if lit { color } else { off }),
        );
    }
    progress.paint_text(centre, theme.foreground);
}
