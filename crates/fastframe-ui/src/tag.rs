//! Small status labels, drawn by a [`TagStyle`]: filled or outlined in
//! the shadcn look, or one of your own.

use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontId, Galley, Painter, Rect, Response, Role, Sense, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo, WidgetText,
};

use crate::button::Tint;
use crate::color::{from_rgb, with_opacity};
use crate::{Size, Tokens, environment, tailwind, theme};

/// A colour family for [`Tag::color`], from the Tailwind palette gpui-kit's
/// colour names use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs, reason = "each variant is the colour it names")]
pub enum TagColor {
    Neutral,
    Gray,
    Red,
    Orange,
    Amber,
    Yellow,
    Lime,
    Green,
    Emerald,
    Teal,
    Cyan,
    Sky,
    Blue,
    Indigo,
    Violet,
    Purple,
    Fuchsia,
    Pink,
    Rose,
}

impl TagColor {
    /// Every colour, in gpui-kit's order.
    pub const ALL: [Self; 19] = [
        Self::Neutral,
        Self::Gray,
        Self::Red,
        Self::Orange,
        Self::Amber,
        Self::Yellow,
        Self::Lime,
        Self::Green,
        Self::Emerald,
        Self::Teal,
        Self::Cyan,
        Self::Sky,
        Self::Blue,
        Self::Indigo,
        Self::Violet,
        Self::Purple,
        Self::Fuchsia,
        Self::Pink,
        Self::Rose,
    ];

    /// The colour's name, as gpui-kit writes it ("Blue").
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Neutral => "Neutral",
            Self::Gray => "Gray",
            Self::Red => "Red",
            Self::Orange => "Orange",
            Self::Amber => "Amber",
            Self::Yellow => "Yellow",
            Self::Lime => "Lime",
            Self::Green => "Green",
            Self::Emerald => "Emerald",
            Self::Teal => "Teal",
            Self::Cyan => "Cyan",
            Self::Sky => "Sky",
            Self::Blue => "Blue",
            Self::Indigo => "Indigo",
            Self::Violet => "Violet",
            Self::Purple => "Purple",
            Self::Fuchsia => "Fuchsia",
            Self::Pink => "Pink",
            Self::Rose => "Rose",
        }
    }

    /// The colour at a Tailwind scale step (50 to 950).
    fn scale(self, step: u16) -> Color32 {
        let family = self.name().to_ascii_lowercase();
        tailwind::lookup(&family, step).map_or(Color32::GRAY, from_rgb)
    }
}

/// What colour a tag is: a theme tint, a palette colour, or colours of
/// its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Colors {
    /// A theme tint, or the quiet secondary colours without one.
    Tint(Option<Tint>),
    /// A pale tint of a palette colour.
    Palette(TagColor),
    /// Colours of its own.
    Custom(TagColors),
}

/// The colours a tag draws with: its fill, its text and its border.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagColors {
    /// The fill.
    pub fill: Color32,
    /// The text.
    pub foreground: Color32,
    /// The border.
    pub border: Color32,
}

/// Draws a [`Tag`], as SwiftUI's views take styles.
///
/// The tag measures its text and takes its space; the style paints its
/// box and its text.
///
/// ```
/// use fastframe_ui::{TagConfiguration, TagStyle};
///
/// /// A dot of the tag's colour before plain text.
/// struct Dot;
///
/// impl TagStyle for Dot {
///     fn paint(&self, ui: &egui::Ui, tag: &TagConfiguration<'_>) {
///         let theme = fastframe_ui::theme(ui.ctx());
///         let colors = tag.colors(&theme, false);
///         let centre = egui::pos2(tag.rect.left() + 5.0, tag.rect.center().y);
///         tag.painter().circle_filled(centre, 3.0, colors.fill);
///         tag.paint_text(theme.foreground);
///     }
/// }
/// ```
pub trait TagStyle: Send + Sync + std::any::Any {
    /// Paints the tag: its box and its text (usually with
    /// [`TagConfiguration::paint_text`]).
    fn paint(&self, ui: &Ui, tag: &TagConfiguration<'_>);
}

/// Everything a [`TagStyle`] needs to draw one tag.
pub struct TagConfiguration<'a> {
    /// Where the tag is.
    pub rect: Rect,
    /// Its theme tint, when it has one rather than a palette colour or
    /// colours of its own.
    pub tint: Option<Tint>,
    /// Its size.
    pub size: Size,
    /// The radius its corners ask for, from [`Tag::rounded`].
    pub corner_radius: f32,
    painter: &'a Painter,
    galley: Arc<Galley>,
    colors: Colors,
}

impl TagConfiguration<'_> {
    /// A painter for the tag.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        self.painter
    }

    /// The tag's colours as gpui-kit draws them, filled or, with
    /// `outline`, as an outline with no fill.
    #[must_use]
    pub fn colors(&self, theme: &Tokens, outline: bool) -> TagColors {
        colors(theme, self.colors, outline)
    }

    /// Paints the text, centred on its capitals, in `color`.
    pub fn paint_text(&self, color: Color32) {
        let ctx = self.painter.ctx();
        let ppp = ctx.pixels_per_point();
        let x = ((self.rect.center().x - self.galley.size().x / 2.0) * ppp).round() / ppp;
        let y = crate::paint::text_top(ctx, self.rect.center().y, &self.galley);
        self.painter
            .galley_with_override_text_color(egui::pos2(x, y), self.galley.clone(), color);
    }

    /// Paints a box with the corners the tag asks for: `fill`, and a
    /// one-point `border` inside its edge.
    pub fn paint_box(&self, fill: Color32, border: Color32) {
        self.painter.rect(
            self.rect,
            CornerRadius::from(self.corner_radius.min(self.rect.height() / 2.0)),
            fill,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
    }
}

/// gpui-kit's tags.
pub mod tag_styles {
    use super::{TagConfiguration, TagStyle};
    use crate::theme;

    /// A tag filled with its colour, and the default.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Filled;

    /// Only the border and text, with no fill.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Outline;

    fn paint(ui: &egui::Ui, tag: &TagConfiguration<'_>, outline: bool) {
        let colors = tag.colors(&theme(ui.ctx()), outline);
        tag.paint_box(colors.fill, colors.border);
        tag.paint_text(colors.foreground);
    }

    impl TagStyle for Filled {
        fn paint(&self, ui: &egui::Ui, tag: &TagConfiguration<'_>) {
            paint(ui, tag, false);
        }
    }

    impl TagStyle for Outline {
        fn paint(&self, ui: &egui::Ui, tag: &TagConfiguration<'_>) {
            paint(ui, tag, true);
        }
    }
}

crate::environment::style_key!(
    /// The key of the [`TagStyle`] set around a point, for a
    /// [`Look`](crate::Look).
    TagStyleKey,
    TagStyle,
    "fastframe-ui-env-tag-style"
);

/// A small label for a status or a category.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Tag, TagColor, Tint, UiExt, tag_styles};
///
/// ui.add(Tag::success("Paid"));
/// ui.add(Tag::new("Draft").style(&tag_styles::Outline));
/// ui.add(Tag::color(TagColor::Violet, "Design").small().rounded_full());
/// ui.add(Tag::new("Beta").tint(Tint::Info));
///
/// // Every tag in here, unless it picks its own style.
/// ui.tag_style(tag_styles::Outline, |ui| {
///     ui.add(Tag::warning("Overdue"));
/// });
/// # }
/// ```
#[must_use = "add it with `ui.add(tag)`"]
pub struct Tag<'a> {
    text: WidgetText,
    colors: Colors,
    style: Option<&'a (dyn TagStyle + 'static)>,
    size: Option<Size>,
    rounded: Option<f32>,
}

impl<'a> Tag<'a> {
    /// A quiet secondary tag.
    pub fn new(text: impl Into<WidgetText>) -> Self {
        Self {
            text: text.into(),
            colors: Colors::Tint(None),
            style: None,
            size: None,
            rounded: None,
        }
    }

    /// A primary tag.
    pub fn primary(text: impl Into<WidgetText>) -> Self {
        Self::new(text).tint(Tint::Primary)
    }

    /// A danger tag.
    pub fn danger(text: impl Into<WidgetText>) -> Self {
        Self::new(text).tint(Tint::Danger)
    }

    /// A success tag.
    pub fn success(text: impl Into<WidgetText>) -> Self {
        Self::new(text).tint(Tint::Success)
    }

    /// A warning tag.
    pub fn warning(text: impl Into<WidgetText>) -> Self {
        Self::new(text).tint(Tint::Warning)
    }

    /// An info tag.
    pub fn info(text: impl Into<WidgetText>) -> Self {
        Self::new(text).tint(Tint::Info)
    }

    /// A tag tinted with a palette colour.
    pub fn color(color: TagColor, text: impl Into<WidgetText>) -> Self {
        Self {
            colors: Colors::Palette(color),
            ..Self::new(text)
        }
    }

    /// A tag in colours of your own.
    pub fn custom(
        text: impl Into<WidgetText>,
        color: Color32,
        foreground: Color32,
        border: Color32,
    ) -> Self {
        Self {
            colors: Colors::Custom(TagColors {
                fill: color,
                foreground,
                border,
            }),
            ..Self::new(text)
        }
    }

    /// One of the theme's colours, for a status.
    pub fn tint(mut self, tint: Tint) -> Self {
        self.colors = Colors::Tint(Some(tint));
        self
    }

    /// Draws it with `style` instead of the style set around it.
    pub fn style(mut self, style: &'a (dyn TagStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// The size: small (and extra small) or medium, with large text for
    /// [`Size::Large`]. Without it, the size set around it with
    /// [`UiExt::control_size`](crate::UiExt::control_size).
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// Shorthand for [`Size::Small`].
    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    /// The corner radius, in points. Half the look's radius when small,
    /// the look's radius otherwise.
    pub fn rounded(mut self, radius: f32) -> Self {
        self.rounded = Some(radius);
        self
    }

    /// Fully round ends: a pill.
    pub fn rounded_full(self) -> Self {
        self.rounded(16.0)
    }
}

/// The colours of a tag, following gpui-kit's `TagVariant`.
pub(crate) fn colors(theme: &crate::theme::Colors, colors: Colors, outline: bool) -> TagColors {
    let dark = theme.dark;
    let status = |fill: crate::Fill| TagColors {
        fill: fill.background,
        border: fill.background,
        foreground: if outline {
            fill.background
        } else {
            fill.foreground
        },
    };
    let look = match colors {
        Colors::Tint(Some(Tint::Secondary) | None) => TagColors {
            fill: theme.secondary.background,
            border: theme.border,
            foreground: if outline {
                theme.muted_foreground
            } else {
                theme.secondary.foreground
            },
        },
        Colors::Tint(Some(tint)) => status(tint.fill(theme)),
        Colors::Palette(color) => {
            if dark {
                TagColors {
                    fill: with_opacity(color.scale(950), 0.5),
                    border: with_opacity(color.scale(800), 0.5),
                    foreground: color.scale(300),
                }
            } else {
                TagColors {
                    fill: color.scale(50),
                    border: color.scale(200),
                    foreground: color.scale(600),
                }
            }
        }
        Colors::Custom(custom) => custom,
    };
    if outline {
        TagColors {
            fill: Color32::TRANSPARENT,
            ..look
        }
    } else {
        look
    }
}

/// The text size and the horizontal and vertical padding of a tag:
/// shadcn's badge at the default size (`px-2 py-0.5 text-xs`, 22 points
/// with its border), and an extra small tag compact enough (16 points) to
/// sit in a dense table row beside its text without making the row
/// taller.
fn metrics(size: Size) -> (f32, f32, f32) {
    match size {
        Size::XSmall => (10.0, 4.0, 0.5),
        Size::Small => (10.0, 6.0, 2.0),
        Size::Medium => (12.0, 8.0, 2.5),
        Size::Large => (14.0, 10.0, 4.0),
    }
}

impl egui::Widget for Tag<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let size = self
            .size
            .or_else(|| environment::control_size(ui.ctx()))
            .unwrap_or_default();
        let (text_size, padding_x, padding_y) = metrics(size);
        let font = FontId::proportional(text_size);
        let galley =
            self.text
                .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, font);
        // gpui-kit's line height of 1.25, the padding and a 1-point border.
        let line = (text_size * 1.25).round();
        let desired = Vec2::new(
            (galley.size().x + 2.0 * padding_x + 2.0).ceil(),
            line + 2.0 * padding_y + 2.0,
        );
        let (rect, response) = ui.allocate_exact_size(desired, Sense::hover());
        // After text of any width, the box would start between pixels and
        // blur its edge: drawn on whole pixels.
        let rect = egui::emath::GuiRounding::round_to_pixels(rect, ui.pixels_per_point());
        let text = galley.text().to_owned();
        response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), &text));
        if !ui.is_rect_visible(rect) {
            return response;
        }

        let resolved = environment::style::<TagStyleKey>(ui.ctx(), self.style, &tag_styles::Filled);
        let style: &dyn TagStyle = &*resolved;
        let corner_radius = self.rounded.unwrap_or(match size {
            Size::XSmall | Size::Small => theme.shape.radius / 2.0,
            Size::Medium | Size::Large => theme.shape.radius,
        });
        let tint = match self.colors {
            Colors::Tint(tint) => tint,
            Colors::Palette(_) | Colors::Custom(_) => None,
        };
        style.paint(
            ui,
            &TagConfiguration {
                rect,
                tint,
                size,
                corner_radius,
                painter: ui.painter(),
                galley,
                colors: self.colors,
            },
        );
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_after_text_of_any_width_draws_on_whole_pixels() {
        for ppp in [1.0, 2.0] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(ppp);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.horizontal(|ui| {
                    ui.allocate_exact_size(egui::vec2(10.3, 1.0), Sense::hover());
                    ui.add(Tag::new("Draft"));
                });
            });
            output.textures_delta.clear();
            let mut boxes = Vec::new();
            let mut stack: Vec<egui::Shape> = output
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect();
            while let Some(shape) = stack.pop() {
                match shape {
                    egui::Shape::Vec(shapes) => stack.extend(shapes),
                    egui::Shape::Rect(rect) => boxes.push(rect.rect),
                    _ => {}
                }
            }
            assert!(!boxes.is_empty());
            for rect in boxes {
                for edge in [rect.left(), rect.right(), rect.top(), rect.bottom()] {
                    let pixels = edge * ppp;
                    assert!((pixels - pixels.round()).abs() < 0.01, "{rect:?} at {ppp}x");
                }
            }
        }
    }

    #[test]
    fn status_tags_fill_with_their_colour() {
        let theme = Tokens::light();
        let danger = colors(&theme, Colors::Tint(Some(Tint::Danger)), false);
        assert_eq!(danger.fill, theme.danger.background);
        assert_eq!(danger.foreground, theme.danger.foreground);
        assert_eq!(danger.border, theme.danger.background);
    }

    #[test]
    fn outlined_tags_have_no_fill_and_coloured_text() {
        let theme = Tokens::dark();
        let primary = colors(&theme, Colors::Tint(Some(Tint::Primary)), true);
        assert_eq!(primary.fill, Color32::TRANSPARENT);
        assert_eq!(primary.foreground, theme.primary.background);
        let secondary = colors(&theme, Colors::Tint(None), true);
        assert_eq!(secondary.foreground, theme.muted_foreground);
        assert_eq!(secondary.border, theme.border);
    }

    #[test]
    fn palette_tags_are_pale_in_light_themes_and_deep_in_dark_ones() {
        let blue = Colors::Palette(TagColor::Blue);
        let light = colors(&Tokens::light(), blue, false);
        assert_eq!(light.fill, from_rgb(0xeff6ff));
        assert_eq!(light.border, from_rgb(0xbfdbfe));
        assert_eq!(light.foreground, from_rgb(0x2563eb));
        let dark = colors(&Tokens::dark(), blue, false);
        assert_eq!(dark.fill, with_opacity(from_rgb(0x172554), 0.5));
        assert_eq!(dark.foreground, from_rgb(0x93c5fd));
    }

    #[test]
    fn every_palette_colour_resolves() {
        for color in TagColor::ALL {
            assert_ne!(color.scale(500), Color32::GRAY, "{}", color.name());
        }
    }

    #[test]
    fn tags_are_as_tall_as_shadcns_badge() {
        let mut heights = Vec::new();
        crate::test_ui(|ui| {
            heights.push(ui.add(Tag::new("Tag").small()).rect.height());
            heights.push(ui.add(Tag::new("Tag")).rect.height());
            heights.push(ui.add(Tag::new("Tag").size(Size::Large)).rect.height());
        });
        assert_eq!(heights, vec![19.0, 22.0, 28.0]);
        let mut compact = 0.0;
        crate::test_ui(|ui| {
            compact = ui.add(Tag::new("Tag").size(Size::XSmall)).rect.height();
        });
        assert_eq!(compact, 16.0);
    }
}
