//! Small status labels, drawn by a [`TagStyle`]: filled or outlined in
//! the shadcn look, or one of your own.

use std::borrow::Cow;
use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontId, Galley, Painter, Rect, Response, Role, Sense, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo, WidgetText,
};

use crate::button::Tint;
use crate::color::{from_rgb, with_opacity};
use crate::{Size, Tokens, environment, tailwind, tokens};

/// A colour family for [`Tag::color`], named as in the Tailwind palette.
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
    /// Every colour: the neutrals, then the hues in the Tailwind palette's
    /// order.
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

    /// The colour's name, capitalised ("Blue").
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
        // Tailwind's family is the name in lower case, compared without
        // allocating one: every tag asks this every frame.
        tailwind::FAMILIES
            .iter()
            .find(|(family, _)| family.eq_ignore_ascii_case(self.name()))
            .and_then(|(_, steps)| steps.iter().find(|(at, _)| *at == step))
            .map_or(Color32::GRAY, |(_, rgb)| from_rgb(*rgb))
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
///         let theme = fastframe_ui::tokens(ui.ctx());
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
    /// Whether a selectable tag ([`Tag::selected`]) is chosen; `None` for
    /// a plain label.
    pub selected: Option<bool>,
    /// Whether the pointer is over a selectable tag.
    pub hovered: bool,
    painter: &'a Painter,
    galley: Arc<Galley>,
    count: Option<Arc<Galley>>,
    colors: Colors,
}

impl<'a> std::fmt::Debug for TagConfiguration<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TagConfiguration").finish_non_exhaustive()
    }
}

impl TagConfiguration<'_> {
    /// A painter for the tag.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        self.painter
    }

    /// The tag's colours as the default style draws them, filled or, with
    /// `outline`, as an outline with no fill. An unchosen selectable tag
    /// under the pointer takes the theme's hover fill.
    #[must_use]
    pub fn colors(&self, theme: &Tokens, outline: bool) -> TagColors {
        let mut colors = colors(theme, self.colors, outline);
        if self.selected == Some(false) && self.hovered {
            colors.fill = theme.accent;
        }
        colors
    }

    /// Whether to draw it outlined, given whether the style asks for an
    /// outline: a selectable tag is filled while chosen and outlined while
    /// not, whatever its style.
    #[must_use]
    pub fn outline(&self, style_outline: bool) -> bool {
        self.selected.map_or(style_outline, |selected| !selected)
    }

    /// Paints the text, and the count after it if there is one, centred
    /// on their capitals, in `color`.
    pub fn paint_text(&self, color: Color32) {
        let ctx = self.painter.ctx();
        let ppp = ctx.pixels_per_point();
        let width = content_width(
            self.galley.size().x,
            self.count.as_ref().map(|count| count.size().x),
        );
        let x = ((self.rect.center().x - width / 2.0) * ppp).round() / ppp;
        let y = crate::paint::text_top(ctx, self.rect.center().y, &self.galley);
        self.painter
            .galley_with_override_text_color(egui::pos2(x, y), self.galley.clone(), color);
        if let Some(count) = &self.count {
            let x = x + width - count.size().x;
            self.painter
                .galley_with_override_text_color(egui::pos2(x, y), count.clone(), color);
        }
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

/// The built-in tag styles.
pub mod tag_styles {
    use super::{TagConfiguration, TagStyle};
    use crate::tokens;

    /// A tag filled with its colour, and the default.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Filled;

    /// Only the border and text, with no fill.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Outline;

    fn paint(ui: &egui::Ui, tag: &TagConfiguration<'_>, outline: bool) {
        let colors = tag.colors(&tokens(ui.ctx()), tag.outline(outline));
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
///
/// A selectable tag with a count is a filter chip:
///
/// ```
/// # fn ui(ui: &mut egui::Ui, unread_only: &mut bool) {
/// use fastframe_ui::{Tag, Tint};
///
/// let chip = Tag::new("Unread")
///     .tint(Tint::Primary)
///     .rounded_full()
///     .count(3)
///     .label("Unread, 3 chats")
///     .selected(*unread_only);
/// if ui.add(chip).clicked() {
///     *unread_only = !*unread_only;
/// }
/// # }
/// ```
#[must_use = "add it with `ui.add(tag)`"]
pub struct Tag<'a> {
    text: WidgetText,
    colors: Colors,
    style: Option<&'a (dyn TagStyle + 'static)>,
    size: Option<Size>,
    rounded: Option<f32>,
    selected: Option<bool>,
    count: usize,
    label: Option<Cow<'a, str>>,
}

impl<'a> std::fmt::Debug for Tag<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tag").finish_non_exhaustive()
    }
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
            selected: None,
            count: 0,
            label: None,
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

    /// Makes it a chip that can be chosen, such as a filter: filled in
    /// its colour while `selected`, outlined while not. It takes clicks
    /// and the keyboard focus, shows the focus ring, and is announced as a
    /// button that is selected or not. Its response is clicked when it is
    /// pressed; flip `selected` then.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// A number after the text, such as how many things a filter finds.
    /// Zero shows none.
    pub fn count(mut self, count: usize) -> Self {
        self.count = count;
        self
    }

    /// What screen readers announce instead of the text (and the count
    /// after it, as "Unread, 3"), such as "Unread, 3 chats".
    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// The space between a tag's text and its count, in points.
const COUNT_GAP: f32 = 4.0;

/// The width of a tag's text `text` wide and its count, if any.
fn content_width(text: f32, count: Option<f32>) -> f32 {
    text + count.map_or(0.0, |count| COUNT_GAP + count)
}

/// The colours of a tag, filled or, with `outline`, outlined.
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
        let theme = tokens(ui.ctx());
        let size = self
            .size
            .or_else(|| environment::control_size(ui.ctx()))
            .unwrap_or_default();
        let (text_size, padding_x, padding_y) = metrics(size);
        let font = FontId::proportional(text_size);
        let galley = crate::bidi::reorder(self.text.into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            font.clone(),
        ));
        let count = (self.count > 0).then(|| {
            crate::bidi::reorder(ui.painter().layout_no_wrap(
                self.count.to_string(),
                font,
                Color32::PLACEHOLDER,
            ))
        });
        // A line height of 1.25, the padding and a 1-point border.
        let line = (text_size * 1.25).round();
        let content = content_width(galley.size().x, count.as_ref().map(|count| count.size().x));
        let desired = Vec2::new(
            (content + 2.0 * padding_x + 2.0).ceil(),
            line + 2.0 * padding_y + 2.0,
        );
        // Allocated with its sense, so a selectable tag keeps the keyboard
        // focus.
        let sense = if self.selected.is_some() {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(desired, sense);
        // After text of any width, the box would start between pixels and
        // blur its edge: drawn on whole pixels.
        let rect = egui::emath::GuiRounding::round_to_pixels(rect, ui.pixels_per_point());
        // Built only when a screen reader asks.
        response.widget_info(|| {
            let spoken = match (&self.label, self.count) {
                (Some(label), _) => label.clone(),
                (None, 0) => Cow::Borrowed(galley.text()),
                (None, count) => Cow::Owned(format!("{}, {count}", galley.text())),
            };
            match self.selected {
                Some(selected) => {
                    WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, &spoken)
                }
                None => WidgetInfo::labeled(Role::Label, ui.is_enabled(), &spoken),
            }
        });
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
                selected: self.selected,
                hovered: self.selected.is_some() && response.hovered(),
                painter: ui.painter(),
                galley,
                count,
                colors: self.colors,
            },
        );
        if crate::keyboard_focused(&response) {
            let radius = corner_radius.min(rect.height() / 2.0);
            crate::paint::focus_ring(ui.painter(), rect, radius, &theme);
        }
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
    fn a_count_follows_the_text() {
        assert_eq!(content_width(40.0, None), 40.0);
        assert_eq!(content_width(40.0, Some(7.0)), 40.0 + COUNT_GAP + 7.0);
        let mut widths = Vec::new();
        crate::test_ui(|ui| {
            widths.push(ui.add(Tag::new("Unread")).rect.width());
            widths.push(ui.add(Tag::new("Unread").count(0)).rect.width());
            widths.push(ui.add(Tag::new("Unread").count(12)).rect.width());
        });
        assert_eq!(widths[0], widths[1]);
        assert!(widths[2] > widths[0] + COUNT_GAP, "{widths:?}");
    }

    /// ZapFast's filter chips: a selectable tag with a count, chosen and
    /// announced as a button that is on or off, clicked from the keyboard,
    /// and holding the keyboard focus from frame to frame.
    #[test]
    fn a_selectable_tag_is_a_toggle_button() {
        use egui::accesskit::{Role as AccessRole, Toggled};

        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let selected = std::cell::Cell::new(false);
        let id = std::cell::Cell::new(egui::Id::NULL);
        let frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let response = ui.add(Tag::new("Unread").count(3).selected(selected.get()));
                id.set(response.id);
                if response.clicked() {
                    selected.set(!selected.get());
                }
            });
            output.textures_delta.clear();
            let update = output
                .platform_output
                .accesskit_update
                .expect("accesskit is on");
            update
                .nodes
                .iter()
                .find(|(node, _)| *node == id.get().accesskit_id())
                .map(|(_, node)| (node.role(), node.toggled(), node.label().map(str::to_owned)))
        };
        let node = frame(Vec::new());
        assert_eq!(
            node,
            Some((
                AccessRole::Button,
                Some(Toggled::False),
                Some("Unread, 3".to_owned())
            ))
        );
        ctx.memory_mut(|memory| memory.request_focus(id.get()));
        frame(Vec::new());
        let press = |pressed| egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![press(true), press(false)]);
        assert!(selected.get());
        let node = frame(Vec::new());
        assert_eq!(node.and_then(|node| node.1), Some(Toggled::True));
        assert!(ctx.memory(|memory| memory.has_focus(id.get())));
    }

    #[test]
    fn a_tag_can_be_announced_in_the_apps_words() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut id = egui::Id::NULL;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            id = ui
                .add(Tag::new("Unread").count(3).label("Unread, 3 chats"))
                .id;
        });
        output.textures_delta.clear();
        let update = output
            .platform_output
            .accesskit_update
            .expect("accesskit is on");
        let node = update
            .nodes
            .iter()
            .find(|(node, _)| *node == id.accesskit_id())
            .map(|(_, node)| (node.role(), node.value().map(str::to_owned)));
        assert_eq!(
            node,
            Some((
                egui::accesskit::Role::Label,
                Some("Unread, 3 chats".to_owned())
            ))
        );
    }

    /// A chosen tag is filled whatever its style, an unchosen one outlined,
    /// with the hover fill under the pointer.
    #[test]
    fn selection_decides_the_fill() {
        let theme = Tokens::light();
        crate::test_ui(|ui| {
            let galley = ui.painter().layout_no_wrap(
                "Tag".to_owned(),
                FontId::proportional(12.0),
                Color32::WHITE,
            );
            let configuration = |selected, hovered| TagConfiguration {
                rect: Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(40.0, 22.0)),
                tint: Some(Tint::Primary),
                size: Size::Medium,
                corner_radius: 6.0,
                selected,
                hovered,
                painter: ui.painter(),
                galley: galley.clone(),
                count: None,
                colors: Colors::Tint(Some(Tint::Primary)),
            };
            assert!(!configuration(Some(true), false).outline(true));
            assert!(configuration(Some(false), false).outline(false));
            assert!(configuration(None, false).outline(true));
            let unchosen = configuration(Some(false), false);
            assert_eq!(unchosen.colors(&theme, true).fill, Color32::TRANSPARENT);
            let hovered = configuration(Some(false), true);
            assert_eq!(hovered.colors(&theme, true).fill, theme.accent);
            let chosen = configuration(Some(true), true);
            assert_eq!(chosen.colors(&theme, false).fill, theme.primary.background);
        });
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
