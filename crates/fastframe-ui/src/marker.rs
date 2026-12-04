//! Status lines in a transcript, as gpui-kit's `Marker` draws them ("Today",
//! "Thinking...", "Alice joined"), and TonePush's two-part marker chip.

use std::sync::Arc;

use egui::{
    Align, Color32, CornerRadius, FontId, Galley, Image, InnerResponse, Painter, Pos2, Rect,
    Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, WidgetText, pos2, vec2,
};

use crate::button::GlyphFn;
use crate::color::with_opacity;
use crate::{Progress, progress_styles, tokens};

/// How a marker is framed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MarkerVariant {
    /// The text alone. The default.
    #[default]
    Plain,
    /// The text between two rules, as a date divider.
    Separator,
    /// The text over a bottom border.
    Border,
}

/// Where a marker's content sits along its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkerAlignment {
    /// At the start: the default for plain and bordered markers.
    Start,
    /// Centred: the default for separators.
    Center,
    /// At the end.
    End,
}

/// How a loading marker shows it is busy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MarkerLoadingStyle {
    /// A small spinner before the text. The default.
    #[default]
    Spinner,
    /// A highlight sweeping across the text.
    Shimmer,
}

/// A one-line status in a transcript: muted 14-point text, optionally with
/// an icon, between rules, over a border, or loading.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Marker, MarkerLoadingStyle, MarkerVariant};
///
/// ui.add(Marker::new("Today").variant(MarkerVariant::Separator));
/// ui.add(Marker::new("Thinking").loading(true).loading_style(MarkerLoadingStyle::Shimmer));
/// Marker::new("Alice left the chat.").show(ui, |ui| {
///     ui.link("Undo")
/// });
/// # }
/// ```
#[must_use = "add it with `ui.add(marker)` or call `show`"]
#[derive(Debug)]
pub struct Marker<'a> {
    text: WidgetText,
    variant: MarkerVariant,
    alignment: Option<MarkerAlignment>,
    loading: bool,
    loading_style: MarkerLoadingStyle,
    icon: Option<Image<'a>>,
    glyph: Option<GlyphFn>,
}

/// The gap between a marker's parts (`gap_2`).
const GAP: f32 = 8.0;
/// The icon slot (`size_4`).
const ICON: f32 = 16.0;
/// The line height of gpui-kit's body text (`text_sm`, 1.5), for tests:
/// a marker's text is in the look's body size.
#[cfg(test)]
const LINE_HEIGHT: f32 = 21.0;
/// How long one shimmer sweep takes (gpui-kit's 2 s).
const SHIMMER_SECONDS: f64 = 2.0;
/// How wide the shimmer's highlight is, as a share of the text's width.
const SHIMMER_SPREAD: f32 = 0.3;
/// How many bands build the highlight's soft edges (gpui-kit's 12 layers).
const SHIMMER_LAYERS: usize = 12;

impl<'a> Marker<'a> {
    /// A plain marker.
    pub fn new(text: impl Into<WidgetText>) -> Self {
        Self {
            text: text.into(),
            variant: MarkerVariant::Plain,
            alignment: None,
            loading: false,
            loading_style: MarkerLoadingStyle::Spinner,
            icon: None,
            glyph: None,
        }
    }

    /// The framing.
    pub fn variant(mut self, variant: MarkerVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Where the content sits, instead of the variant's default.
    pub fn alignment(mut self, alignment: MarkerAlignment) -> Self {
        self.alignment = Some(alignment);
        self
    }

    /// Shows that something is still happening.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// How loading shows.
    pub fn loading_style(mut self, style: MarkerLoadingStyle) -> Self {
        self.loading_style = style;
        self
    }

    /// An icon before the text, 16 points square. It replaces the loading
    /// spinner.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// A painted icon before the text, for the crate's own glyphs.
    #[allow(dead_code, reason = "for components that mark with a painted glyph")]
    pub(crate) fn glyph(mut self, glyph: GlyphFn) -> Self {
        self.glyph = Some(glyph);
        self
    }

    fn resolved_alignment(&self) -> MarkerAlignment {
        self.alignment.unwrap_or(match self.variant {
            MarkerVariant::Separator => MarkerAlignment::Center,
            MarkerVariant::Plain | MarkerVariant::Border => MarkerAlignment::Start,
        })
    }

    /// Shows the marker with `add` laid out after its text, for a link or a
    /// button.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        self.show_impl(ui, add)
    }

    fn show_impl<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let theme = tokens(ui.ctx());
        let id = ui.next_auto_id();
        let alignment = self.resolved_alignment();
        let available = ui.available_rect_before_wrap();
        let separator = self.variant == MarkerVariant::Separator;
        let color = theme.muted_foreground;
        let has_icon = self.icon.is_some() || self.glyph.is_some();
        let spinner =
            self.loading && self.loading_style == MarkerLoadingStyle::Spinner && !has_icon;
        let shimmer = self.loading && self.loading_style == MarkerLoadingStyle::Shimmer;
        let lead = if has_icon || spinner { ICON + GAP } else { 0.0 };
        // Rules need room of their own beside the content.
        let rules = match (separator, alignment) {
            (false, _) => 0.0,
            (true, MarkerAlignment::Center) => 2.0 * (GAP + 4.0 + 8.0),
            (true, _) => GAP + 4.0 + 8.0,
        };
        let wrap = (available.width() - lead - rules).max(1.0);
        let galley = marker_galley(ui, &self.text, wrap, color);
        let spoken = self.text.text().to_owned();
        let align = match alignment {
            MarkerAlignment::Start => Align::Min,
            MarkerAlignment::Center => Align::Center,
            MarkerAlignment::End => Align::Max,
        };
        let icon = self.icon;
        let glyph = self.glyph;
        let row = crate::message::placed_row(
            ui,
            id.with("row"),
            align,
            0.0,
            galley.size().y.max(ICON),
            |ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                ui.set_min_height(ICON);
                if let Some(icon) = icon {
                    ui.add(icon.fit_to_exact_size(Vec2::splat(ICON)).tint(color));
                } else if let Some(glyph) = glyph {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
                    glyph(ui.painter(), rect, color);
                } else if spinner {
                    ui.allocate_ui(Vec2::splat(ICON), |ui| {
                        ui.centered_and_justified(|ui| {
                            ui.add(
                                // The look's spinner.
                                Progress::new()
                                    .style(&progress_styles::Automatic)
                                    .size(crate::Size::XSmall)
                                    .color(color),
                            )
                        });
                    });
                }
                let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
                if ui.is_rect_visible(rect) {
                    if shimmer && !crate::spinner::reduced_motion(ui) {
                        paint_shimmer(ui, ui.painter(), rect.min, &galley, color, theme.foreground);
                    } else {
                        ui.painter().galley_with_override_text_color(
                            rect.min,
                            galley.clone(),
                            color,
                        );
                    }
                }
                add(ui)
            },
        );
        let mut rect = Rect::from_min_max(
            pos2(available.left(), row.rect.top()),
            pos2(
                available.right(),
                row.rect.bottom().max(row.rect.top() + ICON),
            ),
        );
        if separator {
            let y = row.rect.center().y;
            let stroke = Stroke::new(1.0, theme.border);
            let ppp = ui.pixels_per_point();
            let snap = |y: f32| (y * ppp).round() / ppp + 0.5 / ppp;
            if alignment != MarkerAlignment::Start {
                let end = row.rect.left() - GAP - 4.0;
                if end > available.left() {
                    ui.painter().hline(available.left()..=end, snap(y), stroke);
                }
            }
            if alignment != MarkerAlignment::End {
                let start = row.rect.right() + GAP + 4.0;
                if start < available.right() {
                    ui.painter()
                        .hline(start..=available.right(), snap(y), stroke);
                }
            }
        }
        if self.variant == MarkerVariant::Border {
            rect.max.y += 8.0;
            let ppp = ui.pixels_per_point();
            let y = ((rect.bottom() - 0.5) * ppp).round() / ppp;
            ui.painter()
                .hline(rect.x_range(), y, Stroke::new(1.0, theme.border));
        }
        ui.advance_cursor_after_rect(rect);
        let response = ui.interact(rect, id, Sense::hover());
        let loading = self.loading;
        response.widget_info(|| {
            WidgetInfo::labeled(
                if loading { Role::Status } else { Role::Label },
                ui.is_enabled(),
                &spoken,
            )
        });
        InnerResponse::new(row.inner, response)
    }
}

impl egui::Widget for Marker<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show_impl(ui, |_| ()).response
    }
}

fn marker_galley(ui: &Ui, text: &WidgetText, width: f32, color: Color32) -> Arc<Galley> {
    let size = crate::tokens(ui.ctx()).shape.type_scale.body.size;
    let mut job = text.clone().into_layout_job(
        ui.style(),
        egui::FontSelection::FontId(FontId::proportional(size)),
        Align::Center,
    );
    let job_mut = Arc::make_mut(&mut job);
    job_mut.wrap.max_width = width;
    for section in &mut job_mut.sections {
        section.format.line_height = Some(size * 1.5);
        if section.format.color == Color32::PLACEHOLDER {
            section.format.color = color;
        }
    }
    crate::bidi::reorder(ui.painter().layout_job(Arc::unwrap_or_clone(job)))
}

/// The highlight's centre, as a share of the text's width from its left
/// edge, `phase` of the way through a sweep: it enters from beyond the left
/// edge and leaves beyond the right.
pub(crate) fn shimmer_centre(phase: f32) -> f32 {
    -SHIMMER_SPREAD + (1.0 + 2.0 * SHIMMER_SPREAD) * phase.clamp(0.0, 1.0)
}

/// Paints `galley` at `pos` in `base`, with a soft band of `highlight`
/// sweeping across it every two seconds: the band is built of
/// [`SHIMMER_LAYERS`] nested clips, narrower and brighter towards the
/// middle, as gpui-kit's `ShimmerText` layers its gradient. It moves on
/// the [`SMOOTH_FPS`](crate::motion::SMOOTH_FPS) grid and asks for its
/// next frame, so paint it only while it is on screen.
pub(crate) fn paint_shimmer(
    ui: &Ui,
    painter: &Painter,
    pos: Pos2,
    galley: &Arc<Galley>,
    base: Color32,
    highlight: Color32,
) {
    painter.galley_with_override_text_color(pos, galley.clone(), base);
    let width = galley.size().x;
    let Some(time) = crate::spinner::smooth_time(ui) else {
        return;
    };
    let phase = crate::spinner::phase(time, SHIMMER_SECONDS);
    let centre = pos.x + width * shimmer_centre(phase);
    let half = width * SHIMMER_SPREAD / 2.0;
    let text_rect = Rect::from_min_size(pos, galley.size());
    for layer in 0..SHIMMER_LAYERS {
        let share = 1.0 - layer as f32 / SHIMMER_LAYERS as f32;
        let band = Rect::from_x_y_ranges(
            (centre - half * share)..=(centre + half * share),
            text_rect.y_range(),
        );
        let clip = band.intersect(painter.clip_rect()).intersect(text_rect);
        if clip.is_positive() {
            painter
                .with_clip_rect(clip)
                .galley_with_override_text_color(
                    pos,
                    galley.clone(),
                    with_opacity(highlight, 1.0 / SHIMMER_LAYERS as f32 * 2.0),
                );
        }
    }
}

/// TonePush's two-part marker chip: a family ("HX", "PRO") then a model
/// ("Stomp", "2.x") in one rounded chip, split by a rule. Solid when it
/// applies, dashed and faint when it does not. It can paint into a rect it
/// is given without allocating, for a table cell or a tile's corner.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::MarkerChip;
///
/// ui.add(MarkerChip::new("HX", "Stomp"));
/// ui.add(MarkerChip::new("PRO", "2.x").solid(false));
/// ui.add(MarkerChip::new("HX", ""));
/// # }
/// ```
#[derive(Clone, Copy, Debug)]
#[must_use = "add it with `ui.add(chip)`"]
pub struct MarkerChip<'a> {
    family: &'a str,
    model: &'a str,
    solid: bool,
}

/// The chip's height and text size (TonePush's 18 and 10.5 points).
const CHIP_HEIGHT: f32 = 18.0;
const CHIP_TEXT: f32 = 10.5;

impl<'a> MarkerChip<'a> {
    /// A solid chip. An empty `model` leaves the family alone.
    pub fn new(family: &'a str, model: &'a str) -> Self {
        Self {
            family,
            model,
            solid: true,
        }
    }

    /// Solid when it applies; dashed and faint when it does not.
    pub fn solid(mut self, solid: bool) -> Self {
        self.solid = solid;
        self
    }

    fn galleys(&self, ui: &Ui) -> (Arc<Galley>, Option<Arc<Galley>>) {
        let theme = tokens(ui.ctx());
        let (family_ink, model_ink) = if self.solid {
            (theme.foreground, theme.muted_foreground)
        } else {
            let faint = with_opacity(theme.muted_foreground, 0.6);
            (faint, faint)
        };
        let bold = crate::alert::weighted_font(ui.ctx(), CHIP_TEXT, "inter-semibold");
        let medium = crate::alert::weighted_font(ui.ctx(), CHIP_TEXT, "inter-medium");
        let family = ui
            .painter()
            .layout_no_wrap(self.family.to_owned(), bold, family_ink);
        let model = (!self.model.is_empty()).then(|| {
            ui.painter()
                .layout_no_wrap(self.model.to_owned(), medium, model_ink)
        });
        (family, model)
    }

    /// How much room it takes.
    #[must_use]
    pub fn size(&self, ui: &Ui) -> Vec2 {
        let (family, model) = self.galleys(ui);
        chip_size(family.size().x, model.map(|model| model.size().x))
    }

    /// Paints it in `rect` without allocating.
    pub fn paint(&self, ui: &Ui, rect: Rect) {
        let theme = tokens(ui.ctx());
        let painter = ui.painter();
        let (family, model) = self.galleys(ui);
        let split = rect.left() + family.size().x + if model.is_some() { 10.0 } else { 12.0 };
        let radius = 5u8;
        if self.solid {
            painter.rect_filled(
                Rect::from_min_max(rect.min, pos2(split, rect.bottom())),
                CornerRadius {
                    nw: radius,
                    sw: radius,
                    ne: if model.is_some() { 0 } else { radius },
                    se: if model.is_some() { 0 } else { radius },
                },
                theme.muted,
            );
            painter.rect_stroke(
                rect,
                CornerRadius::same(radius),
                Stroke::new(1.0, theme.border),
                StrokeKind::Inside,
            );
            if model.is_some() {
                painter.vline(
                    split + 0.5,
                    (rect.top() + 1.0)..=(rect.bottom() - 1.0),
                    Stroke::new(1.0, theme.border),
                );
            }
        } else {
            dashed_rect(
                painter,
                rect.shrink(0.5),
                4.5,
                Stroke::new(1.0, theme.border),
            );
            if model.is_some() {
                let mut y = rect.top() + 2.0;
                while y < rect.bottom() - 2.0 {
                    painter.vline(
                        split + 0.5,
                        y..=(y + 2.0).min(rect.bottom() - 2.0),
                        Stroke::new(1.0, theme.border),
                    );
                    y += 4.0;
                }
            }
        }
        let y = rect.center().y;
        let family_left = rect.left() + if model.is_some() { 5.0 } else { 6.0 };
        let family_pos = pos2(family_left, (y - family.size().y / 2.0).round());
        painter.galley(family_pos, family, Color32::PLACEHOLDER);
        if let Some(model) = model {
            let model_pos = pos2(split + 6.0, (y - model.size().y / 2.0).round());
            painter.galley(model_pos, model, Color32::PLACEHOLDER);
        }
    }
}

/// A chip around a family `family` points wide and a model `model` wide.
pub(crate) fn chip_size(family: f32, model: Option<f32>) -> Vec2 {
    let mut width = family + if model.is_some() { 10.0 } else { 12.0 };
    if let Some(model) = model {
        width += 1.0 + model + 11.0;
    }
    vec2(width.ceil(), CHIP_HEIGHT)
}

/// A rounded rectangle's outline in three-point dashes with two-point gaps.
fn dashed_rect(painter: &Painter, rect: Rect, radius: f32, stroke: Stroke) {
    let radius = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let mut points = Vec::new();
    let corners = [
        (
            pos2(rect.left() + radius, rect.top() + radius),
            std::f32::consts::PI,
        ),
        (
            pos2(rect.right() - radius, rect.top() + radius),
            -std::f32::consts::FRAC_PI_2,
        ),
        (pos2(rect.right() - radius, rect.bottom() - radius), 0.0),
        (
            pos2(rect.left() + radius, rect.bottom() - radius),
            std::f32::consts::FRAC_PI_2,
        ),
    ];
    for (centre, start) in corners {
        for step in 0..=4 {
            let angle = start + std::f32::consts::FRAC_PI_2 * step as f32 / 4.0;
            points.push(centre + vec2(angle.cos(), angle.sin()) * radius);
        }
    }
    if let Some(first) = points.first().copied() {
        points.push(first);
    }
    painter.extend(egui::Shape::dashed_line(&points, stroke, 3.0, 2.0));
}

impl egui::Widget for MarkerChip<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let size = self.size(ui);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let spoken = if self.model.is_empty() {
            self.family.to_owned()
        } else {
            format!("{} {}", self.family, self.model)
        };
        response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), &spoken));
        if ui.is_rect_visible(rect) {
            self.paint(ui, rect);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separators_centre_by_default() {
        let marker = Marker::new("Today").variant(MarkerVariant::Separator);
        assert_eq!(marker.resolved_alignment(), MarkerAlignment::Center);
        assert_eq!(
            Marker::new("x").resolved_alignment(),
            MarkerAlignment::Start
        );
        let ended = Marker::new("x")
            .variant(MarkerVariant::Separator)
            .alignment(MarkerAlignment::End);
        assert_eq!(ended.resolved_alignment(), MarkerAlignment::End);
    }

    #[test]
    fn the_shimmer_sweeps_from_beyond_one_edge_to_beyond_the_other() {
        assert_eq!(shimmer_centre(0.0), -SHIMMER_SPREAD);
        assert!((shimmer_centre(0.5) - 0.5).abs() < 1e-6);
        assert!((shimmer_centre(1.0) - (1.0 + SHIMMER_SPREAD)).abs() < 1e-6);
    }

    #[test]
    fn a_chip_has_room_for_both_parts() {
        assert_eq!(chip_size(20.0, None), vec2(32.0, CHIP_HEIGHT));
        assert_eq!(chip_size(20.0, Some(30.0)), vec2(72.0, CHIP_HEIGHT));
    }

    #[test]
    fn a_marker_fills_its_row() {
        let mut out = Vec::new();
        crate::test_ui(|ui| {
            let width = ui.available_width();
            let plain = ui.add(Marker::new("Today"));
            let border = ui.add(Marker::new("Today").variant(MarkerVariant::Border));
            out.push((width, plain.rect, border.rect));
        });
        let (width, plain, border) = out[0];
        assert_eq!(plain.width(), width);
        assert_eq!(plain.height(), LINE_HEIGHT);
        assert_eq!(border.height(), LINE_HEIGHT + 8.0);
    }

    #[test]
    fn a_shimmering_marker_repaints_but_holds_still_for_reduced_motion() {
        let marker = |ui: &mut Ui| {
            ui.add(
                Marker::new("Thinking")
                    .loading(true)
                    .loading_style(MarkerLoadingStyle::Shimmer),
            );
        };
        assert!(crate::spinner::repaint_delay(false, marker) < std::time::Duration::from_secs(1));
        assert_eq!(
            crate::spinner::repaint_delay(true, marker),
            std::time::Duration::MAX
        );
    }
}
