//! A count, dot or icon pinned to the corner of another element, or
//! painted at a point, drawn by a [`BadgeStyle`]: the shadcn look by
//! default.

use std::borrow::Cow;
use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::{
    Align2, Color32, FontId, Galley, Id, Image, Painter, Pos2, Rect, Response, Role, Sense, Ui,
    Vec2, WidgetInfo, pos2, vec2,
};

use crate::{Size, environment, tokens};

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

impl<'a> std::fmt::Debug for BadgeConfiguration<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BadgeConfiguration").finish_non_exhaustive()
    }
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

    /// Paints the count or the icon, centred, in `color`: a count on its
    /// digits' ink, not its line box, so it looks centred in any font. A
    /// dot has none.
    pub fn paint_content(&self, ui: &Ui, color: Color32) {
        if let Some(galley) = &self.count {
            let position = crate::paint::centred_text_pos(self.painter.ctx(), self.rect, galley);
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
                        Stroke::new(1.0, crate::environment::backdrop(ui.ctx())),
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
    label: Option<Cow<'a, str>>,
}

impl<'a> std::fmt::Debug for Badge<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Badge").finish_non_exhaustive()
    }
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
    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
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
        let Some(prepared) = self.prepare(ui) else {
            return inner;
        };
        let badge_size = prepared.badge_size;
        let rect = match prepared.mark {
            BadgeMark::Count => match prepared.size {
                // On a small control (an icon button) the count centres
                // on its corner, clear of the icon inside.
                Size::Small | Size::XSmall => {
                    Rect::from_center_size(content.right_top(), badge_size)
                }
                Size::Medium | Size::Large => {
                    let (top, right) = count_offset(prepared.size, prepared.chars);
                    Rect::from_min_size(
                        pos2(content.right() + right - badge_size.x, content.top() + top),
                        badge_size,
                    )
                }
            },
            BadgeMark::Dot => Rect::from_min_size(
                pos2(content.right() - badge_size.x, content.top()),
                badge_size,
            ),
            BadgeMark::Icon => Rect::from_min_size(content.right_bottom() - badge_size, badge_size),
        };
        prepared.paint(ui, inner.id.with("badge"), rect);
        inner
    }

    /// Paints the badge centred on `center`, without taking space or
    /// wrapping an element: for a badge over an avatar or an icon painted
    /// by hand, or at the end of a row. `id` names what screen readers
    /// announce (the id of the element it marks, with a salt, say).
    ///
    /// Returns where it was painted, or `None` when a count of zero hides
    /// it, so a row can lay out what comes before it.
    ///
    /// ```
    /// # fn ui(ui: &mut egui::Ui) {
    /// use fastframe_ui::{Avatar, Badge};
    ///
    /// let avatar = ui.add(Avatar::new().name("Jason Lee").large());
    /// let corner = avatar.rect.right_top() + egui::vec2(-4.0, 4.0);
    /// Badge::new().count(3).paint_at(ui, avatar.id.with("unread"), corner);
    /// # }
    /// ```
    pub fn paint_at(self, ui: &Ui, id: Id, center: Pos2) -> Option<Rect> {
        let prepared = self.prepare(ui)?;
        let rect = Rect::from_center_size(center, prepared.badge_size);
        Some(prepared.paint(ui, id, rect))
    }

    /// What the badge shows and how big it is, before it is placed; `None`
    /// for a count of zero.
    fn prepare(self, ui: &Ui) -> Option<Prepared<'a>> {
        let theme = tokens(ui.ctx());
        let fill = self.color.unwrap_or(theme.hues.red);
        let size = self
            .size
            .or_else(|| environment::control_size(ui.ctx()))
            .unwrap_or_default();
        let (badge_size, spoken, mark, count, icon, icon_side, chars) = match self.mark {
            Mark::Count => {
                let text = count_text(self.count, self.max)?;
                let galley = crate::bidi::reorder(ui.painter().layout_no_wrap(
                    text.clone(),
                    FontId::proportional(10.0),
                    Color32::WHITE,
                ));
                let height = theme.shape.metrics.badge_height;
                let badge_size = vec2(count_width(galley.size().x, height), height);
                let spoken = Some(
                    self.label
                        .unwrap_or_else(|| Cow::Owned(self.count.to_string())),
                );
                (
                    badge_size,
                    spoken,
                    BadgeMark::Count,
                    Some(galley),
                    None,
                    0.0,
                    text.len(),
                )
            }
            Mark::Dot => (
                Vec2::splat(6.0),
                self.label,
                BadgeMark::Dot,
                None,
                None,
                0.0,
                0,
            ),
            Mark::Icon(icon) => {
                let (side, icon_side) = icon_sizes(size);
                (
                    Vec2::splat(side),
                    self.label,
                    BadgeMark::Icon,
                    None,
                    Some(icon),
                    icon_side,
                    0,
                )
            }
        };
        Some(Prepared {
            badge_size,
            spoken,
            mark,
            fill,
            size,
            count,
            icon,
            icon_side,
            chars,
            style: self.style,
        })
    }
}

/// A badge measured but not yet placed.
struct Prepared<'a> {
    badge_size: Vec2,
    spoken: Option<Cow<'a, str>>,
    mark: BadgeMark,
    fill: Color32,
    size: Size,
    count: Option<Arc<Galley>>,
    icon: Option<Image<'a>>,
    icon_side: f32,
    /// How many characters the count is.
    chars: usize,
    style: Option<&'a (dyn BadgeStyle + 'static)>,
}

impl Prepared<'_> {
    /// Paints the badge in `rect`, on whole pixels, gives it a node named
    /// `id` for screen readers when it says something, and returns the
    /// rect it was painted in.
    fn paint(self, ui: &Ui, id: Id, rect: Rect) -> Rect {
        let rect = rect.round_to_pixels(ui.pixels_per_point());
        if ui.is_rect_visible(rect) {
            let resolved =
                environment::style::<BadgeStyleKey>(ui.ctx(), self.style, &badge_styles::Standard);
            let style: &dyn BadgeStyle = &*resolved;
            style.paint(
                ui,
                &BadgeConfiguration {
                    rect,
                    mark: self.mark,
                    color: self.fill,
                    size: self.size,
                    painter: ui.painter(),
                    count: self.count,
                    icon: self.icon,
                    icon_side: self.icon_side,
                },
            );
        }
        if let Some(spoken) = self.spoken {
            let badge = ui.interact(rect, id, Sense::hover());
            badge.widget_info(|| WidgetInfo::labeled(Role::Status, ui.is_enabled(), &spoken));
        }
        rect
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

/// How far a ring cut out round a badge reaches past it, in points: a
/// point and a half, rounded to whole physical pixels so the ring's edge
/// lands on the pixel grid as the badge's does (two points at 1x, one and
/// a half at 2x).
pub(crate) fn ring_width(pixels_per_point: f32) -> f32 {
    (1.5 * pixels_per_point).round() / pixels_per_point
}

/// The width of a count's pill `height` points tall around text
/// `text_width` across: a circle for one digit, and four points either
/// side of a longer count, so "12" or "99+" do not fill it to the edge.
pub(crate) fn count_width(text_width: f32, height: f32) -> f32 {
    (text_width + 8.0).max(height).round()
}

/// Where a count sits against its content's top right corner, as gpui-kit
/// places it: `(top, right)` in points, for a count `chars` long. A
/// positive `right` pushes the badge past the corner.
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
    fn a_badges_ring_lands_on_whole_pixels() {
        for ppp in [1.0, 1.25, 1.5, 2.0, 3.0] {
            let pixels = ring_width(ppp) * ppp;
            assert!(
                (pixels - pixels.round()).abs() < 1e-4,
                "{ppp}x: the ring is {pixels} pixels"
            );
            assert!((ring_width(ppp) - 1.5).abs() <= 0.5 / ppp + 1e-4);
        }
        assert_eq!(ring_width(1.0), 2.0);
        assert_eq!(ring_width(2.0), 1.5);
    }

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

    /// ZapFast paints its unread count over an avatar's corner or at the
    /// end of a chat row: centred on the point it is given, taking no
    /// space, and still announced.
    #[test]
    fn a_badge_painted_at_a_point_centres_on_it() {
        let id = Id::unique("unread");
        let mut found = None;
        crate::test_ui(|ui| {
            let before = ui.cursor();
            let painted = Badge::new().count(103).paint_at(ui, id, pos2(100.0, 50.0));
            assert_eq!(ui.cursor(), before);
            found = painted.zip(ui.ctx().read_response(id).map(|node| node.rect));
        });
        let (painted, node) = found.expect("a count badge has a node");
        assert_eq!(painted, node);
        assert!((painted.center() - pos2(100.0, 50.0)).length() <= 0.5);
        assert_eq!(painted.height(), 14.0);
        assert!(painted.width() > painted.height());
    }

    /// A look sets how tall a count badge is (ZapFast's are 20, Spotifast's
    /// 15); a short count stays a circle.
    #[test]
    fn a_look_sets_the_badge_height() {
        let ctx = egui::Context::default();
        let mut shape = crate::Shape::default();
        shape.metrics.badge_height = 20.0;
        crate::set_look(&ctx, crate::Look::new("Tall", shape));
        let mut painted = None;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            painted = Badge::new()
                .count(3)
                .paint_at(ui, Id::unique("tall"), pos2(50.0, 50.0));
        });
        output.textures_delta.clear();
        let painted = painted.expect("painted");
        assert_eq!(painted.size(), vec2(20.0, 20.0));
    }

    /// A badge's count sits in the middle of its pill on its digits' ink,
    /// whether the font's ink sits high, even or low in its line box, as
    /// Segoe UI's and Inter's differ.
    #[test]
    fn a_badges_count_centres_on_its_digits_in_any_font() {
        for shift in [-0.12, 0.0, 0.12] {
            for ppp in [1.0, 2.0] {
                let ctx = crate::paint::testing::context_with_ink_shifted(shift, ppp);
                for count in [3, 12, 103] {
                    let mut painted = None;
                    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                        painted = Badge::new().count(count).paint_at(
                            ui,
                            Id::unique("count"),
                            pos2(100.0, 50.0),
                        );
                    });
                    output.textures_delta.clear();
                    let rect = painted.expect("a count badge is painted");
                    let texts = crate::paint::testing::text_ink(&output.shapes);
                    let &[(pos, ink)] = texts.as_slice() else {
                        panic!("one count is painted: {texts:?}");
                    };
                    crate::paint::testing::assert_count_centred(
                        pos,
                        ink,
                        rect,
                        ppp,
                        &format!("{count}, ink shifted {shift}, {ppp}x"),
                    );
                }
            }
        }
    }

    #[test]
    fn a_zero_count_paints_nothing_at_a_point() {
        let mut painted = Some(Rect::NOTHING);
        crate::test_ui(|ui| {
            painted = Badge::new()
                .count(0)
                .paint_at(ui, Id::unique("none"), pos2(10.0, 10.0));
        });
        assert_eq!(painted, None);
        let mut dot = None;
        crate::test_ui(|ui| {
            dot = Badge::new()
                .dot()
                .paint_at(ui, Id::unique("dot"), pos2(10.0, 10.0));
        });
        assert_eq!(
            dot,
            Some(Rect::from_center_size(pos2(10.0, 10.0), Vec2::splat(6.0)))
        );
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
