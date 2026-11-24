//! A count, dot or icon pinned to the corner of another element, as
//! gpui-kit's `Badge` draws it.

use egui::emath::GuiRounding as _;
use egui::{
    Align2, Color32, CornerRadius, FontId, Image, Rect, Response, Role, Sense, Stroke, StrokeKind,
    Ui, Vec2, WidgetInfo, pos2, vec2,
};

use crate::{Size, theme};

/// What a badge shows.
enum Mark<'a> {
    Count,
    Dot,
    Icon(Image<'a>),
}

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
    size: Size,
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
            size: Size::Medium,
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

    /// The size. It sets the icon disc (10, 16 or 24 points across); counts
    /// stay 10-point text, and sit closer to the corner when large.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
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
        let content = inner.rect;
        let theme = theme(ui.ctx());
        let fill = self.color.unwrap_or(theme.hues.red);
        let ppp = ui.pixels_per_point();
        let painter = ui.painter();

        let (rect, spoken) = match self.mark {
            Mark::Count => {
                let Some(text) = count_text(self.count, self.max) else {
                    return inner;
                };
                let galley = painter.layout_no_wrap(
                    text.clone(),
                    FontId::proportional(10.0),
                    Color32::WHITE,
                );
                let size = vec2((galley.size().x + 4.0).max(14.0).round(), 14.0);
                let (top, right) = count_offset(self.size, text.len());
                let rect = Rect::from_min_size(
                    pos2(content.right() + right - size.x, content.top() + top),
                    size,
                )
                .round_to_pixels(ppp);
                painter.rect_filled(rect, CornerRadius::from(rect.height() / 2.0), fill);
                let position = (rect.center() - galley.size() / 2.0).round();
                painter.galley_with_override_text_color(position, galley, Color32::WHITE);
                (
                    rect,
                    Some(self.label.unwrap_or_else(|| self.count.to_string())),
                )
            }
            Mark::Dot => {
                let rect = Rect::from_min_size(
                    pos2(content.right() - 6.0, content.top()),
                    Vec2::splat(6.0),
                )
                .round_to_pixels(ppp);
                painter.circle_filled(rect.center(), 3.0, fill);
                (rect, self.label)
            }
            Mark::Icon(icon) => {
                let (side, icon_side) = icon_sizes(self.size);
                let rect = Rect::from_min_size(
                    content.right_bottom() - Vec2::splat(side),
                    Vec2::splat(side),
                )
                .round_to_pixels(ppp);
                painter.rect(
                    rect,
                    CornerRadius::from(side / 2.0),
                    fill,
                    Stroke::new(1.0, theme.background),
                    StrokeKind::Inside,
                );
                let icon_rect =
                    Align2::CENTER_CENTER.align_size_within_rect(Vec2::splat(icon_side), rect);
                icon.tint(Color32::WHITE).paint_at(ui, icon_rect);
                (rect, self.label)
            }
        };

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
        assert_eq!(count_offset(Size::Small, 2), (-4.0, 8.0));
        assert_eq!(count_offset(Size::Large, 3), (2.0, 3.0));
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
