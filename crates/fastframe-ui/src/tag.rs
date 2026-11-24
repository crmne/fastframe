//! Small status labels in gpui-kit's `Tag` variants.

use egui::{
    Color32, CornerRadius, FontId, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
    WidgetText,
};

use crate::color::{from_rgb, with_opacity};
use crate::{Size, Theme, tailwind, theme};

/// A colour family for [`TagVariant::Color`], from the Tailwind palette
/// gpui-kit's colour names use.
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

/// A tag's colour scheme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TagVariant {
    /// The theme's primary colour.
    Primary,
    /// A quiet grey tag. The default.
    #[default]
    Secondary,
    /// The danger colour.
    Danger,
    /// The success colour.
    Success,
    /// The warning colour.
    Warning,
    /// The info colour.
    Info,
    /// A pale tint of a palette colour, readable in light and dark themes.
    Color(TagColor),
    /// Colours of your own.
    Custom {
        /// The fill.
        color: Color32,
        /// The text.
        foreground: Color32,
        /// The border.
        border: Color32,
    },
}

/// A small label for a status or a category.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Tag, TagColor};
///
/// ui.add(Tag::success("Paid"));
/// ui.add(Tag::new("Draft").outline());
/// ui.add(Tag::color(TagColor::Violet, "Design").small().rounded_full());
/// # }
/// ```
#[must_use = "add it with `ui.add(tag)`"]
pub struct Tag {
    text: WidgetText,
    variant: TagVariant,
    outline: bool,
    size: Size,
    rounded: Option<f32>,
}

impl Tag {
    /// A secondary tag.
    pub fn new(text: impl Into<WidgetText>) -> Self {
        Self {
            text: text.into(),
            variant: TagVariant::Secondary,
            outline: false,
            size: Size::Medium,
            rounded: None,
        }
    }

    /// A primary tag.
    pub fn primary(text: impl Into<WidgetText>) -> Self {
        Self::new(text).variant(TagVariant::Primary)
    }

    /// A danger tag.
    pub fn danger(text: impl Into<WidgetText>) -> Self {
        Self::new(text).variant(TagVariant::Danger)
    }

    /// A success tag.
    pub fn success(text: impl Into<WidgetText>) -> Self {
        Self::new(text).variant(TagVariant::Success)
    }

    /// A warning tag.
    pub fn warning(text: impl Into<WidgetText>) -> Self {
        Self::new(text).variant(TagVariant::Warning)
    }

    /// An info tag.
    pub fn info(text: impl Into<WidgetText>) -> Self {
        Self::new(text).variant(TagVariant::Info)
    }

    /// A tag tinted with a palette colour.
    pub fn color(color: TagColor, text: impl Into<WidgetText>) -> Self {
        Self::new(text).variant(TagVariant::Color(color))
    }

    /// A tag in colours of your own.
    pub fn custom(
        text: impl Into<WidgetText>,
        color: Color32,
        foreground: Color32,
        border: Color32,
    ) -> Self {
        Self::new(text).variant(TagVariant::Custom {
            color,
            foreground,
            border,
        })
    }

    /// The colour scheme.
    pub fn variant(mut self, variant: TagVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Only the border and text, with no fill.
    pub fn outline(mut self) -> Self {
        self.outline = true;
        self
    }

    /// The size: small (and extra small) or medium, with large text for
    /// [`Size::Large`].
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Shorthand for [`Size::Small`].
    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    /// The corner radius, in points. Half the theme's radius when small,
    /// the theme's radius otherwise.
    pub fn rounded(mut self, radius: f32) -> Self {
        self.rounded = Some(radius);
        self
    }

    /// Fully round ends: a pill.
    pub fn rounded_full(self) -> Self {
        self.rounded(16.0)
    }
}

/// The colours a tag draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Look {
    pub(crate) background: Color32,
    pub(crate) border: Color32,
    pub(crate) foreground: Color32,
}

/// The colours of `variant`, following gpui-kit's `TagVariant`.
pub(crate) fn look(theme: &Theme, variant: TagVariant, outline: bool) -> Look {
    use TagVariant as V;
    let dark = theme.dark;
    let status = |fill: crate::Fill| Look {
        background: fill.background,
        border: fill.background,
        foreground: if outline {
            fill.background
        } else {
            fill.foreground
        },
    };
    let look = match variant {
        V::Primary => status(theme.primary),
        V::Danger => status(theme.danger),
        V::Success => status(theme.success),
        V::Warning => status(theme.warning),
        V::Info => status(theme.info),
        V::Secondary => Look {
            background: theme.secondary.background,
            border: theme.border,
            foreground: if outline {
                theme.muted_foreground
            } else {
                theme.secondary.foreground
            },
        },
        V::Color(color) => {
            if dark {
                Look {
                    background: with_opacity(color.scale(950), 0.5),
                    border: with_opacity(color.scale(800), 0.5),
                    foreground: color.scale(300),
                }
            } else {
                Look {
                    background: color.scale(50),
                    border: color.scale(200),
                    foreground: color.scale(600),
                }
            }
        }
        V::Custom {
            color,
            foreground,
            border,
        } => Look {
            background: color,
            border,
            foreground,
        },
    };
    if outline {
        Look {
            background: Color32::TRANSPARENT,
            ..look
        }
    } else {
        look
    }
}

/// The text size and the horizontal and vertical padding of a tag.
fn metrics(size: Size) -> (f32, f32, f32) {
    match size {
        Size::XSmall | Size::Small => (10.0, 6.0, 2.0),
        Size::Medium => (12.0, 10.0, 4.0),
        Size::Large => (14.0, 10.0, 4.0),
    }
}

impl egui::Widget for Tag {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let (text_size, padding_x, padding_y) = metrics(self.size);
        let font = FontId::proportional(text_size);
        let galley =
            self.text
                .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, font);
        // gpui-kit's line height of 1.25, the padding and a 1-point border.
        let line = (text_size * 1.25).round();
        let size = Vec2::new(
            (galley.size().x + 2.0 * padding_x + 2.0).ceil(),
            line + 2.0 * padding_y + 2.0,
        );
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let text = galley.text().to_owned();
        response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), &text));
        if !ui.is_rect_visible(rect) {
            return response;
        }

        let look = look(&theme, self.variant, self.outline);
        let radius = self.rounded.unwrap_or(match self.size {
            Size::XSmall | Size::Small => theme.radius / 2.0,
            Size::Medium | Size::Large => theme.radius,
        });
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::from(radius.min(rect.height() / 2.0)),
            look.background,
            Stroke::new(1.0, look.border),
            StrokeKind::Inside,
        );
        let position = rect.center() - galley.size() / 2.0;
        painter.galley_with_override_text_color(position.round(), galley, look.foreground);
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_tags_fill_with_their_colour() {
        let theme = Theme::light();
        let danger = look(&theme, TagVariant::Danger, false);
        assert_eq!(danger.background, theme.danger.background);
        assert_eq!(danger.foreground, theme.danger.foreground);
        assert_eq!(danger.border, theme.danger.background);
    }

    #[test]
    fn outlined_tags_have_no_fill_and_coloured_text() {
        let theme = Theme::dark();
        let primary = look(&theme, TagVariant::Primary, true);
        assert_eq!(primary.background, Color32::TRANSPARENT);
        assert_eq!(primary.foreground, theme.primary.background);
        let secondary = look(&theme, TagVariant::Secondary, true);
        assert_eq!(secondary.foreground, theme.muted_foreground);
        assert_eq!(secondary.border, theme.border);
    }

    #[test]
    fn palette_tags_are_pale_in_light_themes_and_deep_in_dark_ones() {
        let light = look(&Theme::light(), TagVariant::Color(TagColor::Blue), false);
        assert_eq!(light.background, from_rgb(0xeff6ff));
        assert_eq!(light.border, from_rgb(0xbfdbfe));
        assert_eq!(light.foreground, from_rgb(0x2563eb));
        let dark = look(&Theme::dark(), TagVariant::Color(TagColor::Blue), false);
        assert_eq!(dark.background, with_opacity(from_rgb(0x172554), 0.5));
        assert_eq!(dark.foreground, from_rgb(0x93c5fd));
    }

    #[test]
    fn every_palette_colour_resolves() {
        for color in TagColor::ALL {
            assert_ne!(color.scale(500), Color32::GRAY, "{}", color.name());
        }
    }

    #[test]
    fn tags_are_as_tall_as_gpui_kit_draws_them() {
        let mut heights = Vec::new();
        crate::test_ui(|ui| {
            heights.push(ui.add(Tag::new("Tag").small()).rect.height());
            heights.push(ui.add(Tag::new("Tag")).rect.height());
            heights.push(ui.add(Tag::new("Tag").size(Size::Large)).rect.height());
        });
        assert_eq!(heights, vec![19.0, 25.0, 28.0]);
    }
}
