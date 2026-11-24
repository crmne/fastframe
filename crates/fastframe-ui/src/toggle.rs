//! Toggle buttons and toggle groups in gpui-kit's look: a quiet button
//! that stays washed with the accent colour while it is on.

use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontId, Galley, Image, Rect, Response, Role, Sense, Stroke, StrokeKind,
    TextWrapMode, Ui, Vec2, WidgetInfo, WidgetText, pos2, vec2,
};

use crate::color::with_opacity;
use crate::{Size, Theme, paint, theme};

/// How a toggle is drawn when off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToggleVariant {
    /// No fill or border until hovered or on. The default.
    #[default]
    Ghost,
    /// A border on the background.
    Outline,
}

/// What a toggle shows: a label, an icon, or both.
struct Content<'a> {
    label: Option<WidgetText>,
    icon: Option<Image<'a>>,
    /// The name an icon-only toggle gives assistive technology.
    name: String,
}

/// The side of a toggle's icon, in points. gpui-kit's toggle keeps the
/// icon's default size whatever the toggle's size.
const ICON_SIZE: f32 = 16.0;

/// The gap between a toggle's icon and its label.
const ICON_GAP: f32 = 6.0;

/// A toggle's height (and least width), horizontal padding and text size,
/// from gpui-kit. `Large` is 36 points tall, taller than a button.
pub(crate) fn metrics(size: Size) -> (f32, f32, f32) {
    match size {
        Size::XSmall => (20.0, 2.0, 12.0),
        Size::Small => (24.0, 4.0, 14.0),
        Size::Medium => (32.0, 8.0, 14.0),
        Size::Large => (36.0, 12.0, 16.0),
    }
}

/// The colours a toggle draws with in one state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Look {
    pub(crate) background: Color32,
    pub(crate) border: Color32,
    pub(crate) foreground: Color32,
}

/// The colours of a toggle, following gpui-kit's `Toggle`: the accent wash
/// when on or hovered, and the background with a border when outlined.
/// Disabled, the content fades by half (shadcn/ui's `opacity-50`) and the
/// hover goes away.
pub(crate) fn look(
    theme: &Theme,
    variant: ToggleVariant,
    on: bool,
    hovered: bool,
    disabled: bool,
) -> Look {
    let outline = variant == ToggleVariant::Outline;
    let border = if outline {
        theme.border
    } else {
        Color32::TRANSPARENT
    };
    let (background, foreground) = if on || (hovered && !disabled) {
        (theme.accent, theme.accent_foreground)
    } else if outline {
        (theme.background, theme.foreground)
    } else {
        (Color32::TRANSPARENT, theme.foreground)
    };
    if disabled {
        Look {
            background,
            border,
            foreground: with_opacity(foreground, 0.5),
        }
    } else {
        Look {
            background,
            border,
            foreground,
        }
    }
}

/// A content laid out for one size.
struct Laid<'a> {
    galley: Option<Arc<Galley>>,
    icon: Option<Image<'a>>,
    width: f32,
    content_width: f32,
}

impl<'a> Content<'a> {
    fn lay_out(self, ui: &Ui, size: Size) -> (Laid<'a>, String) {
        let (height, padding, text_size) = metrics(size);
        let galley = self.label.map(|label| {
            label.into_galley(
                ui,
                Some(TextWrapMode::Extend),
                f32::INFINITY,
                FontId::proportional(text_size),
            )
        });
        let name = galley
            .as_ref()
            .map_or(self.name, |galley| galley.text().to_owned());
        let text_width = galley.as_ref().map_or(0.0, |galley| galley.size().x);
        let icon_width = if self.icon.is_some() { ICON_SIZE } else { 0.0 };
        let gap = if galley.is_some() && self.icon.is_some() {
            ICON_GAP
        } else {
            0.0
        };
        let content_width = text_width + icon_width + gap;
        let laid = Laid {
            galley,
            icon: self.icon,
            width: (content_width + 2.0 * padding).max(height),
            content_width,
        };
        (laid, name)
    }
}

/// Paints a toggle's background, border and content in `rect`.
fn paint_toggle(
    ui: &Ui,
    rect: Rect,
    laid: Laid<'_>,
    look: Look,
    corners: CornerRadius,
    border: bool,
) {
    let painter = ui.painter();
    painter.rect(
        rect,
        corners,
        look.background,
        if border {
            Stroke::new(1.0, look.border)
        } else {
            Stroke::NONE
        },
        StrokeKind::Inside,
    );
    let mut x = rect.center().x - laid.content_width / 2.0;
    if let Some(icon) = laid.icon {
        let icon_rect = Rect::from_min_size(
            pos2(x, rect.center().y - ICON_SIZE / 2.0),
            Vec2::splat(ICON_SIZE),
        );
        icon.tint(look.foreground).paint_at(ui, icon_rect);
        x += ICON_SIZE + ICON_GAP;
    }
    if let Some(galley) = laid.galley {
        let pos = pos2(
            x,
            crate::paint::text_top(ui.ctx(), rect.center().y, &galley),
        );
        painter.galley_with_override_text_color(pos, galley, look.foreground);
    }
}

/// A button that stays pressed while on, bound to a `bool`.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, star: egui::ImageSource<'static>) {
/// use fastframe_ui::Toggle;
///
/// let mut preview = false;
/// if ui.add(Toggle::new(&mut preview, "Preview")).changed() {
///     // show or hide the preview
/// }
/// let mut favourite = false;
/// ui.add(Toggle::icon_only(&mut favourite, star, "Favourite").outline());
/// # }
/// ```
#[must_use = "add it with `ui.add(toggle)`"]
pub struct Toggle<'a> {
    on: &'a mut bool,
    content: Content<'a>,
    variant: ToggleVariant,
    size: Size,
    disabled: bool,
}

impl<'a> Toggle<'a> {
    /// A toggle with a label.
    pub fn new(on: &'a mut bool, label: impl Into<WidgetText>) -> Self {
        Self {
            on,
            content: Content {
                label: Some(label.into()),
                icon: None,
                name: String::new(),
            },
            variant: ToggleVariant::Ghost,
            size: Size::Medium,
            disabled: false,
        }
    }

    /// A square toggle showing only an icon. `name` is what assistive
    /// technology announces.
    pub fn icon_only(
        on: &'a mut bool,
        icon: impl Into<Image<'a>>,
        name: impl Into<String>,
    ) -> Self {
        Self {
            on,
            content: Content {
                label: None,
                icon: Some(icon.into()),
                name: name.into(),
            },
            variant: ToggleVariant::Ghost,
            size: Size::Medium,
            disabled: false,
        }
    }

    /// An icon before the label.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.content.icon = Some(icon.into());
        self
    }

    /// How the toggle is drawn when off.
    pub fn variant(mut self, variant: ToggleVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Shorthand for [`ToggleVariant::Outline`].
    pub fn outline(self) -> Self {
        self.variant(ToggleVariant::Outline)
    }

    /// The size: 20, 24, 32 or 36 points tall.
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

    /// Fades the toggle and ignores clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl egui::Widget for Toggle<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let (height, _, _) = metrics(self.size);
        let enabled = ui.is_enabled() && !self.disabled;
        let (laid, name) = self.content.lay_out(ui, self.size);
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(vec2(laid.width, height), sense);
        if response.clicked() {
            *self.on = !*self.on;
            response.mark_changed();
        }
        let on = *self.on;
        response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, on, &name));
        if ui.is_rect_visible(rect) {
            let look = look(&theme, self.variant, on, response.hovered(), !enabled);
            let border = self.variant == ToggleVariant::Outline;
            paint_toggle(
                ui,
                rect,
                laid,
                look,
                CornerRadius::from(theme.radius),
                border,
            );
            if response.has_focus() {
                paint::focus_ring(ui.painter(), rect, theme.radius, &theme);
            }
        }
        response
    }
}

/// What a toggle group's toggles are bound to.
enum Binding<'a> {
    /// Each toggle turns on and off by itself.
    Multiple(&'a mut [bool]),
    /// At most one toggle is on.
    Single(&'a mut Option<usize>),
}

/// A row of toggles: any number on at once, or at most one.
///
/// Segmented, the toggles join into one bar; otherwise they sit eight
/// points apart.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::ToggleGroup;
///
/// let mut styles = [true, false, false];
/// ui.add(ToggleGroup::new(&mut styles).label("Bold").label("Italic").label("Code").segmented().outline());
///
/// let mut period = Some(0);
/// let response = ui.add(ToggleGroup::single(&mut period).label("Day").label("Week").label("Month"));
/// if response.changed() {
///     // reload for the new period
/// }
/// # }
/// ```
#[must_use = "add it with `ui.add(group)`"]
pub struct ToggleGroup<'a> {
    binding: Binding<'a>,
    items: Vec<Content<'a>>,
    variant: ToggleVariant,
    size: Size,
    segmented: bool,
    disabled: bool,
}

impl<'a> ToggleGroup<'a> {
    /// A group whose toggles turn on and off independently, the `n`th bound
    /// to `on[n]`. Items past the end of `on` show as off and do nothing.
    pub fn new(on: &'a mut [bool]) -> Self {
        Self::with_binding(Binding::Multiple(on))
    }

    /// A group where at most one toggle is on: `selected` holds its index.
    /// Clicking the one that is on turns it off.
    pub fn single(selected: &'a mut Option<usize>) -> Self {
        Self::with_binding(Binding::Single(selected))
    }

    fn with_binding(binding: Binding<'a>) -> Self {
        Self {
            binding,
            items: Vec::new(),
            variant: ToggleVariant::Ghost,
            size: Size::Medium,
            segmented: false,
            disabled: false,
        }
    }

    /// Adds a toggle with a label.
    pub fn label(mut self, label: impl Into<WidgetText>) -> Self {
        self.items.push(Content {
            label: Some(label.into()),
            icon: None,
            name: String::new(),
        });
        self
    }

    /// Adds a toggle showing an icon. `name` is what assistive technology
    /// announces.
    pub fn icon(mut self, icon: impl Into<Image<'a>>, name: impl Into<String>) -> Self {
        self.items.push(Content {
            label: None,
            icon: Some(icon.into()),
            name: name.into(),
        });
        self
    }

    /// How every toggle is drawn when off.
    pub fn variant(mut self, variant: ToggleVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Shorthand for [`ToggleVariant::Outline`].
    pub fn outline(self) -> Self {
        self.variant(ToggleVariant::Outline)
    }

    /// Joins the toggles into one bar, rounding only its outer corners.
    pub fn segmented(mut self) -> Self {
        self.segmented = true;
        self
    }

    /// The size of every toggle.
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

    /// Fades every toggle and ignores clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Which corners of item `index` of `count` are rounded in a segmented
/// group: the outer ones only.
pub(crate) fn segment_corners(index: usize, count: usize, radius: f32) -> CornerRadius {
    let radius = radius.round().clamp(0.0, 255.0) as u8;
    let first = index == 0;
    let last = index + 1 == count;
    CornerRadius {
        nw: if first { radius } else { 0 },
        sw: if first { radius } else { 0 },
        ne: if last { radius } else { 0 },
        se: if last { radius } else { 0 },
    }
}

/// The states after clicking item `index`: a single group clears every
/// other item, and clicking the one that is on turns it off.
pub(crate) fn single_after_click(selected: Option<usize>, index: usize) -> Option<usize> {
    if selected == Some(index) {
        None
    } else {
        Some(index)
    }
}

impl egui::Widget for ToggleGroup<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let (height, _, _) = metrics(self.size);
        let enabled = ui.is_enabled() && !self.disabled;
        let count = self.items.len();
        let mut binding = self.binding;
        let is_on = |binding: &Binding<'_>, index: usize| match binding {
            Binding::Multiple(on) => on.get(index).copied().unwrap_or(false),
            Binding::Single(selected) => **selected == Some(index),
        };
        let gap = if self.segmented { 0.0 } else { 8.0 };
        let border = self.variant == ToggleVariant::Outline;
        let size = self.size;
        let variant = self.variant;
        let segmented = self.segmented;

        let inner = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            let mut rects = Vec::with_capacity(count);
            let mut changed = false;
            let mut response: Option<Response> = None;
            for (index, content) in self.items.into_iter().enumerate() {
                let (laid, name) = content.lay_out(ui, size);
                let sense = if enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let (rect, mut item) = ui.allocate_exact_size(vec2(laid.width, height), sense);
                if item.clicked() {
                    match &mut binding {
                        Binding::Multiple(on) => {
                            if let Some(on) = on.get_mut(index) {
                                *on = !*on;
                                item.mark_changed();
                            }
                        }
                        Binding::Single(selected) => {
                            **selected = single_after_click(**selected, index);
                            item.mark_changed();
                        }
                    }
                }
                changed |= item.changed();
                let on = is_on(&binding, index);
                item.widget_info(|| WidgetInfo::selected(Role::Button, enabled, on, &name));
                if ui.is_rect_visible(rect) {
                    let look = look(&theme, variant, on, item.hovered(), !enabled);
                    let corners = if segmented {
                        segment_corners(index, count, theme.radius)
                    } else {
                        CornerRadius::from(theme.radius)
                    };
                    // A segmented bar draws one outline round the whole.
                    paint_toggle(ui, rect, laid, look, corners, border && !segmented);
                    if item.has_focus() {
                        paint::focus_ring(ui.painter(), rect, theme.radius, &theme);
                    }
                }
                rects.push(rect);
                response = Some(match response {
                    Some(all) => all | item,
                    None => item,
                });
            }
            if segmented
                && border
                && let (Some(first), Some(last)) = (rects.first(), rects.last())
            {
                let bar = first.union(*last);
                let stroke = Stroke::new(
                    1.0,
                    with_opacity(theme.border, if enabled { 1.0 } else { 0.5 }),
                );
                for rect in &rects[1..] {
                    ui.painter().vline(rect.left() + 0.5, bar.y_range(), stroke);
                }
                ui.painter().rect_stroke(
                    bar,
                    CornerRadius::from(theme.radius),
                    stroke,
                    StrokeKind::Inside,
                );
            }
            (response, changed)
        });
        let (items, changed) = inner.inner;
        let mut response = match items {
            Some(items) => inner.response | items,
            None => inner.response,
        };
        if changed {
            response.mark_changed();
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_toggle_washes_with_the_accent_when_on_or_hovered() {
        let theme = Theme::light();
        let off = look(&theme, ToggleVariant::Ghost, false, false, false);
        assert_eq!(off.background, Color32::TRANSPARENT);
        assert_eq!(off.foreground, theme.foreground);
        for (on, hovered) in [(true, false), (false, true), (true, true)] {
            let look = look(&theme, ToggleVariant::Ghost, on, hovered, false);
            assert_eq!(look.background, theme.accent);
            assert_eq!(look.foreground, theme.accent_foreground);
        }
    }

    #[test]
    fn an_outline_toggle_sits_on_the_background_with_a_border() {
        let theme = Theme::dark();
        let off = look(&theme, ToggleVariant::Outline, false, false, false);
        assert_eq!(off.background, theme.background);
        assert_eq!(off.border, theme.border);
    }

    #[test]
    fn a_disabled_toggle_ignores_hover_and_fades() {
        let theme = Theme::light();
        let disabled = look(&theme, ToggleVariant::Ghost, false, true, true);
        assert_eq!(disabled.background, Color32::TRANSPARENT);
        assert_eq!(disabled.foreground, with_opacity(theme.foreground, 0.5));
    }

    #[test]
    fn a_single_group_turns_one_on_and_the_same_one_off() {
        assert_eq!(single_after_click(None, 1), Some(1));
        assert_eq!(single_after_click(Some(0), 2), Some(2));
        assert_eq!(single_after_click(Some(2), 2), None);
    }

    #[test]
    fn a_segmented_bar_rounds_only_its_outer_corners() {
        let first = segment_corners(0, 3, 6.0);
        assert_eq!((first.nw, first.sw, first.ne, first.se), (6, 6, 0, 0));
        let middle = segment_corners(1, 3, 6.0);
        assert_eq!(middle, CornerRadius::ZERO);
        let last = segment_corners(2, 3, 6.0);
        assert_eq!((last.nw, last.sw, last.ne, last.se), (0, 0, 6, 6));
        assert_eq!(segment_corners(0, 1, 6.0), CornerRadius::same(6));
    }

    #[test]
    fn a_toggle_is_as_tall_as_its_size_and_at_least_square() {
        let mut rects = Vec::new();
        crate::test_ui(|ui| {
            let mut on = false;
            for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                rects.push(ui.add(Toggle::new(&mut on, "B").size(size)).rect);
            }
        });
        let heights: Vec<f32> = rects.iter().map(Rect::height).collect();
        assert_eq!(heights, vec![20.0, 24.0, 32.0, 36.0]);
        assert!(rects.iter().all(|rect| rect.width() >= rect.height()));
    }

    #[test]
    fn a_segmented_group_has_no_gaps() {
        let mut joined = 0.0;
        let mut apart = 0.0;
        crate::test_ui(|ui| {
            let mut on = [false; 3];
            joined = ui
                .add(
                    ToggleGroup::new(&mut on)
                        .label("A")
                        .label("B")
                        .label("C")
                        .segmented(),
                )
                .rect
                .width();
            apart = ui
                .add(ToggleGroup::new(&mut on).label("A").label("B").label("C"))
                .rect
                .width();
        });
        assert_eq!(apart - joined, 16.0);
    }
}
