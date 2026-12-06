//! One progress indicator, drawn by a style, as SwiftUI's `ProgressView`.
//!
//! A [`Progress`] says what it is: how far along the work is (or that
//! nobody knows), its [`Size`], its colour and what a screen reader calls
//! it. A [`ProgressStyle`] decides how it looks: the built-in styles in
//! [`progress_styles`] draw the default bar, ring and spinner, and three
//! looks from fastframe's apps. Set one for one indicator with
//! [`Progress::style`] or for a part of the window with
//! [`UiExt::progress_style`](crate::UiExt::progress_style).

use std::borrow::Cow;
use std::f32::consts::TAU;
use std::sync::Arc;

use egui::{
    Color32, Galley, Id, Image, Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui,
    Vec2, WidgetInfo, WidgetText, pos2,
};

use crate::button::Tint;
use crate::motion::{SMOOTH_FPS, STEPPED_FPS, indicator_time};
use crate::spinner::{ease_in_out, phase, reduced_motion};
use crate::{Size, environment, tokens};

/// How long a change of value takes to show, in seconds (the
/// normal duration).
const TRANSITION_SECONDS: f64 = 0.18;
/// One loop of the indeterminate bar and ring, in seconds.
pub(crate) const LOADING_SECONDS: f64 = 1.0;
/// The steps of one loop of the indeterminate bar and ring: one a
/// [`STEPPED_FPS`] tick.
const LOADING_STEPS: f32 = (LOADING_SECONDS * STEPPED_FPS) as f32;
/// The length of the indeterminate bar's segment, as a fraction of the
/// bar.
const SLIDING_LENGTH: f32 = 0.35;
/// How far round the indeterminate ring's arc reaches, as a fraction of a
/// turn.
const CHASING_SWEEP: f32 = 0.3;
/// Where a still indeterminate bar sits, as fractions of its length.
pub(crate) const STILL_LOADING: (f32, f32) = (0.325, 0.675);
/// How long one turn of the spinner takes, in seconds.
const TURN_SECONDS: f64 = 0.8;

/// Draws a [`Progress`], like SwiftUI's `ProgressViewStyle`.
///
/// The indicator does everything else: it eases between values, takes
/// its space, tells screen readers what it is, and, while it has no value
/// and is on screen, asks for a frame each time the drawing changes, at
/// the style's [`frame_rate`](ProgressStyle::frame_rate), unless the app
/// asks for reduced motion or the window is in the background
/// ([`motion::indicator_time`](crate::motion::indicator_time)). The style
/// is handed what it needs in a [`ProgressConfiguration`] and paints it.
///
/// ```
/// use egui::{Rect, Vec2, vec2};
/// use fastframe_ui::{ProgressConfiguration, ProgressStyle, Size};
///
/// /// Ten blocks, lit as far as the work has gone; a block running along
/// /// them while nobody knows how far.
/// struct Blocks;
///
/// impl ProgressStyle for Blocks {
///     fn paint(&self, ui: &egui::Ui, progress: &ProgressConfiguration<'_>) {
///         let theme = fastframe_ui::tokens(ui.ctx());
///         let color = progress.color_or(theme.controls.progress_bar);
///         let lit = |block: usize| match progress.fraction {
///             Some(fraction) => (block as f32) < fraction * 10.0,
///             None => block == (progress.phase(1.0) * 10.0) as usize,
///         };
///         let width = progress.rect.width() / 10.0;
///         for block in 0..10 {
///             let rect = Rect::from_min_size(
///                 progress.rect.min + vec2(block as f32 * width, 0.0),
///                 vec2(width - 2.0, progress.rect.height()),
///             );
///             let fill = if lit(block) { color } else { theme.muted };
///             progress.painter().rect_filled(rect, 1.0, fill);
///         }
///     }
///
///     fn size(&self, _: Size, _: bool, width: Option<f32>) -> Vec2 {
///         vec2(width.unwrap_or(120.0), 6.0)
///     }
/// }
/// ```
pub trait ProgressStyle: Send + Sync + std::any::Any {
    /// Paints the indicator in [`ProgressConfiguration::rect`].
    fn paint(&self, ui: &Ui, progress: &ProgressConfiguration<'_>);

    /// The space it takes at `size`, with a value or without one
    /// (`determinate`), given the width asked for with
    /// [`Progress::width`]. An infinite width fills the available width.
    /// A square of `width`, or of an icon's size, unless the style says
    /// otherwise.
    fn size(&self, size: Size, determinate: bool, width: Option<f32>) -> Vec2 {
        let _ = determinate;
        Vec2::splat(width.unwrap_or_else(|| spinner_side(size)).round())
    }

    /// How many times a second the drawing changes while it loops, which
    /// is how often the indicator asks for a frame:
    /// [`ProgressConfiguration::time`] moves on in steps of this.
    ///
    /// A busy indicator is drawn for as long as the work takes, so it steps
    /// between poses at [`motion::STEPPED_FPS`](crate::motion::STEPPED_FPS),
    /// ten a second, by default, as every built-in style does: draw poses
    /// that read as steps (a lit spoke moving round, an arc a tenth of a
    /// turn further on) rather than a smooth motion sampled ten times a
    /// second. A style whose motion only reads when smooth opts in by
    /// returning more, at most
    /// [`motion::SMOOTH_FPS`](crate::motion::SMOOTH_FPS).
    fn frame_rate(&self) -> f64 {
        STEPPED_FPS
    }
}

/// Everything a [`ProgressStyle`] needs to draw one indicator.
pub struct ProgressConfiguration<'a> {
    /// Where the indicator is.
    pub rect: Rect,
    /// How far along, from 0 to 1, eased towards a new value; `None` while
    /// nobody knows.
    pub fraction: Option<f32>,
    /// Its size.
    pub size: Size,
    /// The colour it asks for, from [`Progress::color`] or
    /// [`Progress::tint`]; the style's own when `None`.
    pub color: Option<Color32>,
    /// Whether it holds still, because the app asks for reduced motion: a
    /// looping style draws one still frame.
    pub still: bool,
    /// The time, in seconds, for looping styles: the clock in steps of the
    /// style's [`frame_rate`](ProgressStyle::frame_rate), held while the
    /// window is in the background.
    pub time: f64,
    /// The timing curve of each loop, from [`Progress::ease`], for styles
    /// that turn. Ease in and out by default.
    pub ease: fn(f32) -> f32,
    painter: Painter,
    text: Option<Arc<Galley>>,
    icon: Option<Image<'a>>,
    /// Whether the spinner turns (an icon, or a curve of the app's own)
    /// rather than stepping its lit spoke round.
    turning: bool,
}

impl<'a> std::fmt::Debug for ProgressConfiguration<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProgressConfiguration")
            .finish_non_exhaustive()
    }
}

impl ProgressConfiguration<'_> {
    /// The painter to draw with.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        &self.painter
    }

    /// The colour it asks for, or `default`.
    #[must_use]
    pub fn color_or(&self, default: Color32) -> Color32 {
        self.color.unwrap_or(default)
    }

    /// The fraction through a loop of `period` seconds: 0 while it holds
    /// still.
    #[must_use]
    pub fn phase(&self, period: f64) -> f32 {
        if self.still {
            0.0
        } else {
            phase(self.time, period)
        }
    }

    /// The text to show in the middle, from [`Progress::text`].
    #[must_use]
    pub fn text(&self) -> Option<&Arc<Galley>> {
        self.text.as_ref()
    }

    /// Paints [`Self::text`] centred on `center`, in `color` where the
    /// text names none.
    pub fn paint_text(&self, center: Pos2, color: Color32) {
        if let Some(galley) = &self.text {
            let position = (center - galley.size() / 2.0).round();
            self.painter.galley(position, galley.clone(), color);
        }
    }

    /// Paints the default spinner, Lucide's `loader` glyph, where it is now:
    /// its lit spoke stepping round once every 0.8 seconds, a spoke a
    /// tenth of a second, the others fading behind it. With an icon from
    /// [`Progress::icon`] or a curve from [`Progress::ease`], the glyph
    /// turns along the curve instead. Still, it is the glyph with every
    /// spoke alike.
    pub fn paint_spinner(&self, ui: &Ui, rect: Rect, color: Color32) {
        if self.still {
            paint_turned(ui, &self.painter, rect, color, 0.0, self.icon.clone());
        } else if self.turning {
            let angle = angle_at(self.time, self.ease);
            paint_turned(ui, &self.painter, rect, color, angle, self.icon.clone());
        } else {
            paint_stepping(&self.painter, rect, color, self.time);
        }
    }
}

/// The styles that draw progress: the default bar, ring and spinner, and
/// the activity marks of fastframe's apps.
///
/// With a value, each shows how far along the work is; without one, each
/// loops (and holds one still frame under reduced motion).
pub mod progress_styles {
    use std::f32::consts::TAU;

    use egui::{CornerRadius, Rect, Stroke, Vec2, pos2, vec2};

    use super::{
        LOADING_SECONDS, ProgressConfiguration, ProgressStyle, STILL_LOADING, arc, bar_height,
        chasing_arc, ring_side, sliding_segment, spinner_side,
    };
    use crate::Size;
    use crate::color::with_opacity;

    /// The default, as SwiftUI's `automatic`: [`Linear`] with a value,
    /// [`Circular`]'s spinner without one.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Automatic;

    /// The default progress bar: a pill filling to the value across the
    /// available width; without one, a segment stepping along it, a tenth
    /// of the way a tenth of a second.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Linear;

    /// The default progress circle: a ring filling clockwise from the top,
    /// with any text in its middle, drawn as the look draws [`Ring`];
    /// without a value, the default spinner, Lucide's `loader` glyph, its
    /// lit spoke stepping round once every 0.8 seconds
    /// ([`ProgressConfiguration::paint_spinner`]). [`Look::fastframe`],
    /// [`Look::signal`] and [`Look::studio`] leave it as it is: an app
    /// that names it gets this spinner, and the look's own spinner is its
    /// [`Automatic`]. With a value it takes the room the look's [`Ring`]
    /// takes.
    ///
    /// [`Look::fastframe`]: crate::Look::fastframe
    /// [`Look::signal`]: crate::Look::signal
    /// [`Look::studio`]: crate::Look::studio
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Circular;

    /// The ring of [`Circular`], kept without a value: an arc stepping
    /// round it, a tenth of a turn a tenth of a second.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Ring;

    /// Solco's activity mark: a short arc turning round a faint ring; with
    /// a value, the arc fills the ring to it.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Orbit;

    /// ZapFast's typing indicator: three dots rising in a wave; with a
    /// value, the dots light up as it passes each third.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Dots;

    /// Spotifast's listening bars: four bars of uneven height rising and
    /// falling; with a value, they light up as it passes each quarter.
    /// Still, they stand at the heights Spotifast draws.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Bars;

    impl ProgressStyle for Automatic {
        fn paint(&self, ui: &egui::Ui, progress: &ProgressConfiguration<'_>) {
            if progress.fraction.is_some() {
                Linear.paint(ui, progress);
            } else {
                Circular.paint(ui, progress);
            }
        }

        fn size(&self, size: Size, determinate: bool, width: Option<f32>) -> Vec2 {
            if determinate {
                Linear.size(size, determinate, width)
            } else {
                Circular.size(size, determinate, width)
            }
        }
    }

    impl ProgressStyle for Linear {
        fn paint(&self, ui: &egui::Ui, progress: &ProgressConfiguration<'_>) {
            let theme = crate::tokens(ui.ctx());
            let rect = progress.rect;
            let color = progress.color_or(theme.controls.progress_bar);
            // A pill of half its height, squared off when the theme is.
            let radius = if theme.shape.radius == 0.0 {
                0.0
            } else {
                rect.height() / 2.0
            };
            let painter = progress.painter();
            painter.rect_filled(rect, CornerRadius::from(radius), with_opacity(color, 0.2));
            let (from, to) = match progress.fraction {
                Some(fraction) => (0.0, fraction),
                None if progress.still => STILL_LOADING,
                None => sliding_segment(progress.phase(LOADING_SECONDS)),
            };
            if to > from {
                let fill = Rect::from_x_y_ranges(
                    rect.left() + from * rect.width()..=rect.left() + to * rect.width(),
                    rect.y_range(),
                );
                painter.rect_filled(fill, CornerRadius::from(radius), color);
            }
        }

        fn size(&self, size: Size, _: bool, width: Option<f32>) -> Vec2 {
            vec2(width.unwrap_or(f32::INFINITY), bar_height(size))
        }
    }

    /// Calls `f` with the style the look draws for [`Ring`], which
    /// [`Circular`] draws and sizes itself by when it has a value.
    pub(super) fn looks_ring<R>(ctx: &egui::Context, f: impl FnOnce(&dyn ProgressStyle) -> R) -> R {
        let ring = crate::environment::style::<super::ProgressStyleKey>(ctx, Some(&Ring), &Ring);
        let ring: &dyn ProgressStyle = &*ring;
        if (ring as &dyn std::any::Any).is::<Circular>() {
            f(&Ring)
        } else {
            f(ring)
        }
    }

    impl ProgressStyle for Circular {
        fn paint(&self, ui: &egui::Ui, progress: &ProgressConfiguration<'_>) {
            if progress.fraction.is_some() {
                // With a value it is a ring, drawn as the look draws rings.
                looks_ring(ui.ctx(), |ring| ring.paint(ui, progress));
            } else {
                let color = progress.color_or(crate::tokens(ui.ctx()).foreground);
                progress.paint_spinner(ui, progress.rect, color);
            }
        }

        fn size(&self, size: Size, determinate: bool, width: Option<f32>) -> Vec2 {
            if determinate {
                Ring.size(size, determinate, width)
            } else {
                Vec2::splat(width.unwrap_or_else(|| spinner_side(size)).round())
            }
        }
    }

    impl ProgressStyle for Ring {
        fn paint(&self, ui: &egui::Ui, progress: &ProgressConfiguration<'_>) {
            let theme = crate::tokens(ui.ctx());
            let side = progress.rect.width();
            let color = progress.color_or(theme.controls.progress_bar);
            let thickness = (side * 0.15).min(5.0);
            let radius = (side - thickness) / 2.0;
            let center = progress.rect.center();
            let painter = progress.painter();
            arc(
                painter,
                center,
                radius,
                0.0,
                1.0,
                Stroke::new(thickness, with_opacity(color, 0.2)),
            );
            let (from, to) = match progress.fraction {
                Some(fraction) => (0.0, fraction),
                None if progress.still => STILL_LOADING,
                None => chasing_arc(progress.phase(LOADING_SECONDS)),
            };
            arc(
                painter,
                center,
                radius,
                from,
                to,
                Stroke::new(thickness, color),
            );
            progress.paint_text(center, theme.foreground);
        }

        fn size(&self, size: Size, _: bool, width: Option<f32>) -> Vec2 {
            Vec2::splat(width.unwrap_or_else(|| ring_side(size)).round())
        }
    }

    /// How long one turn of [`Orbit`] takes, in seconds (Solco's 0.8 turns
    /// a second).
    const ORBIT_SECONDS: f64 = 1.25;
    /// How far round the ring [`Orbit`]'s arc reaches, in radians.
    const ORBIT_SWEEP: f32 = 1.8;

    impl ProgressStyle for Orbit {
        fn paint(&self, ui: &egui::Ui, progress: &ProgressConfiguration<'_>) {
            let theme = crate::tokens(ui.ctx());
            let side = progress.rect.width().min(progress.rect.height());
            // Solco's 1.5 points at 13 across and 2 at 24.
            let width = (1.5 + (side - 13.0) / 22.0).max(1.0);
            let radius = (side - width) / 2.0;
            let center = progress.rect.center();
            let color = progress.color_or(theme.controls.progress_bar);
            let painter = progress.painter();
            painter.circle_stroke(center, radius, Stroke::new(width, theme.border));
            match progress.fraction {
                Some(fraction) => arc(
                    painter,
                    center,
                    radius,
                    0.0,
                    fraction,
                    Stroke::new(width, color),
                ),
                None => {
                    let start = progress.phase(ORBIT_SECONDS) * TAU - TAU / 4.0;
                    let points = (0..12)
                        .map(|index| {
                            let angle = start + ORBIT_SWEEP * index as f32 / 11.0;
                            center + radius * Vec2::angled(angle)
                        })
                        .collect();
                    painter.add(egui::Shape::line(points, Stroke::new(width, color)));
                }
            }
        }
    }

    /// The dots' radius, gap and rise at [`Size::Medium`] (ZapFast's).
    const DOT: (f32, f32, f32) = (3.0, 5.0, 3.0);
    /// One wave of [`Dots`], in seconds.
    const WAVE_SECONDS: f64 = 1.2;
    /// The faintest a dot gets, as a fraction of its colour.
    const DOT_REST: f32 = 0.45;

    impl ProgressStyle for Dots {
        fn paint(&self, ui: &egui::Ui, progress: &ProgressConfiguration<'_>) {
            let theme = crate::tokens(ui.ctx());
            let color = progress.color_or(theme.muted_foreground);
            let (radius, gap, lift) = DOT;
            let scale = progress.rect.width() / (radius * 6.0 + gap * 2.0);
            let (radius, gap, lift) = (radius * scale, gap * scale, lift * scale);
            // Still, the wave stands with its first dot at the top.
            let time = if progress.still {
                WAVE_SECONDS / 4.0
            } else {
                progress.time
            };
            let rect = progress.rect;
            for index in 0..3 {
                let (rise, strength) = match progress.fraction {
                    Some(fraction) => {
                        let lit = fraction * 3.0 >= index as f32 + 1.0;
                        (0.0, if lit { 1.0 } else { DOT_REST })
                    }
                    None => {
                        let wave = ((time * TAU as f64 / WAVE_SECONDS) - f64::from(index) * 0.9)
                            .sin() as f32;
                        let rise = wave.max(0.0);
                        (rise, DOT_REST + (1.0 - DOT_REST) * rise)
                    }
                };
                let center = pos2(
                    rect.left() + radius + (radius * 2.0 + gap) * index as f32,
                    rect.bottom() - radius - rise * lift,
                );
                progress
                    .painter()
                    .circle_filled(center, radius, color.gamma_multiply(strength));
            }
        }

        fn size(&self, size: Size, _: bool, width: Option<f32>) -> Vec2 {
            let (radius, gap, lift) = DOT;
            let natural = vec2(radius * 6.0 + gap * 2.0, radius * 2.0 + lift);
            let scale = width.map_or(spinner_side(size) / 16.0, |width| width / natural.x);
            natural * scale
        }
    }

    /// Spotifast's still heights of the four bars, as fractions of the
    /// tallest.
    const LEVELS: [f32; 4] = [0.6, 1.0, 0.45, 0.8];
    /// A bar's width, the gap between bars and their height at
    /// [`Size::Medium`] (Spotifast's).
    const BAR: (f32, f32, f32) = (2.5, 2.0, 13.0);
    /// One rise and fall of a bar, in seconds.
    const BOUNCE_SECONDS: f64 = 0.9;

    impl ProgressStyle for Bars {
        fn paint(&self, ui: &egui::Ui, progress: &ProgressConfiguration<'_>) {
            let theme = crate::tokens(ui.ctx());
            let color = progress.color_or(theme.muted_foreground);
            let rect = progress.rect;
            let (bar, gap, _) = BAR;
            let scale = rect.width() / (4.0 * bar + 3.0 * gap);
            let (bar, gap) = (bar * scale, gap * scale);
            let height = rect.height();
            let turn = progress.phase(BOUNCE_SECONDS) * TAU;
            for (index, still) in LEVELS.iter().enumerate() {
                let (level, fill) = match progress.fraction {
                    Some(fraction) => {
                        let lit = fraction * 4.0 >= index as f32 + 1.0;
                        (
                            *still,
                            if lit {
                                color
                            } else {
                                color.gamma_multiply(0.35)
                            },
                        )
                    }
                    None if progress.still => (*still, color),
                    None => {
                        // Each bar a little behind the last, never flat.
                        let wave = (turn - index as f32 * 1.9).cos();
                        (0.3 + 0.7 * (0.5 + 0.5 * wave), color)
                    }
                };
                let x = rect.left() + index as f32 * (bar + gap);
                let bar_rect = Rect::from_min_max(
                    pos2(x, rect.bottom() - height * level),
                    pos2(x + bar, rect.bottom()),
                );
                progress.painter().rect_filled(bar_rect, bar / 2.0, fill);
            }
        }

        fn size(&self, size: Size, _: bool, width: Option<f32>) -> Vec2 {
            let (bar, gap, height) = BAR;
            let natural = vec2(4.0 * bar + 3.0 * gap, height);
            let scale = width.map_or(spinner_side(size) / 16.0, |width| width / natural.x);
            natural * scale
        }
    }

    #[cfg(test)]
    pub(super) const ALL: [&dyn ProgressStyle; 7] =
        [&Automatic, &Linear, &Circular, &Ring, &Orbit, &Dots, &Bars];
}

/// A progress indicator: how far along some work is, or that it is under
/// way when nobody knows how far, like SwiftUI's `ProgressView`.
///
/// With [`Progress::value`] it shows the value, sliding smoothly to a new
/// one; without, it loops. Its [`ProgressStyle`] decides how it looks: by
/// default a bar with a value and a spinner without
/// ([`progress_styles::Automatic`]). A looping indicator steps ten times a
/// second ([`ProgressStyle::frame_rate`]) only while it is on screen and
/// its window is in front, and holds still when the app asks for reduced
/// motion (an [`egui::Style::animation_time`] of
/// zero). A screen reader hears its value.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Progress, Size, progress_styles};
///
/// // A bar at 42%, and a spinner.
/// ui.add(Progress::new().value(42.0).label("Upload"));
/// ui.add(Progress::new().size(Size::Large).label("Loading messages"));
///
/// // A ring with its percentage, and a bar sliding while nobody knows.
/// ui.add(Progress::new().value(75.0).style(&progress_styles::Circular).width(80.0).text("75%"));
/// ui.add(Progress::new().style(&progress_styles::Linear).width(240.0));
/// # }
/// ```
#[must_use = "add it with `ui.add(progress)`"]
pub struct Progress<'a> {
    value: Option<f32>,
    style: Option<&'a (dyn ProgressStyle + 'static)>,
    color: Option<Color32>,
    tint: Option<Tint>,
    size: Option<Size>,
    width: Option<f32>,
    text: Option<WidgetText>,
    icon: Option<Image<'a>>,
    /// The curve of a turn the app asked for; the spinner steps without one.
    ease: Option<fn(f32) -> f32>,
    label: Option<Cow<'a, str>>,
}

impl<'a> std::fmt::Debug for Progress<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Progress").finish_non_exhaustive()
    }
}

impl Default for Progress<'_> {
    fn default() -> Self {
        Self::new()
    }
}

/// The style a progress indicator draws with: its own, or the one around
/// it.
type ResolvedStyle<'a> = crate::environment::Styled<'a, dyn ProgressStyle>;

crate::environment::style_key!(
    /// The key of the [`ProgressStyle`] set around a point, for a
    /// [`Look`](crate::Look).
    ProgressStyleKey,
    ProgressStyle,
    "fastframe-ui-env-progress-style"
);

/// Sets `style` for every [`Progress`] `add_contents` draws.
pub(crate) fn with_style<R>(
    ui: &mut Ui,
    style: Arc<dyn ProgressStyle>,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    environment::with::<ProgressStyleKey, R>(ui, style, add_contents)
}

impl<'a> Progress<'a> {
    /// A medium indicator with no value yet: it loops until given one.
    pub fn new() -> Self {
        Self {
            value: None,
            style: None,
            color: None,
            tint: None,
            size: None,
            width: None,
            text: None,
            icon: None,
            ease: None,
            label: None,
        }
    }

    /// How far along, from 0 to 100; `None` while nobody knows, which
    /// loops.
    pub fn value(mut self, percent: impl Into<Option<f32>>) -> Self {
        self.value = percent.into().map(|percent| percent.clamp(0.0, 100.0));
        self
    }

    /// Draws it with `style` instead of the style set around it.
    pub fn style(mut self, style: &'a (dyn ProgressStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// The colour. Each style has its own by default: the theme's
    /// progress bar colour for bars and rings, its foreground for the
    /// spinner.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// One of the theme's colours: its background, as a filled button of
    /// that tint has. [`Self::color`] wins over it.
    pub fn tint(mut self, tint: Tint) -> Self {
        self.tint = Some(tint);
        self
    }

    /// The size, instead of the one set around it with
    /// [`UiExt::control_size`](crate::UiExt::control_size): a bar 4, 6, 8
    /// or 10 points thick, a ring 8, 12, 16 or 20 points across, a spinner
    /// 12, 14, 16 or 24.
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// Shorthand for [`Size::Small`].
    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    /// Shorthand for [`Size::Large`].
    pub fn large(self) -> Self {
        self.size(Size::Large)
    }

    /// How wide it is, in points: a bar's length, or a round indicator's
    /// diameter. By default a bar takes the available width and the rest
    /// their size's.
    pub fn width(mut self, points: f32) -> Self {
        self.width = Some(points);
        self
    }

    /// Text in the middle, such as the percentage, for styles that have
    /// room for it ([`progress_styles::Circular`] and
    /// [`progress_styles::Ring`]).
    pub fn text(mut self, text: impl Into<WidgetText>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Turns this icon in place of the spinner's glyph. Pick one that reads
    /// as a loading indicator.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Turns the spinner's glyph along this timing curve, from the fraction
    /// of the turn's time passed to the fraction turned, rather than
    /// stepping its lit spoke round. A turning glyph moves continuously, so
    /// it asks for up to [`motion::SMOOTH_FPS`](crate::motion::SMOOTH_FPS)
    /// frames a second where the stepping spinner asks for
    /// [`motion::STEPPED_FPS`](crate::motion::STEPPED_FPS). With an icon
    /// ([`Progress::icon`]) the curve is ease in and out unless set.
    pub fn ease(mut self, ease: fn(f32) -> f32) -> Self {
        self.ease = Some(ease);
        self
    }

    /// What a screen reader calls it, such as "Upload progress".
    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = Some(label.into());
        self
    }

    fn resolved_style(&self, ctx: &egui::Context) -> ResolvedStyle<'a> {
        environment::style::<ProgressStyleKey>(ctx, self.style, &progress_styles::Automatic)
    }
}

impl Progress<'_> {
    /// Paints the indicator into `rect` without taking space, for one that
    /// sits inside something else: a spinner in a row or over a picture, a
    /// ring round an avatar. It loops and holds still as the widget does,
    /// at any size; a value is drawn as given, without easing towards it.
    /// The rect is the style's to fill, so give a spinner or ring a square.
    ///
    /// ```
    /// # fn ui(ui: &mut egui::Ui, rect: egui::Rect) {
    /// use fastframe_ui::{Progress, progress_styles};
    ///
    /// // A 20-point spinner in light blue, and a ring at 40%.
    /// let spinner = egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0));
    /// Progress::new().color(egui::Color32::LIGHT_BLUE).paint_at(ui, spinner);
    /// Progress::new().value(40.0).style(&progress_styles::Ring).paint_at(ui, rect);
    /// # }
    /// ```
    pub fn paint_at(self, ui: &Ui, rect: Rect) {
        let fraction = self.value.map(|value| value / 100.0);
        self.paint(ui, rect, fraction);
    }

    fn resolved_size(&self, ctx: &egui::Context) -> Size {
        self.size
            .or_else(|| environment::control_size(ctx))
            .unwrap_or_default()
    }

    /// Paints the indicator in `rect` at `fraction` (0 to 1), or looping
    /// when `None`.
    fn paint(self, ui: &Ui, rect: Rect, fraction: Option<f32>) {
        if !ui.is_rect_visible(rect) {
            return;
        }
        let theme = tokens(ui.ctx());
        let style = self.resolved_style(ui.ctx());
        let size = self.resolved_size(ui.ctx());
        let still = reduced_motion(ui);
        let turning = self.ease.is_some() || self.icon.is_some();
        // A looping indicator draws on its style's frame grid and asks for
        // the frame at which its drawing next changes.
        let time = fraction
            .is_none()
            .then(|| {
                let fps = if turning {
                    SMOOTH_FPS
                } else {
                    style.frame_rate()
                };
                indicator_time(ui, fps)
            })
            .flatten()
            .unwrap_or_else(|| ui.input(|input| input.time));
        let text = self.text.map(|text| {
            crate::bidi::reorder(text.into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::TextStyle::Body,
            ))
        });
        let configuration = ProgressConfiguration {
            rect,
            fraction,
            size,
            color: self
                .color
                .or_else(|| self.tint.map(|tint| tint.fill(&theme).background)),
            still,
            time,
            ease: self.ease.unwrap_or(ease_in_out),
            painter: ui.painter().clone(),
            text,
            icon: self.icon,
            turning,
        };
        style.paint(ui, &configuration);
    }
}

impl egui::Widget for Progress<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let size = self.resolved_size(ui.ctx());
        let style = self.resolved_style(ui.ctx());
        let style: &dyn ProgressStyle = &*style;
        let determinate = self.value.is_some();
        let mut desired =
            if determinate && (style as &dyn std::any::Any).is::<progress_styles::Circular>() {
                // A named `Circular` with a value is the look's ring, at its size.
                progress_styles::looks_ring(ui.ctx(), |ring| ring.size(size, true, self.width))
            } else {
                style.size(size, determinate, self.width)
            };
        if desired.x.is_infinite() {
            desired.x = ui.available_width();
        }
        let (rect, response) = ui.allocate_exact_size(desired, Sense::hover());
        response.widget_info(|| info(ui.is_enabled(), self.label.as_deref(), self.value));
        let shown = self
            .value
            .map(|value| transition(ui, response.id.with("value"), value));
        self.paint(ui, rect, shown.map(|shown| shown / 100.0));
        response
    }
}

/// The default spinner filling `rect` where it is now, its lit spoke
/// stepping round, asking for the next step while visible: what
/// [`progress_styles::Circular`] draws without a value, for components
/// that show one inside themselves.
pub(crate) fn paint_spinner(ui: &Ui, painter: &Painter, rect: Rect, color: Color32) {
    let time = if ui.is_rect_visible(rect) {
        indicator_time(ui, STEPPED_FPS)
    } else {
        None
    };
    match time {
        Some(time) => paint_stepping(painter, rect, color, time),
        None => paint_loader(painter, rect, color, 0.0),
    }
}

/// The side of a spinner of `size`, in points: the default icon sizes.
fn spinner_side(size: Size) -> f32 {
    match size {
        Size::XSmall => 12.0,
        Size::Small => 14.0,
        Size::Medium => 16.0,
        Size::Large => 24.0,
    }
}

/// The angle a spinner is turned to at `time`, in radians.
fn angle_at(time: f64, ease: fn(f32) -> f32) -> f32 {
    ease(phase(time, TURN_SECONDS)) * TAU
}

/// Draws Lucide's `loader` glyph (eight spokes) in `rect`, turned by
/// `angle` radians.
fn paint_loader(painter: &Painter, rect: Rect, color: Color32, angle: f32) {
    let scale = rect.width().min(rect.height()) / 24.0;
    let width = 2.0 * scale;
    let center = rect.center();
    for spoke in 0..8 {
        let a = angle + spoke as f32 * TAU / 8.0 - TAU / 4.0;
        let direction = Vec2::angled(a);
        let inner = center + direction * 6.0 * scale;
        let outer = center + direction * 10.0 * scale;
        painter.line_segment([inner, outer], Stroke::new(width, color));
        // Round caps, as the glyph's `stroke-linecap="round"`.
        painter.circle_filled(inner, width / 2.0, color);
        painter.circle_filled(outer, width / 2.0, color);
    }
}

/// How faint the spoke furthest behind the lit one is.
const TRAIL_OPACITY: f32 = 0.25;

/// The spoke lit at `time`: one step a [`STEPPED_FPS`] tick, round once a
/// [`TURN_SECONDS`], counted clockwise from twelve o'clock.
fn lit_spoke(time: f64) -> usize {
    (phase(time, TURN_SECONDS) * 8.0).floor() as usize % 8
}

/// Draws Lucide's `loader` glyph in `rect` as a stepping spinner, as
/// macOS's and iOS's spoked spinners are: the spoke lit at `time` in full
/// `color`, the ones behind it fading to [`TRAIL_OPACITY`]. Only the
/// opacities change, a step a tenth of a second, so the spinner reads as
/// turning at ten frames a second, where turning the glyph itself needs
/// about sixty (its eight alike spokes would seem to turn backwards).
/// Each spoke is one shape, so a faint one's round ends do not darken
/// where they overlap its line.
fn paint_stepping(painter: &Painter, rect: Rect, color: Color32, time: f64) {
    let scale = rect.width().min(rect.height()) / 24.0;
    let half_width = scale;
    let center = rect.center();
    let lit = lit_spoke(time);
    for spoke in 0..8 {
        let behind = (lit + 8 - spoke) % 8;
        let opacity = 1.0 - (1.0 - TRAIL_OPACITY) * behind as f32 / 7.0;
        let direction = Vec2::angled(spoke as f32 * TAU / 8.0 - TAU / 4.0);
        let inner = center + direction * 6.0 * scale;
        let outer = center + direction * 10.0 * scale;
        painter.add(Shape::convex_polygon(
            capsule(inner, outer, half_width),
            crate::color::with_opacity(color, opacity),
            Stroke::NONE,
        ));
    }
}

/// The outline of a line from `a` to `b` with round ends of `radius`,
/// clockwise.
fn capsule(a: Pos2, b: Pos2, radius: f32) -> Vec<Pos2> {
    const STEPS: usize = 6;
    let along = (b - a).normalized();
    let start = along.angle() + TAU / 4.0;
    let mut points = Vec::with_capacity(2 * (STEPS + 1));
    for (end, from) in [(b, start - TAU / 2.0), (a, start)] {
        for step in 0..=STEPS {
            let angle = from + step as f32 / STEPS as f32 * TAU / 2.0;
            points.push(end + Vec2::angled(angle) * radius);
        }
    }
    points
}

/// Draws the spinner's glyph, or `icon`, in `rect`, turned by `angle`.
fn paint_turned(
    ui: &Ui,
    painter: &Painter,
    rect: Rect,
    color: Color32,
    angle: f32,
    icon: Option<Image<'_>>,
) {
    match icon {
        Some(icon) => {
            let side = rect.width().min(rect.height());
            let rect = Rect::from_center_size(rect.center(), Vec2::splat(side));
            icon.tint(color)
                .rotate(angle, Vec2::splat(0.5))
                .paint_at(ui, rect);
        }
        None => paint_loader(painter, rect, color, angle),
    }
}

/// A value easing from one target to the next.
#[derive(Clone, Copy, Debug)]
struct Transition {
    from: f32,
    to: f32,
    start: f64,
}

impl Transition {
    fn value_at(self, now: f64, duration: f64) -> f32 {
        if duration <= 0.0 || now >= self.start + duration {
            return self.to;
        }
        let t = ((now - self.start) / duration) as f32;
        self.from + (self.to - self.from) * ease_move(t)
    }
}

/// The move easing curve, `cubic-bezier(0.2, 0, 0, 1)`.
pub(crate) fn ease_move(x: f32) -> f32 {
    cubic_bezier((0.2, 0.0), (0.0, 1.0), x)
}

/// The CSS `cubic-bezier` timing function with control points `p1` and
/// `p2`, at `x`.
pub(crate) fn cubic_bezier(p1: (f32, f32), p2: (f32, f32), x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let curve = |a: f32, b: f32, t: f32| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    // The curve's x rises with t, so bisection finds the t for `x`.
    let (mut low, mut high) = (0.0_f32, 1.0_f32);
    for _ in 0..30 {
        let middle = (low + high) / 2.0;
        if curve(p1.0, p2.0, middle) < x {
            low = middle;
        } else {
            high = middle;
        }
    }
    curve(p1.1, p2.1, (low + high) / 2.0)
}

/// The value to draw this frame for `target`, easing from the last one.
fn transition(ui: &Ui, id: Id, target: f32) -> f32 {
    let now = ui.input(|input| input.time);
    let duration = if reduced_motion(ui) {
        0.0
    } else {
        TRANSITION_SECONDS
    };
    let mut state = ui
        .data(|data| data.get_temp::<Transition>(id))
        .unwrap_or(Transition {
            from: target,
            to: target,
            start: now,
        });
    if state.to != target {
        state = Transition {
            from: state.value_at(now, duration),
            to: target,
            start: now,
        };
    }
    ui.data_mut(|data| data.insert_temp(id, state));
    if now < state.start + duration {
        ui.ctx().request_repaint();
    }
    state.value_at(now, duration)
}

/// The step of a loop of [`LOADING_STEPS`] that `phase` falls in.
fn loading_step(phase: f32) -> f32 {
    (phase * LOADING_STEPS)
        .floor()
        .clamp(0.0, LOADING_STEPS - 1.0)
}

/// The filled part of an indeterminate bar `phase` through its loop, as
/// fractions of its length: a segment of [`SLIDING_LENGTH`] coming in at
/// the start and leaving at the end in [`LOADING_STEPS`] equal steps, so
/// it moves the same distance each tick, clipped to the bar.
pub(crate) fn sliding_segment(phase: f32) -> (f32, f32) {
    // The middle of each step, so the first pose shows a sliver at the
    // start and the last a sliver at the end.
    let along = (loading_step(phase) + 0.5) / LOADING_STEPS;
    let start = (1.0 + SLIDING_LENGTH) * along - SLIDING_LENGTH;
    (start.max(0.0), (start + SLIDING_LENGTH).min(1.0))
}

/// The arc of an indeterminate ring `phase` through its loop, as fractions
/// of a turn: [`CHASING_SWEEP`] of a turn going round in
/// [`LOADING_STEPS`] equal steps. Its end may pass 1, a turn round.
pub(crate) fn chasing_arc(phase: f32) -> (f32, f32) {
    let start = loading_step(phase) / LOADING_STEPS;
    (start, start + CHASING_SWEEP)
}

/// A bar's thickness for `size`, in points.
fn bar_height(size: Size) -> f32 {
    match size {
        Size::XSmall => 4.0,
        Size::Small => 6.0,
        Size::Medium => 8.0,
        Size::Large => 10.0,
    }
}

/// A ring's diameter for `size`, in points.
fn ring_side(size: Size) -> f32 {
    match size {
        Size::XSmall => 8.0,
        Size::Small => 12.0,
        Size::Medium => 16.0,
        Size::Large => 20.0,
    }
}

/// What a progress indicator tells a screen reader: its value, unless it
/// has none.
fn info(enabled: bool, label: Option<&str>, value: Option<f32>) -> WidgetInfo {
    let mut info = WidgetInfo::labeled(Role::ProgressIndicator, enabled, label.unwrap_or(""));
    info.value = value.map(f64::from);
    info
}

/// Draws the part of a ring from `from` to `to` (fractions of a turn,
/// clockwise from the top).
pub(crate) fn arc(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    from: f32,
    to: f32,
    stroke: Stroke,
) {
    let sweep = (to - from).clamp(0.0, 1.0);
    if sweep <= 0.0 {
        return;
    }
    let steps = ((sweep * 64.0).ceil() as usize).max(2);
    let points: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let turn = from + sweep * i as f32 / steps as f32;
            let angle = turn * TAU - TAU / 4.0;
            pos2(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            )
        })
        .collect();
    if sweep >= 1.0 {
        painter.add(Shape::closed_line(points, stroke));
    } else {
        painter.add(Shape::line(points, stroke));
    }
}

/// Checks that `look` leaves a named [`progress_styles::Circular`] alone:
/// it paints the default spinner as shadcn's look does, and with a value
/// the look's ring, in the room the ring takes, while an indicator that
/// names nothing, or [`progress_styles::Automatic`], gets `automatic`, the
/// look's own style.
#[cfg(test)]
pub(crate) fn assert_a_look_keeps_a_named_circular<P>(look: fn() -> crate::Look, automatic: P)
where
    P: ProgressStyle + PartialEq + Copy + std::fmt::Debug,
{
    use crate::{Look, set_look};
    /// The shapes `progress` paints in `look`, in red, and the room it
    /// takes laid out.
    fn painted(look: Look, progress: impl Fn() -> Progress<'static>) -> (Vec<egui::Shape>, Vec2) {
        let ctx = egui::Context::default();
        set_look(&ctx, look);
        let mut room = Vec2::ZERO;
        // Where a laid-out indicator lands follows the look's spacing, so
        // only the room it takes is compared.
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            room = ui.add(progress()).rect.size();
        });
        output.textures_delta.clear();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let rect = Rect::from_min_size(egui::pos2(10.0, 10.0), Vec2::splat(16.0));
            progress().color(Color32::RED).paint_at(ui, rect);
        });
        output.textures_delta.clear();
        let shapes = output
            .shapes
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect();
        (shapes, room)
    }
    let circular = || Progress::new().style(&progress_styles::Circular);
    let spinner = painted(Look::shadcn(), circular);
    assert!(!spinner.0.is_empty());
    assert_eq!(painted(look(), circular), spinner);
    // With a value, the look's ring, as `Ring` draws it, in its room.
    let ring = || Progress::new().value(40.0).style(&progress_styles::Ring);
    let circle = || {
        Progress::new()
            .value(40.0)
            .style(&progress_styles::Circular)
    };
    assert_eq!(painted(look(), circle), painted(look(), ring));
    assert_ne!(painted(look(), circle).0, painted(Look::shadcn(), circle).0);
    // Naming nothing, or `Automatic`, the look's own.
    let ctx = egui::Context::default();
    set_look(&ctx, look());
    let kind = |own: Option<&'static dyn ProgressStyle>| {
        let style = environment::style::<ProgressStyleKey>(&ctx, own, &progress_styles::Automatic);
        let style: &dyn ProgressStyle = &*style;
        let style: &dyn std::any::Any = style;
        (
            style.downcast_ref::<P>().copied(),
            style.is::<progress_styles::Circular>(),
        )
    };
    assert_eq!(kind(None), (Some(automatic), false));
    assert_eq!(
        kind(Some(&progress_styles::Automatic)),
        (Some(automatic), false)
    );
    assert_eq!(kind(Some(&progress_styles::Circular)), (None, true));
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::UiExt;
    use crate::spinner::repaint_delay;

    #[test]
    fn the_move_curve_starts_fast_and_settles() {
        assert!(ease_move(0.0).abs() < 1e-3);
        assert!((ease_move(1.0) - 1.0).abs() < 1e-3);
        assert!(ease_move(0.25) > 0.5);
        let linear = cubic_bezier((0.0, 0.0), (1.0, 1.0), 0.3);
        assert!((linear - 0.3).abs() < 1e-3);
    }

    /// The poses of a loop, one a tenth of a second at the middle of each
    /// step, as the indicator draws them.
    fn loop_poses(shape: fn(f32) -> (f32, f32)) -> Vec<(f32, f32)> {
        (0..10)
            .map(|step| shape((step as f32 + 0.5) / 10.0))
            .collect()
    }

    /// Stepping ten times a second, the bar's segment moves the same
    /// distance each step, never stalls or jumps back mid-loop, and shows
    /// something at every step.
    #[test]
    fn the_sliding_segment_steps_along_the_bar_in_equal_steps() {
        let poses = loop_poses(sliding_segment);
        let step = (1.0 + SLIDING_LENGTH) / 10.0;
        for pair in poses.windows(2) {
            let ((_, a), (_, b)) = (pair[0], pair[1]);
            if b < 1.0 {
                assert!((b - a - step).abs() < 1e-5, "{poses:?}");
            }
        }
        assert!(
            poses
                .iter()
                .all(|(start, end)| end > start && *start >= 0.0 && *end <= 1.0),
            "{poses:?}"
        );
        assert_eq!(poses[0].0, 0.0);
        assert_eq!(poses[9].1, 1.0);
        // Anywhere in a step draws that step's pose.
        assert_eq!(sliding_segment(0.31), sliding_segment(0.39));
    }

    /// Stepping ten times a second, the ring's arc goes round a tenth of
    /// a turn a step, the same length all the way.
    #[test]
    fn the_chasing_arc_steps_round_a_tenth_of_a_turn() {
        let poses = loop_poses(chasing_arc);
        for (step, (start, end)) in poses.iter().enumerate() {
            assert!((start - step as f32 / 10.0).abs() < 1e-5, "{poses:?}");
            assert!((end - start - CHASING_SWEEP).abs() < 1e-5, "{poses:?}");
        }
        assert_eq!(chasing_arc(0.0), chasing_arc(0.099));
        assert_eq!(chasing_arc(1.0), chasing_arc(0.95));
    }

    #[test]
    fn a_value_change_eases_rather_than_jumps() {
        let step = Transition {
            from: 0.0,
            to: 100.0,
            start: 1.0,
        };
        assert!(step.value_at(1.0, TRANSITION_SECONDS).abs() < 1e-3);
        let halfway = step.value_at(1.0 + TRANSITION_SECONDS / 2.0, TRANSITION_SECONDS);
        assert!(halfway > 50.0 && halfway < 100.0);
        assert_eq!(step.value_at(2.0, TRANSITION_SECONDS), 100.0);
        assert_eq!(step.value_at(1.0, 0.0), 100.0);
    }

    #[test]
    fn a_screen_reader_hears_the_value_unless_there_is_none() {
        assert_eq!(info(true, Some("Upload"), Some(40.0)).value, Some(40.0));
        assert_eq!(info(true, Some("Upload"), None).value, None);
        assert_eq!(
            info(true, Some("Upload"), Some(40.0)).label.as_deref(),
            Some("Upload")
        );
    }

    #[test]
    fn a_turn_takes_eight_tenths_of_a_second() {
        assert_eq!(angle_at(0.0, ease_in_out), 0.0);
        assert!((angle_at(0.4, ease_in_out) - TAU / 2.0).abs() < 1e-4);
        assert!(angle_at(0.8, ease_in_out).abs() < 1e-4);
        let linear: fn(f32) -> f32 = |t| t;
        assert!((angle_at(0.2, linear) - TAU / 4.0).abs() < 1e-4);
    }

    /// Painted into a rect, an indicator takes no space, draws inside the
    /// rect at whatever size it is, and a spinner keeps turning.
    #[test]
    fn an_indicator_paints_into_a_rect_without_taking_space() {
        let rect = Rect::from_min_size(egui::pos2(40.0, 40.0), Vec2::splat(56.0));
        let ctx = egui::Context::default();
        let mut used = Rect::NOTHING;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let before = ui.min_rect();
            Progress::new().color(Color32::RED).paint_at(ui, rect);
            Progress::new()
                .value(40.0)
                .style(&progress_styles::Ring)
                .paint_at(ui, rect);
            used = ui.min_rect();
            assert_eq!(used, before, "no space taken");
        });
        output.textures_delta.clear();
        let painted = output.shapes.iter().fold(Rect::NOTHING, |all, clipped| {
            all.union(clipped.shape.visual_bounding_rect())
        });
        assert!(rect.expand(1.0).contains_rect(painted), "{painted:?}");
        assert!(
            painted.width() > 50.0,
            "drawn at the rect's size: {painted:?}"
        );
        let turning = repaint_delay(false, |ui| {
            Progress::new().paint_at(ui, rect);
        });
        assert!(turning <= Duration::from_secs_f64(1.0 / STEPPED_FPS) + Duration::from_millis(1));
        let still = repaint_delay(true, |ui| {
            Progress::new().paint_at(ui, rect);
        });
        assert_eq!(still, Duration::MAX);
    }

    #[test]
    fn bars_rings_and_spinners_match_the_default_sizes() {
        let sizes = [Size::XSmall, Size::Small, Size::Medium, Size::Large];
        let mut measured = Vec::new();
        crate::shadcn_test_ui(|ui| {
            for size in sizes {
                let bar = Progress::new().value(10.0).size(size).width(100.0);
                measured.push(ui.add(bar).rect.height());
            }
            for size in sizes {
                let ring = Progress::new()
                    .value(10.0)
                    .style(&progress_styles::Circular)
                    .size(size);
                measured.push(ui.add(ring).rect.width());
            }
            for size in sizes {
                measured.push(ui.add(Progress::new().size(size)).rect.width());
            }
            measured.push(ui.add(Progress::new().width(64.0)).rect.height());
        });
        assert_eq!(
            measured,
            vec![
                4.0, 6.0, 8.0, 10.0, 8.0, 12.0, 16.0, 20.0, 12.0, 14.0, 16.0, 24.0, 64.0
            ]
        );
    }

    #[test]
    fn a_bar_fills_the_available_width_unless_given_one() {
        crate::test_ui(|ui| {
            let available = ui.available_width();
            let bar = ui.add(Progress::new().value(5.0)).rect.width();
            assert_eq!(bar, available);
            let sliding = Progress::new().style(&progress_styles::Linear);
            assert_eq!(ui.add(sliding).rect.width(), available);
        });
    }

    #[test]
    fn without_a_value_it_asks_for_paced_frames_and_none_when_still() {
        for style in progress_styles::ALL {
            let moving = repaint_delay(false, |ui| {
                ui.add(Progress::new().style(style));
            });
            // The settled frame is at a whole second, on every grid's tick,
            // so the next frame is a whole tick away.
            let tick = Duration::from_secs_f64(1.0 / style.frame_rate());
            assert!(
                moving.abs_diff(tick) < Duration::from_millis(1),
                "{moving:?}"
            );
            let still = repaint_delay(true, |ui| {
                ui.add(Progress::new().style(style));
            });
            assert!(still > Duration::from_secs(1), "{still:?}");
        }
    }

    /// Driven as a window is, for two seconds, every built-in looping style
    /// in every look steps ten times a second, each frame drawing a new
    /// pose; a turning glyph the app asked for draws thirty. In a window in
    /// the background each draws its one frame and asks for no more.
    #[test]
    fn a_looping_indicator_draws_a_frame_only_when_its_drawing_changes() {
        use crate::spinner::run_for;
        use crate::{fastframe_styles, signal_styles, studio_styles};
        let looks: [&dyn ProgressStyle; 12] = [
            &fastframe_styles::Progress::Automatic,
            &fastframe_styles::Progress::Linear,
            &fastframe_styles::Progress::Circular,
            &fastframe_styles::Progress::Ring,
            &signal_styles::Progress::Automatic,
            &signal_styles::Progress::Linear,
            &signal_styles::Progress::Circular,
            &signal_styles::Progress::Ring,
            &studio_styles::Progress::Automatic,
            &studio_styles::Progress::Linear,
            &studio_styles::Progress::Circular,
            &studio_styles::Progress::Ring,
        ];
        for (index, style) in progress_styles::ALL.into_iter().chain(looks).enumerate() {
            assert_eq!(style.frame_rate(), STEPPED_FPS, "style {index}");
            let add = |ui: &mut Ui| {
                ui.add(Progress::new().style(style));
            };
            let (frames, changed) = run_for(2.0, true, add);
            let expected = 2.0 * STEPPED_FPS;
            assert!(
                (f64::from(frames) - expected).abs() <= 1.0,
                "style {index}: {frames} frames, {expected} expected"
            );
            if (style as &dyn std::any::Any).is::<progress_styles::Dots>() {
                // The typing dots rest between waves, so a few frames match.
                assert!(
                    4 * changed >= 3 * frames,
                    "style {index}: {changed} of {frames} moved"
                );
            } else {
                assert_eq!(changed, frames - 1, "style {index}: every step moves it");
            }
            assert_eq!(
                run_for(2.0, false, add),
                (1, 0),
                "style {index} in the background"
            );
        }
        let turning = |ui: &mut Ui| {
            ui.add(Progress::new().ease(|t| t));
        };
        let (frames, _) = run_for(2.0, true, turning);
        assert!(
            (f64::from(frames) - 2.0 * SMOOTH_FPS).abs() <= 1.0,
            "{frames}"
        );
    }

    /// The spinner components draw inside themselves (a loading button or
    /// field) steps as the indicator's does.
    #[test]
    fn the_inline_spinner_steps_ten_times_a_second() {
        use crate::spinner::run_for;
        let rect = Rect::from_min_size(egui::pos2(10.0, 10.0), Vec2::splat(16.0));
        let (frames, changed) = run_for(2.0, true, |ui| {
            paint_spinner(ui, ui.painter(), rect, Color32::WHITE);
        });
        assert!(
            (f64::from(frames) - 2.0 * STEPPED_FPS).abs() <= 1.0,
            "{frames}"
        );
        assert_eq!(changed, frames - 1);
    }

    /// Moving, the spinner lights one spoke and fades the rest behind it,
    /// the lit spoke a step further on each tenth of a second, round once
    /// every 0.8 seconds.
    #[test]
    fn the_spinner_steps_its_lit_spoke_round() {
        let lit: Vec<usize> = (0..9)
            .map(|step| lit_spoke(0.05 + 0.1 * f64::from(step)))
            .collect();
        assert_eq!(lit, vec![0, 1, 2, 3, 4, 5, 6, 7, 0]);
        let alphas = |time: f64| {
            let (_, shapes) = crate::spinner::frame_at(false, time, |ui| {
                crate::set_look(ui.ctx(), crate::Look::shadcn());
                Progress::new()
                    .color(Color32::WHITE)
                    .paint_at(ui, Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(24.0)));
            });
            shapes
                .into_iter()
                .filter_map(|clipped| match clipped.shape {
                    Shape::Path(path) => Some(path.fill.a()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        // 9.85 seconds is twelve turns and 0.3125 of one: spoke 2 is lit.
        let at = alphas(9.85);
        assert_eq!(at.len(), 8);
        assert_eq!(at[2], 255, "{at:?}");
        assert!(at[1] < 255 && at[1] > at[0] && at[3] < at[0], "{at:?}");
    }

    /// With a screen reader attached, every looping style (the spinner and
    /// the typing dots among them) asks for its next frame at the next
    /// step, a tenth of a second, and draws what it draws without one at
    /// that step's time, so it moves in steps rather than slowing down
    /// (ZapFast's
    /// `typing_dots_step_with_a_screen_reader_and_keep_their_phase`).
    #[test]
    fn with_a_screen_reader_it_steps_and_keeps_its_phase() {
        use crate::spinner::frame_at;
        let step = crate::motion::STEP.as_secs_f64();
        for (index, style) in progress_styles::ALL.into_iter().enumerate() {
            let draw = |reader: bool, time: f64| {
                let (delay, shapes) = frame_at(reader, time, |ui| {
                    ui.add(Progress::new().style(style));
                });
                let shapes: Vec<_> = shapes.into_iter().map(|clipped| clipped.shape).collect();
                (delay, format!("{shapes:?}"))
            };
            for time in [0.35, 1.72, 3.3] {
                let (plain_delay, _) = draw(false, time);
                let (stepped_delay, stepped) = draw(true, time);
                let tick = 1.0 / style.frame_rate();
                assert!(
                    plain_delay <= Duration::from_secs_f64(tick) + Duration::from_millis(1),
                    "{plain_delay:?}"
                );
                // The next step's tick, never more than a step away.
                let next = time + stepped_delay.as_secs_f64();
                assert!(stepped_delay <= crate::motion::STEP, "{stepped_delay:?}");
                assert!(((next / step).round() * step - next).abs() < 1e-3, "{next}");
                // The pose of the middle of the step, as drawn without one.
                let middle = ((time / step + 1e-3).floor() + 0.5) * step;
                assert_eq!(draw(false, middle).1, stepped, "the same phase at {time}");
            }
            // And it still moves from one step to the next.
            assert_ne!(draw(true, 0.3).1, draw(true, 0.4).1, "style {index}");
        }
    }

    #[test]
    fn with_a_settled_value_it_asks_for_nothing() {
        for style in progress_styles::ALL {
            let delay = repaint_delay(false, |ui| {
                ui.add(Progress::new().value(40.0).style(style));
            });
            assert!(delay > Duration::from_secs(1), "{delay:?}");
        }
    }

    /// Records the sizes and values it is asked to paint.
    struct Recorder(std::sync::Mutex<Vec<(Size, Option<f32>)>>);

    impl ProgressStyle for &'static Recorder {
        fn paint(&self, _: &Ui, progress: &ProgressConfiguration<'_>) {
            self.0
                .lock()
                .unwrap()
                .push((progress.size, progress.fraction));
        }
    }

    #[test]
    fn the_style_and_size_around_it_reach_it_and_its_own_win() {
        static AROUND: Recorder = Recorder(std::sync::Mutex::new(Vec::new()));
        static OWN: Recorder = Recorder(std::sync::Mutex::new(Vec::new()));
        let own: &'static Recorder = &OWN;
        crate::test_ui(|ui| {
            ui.control_size(Size::Small, |ui| {
                ui.progress_style(&AROUND, |ui| {
                    ui.add(Progress::new().value(50.0));
                    ui.add(Progress::new().style(&own).size(Size::Large));
                });
            });
            ui.add(Progress::new().style(&own));
        });
        assert_eq!(*AROUND.0.lock().unwrap(), vec![(Size::Small, Some(0.5))]);
        assert_eq!(
            *OWN.0.lock().unwrap(),
            vec![(Size::Large, None), (Size::Medium, None)]
        );
    }

    #[test]
    fn a_colour_wins_over_a_tint() {
        struct Colour(std::sync::Mutex<Vec<Option<Color32>>>);
        impl ProgressStyle for &'static Colour {
            fn paint(&self, _: &Ui, progress: &ProgressConfiguration<'_>) {
                self.0.lock().unwrap().push(progress.color);
            }
        }
        static SEEN: Colour = Colour(std::sync::Mutex::new(Vec::new()));
        let seen: &'static Colour = &SEEN;
        let mut danger = Color32::TRANSPARENT;
        crate::test_ui(|ui| {
            danger = tokens(ui.ctx()).danger.background;
            ui.add(Progress::new().style(&seen).tint(Tint::Danger));
            ui.add(
                Progress::new()
                    .style(&seen)
                    .tint(Tint::Danger)
                    .color(Color32::RED),
            );
            ui.add(Progress::new().style(&seen));
        });
        assert_eq!(
            *SEEN.0.lock().unwrap(),
            vec![Some(danger), Some(Color32::RED), None]
        );
    }
}
