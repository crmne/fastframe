//! Switches in gpui-kit's look: a pill track whose thumb slides across
//! when it turns on.

use egui::{
    Color32, CornerRadius, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
    WidgetText, pos2, vec2,
};

use crate::checkbox::{RowLayout, allocate_row, label_text, paint_text};
use crate::color::with_opacity;
use crate::{Size, Theme, paint, theme};

/// An on and off switch bound to a `bool`, with an optional label.
///
/// Clicking it, or pressing Space or Enter while it has focus, flips the
/// value and marks the response changed. The thumb slides over egui's
/// animation time.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::Switch;
///
/// let mut airplane = false;
/// if ui.add(Switch::new(&mut airplane).label("Airplane mode")).changed() {
///     // apply the setting
/// }
/// # }
/// ```
#[must_use = "add it with `ui.add(switch)`"]
pub struct Switch<'a> {
    on: &'a mut bool,
    label: Option<WidgetText>,
    label_first: bool,
    color: Option<Color32>,
    size: Size,
    disabled: bool,
}

impl<'a> Switch<'a> {
    /// A switch with no label. Name it with [`Switch::label`] or a
    /// [`Response::on_hover_text`].
    pub fn new(on: &'a mut bool) -> Self {
        Self {
            on,
            label: None,
            label_first: false,
            color: None,
            size: Size::Medium,
            disabled: false,
        }
    }

    /// A label after the track.
    pub fn label(mut self, label: impl Into<WidgetText>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Puts the label before the track instead of after it.
    pub fn label_first(mut self) -> Self {
        self.label_first = true;
        self
    }

    /// The track's colour while on, in place of the primary colour.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// The size: a 28 by 16, 36 by 20 or 44 by 24 point track. `XSmall`
    /// draws as `Small`.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Shorthand for [`Size::Small`].
    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    /// Shorthand for [`Size::XSmall`].
    pub fn xsmall(self) -> Self {
        self.size(Size::XSmall)
    }

    /// Shorthand for [`Size::Large`].
    pub fn large(self) -> Self {
        self.size(Size::Large)
    }

    /// Fades the track and ignores clicks, keeping the value visible.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// The track's size and the thumb's side, in points, from gpui-kit.
pub(crate) fn metrics(size: Size) -> (Vec2, f32) {
    match size {
        Size::XSmall | Size::Small => (vec2(28.0, 16.0), 12.0),
        Size::Medium => (vec2(36.0, 20.0), 16.0),
        Size::Large => (vec2(44.0, 24.0), 20.0),
    }
}

/// The gap between the thumb and the track's edge.
const INSET: f32 = 2.0;

/// The colours a switch draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Look {
    pub(crate) track: Color32,
    pub(crate) thumb: Color32,
    pub(crate) label: Color32,
}

/// The colours of a switch, following gpui-kit's `Switch`. Disabled, only
/// the track fades: the thumb keeps its colour.
pub(crate) fn look(theme: &Theme, on: bool, color: Option<Color32>, disabled: bool) -> Look {
    let track = if on {
        color.unwrap_or(theme.primary.background)
    } else {
        theme.switch
    };
    Look {
        track: if disabled {
            with_opacity(track, 0.5)
        } else {
            track
        },
        thumb: theme.switch_thumb,
        label: if disabled {
            theme.muted_foreground
        } else {
            theme.foreground
        },
    }
}

/// The track's corner radius: a pill unless the theme's corners are
/// sharper than four points, then the theme's radius.
pub(crate) fn track_radius(theme: &Theme, height: f32) -> f32 {
    if theme.radius >= 4.0 {
        height / 2.0
    } else {
        theme.radius
    }
}

/// How far the thumb sits from the track's left edge at animation
/// progress `t` (0 off, 1 on).
pub(crate) fn thumb_offset(size: Size, t: f32) -> f32 {
    let (track, thumb) = metrics(size);
    INSET + (track.x - thumb - 2.0 * INSET) * t.clamp(0.0, 1.0)
}

impl egui::Widget for Switch<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let (track, thumb) = metrics(self.size);
        let enabled = ui.is_enabled() && !self.disabled;
        let label_text = label_text(self.label.as_ref());
        let layout = RowLayout {
            indicator: track,
            // gpui-kit sets a switch's label in the input text size.
            text_size: self.size.text_size(),
            gap: 8.0,
            label_first: self.label_first,
            line_height: Some(track.y),
        };
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let mut row = allocate_row(ui, &layout, self.label, None, None, sense);
        if row.response.clicked() {
            *self.on = !*self.on;
            row.response.mark_changed();
        }
        let on = *self.on;
        row.response
            .widget_info(|| WidgetInfo::selected(Role::Switch, enabled, on, &label_text));

        let rect = row.response.rect;
        if !ui.is_rect_visible(rect) {
            return row.response;
        }
        let look = look(&theme, on, self.color, !enabled);
        let painter = ui.painter_at(rect.expand(4.0));
        let radius = track_radius(&theme, track.y);
        painter.rect(
            row.indicator,
            CornerRadius::from(radius),
            look.track,
            Stroke::NONE,
            StrokeKind::Inside,
        );
        let t = ui
            .ctx()
            .animate_bool_responsive(row.response.id.with("thumb"), on);
        let thumb_rect = Rect::from_min_size(
            pos2(
                row.indicator.left() + thumb_offset(self.size, t),
                row.indicator.center().y - thumb / 2.0,
            ),
            Vec2::splat(thumb),
        );
        painter.rect_filled(
            thumb_rect,
            CornerRadius::from(radius.min(thumb / 2.0)),
            look.thumb,
        );
        paint_text(&painter, &row, look.label, &theme);
        // The ring hugs the track, so the label stays outside it.
        if row.response.has_focus() {
            paint::focus_ring(&painter, row.indicator, radius, &theme);
        }
        row.response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_off_switch_uses_the_switch_colour_and_an_on_one_the_primary() {
        let theme = Theme::light();
        assert_eq!(look(&theme, false, None, false).track, theme.switch);
        assert_eq!(
            look(&theme, true, None, false).track,
            theme.primary.background
        );
        assert_eq!(look(&theme, true, None, false).thumb, theme.switch_thumb);
    }

    #[test]
    fn a_colour_replaces_the_primary_only_when_on() {
        let theme = Theme::dark();
        let green = theme.success.background;
        assert_eq!(look(&theme, true, Some(green), false).track, green);
        assert_eq!(look(&theme, false, Some(green), false).track, theme.switch);
    }

    #[test]
    fn a_disabled_switch_fades_only_its_track() {
        let theme = Theme::light();
        let disabled = look(&theme, true, None, true);
        assert_eq!(disabled.track, with_opacity(theme.primary.background, 0.5));
        assert_eq!(disabled.thumb, theme.switch_thumb);
        assert_eq!(disabled.label, theme.muted_foreground);
    }

    #[test]
    fn the_thumb_travels_from_inset_to_inset() {
        assert_eq!(thumb_offset(Size::Medium, 0.0), 2.0);
        assert_eq!(thumb_offset(Size::Medium, 1.0), 36.0 - 16.0 - 2.0);
        assert_eq!(thumb_offset(Size::Small, 1.0), 28.0 - 12.0 - 2.0);
        assert_eq!(thumb_offset(Size::Large, 2.0), 44.0 - 20.0 - 2.0);
    }

    #[test]
    fn the_track_is_a_pill_unless_the_theme_is_square() {
        let mut theme = Theme::light();
        theme.radius = 6.0;
        assert_eq!(track_radius(&theme, 20.0), 10.0);
        theme.radius = 2.0;
        assert_eq!(track_radius(&theme, 20.0), 2.0);
    }

    #[test]
    fn an_unlabelled_switch_is_its_track() {
        let mut sizes = Vec::new();
        crate::test_ui(|ui| {
            let mut on = false;
            for size in [Size::Small, Size::Medium, Size::Large] {
                sizes.push(ui.add(Switch::new(&mut on).size(size)).rect.size());
            }
        });
        assert_eq!(
            sizes,
            vec![vec2(28.0, 16.0), vec2(36.0, 20.0), vec2(44.0, 24.0)]
        );
    }

    #[test]
    fn a_label_first_switch_puts_its_track_at_the_end() {
        let mut row = Rect::NOTHING;
        crate::test_ui(|ui| {
            let mut on = true;
            row = ui
                .add(Switch::new(&mut on).label("Wi-Fi").label_first())
                .rect;
        });
        assert!(row.width() > 36.0 + 8.0);
        assert_eq!(row.height(), 20.0);
    }
}
