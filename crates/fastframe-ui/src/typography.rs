//! Text styles: a type scale in a look's [`Shape`](crate::Shape), as SwiftUI's
//! `.font(.headline)`.
//!
//! A [`TextRole`] says what a piece of text is (a title, body text, a
//! caption); the theme's [`TextStyles`] say how large and heavy each role
//! is and how tall its lines are, sized off the look's base font size.
//!
//! ```
//! # fn ui(ui: &mut egui::Ui) {
//! use fastframe_ui::{Label, TextRole, UiExt};
//!
//! ui.add(Label::new("Account").font(TextRole::Title3));
//! ui.add(Label::new("Updated a minute ago").font(TextRole::Caption));
//!
//! // Every label inside, egui's own included, in one role.
//! ui.text_style(TextRole::Caption, |ui| {
//!     ui.label("12 items");
//!     ui.add(Label::new("3 selected"));
//! });
//!
//! // egui's own rich text in a role.
//! ui.label(egui::RichText::new("Storage").font(TextRole::Headline.font_id(ui.ctx())));
//! # }
//! ```

use std::sync::Arc;

use egui::{Context, FontId, Ui};
pub use fastframe_fonts::Weight;

use crate::environment::{self, Key};

/// What a piece of text is, which decides its size and weight: SwiftUI's
/// `Font.TextStyle`.
///
/// The set is SwiftUI's for a desktop: without `footnote` and `caption2`,
/// which at desktop sizes draw as large as [`Subheadline`](Self::Subheadline)
/// and [`Caption`](Self::Caption) (macOS itself draws footnote, caption and
/// caption2 alike).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextRole {
    /// A page's own title: 26 points, semibold.
    LargeTitle,
    /// A window or pane's title: 22 points, semibold.
    Title,
    /// A second-level title: 18 points, semibold.
    Title2,
    /// A dialog's or sheet's title: 16 points, semibold.
    Title3,
    /// A heading at body size, such as a notification's or a group's
    /// title: 14 points, semibold.
    Headline,
    /// Running text and labels: 14 points. Labels draw in it by default.
    Body,
    /// Text a size under body, set beside it to call something out:
    /// 13 points.
    Callout,
    /// A description under a title or headline: 12 points.
    Subheadline,
    /// A small label on something else, such as a count, a hint or a
    /// status: 12 points.
    Caption,
}

impl TextRole {
    /// Every role, largest first.
    pub const ALL: [Self; 9] = [
        Self::LargeTitle,
        Self::Title,
        Self::Title2,
        Self::Title3,
        Self::Headline,
        Self::Body,
        Self::Callout,
        Self::Subheadline,
        Self::Caption,
    ];

    /// The role's name, as SwiftUI spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::LargeTitle => "largeTitle",
            Self::Title => "title",
            Self::Title2 => "title2",
            Self::Title3 => "title3",
            Self::Headline => "headline",
            Self::Body => "body",
            Self::Callout => "callout",
            Self::Subheadline => "subheadline",
            Self::Caption => "caption",
        }
    }

    /// The role's style in the theme `ctx` draws with.
    #[must_use]
    pub fn style(self, ctx: &Context) -> TextStyle {
        crate::tokens(ctx).shape.text_styles.get(self)
    }

    /// The font the role draws with in `ctx`'s theme, for egui's own text:
    /// `RichText::new(text).font(TextRole::Caption.font_id(ui.ctx()))`.
    #[must_use]
    pub fn font_id(self, ctx: &Context) -> FontId {
        self.style(ctx).font_id(ctx)
    }
}

/// How one [`TextRole`] draws: its size, weight and line height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    /// The text size, in points.
    pub size: f32,
    /// The weight of the interface face. A weight the app did not register
    /// with fastframe-fonts draws regular.
    pub weight: Weight,
    /// The height of one line, in points.
    pub line_height: f32,
    /// Extra space between letters, in points: a caption's tracking.
    pub tracking: f32,
    /// Set in capitals, as a section caption is.
    pub uppercase: bool,
}

impl TextStyle {
    /// A style of `size` points in `weight`, with gpui-kit's line height:
    /// a quarter more than the size, and at least four points more,
    /// rounded to a whole point.
    #[must_use]
    pub fn new(size: f32, weight: Weight) -> Self {
        Self {
            size,
            weight,
            line_height: line_height(size),
            tracking: 0.0,
            uppercase: false,
        }
    }

    /// The same style set in capitals with `tracking` points between
    /// letters, as a section caption is.
    #[must_use]
    pub fn caps(mut self, tracking: f32) -> Self {
        self.uppercase = true;
        self.tracking = tracking;
        self
    }

    /// `text` laid out on one line in this style and `color`, in capitals
    /// and tracked when the style says so.
    #[must_use]
    pub fn layout(&self, ctx: &Context, text: &str, color: egui::Color32) -> Arc<egui::Galley> {
        let font_id = self.font_id(ctx);
        let text = if self.uppercase {
            text.to_uppercase()
        } else {
            text.to_owned()
        };
        let mut job = egui::text::LayoutJob::single_section(
            text,
            egui::TextFormat {
                font_id,
                color,
                extra_letter_spacing: self.tracking,
                ..egui::TextFormat::default()
            },
        );
        job.wrap.max_width = f32::INFINITY;
        crate::bidi::reorder(ctx.fonts_mut(|fonts| fonts.layout_job(job)))
    }

    /// The same style with lines `line_height` points tall.
    #[must_use]
    pub fn with_line_height(mut self, line_height: f32) -> Self {
        self.line_height = line_height;
        self
    }

    /// The font this style draws with in `ctx`: its weight's family when
    /// the app registered it, the regular one otherwise.
    #[must_use]
    pub fn font_id(&self, ctx: &Context) -> FontId {
        match self.weight {
            Weight::Regular => FontId::proportional(self.size),
            weight => crate::alert::weighted_font(ctx, self.size, weight.name()),
        }
    }
}

/// gpui-kit's line height for text of `size` points (its 1.25rem line).
pub(crate) fn line_height(size: f32) -> f32 {
    (size * 1.25).max(size + 4.0).round()
}

/// The type scale: a [`TextStyle`] for every [`TextRole`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyles {
    /// [`TextRole::LargeTitle`].
    pub large_title: TextStyle,
    /// [`TextRole::Title`].
    pub title: TextStyle,
    /// [`TextRole::Title2`].
    pub title2: TextStyle,
    /// [`TextRole::Title3`].
    pub title3: TextStyle,
    /// [`TextRole::Headline`].
    pub headline: TextStyle,
    /// [`TextRole::Body`].
    pub body: TextStyle,
    /// [`TextRole::Callout`].
    pub callout: TextStyle,
    /// [`TextRole::Subheadline`].
    pub subheadline: TextStyle,
    /// [`TextRole::Caption`].
    pub caption: TextStyle,
    /// The caption over a group of controls or rows, such as a settings
    /// section's or a sidebar group's title, where a look draws one of its
    /// own ([`TextStyle::caps`]). Not a role a label takes.
    pub section: TextStyle,
}

impl TextStyles {
    /// The scale for a base font size of `base` points, as every theme
    /// builds it from its own: titles 12, 8, 4 and 2 points larger, the
    /// headline and body at the base, callout a point smaller, subheadline
    /// and caption two. At the default 14 that is 26, 22, 18, 16, 14, 14,
    /// 13, 12 and 12, the sizes fastframe-ui's components already draw.
    #[must_use]
    pub fn for_base_size(base: f32) -> Self {
        let semibold = |step: f32| TextStyle::new(base + step, Weight::SemiBold);
        let regular = |step: f32| TextStyle::new(base + step, Weight::Regular);
        Self {
            large_title: semibold(12.0),
            title: semibold(8.0),
            title2: semibold(4.0),
            title3: semibold(2.0),
            headline: semibold(0.0),
            body: regular(0.0),
            callout: regular(-1.0),
            subheadline: regular(-2.0),
            caption: regular(-2.0),
            section: semibold(-2.0),
        }
    }

    /// The style of `role`.
    #[must_use]
    pub fn get(&self, role: TextRole) -> TextStyle {
        *self.get_ref(role)
    }

    /// The style of `role`, to change it.
    pub fn get_mut(&mut self, role: TextRole) -> &mut TextStyle {
        match role {
            TextRole::LargeTitle => &mut self.large_title,
            TextRole::Title => &mut self.title,
            TextRole::Title2 => &mut self.title2,
            TextRole::Title3 => &mut self.title3,
            TextRole::Headline => &mut self.headline,
            TextRole::Body => &mut self.body,
            TextRole::Callout => &mut self.callout,
            TextRole::Subheadline => &mut self.subheadline,
            TextRole::Caption => &mut self.caption,
        }
    }

    fn get_ref(&self, role: TextRole) -> &TextStyle {
        match role {
            TextRole::LargeTitle => &self.large_title,
            TextRole::Title => &self.title,
            TextRole::Title2 => &self.title2,
            TextRole::Title3 => &self.title3,
            TextRole::Headline => &self.headline,
            TextRole::Body => &self.body,
            TextRole::Callout => &self.callout,
            TextRole::Subheadline => &self.subheadline,
            TextRole::Caption => &self.caption,
        }
    }
}

impl Default for TextStyles {
    fn default() -> Self {
        Self::for_base_size(14.0)
    }
}

pub(crate) struct TextRoleKey;

impl Key for TextRoleKey {
    type Value = TextRole;
    const NAME: &'static str = "fastframe-ui-env-text-role";
}

/// The text role set around this point, if any.
pub(crate) fn text_role(ctx: &Context) -> Option<TextRole> {
    environment::get::<TextRoleKey>(ctx)
}

/// Runs `add_contents` with `role` in the environment and as the font of
/// egui's own text, then puts the style back.
pub(crate) fn with_text_role<R>(
    ui: &mut Ui,
    role: TextRole,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    let font = role.font_id(ui.ctx());
    let saved = Arc::clone(ui.style());
    ui.style_mut().override_font_id = Some(font);
    let inner = environment::with::<TextRoleKey, R>(ui, role, add_contents);
    ui.set_style(saved);
    inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UiExt;

    #[test]
    fn the_default_scale_draws_the_sizes_the_components_use() {
        let scale = TextStyles::default();
        let sizes: Vec<f32> = TextRole::ALL.iter().map(|r| scale.get(*r).size).collect();
        assert_eq!(
            sizes,
            [26.0, 22.0, 18.0, 16.0, 14.0, 14.0, 13.0, 12.0, 12.0]
        );
        // A label's 18-point line at 14, as gpui-kit's 1.25rem.
        assert_eq!(scale.body.line_height, 18.0);
        assert_eq!(scale.caption.line_height, 16.0);
        assert_eq!(scale.title3.weight, Weight::SemiBold);
        assert_eq!(scale.body.weight, Weight::Regular);
    }

    #[test]
    fn the_scale_follows_the_base_size() {
        let scale = TextStyles::for_base_size(16.0);
        assert_eq!(scale.body.size, 16.0);
        assert_eq!(scale.title3.size, 18.0);
        assert_eq!(scale.caption.size, 14.0);
    }

    #[test]
    fn a_role_styles_the_text_inside_and_only_there() {
        crate::test_ui(|ui| {
            assert_eq!(text_role(ui.ctx()), None);
            assert!(ui.style().override_font_id.is_none());
            ui.text_style(TextRole::Caption, |ui| {
                assert_eq!(text_role(ui.ctx()), Some(TextRole::Caption));
                assert_eq!(
                    ui.style().override_font_id,
                    Some(FontId::proportional(12.0))
                );
            });
            assert_eq!(text_role(ui.ctx()), None);
            assert!(ui.style().override_font_id.is_none());
        });
    }

    #[test]
    fn an_unregistered_weight_draws_regular() {
        crate::test_ui(|ui| {
            let font = TextRole::Title3.font_id(ui.ctx());
            assert_eq!(font, FontId::proportional(16.0));
        });
    }
}
