//! A count, dot or icon pinned to the corner of another element, drawn by
//! a [`BadgeStyle`]: the shadcn look by default.

use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::{
    Align2, Color32, FontId, Galley, Image, Painter, Rect, Response, Role, Sense, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};

use crate::{Size, environment, theme};

/// What a badge shows.
enum Mark<'a> {
    Count,
    Dot,
    Icon(Image<'a>),
}

/// What a badge shows, for its style to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BadgeMark {
    /// A count, such as "3" or "99+".
    Count,
    /// A small dot.
    Dot,
    /// An icon on the bottom corner.
    Icon,
}

/// Draws a [`Badge`], as SwiftUI's views take styles.
///
/// The badge places itself on its element's corner and tells screen
/// readers what it says; the style paints it in the rect it was given.
///
/// ```
/// use egui::Stroke;
/// use fastframe_ui::{BadgeConfiguration, BadgeMark, BadgeStyle};
///
/// /// A ring of the badge's colour around a white centre.
/// struct Ring;
///
/// impl BadgeStyle for Ring {
///     fn paint(&self, ui: &egui::Ui, badge: &BadgeConfiguration<'_>) {
///         let radius = badge.rect.height() / 2.0;
///         badge.painter().rect(
///             badge.rect,
///             radius,
///             egui::Color32::WHITE,
///             Stroke::new(1.5, badge.color),
///             egui::StrokeKind::Inside,
///         );
///         if badge.mark != BadgeMark::Dot {
///             badge.paint_content(ui, badge.color);
///         }
///     }
/// }
/// ```
pub trait BadgeStyle: Send + Sync + std::any::Any {
    /// Paints the badge: its shape and its content (usually with
    /// [`BadgeConfiguration::paint_content`]).
    fn paint(&self, ui: &Ui, badge: &BadgeConfiguration<'_>);
}

/// Everything a [`BadgeStyle`] needs to draw one badge.
pub struct BadgeConfiguration<'a> {
    /// Where the badge is.
    pub rect: Rect,
    /// What it shows.
    pub mark: BadgeMark,
    /// Its colour: the one it was given, or the theme's red.
    pub color: Color32,
    /// Its size.
    pub size: Size,
    painter: &'a Painter,
    count: Option<Arc<Galley>>,
    icon: Option<Image<'a>>,
    icon_side: f32,
}

impl BadgeConfiguration<'_> {
    /// A painter for the badge.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        self.painter
    }

    /// The colour for its count or icon: white, or near-black on a colour
    /// too light for white text to read on.
    #[must_use]
    pub fn ink(&self) -> Color32 {
        ink(self.color)
    }

    /// Paints the count or the icon, centred, in `color`. A dot has none.
    pub fn paint_content(&self, ui: &Ui, color: Color32) {
        if let Some(galley) = &self.count {
            let position = (self.rect.center() - galley.size() / 2.0).round();
            self.painter
                .galley_with_override_text_color(position, galley.clone(), color);
        }
        if let Some(icon) = &self.icon {
            let icon_rect = Align2::CENTER_CENTER
                .align_size_within_rect(Vec2::splat(self.icon_side), self.rect);
            icon.clone().tint(color).paint_at(ui, icon_rect);
        }
    }
}

/// gpui-kit's badge.
pub mod badge_styles {
    use egui::{CornerRadius, Stroke, StrokeKind};

    use super::{BadgeConfiguration, BadgeMark, BadgeStyle};
    use crate::theme;

    /// A filled pill for a count, a dot, or a disc ringed in the
    /// background colour for an icon, with white content (near-black on a
    /// light colour). The default.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Standard;

    impl BadgeStyle for Standard {
        fn paint(&self, ui: &egui::Ui, badge: &BadgeConfiguration<'_>) {
            let rect = badge.rect;
            let painter = badge.painter();
            match badge.mark {
                BadgeMark::Count => {
                    painter.rect_filled(rect, CornerRadius::from(rect.height() / 2.0), badge.color);
                }
                BadgeMark::Dot => {
                    painter.circle_filled(rect.center(), 3.0, badge.color);
                }
                BadgeMark::Icon => {
                    painter.rect(
                        rect,
                        CornerRadius::from(rect.width() / 2.0),
                        badge.color,
                        Stroke::new(1.0, theme(ui.ctx()).background),
                        StrokeKind::Inside,
                    );
                }
            }
            badge.paint_content(ui, badge.ink());
        }
    }
}

/// White, or near-black where white stands under 4.5:1 on `fill` and the
/// dark one stands further off it.
pub(crate) fn ink(fill: Color32) -> Color32 {
    crate::color::ink_on(
        fill,
        Color32::WHITE,
        [Color32::WHITE, Color32::from_rgb(0x12, 0x12, 0x12)],
        crate::ContrastIssue::TEXT,
    )
}

crate::environment::style_key!(
    /// The key of the [`BadgeStyle`] set around a point, for a
    /// [`Look`](crate::Look).
    BadgeStyleKey,
    BadgeStyle,
    "fastframe-ui-env-badge-style"
);

/// A count, a dot or an icon on the corner of whatever it wraps: unread
/// messages on an inbox, a status on an avatar.
///
/// A count of zero hides the badge; a count above the maximum (99 unless
/// set) shows as "99+".
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Avatar, Badge};
///
/// Badge::new().count(3).show(ui, |ui| ui.add(Avatar::new().name("Jason Lee")));
/// Badge::new().dot().show(ui, |ui| ui.label("Inbox"));
/// # }
/// ```
#[must_use = "show it with `badge.show(ui, |ui| ...)`"]
pub struct Badge<'a> {
    mark: Mark<'a>,
    count: usize,
    max: usize,
    color: Option<Color32>,
    style: Option<&'a (dyn BadgeStyle + 'static)>,
    size: Option<Size>,
    label: Option<String>,
}

impl Default for Badge<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> Badge<'a> {
    /// A count badge, hidden until given a count above zero.
    pub fn new() -> Self {
        Self {
            mark: Mark::Count,
            count: 0,
            max: 99,
            color: None,
            style: None,
            size: None,
            label: None,
        }
    }

    /// The count to show. Zero hides a count badge.
    pub fn count(mut self, count: usize) -> Self {
        self.count = count;
        self
    }

    /// The largest count shown as is; above it the badge reads "max+".
    pub fn max(mut self, max: usize) -> Self {
        self.max = max;
        self
    }

    /// A small dot instead of a count, shown whatever the count.
    pub fn dot(mut self) -> Self {
        self.mark = Mark::Dot;
        self
    }

    /// An icon in a ringed disc on the bottom corner, instead of a count.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.mark = Mark::Icon(icon.into());
        self
    }

    /// The badge's fill. The theme's red by default.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// Draws it with `style` instead of the style set around it.
    pub fn style(mut self, style: &'a (dyn BadgeStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// The size. It sets the icon disc (10, 16 or 24 points across); counts
    /// stay 10-point text, and sit closer to the corner when large.
    /// Without it, the size set around it with
    /// [`UiExt::control_size`](crate::UiExt::control_size).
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

    /// What a screen reader announces, such as "3 unread". A count badge
    /// announces its count without one; a dot or an icon announces nothing.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Adds the element `add` returns the response of, then draws the badge
    /// on that element's corner. Returns the element's response.
    pub fn show(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> Response) -> Response {
        let inner = add(ui);
        self.attach(ui, inner)
    }

    /// Draws the badge on the corner of `inner`, an element already added,
    /// and returns its response: what
    /// [`ResponseExt::badge`](crate::ResponseExt::badge) does.
    pub(crate) fn attach(self, ui: &Ui, inner: Response) -> Response {
        let content = inner.rect;
        let theme = theme(ui.ctx());
        let fill = self.color.unwrap_or(theme.hues.red);
        let size = self
            .size
            .or_else(|| environment::control_size(ui.ctx()))
            .unwrap_or_default();
        let ppp = ui.pixels_per_point();
        let painter = ui.painter();

        let (rect, spoken, mark, count, icon, icon_side) = match self.mark {
            Mark::Count => {
                let Some(text) = count_text(self.count, self.max) else {
                    return inner;
                };
                let galley = painter.layout_no_wrap(
                    text.clone(),
                    FontId::proportional(10.0),
                    Color32::WHITE,
                );
                let badge_size = vec2(count_width(galley.size().x, 14.0), 14.0);
                let rect = match size {
                    // On a small control (an icon button) the count
                    // centres on its corner, clear of the icon inside.
                    Size::Small | Size::XSmall => {
                        Rect::from_center_size(content.right_top(), badge_size)
                    }
                    Size::Medium | Size::Large => {
                        let (top, right) = count_offset(size, text.len());
                        Rect::from_min_size(
                            pos2(content.right() + right - badge_size.x, content.top() + top),
                            badge_size,
                        )
                    }
                }
                .round_to_pixels(ppp);
                let spoken = Some(self.label.unwrap_or_else(|| self.count.to_string()));
                (rect, spoken, BadgeMark::Count, Some(galley), None, 0.0)
            }
            Mark::Dot => {
                let rect = Rect::from_min_size(
                    pos2(content.right() - 6.0, content.top()),
                    Vec2::splat(6.0),
                )
                .round_to_pixels(ppp);
                (rect, self.label, BadgeMark::Dot, None, None, 0.0)
            }
            Mark::Icon(icon) => {
                let (side, icon_side) = icon_sizes(size);
                let rect = Rect::from_min_size(
                    content.right_bottom() - Vec2::splat(side),
                    Vec2::splat(side),
                )
                .round_to_pixels(ppp);
                (
                    rect,
                    self.label,
                    BadgeMark::Icon,
                    None,
                    Some(icon),
                    icon_side,
                )
            }
        };
        if ui.is_rect_visible(rect) {
            let resolved =
                environment::style::<BadgeStyleKey>(ui.ctx(), self.style, &badge_styles::Standard);
            let style: &dyn BadgeStyle = &*resolved;
            style.paint(
                ui,
                &BadgeConfiguration {
                    rect,
                    mark,
                    color: fill,
                    size,
                    painter,
                    count,
                    icon,
                    icon_side,
                },
            );
        }

        if let Some(spoken) = spoken {
            let id = inner.id.with("badge");
            let badge = ui.interact(rect, id, Sense::hover());
            badge.widget_info(|| WidgetInfo::labeled(Role::Status, ui.is_enabled(), &spoken));
        }
        inner
    }
}

/// The text a count badge shows: nothing for zero, "max+" above the maximum.
pub(crate) fn count_text(count: usize, max: usize) -> Option<String> {
    match count {
        0 => None,
        count if count > max => Some(format!("{max}+")),
        count => Some(count.to_string()),
    }
}

/// Where a count sits against its content's top right corner, as gpui-kit
/// places it: `(top, right)` in points, for a count `chars` long. A
/// positive `right` pushes the badge past the corner.
/// The width of a count's pill `height` points tall around text
/// `text_width` across: a circle for one digit, and four points either
/// side of a longer count, so "12" or "99+" do not fill it to the edge.
pub(crate) fn count_width(text_width: f32, height: f32) -> f32 {
    (text_width + 8.0).max(height).round()
}

fn count_offset(size: Size, chars: usize) -> (f32, f32) {
    let chars = chars as f32;
    match size {
        Size::Large => (2.0, chars),
        Size::Medium => (-3.0, 3.0 * chars),
        Size::Small | Size::XSmall => (-4.0, 4.0 * chars),
    }
}

/// The icon disc's side and the icon's, in points.
fn icon_sizes(size: Size) -> (f32, f32) {
    match size {
        Size::Large => (24.0, 14.0),
        Size::Medium => (16.0, 10.0),
        Size::Small | Size::XSmall => (10.0, 8.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_cap_at_the_maximum() {
        assert_eq!(count_text(0, 99), None);
        assert_eq!(count_text(3, 99).as_deref(), Some("3"));
        assert_eq!(count_text(99, 99).as_deref(), Some("99"));
        assert_eq!(count_text(103, 99).as_deref(), Some("99+"));
        assert_eq!(count_text(12, 9).as_deref(), Some("9+"));
    }

    #[test]
    fn longer_counts_push_further_past_the_corner() {
        assert_eq!(count_offset(Size::Medium, 1), (-3.0, 3.0));
        assert_eq!(count_offset(Size::Medium, 3), (-3.0, 9.0));
        assert_eq!(count_offset(Size::Large, 3), (2.0, 3.0));
    }

    #[test]
    fn one_digit_is_a_circle_and_more_a_padded_pill() {
        assert_eq!(count_width(6.0, 14.0), 14.0);
        assert_eq!(count_width(12.4, 14.0), 20.0);
        assert_eq!(count_width(12.4, 16.0), 20.0);
    }

    #[test]
    fn a_small_controls_count_centres_on_its_corner() {
        let mut found = None;
        crate::test_ui(|ui| {
            let small = Badge::new()
                .count(4)
                .small()
                .show(ui, |ui| ui.add_sized([24.0, 24.0], egui::Label::new("x")));
            let badge = ui.ctx().read_response(small.id.with("badge"));
            found = badge.map(|badge| (small.rect, badge.rect));
        });
        let (element, badge) = found.expect("a count badge has a node");
        assert!((badge.center() - element.right_top()).length() <= 0.5);
    }

    #[test]
    fn a_badge_keeps_its_content_where_it_was() {
        let mut rects = Vec::new();
        crate::test_ui(|ui| {
            let plain = ui.add_sized([40.0, 40.0], egui::Label::new("x"));
            let badged = Badge::new()
                .count(103)
                .show(ui, |ui| ui.add_sized([40.0, 40.0], egui::Label::new("x")));
            rects.push(plain.rect.size());
            rects.push(badged.rect.size());
        });
        assert_eq!(rects[0], rects[1]);
    }

    #[test]
    fn a_badge_sits_on_its_element_not_its_row() {
        let mut found = None;
        crate::test_ui(|ui| {
            ui.horizontal(|ui| {
                ui.add_sized([80.0, 80.0], egui::Label::new("tall"));
                let small = Badge::new()
                    .count(3)
                    .show(ui, |ui| ui.add_sized([24.0, 24.0], egui::Label::new("x")));
                let badge = ui.ctx().read_response(small.id.with("badge"));
                found = badge.map(|badge| (small.rect, badge.rect));
            });
        });
        let (element, badge) = found.expect("a count badge has a node");
        assert_eq!(badge.top(), element.top() - 3.0);
        assert_eq!(badge.right(), element.right() + 3.0);
    }

    #[test]
    fn a_hidden_badge_still_shows_its_content() {
        let mut shown = false;
        crate::test_ui(|ui| {
            Badge::new().count(0).show(ui, |ui| {
                shown = true;
                ui.label("Inbox")
            });
        });
        assert!(shown);
    }
}
