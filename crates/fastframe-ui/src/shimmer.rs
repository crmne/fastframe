//! A highlight sweeping across text or a block while something loads, as
//! gpui-kit's `ShimmerText` draws it.

use std::time::Duration;

use egui::{
    Color32, CornerRadius, Rect, Response, Role, Sense, TextWrapMode, Ui, Vec2, WidgetInfo,
    WidgetText, pos2,
};

use crate::color::with_opacity;
use crate::spinner::{reduced_motion, smooth_time};
use crate::tokens;

/// How many soft-edged bands stack into the highlight (gpui-kit's 12).
const LAYERS: usize = 12;
/// The default half-width, as a share of the width (gpui-kit's 0.3).
const DEFAULT_SPREAD: f32 = 0.3;
/// A highlight closer than this in lightness to the text would not show,
/// so it sweeps toward the other end instead.
const MIN_LIGHTNESS_GAP: f32 = 0.1;

/// How wide the highlight is: half its width, as a share of the shimmering
/// content's width or in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShimmerSpread {
    /// Half-width as a share of the width, from 0.05 to 1.
    Relative(f32),
    /// Half-width in points, at least 1.
    Absolute(f32),
}

impl Default for ShimmerSpread {
    fn default() -> Self {
        Self::Relative(DEFAULT_SPREAD)
    }
}

/// What shimmers.
enum Content {
    Text(WidgetText),
    Block { size: Vec2, radius: f32 },
}

/// Text, or a block standing in for content, with a soft highlight
/// sweeping across it every two seconds: gpui-kit's `ShimmerText`, for a
/// "Thinking..." label or a loading row.
///
/// The highlight follows the text colour, lightening it in a dark theme and
/// darkening it in a light one. The sweep repaints at 30 frames a second
/// only while on screen, and with reduced motion (an
/// [`egui::Style::animation_time`] of zero) the text shows still.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use std::time::Duration;
/// use fastframe_ui::{Shimmer, ShimmerSpread};
///
/// ui.add(Shimmer::new("Thinking..."));
/// ui.add(Shimmer::new("Searching the project...").duration(Duration::from_secs(3)).spread(ShimmerSpread::Relative(0.4)));
/// ui.add(Shimmer::block([240.0, 16.0]).rounded(4.0));
/// # }
/// ```
#[must_use = "add it with `ui.add(shimmer)`"]
pub struct Shimmer {
    content: Content,
    duration: Duration,
    highlight: Option<Color32>,
    color: Option<Color32>,
    spread: ShimmerSpread,
    reverse: bool,
    once: bool,
    id_salt: Option<egui::IdSalt>,
}

impl std::fmt::Debug for Shimmer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shimmer").finish_non_exhaustive()
    }
}

impl Shimmer {
    /// Shimmering text, wrapped to the available width.
    pub fn new(text: impl Into<WidgetText>) -> Self {
        Self::with_content(Content::Text(text.into()))
    }

    /// A block of `size` points in the theme's skeleton colour, with the
    /// highlight sweeping across it.
    pub fn block(size: impl Into<Vec2>) -> Self {
        Self::with_content(Content::Block {
            size: size.into(),
            radius: 0.0,
        })
    }

    fn with_content(content: Content) -> Self {
        Self {
            content,
            duration: Duration::from_secs(2),
            highlight: None,
            color: None,
            spread: ShimmerSpread::default(),
            reverse: false,
            once: false,
            id_salt: None,
        }
    }

    /// How long one sweep takes. Two seconds unless set; never less than a
    /// millisecond.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration.max(Duration::from_millis(1));
        self
    }

    /// The highlight's colour, in place of one worked out from the text.
    pub fn highlight_color(mut self, color: Color32) -> Self {
        self.highlight = Some(color);
        self
    }

    /// The text's colour, or the block's, in place of the theme's.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// The highlight's half-width. A relative spread is clamped to 0.05 to
    /// 1 and an absolute one to at least a point; a value that is not
    /// finite leaves the spread as it was.
    pub fn spread(mut self, spread: ShimmerSpread) -> Self {
        self.spread = clamp_spread(self.spread, spread);
        self
    }

    /// Sweeps right to left.
    pub fn reverse(mut self, reverse: bool) -> Self {
        self.reverse = reverse;
        self
    }

    /// Sweeps once, then stops, instead of looping. The sweep starts the
    /// first frame the shimmer shows under its id.
    pub fn once(mut self, once: bool) -> Self {
        self.once = once;
        self
    }

    /// Tells apart shimmers with the same text, for [`Shimmer::once`].
    pub fn id_salt(mut self, id_salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(id_salt));
        self
    }

    /// The block's corner radius, in points. No effect on text.
    pub fn rounded(mut self, radius: f32) -> Self {
        if let Content::Block { radius: r, .. } = &mut self.content {
            *r = radius.max(0.0);
        }
        self
    }
}

fn clamp_spread(old: ShimmerSpread, new: ShimmerSpread) -> ShimmerSpread {
    match new {
        ShimmerSpread::Relative(share) if share.is_finite() => {
            ShimmerSpread::Relative(share.clamp(0.05, 1.0))
        }
        ShimmerSpread::Absolute(points) if points.is_finite() => {
            ShimmerSpread::Absolute(points.max(1.0))
        }
        _ => old,
    }
}

/// The band of highlight layer `layer` at `phase` (0 to 1 through a
/// sweep) over `rect`, or `None` when it is off the edge. Layer 0 is the
/// widest and each next one narrower, so stacked they fade at the edges
/// (gpui-kit's `shimmer_band_bounds`).
pub(crate) fn band(rect: Rect, phase: f32, spread: ShimmerSpread, layer: usize) -> Option<Rect> {
    let width = rect.width();
    if width <= 0.0 || rect.height() <= 0.0 || layer >= LAYERS {
        return None;
    }
    let half = match spread {
        ShimmerSpread::Relative(share) => width * share,
        ShimmerSpread::Absolute(points) => points,
    };
    // Start and end fully off the content, with a little room.
    let padding = half / width + 0.05;
    let center = phase.mul_add(1.0 + padding * 2.0, -padding) * width;
    let radius = half * (1.0 - layer as f32 / LAYERS as f32);
    let left = (center - radius).max(0.0);
    let right = (center + radius).min(width);
    (right > left).then(|| {
        Rect::from_min_max(
            pos2(rect.left() + left, rect.top()),
            pos2(rect.left() + right, rect.bottom()),
        )
    })
}

/// HSL lightness, from 0 to 1.
fn lightness(color: Color32) -> f32 {
    let [r, g, b, _] = color.to_array();
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    (f32::from(max) + f32::from(min)) / 2.0 / 255.0
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
        channel(a.a(), b.a()),
    )
}

/// The colour of one highlight layer over `text`: a fifth of the way to
/// the theme's foreground in a dark theme or its background in a light one
/// (to the other end when the text is already there), at an opacity that
/// stacks to 60% in the dark and 75% in the light.
pub(crate) fn layer_color(
    text: Color32,
    background: Color32,
    foreground: Color32,
    dark: bool,
    highlight: Option<Color32>,
) -> Color32 {
    let highlight = highlight.unwrap_or_else(|| {
        let (target, opposite) = if dark {
            (foreground, background)
        } else {
            (background, foreground)
        };
        let target = if (lightness(target) - lightness(text)).abs() < MIN_LIGHTNESS_GAP {
            opposite
        } else {
            target
        };
        mix(text, target, 0.2)
    });
    let peak: f32 = if dark { 0.6 } else { 0.75 };
    let per_layer = 1.0 - (1.0 - peak).powf(1.0 / LAYERS as f32);
    with_opacity(highlight, per_layer)
}

/// How far through its sweep a shimmer is `elapsed` seconds in, and
/// whether it has finished (a looping one never does).
pub(crate) fn sweep_phase(elapsed: f64, duration: f64, once: bool, reverse: bool) -> (f32, bool) {
    let (phase, done) = if once {
        let t = (elapsed / duration).clamp(0.0, 1.0) as f32;
        (t, elapsed >= duration)
    } else {
        ((elapsed / duration).rem_euclid(1.0) as f32, false)
    };
    (if reverse { 1.0 - phase } else { phase }, done)
}

impl egui::Widget for Shimmer {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        let (rect, response, galley, label) = match &self.content {
            Content::Text(text) => {
                let galley = crate::bidi::reorder(text.clone().into_galley(
                    ui,
                    Some(TextWrapMode::Wrap),
                    ui.available_width(),
                    egui::TextStyle::Body,
                ));
                let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
                (rect, response, Some(galley), Some(text.text().to_owned()))
            }
            Content::Block { size, .. } => {
                let (rect, response) = ui.allocate_exact_size(*size, Sense::hover());
                (rect, response, None, None)
            }
        };
        let enabled = ui.is_enabled();
        response.widget_info(|| match &label {
            Some(label) => WidgetInfo::labeled(Role::Label, enabled, label),
            None => WidgetInfo::new(Role::GenericContainer),
        });
        if !ui.is_rect_visible(rect) {
            return response;
        }

        let base = self.color.unwrap_or(match self.content {
            Content::Text(_) => ui.visuals().text_color(),
            Content::Block { .. } => theme.controls.skeleton,
        });
        let painter = ui.painter();
        let radius = match self.content {
            Content::Block { radius, .. } => radius,
            Content::Text(_) => 0.0,
        };
        let position = rect.min;
        match &galley {
            Some(galley) => painter.galley(position, galley.clone(), base),
            None => {
                painter.rect_filled(rect, CornerRadius::from(radius), base);
            }
        }
        if reduced_motion(ui) {
            return response;
        }

        let now = ui.input(|input| input.time);
        let start = if self.once {
            let salt = self.id_salt.unwrap_or_else(|| {
                egui::IdSalt::new(("fastframe-shimmer", label.as_deref().unwrap_or_default()))
            });
            let id = ui.scope_id().with_salt(salt);
            ui.ctx()
                .data_mut(|data| *data.get_temp_mut_or_insert_with(id, || now))
        } else {
            0.0
        };
        let duration = self.duration.as_secs_f64();
        // A sweep that has run its course asks for nothing more.
        if sweep_phase(now - start, duration, self.once, self.reverse).1 {
            return response;
        }
        let Some(time) = smooth_time(ui) else {
            return response;
        };
        let (phase, _) = sweep_phase(time - start, duration, self.once, self.reverse);
        let color = layer_color(
            base,
            theme.background,
            theme.foreground,
            theme.dark,
            self.highlight,
        );
        for layer in 0..LAYERS {
            let Some(band) = band(rect, phase, self.spread, layer) else {
                continue;
            };
            let clipped = painter.with_clip_rect(band.intersect(painter.clip_rect()));
            match &galley {
                Some(galley) => {
                    clipped.galley_with_override_text_color(position, galley.clone(), color);
                }
                None => {
                    clipped.rect_filled(rect, CornerRadius::from(radius), color);
                }
            }
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line() -> Rect {
        Rect::from_min_size(pos2(10.0, 0.0), egui::vec2(100.0, 20.0))
    }

    #[test]
    fn the_band_starts_and_ends_off_the_content() {
        let spread = ShimmerSpread::default();
        assert_eq!(band(line(), 0.0, spread, 0), None);
        assert_eq!(band(line(), 1.0, spread, 0), None);
        let middle = band(line(), 0.5, spread, 0).expect("on the content");
        assert!((middle.center().x - 60.0).abs() < 1e-3);
        assert!((middle.width() - 60.0).abs() < 1e-3);
        assert_eq!(middle.height(), 20.0);
    }

    #[test]
    fn inner_layers_are_narrower() {
        let spread = ShimmerSpread::Absolute(24.0);
        let outer = band(line(), 0.5, spread, 0).expect("on the content");
        let inner = band(line(), 0.5, spread, LAYERS - 1).expect("on the content");
        assert!((outer.width() - 48.0).abs() < 1e-3);
        assert!(inner.width() < outer.width() / 4.0);
        assert_eq!(band(line(), 0.5, spread, LAYERS), None);
    }

    #[test]
    fn spread_is_clamped_and_ignores_nonsense() {
        let start = ShimmerSpread::default();
        assert_eq!(
            clamp_spread(start, ShimmerSpread::Relative(0.0)),
            ShimmerSpread::Relative(0.05)
        );
        assert_eq!(
            clamp_spread(start, ShimmerSpread::Relative(2.0)),
            ShimmerSpread::Relative(1.0)
        );
        assert_eq!(
            clamp_spread(start, ShimmerSpread::Absolute(0.0)),
            ShimmerSpread::Absolute(1.0)
        );
        assert_eq!(
            clamp_spread(start, ShimmerSpread::Relative(f32::NAN)),
            start
        );
    }

    #[test]
    fn the_highlight_moves_away_from_the_text() {
        let black = Color32::from_rgb(10, 10, 10);
        let white = Color32::from_rgb(250, 250, 250);
        // Dark theme, light text: already at the foreground, so it darkens.
        let dark = layer_color(white, black, white, true, None);
        assert!(dark.r() < 250);
        // Dark theme, grey text: lightens toward the foreground.
        let grey = Color32::from_rgb(128, 128, 128);
        let lit = layer_color(grey, black, white, true, None);
        let opacity = f32::from(lit.a()) / 255.0;
        assert!(f32::from(lit.r()) / opacity > 128.0);
        // An explicit colour wins.
        let red = layer_color(grey, black, white, false, Some(Color32::RED));
        assert!(red.r() > 0 && red.g() == 0);
    }

    #[test]
    fn stacked_layers_peak_at_the_theme_opacity() {
        let one = layer_color(Color32::GRAY, Color32::BLACK, Color32::WHITE, true, None);
        let per = f32::from(one.a()) / 255.0;
        let stacked = 1.0 - (1.0 - per).powi(LAYERS as i32);
        assert!((stacked - 0.6).abs() < 0.03, "{stacked}");
    }

    #[test]
    fn a_loop_wraps_and_a_single_sweep_finishes() {
        assert_eq!(sweep_phase(0.5, 2.0, false, false), (0.25, false));
        assert_eq!(sweep_phase(2.5, 2.0, false, false), (0.25, false));
        assert_eq!(sweep_phase(0.5, 2.0, false, true), (0.75, false));
        assert_eq!(sweep_phase(1.0, 2.0, true, false), (0.5, false));
        assert_eq!(sweep_phase(3.0, 2.0, true, false), (1.0, true));
    }

    #[test]
    fn a_still_shimmer_asks_for_no_frames() {
        let add = |ui: &mut Ui| {
            ui.add(Shimmer::new("Thinking..."));
        };
        assert!(crate::spinner::repaint_delay(true, add) > std::time::Duration::from_secs(1));
        assert!(crate::spinner::repaint_delay(false, add) < std::time::Duration::from_secs(1));
    }

    #[test]
    fn a_block_takes_its_size() {
        let mut size = Vec2::ZERO;
        crate::test_ui(|ui| {
            size = ui
                .add(Shimmer::block([120.0, 16.0]).rounded(4.0))
                .rect
                .size();
        });
        assert_eq!(size, egui::vec2(120.0, 16.0));
    }
}
