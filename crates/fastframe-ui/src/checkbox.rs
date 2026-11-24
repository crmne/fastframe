//! Checkboxes in gpui-kit's look: a small square that fills with the
//! primary colour and shows a check mark, or a dash when mixed.

use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::{
    Color32, CornerRadius, FontId, Galley, Id, Painter, Pos2, Rect, Response, Role, Sense, Shape,
    Stroke, StrokeKind, TextWrapMode, Ui, Vec2, WidgetInfo, WidgetText, pos2, vec2,
};

use crate::color::with_opacity;
use crate::{Size, Theme, paint, theme};

/// A checkbox bound to a `bool`, with an optional label and description.
///
/// Clicking it, or pressing Space or Enter while it has focus, flips the
/// value and marks the response changed. The whole row is clickable.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::Checkbox;
///
/// let mut updates = true;
/// if ui.add(Checkbox::new(&mut updates, "Product updates")).changed() {
///     // save the setting
/// }
/// ui.add(
///     Checkbox::new(&mut updates, "Automatic updates")
///         .description("Download updates when the application is idle."),
/// );
/// # }
/// ```
#[must_use = "add it with `ui.add(checkbox)`"]
pub struct Checkbox<'a> {
    checked: &'a mut bool,
    label: Option<WidgetText>,
    description: Option<WidgetText>,
    indeterminate: bool,
    size: Size,
    disabled: bool,
}

impl<'a> Checkbox<'a> {
    /// A checkbox with a label after it.
    pub fn new(checked: &'a mut bool, label: impl Into<WidgetText>) -> Self {
        Self {
            label: Some(label.into()),
            ..Self::without_label(checked)
        }
    }

    /// A checkbox with no visible label, for when the surrounding content
    /// names it. Give it a [`Response::on_hover_text`] or nearby label.
    pub fn without_label(checked: &'a mut bool) -> Self {
        Self {
            checked,
            label: None,
            description: None,
            indeterminate: false,
            size: Size::Medium,
            disabled: false,
        }
    }

    /// Supporting text under the label, in the muted colour.
    pub fn description(mut self, description: impl Into<WidgetText>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Shows the mixed state: a dash instead of the check mark, whatever
    /// the value. For a checkbox over a group whose items are only partly
    /// checked. Clicking it checks it.
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    /// The size: a 12, 14, 16 or 18 point box.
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

    /// Greys the checkbox out and ignores clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// The colours a checkbox or radio indicator draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Look {
    pub(crate) background: Color32,
    pub(crate) border: Color32,
    pub(crate) mark: Color32,
    pub(crate) label: Color32,
}

/// gpui-kit's `input_background`: the page in light themes, a faint wash
/// of the input border in dark ones.
pub(crate) fn input_background(theme: &Theme) -> Color32 {
    if theme.dark {
        with_opacity(theme.input, 0.3)
    } else {
        theme.background
    }
}

/// The colours of a checkbox that is `filled` (checked or mixed) or not,
/// following gpui-kit's `Checkbox`.
pub(crate) fn look(theme: &Theme, filled: bool, disabled: bool) -> Look {
    let primary = theme.primary.background;
    let (background, border) = if filled {
        (primary, primary)
    } else {
        (input_background(theme), theme.input)
    };
    if disabled {
        Look {
            background: if filled {
                with_opacity(primary, 0.5)
            } else {
                background
            },
            border: with_opacity(border, 0.5),
            mark: with_opacity(theme.primary.foreground, 0.5),
            label: theme.muted_foreground,
        }
    } else {
        Look {
            background,
            border,
            mark: theme.primary.foreground,
            label: theme.foreground,
        }
    }
}

/// The side of a checkbox or radio indicator, in points.
pub(crate) fn indicator_size(size: Size) -> f32 {
    match size {
        Size::XSmall => 12.0,
        Size::Small => 14.0,
        Size::Medium => 16.0,
        Size::Large => 18.0,
    }
}

/// The side of the mark inside an indicator, in points: two points inside
/// the box on every side.
pub(crate) fn mark_size(size: Size) -> f32 {
    indicator_size(size) - 4.0
}

/// The value a click or Space asks for: checked from the mixed state,
/// otherwise the opposite of `checked`.
pub(crate) fn toggled(checked: bool, indeterminate: bool) -> bool {
    indeterminate || !checked
}

/// Which mark an indicator shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Check,
    Dash,
}

/// Paints Lucide's check or minus icon, as gpui-kit draws them, filling
/// `rect` (a 24-unit view box with a 2-unit stroke).
pub(crate) fn paint_mark(painter: &Painter, rect: Rect, mark: Mark, color: Color32) {
    let unit = rect.width() / 24.0;
    let at = |x: f32, y: f32| pos2(rect.left() + x * unit, rect.top() + y * unit);
    let stroke = Stroke::new(2.0 * unit, color);
    let points = match mark {
        Mark::Check => vec![at(20.0, 6.0), at(9.0, 17.0), at(4.0, 12.0)],
        Mark::Dash => vec![at(5.0, 12.0), at(19.0, 12.0)],
    };
    // Round caps and joins, as the icon's `stroke-linecap="round"`.
    for point in &points {
        painter.circle_filled(*point, stroke.width / 2.0, color);
    }
    painter.add(Shape::line(points, stroke));
}

/// A control's indicator (a box, circle or track) laid out beside an
/// optional label and description, gpui-kit's checkbox, radio and switch
/// row.
pub(crate) struct Row {
    pub(crate) response: Response,
    pub(crate) indicator: Rect,
    pub(crate) label: Option<(Pos2, Arc<Galley>)>,
    pub(crate) description: Option<(Pos2, Arc<Galley>)>,
}

/// How the label sits beside the indicator.
pub(crate) struct RowLayout {
    /// The indicator's size.
    pub(crate) indicator: Vec2,
    /// The label's text size.
    pub(crate) text_size: f32,
    /// Space between the indicator and the label.
    pub(crate) gap: f32,
    /// Puts the label before the indicator instead of after it.
    pub(crate) label_first: bool,
    /// The height of the label's first line, which the indicator centres
    /// on. `None` takes the text's own line height.
    pub(crate) line_height: Option<f32>,
}

/// The width a label may wrap at, after `used` points of the row.
fn wrap_width(ui: &Ui, used: f32) -> f32 {
    let layout = ui.layout();
    let width = if layout.is_horizontal() {
        if layout.main_wrap {
            ui.max_rect().width()
        } else {
            f32::INFINITY
        }
    } else {
        ui.available_width()
    };
    (width - used).max(0.0)
}

/// Lays out and allocates a row, without painting it.
pub(crate) fn allocate_row(
    ui: &mut Ui,
    layout: &RowLayout,
    label: Option<WidgetText>,
    description: Option<WidgetText>,
    id: Option<Id>,
    sense: Sense,
) -> Row {
    let used = layout.indicator.x + layout.gap;
    let width = wrap_width(ui, used);
    let wrap = if width.is_finite() {
        TextWrapMode::Wrap
    } else {
        TextWrapMode::Extend
    };
    let galley = |text: WidgetText, size: f32| {
        text.into_galley(ui, Some(wrap), width, FontId::proportional(size))
    };
    let label = label.map(|text| galley(text, layout.text_size));
    // gpui-kit's stories set descriptions in `text_xs`.
    let description = description.map(|text| galley(text, 12.0));
    let has_text = label.is_some() || description.is_some();

    let label_size = label.as_ref().map_or(Vec2::ZERO, |galley| galley.size());
    let description_gap = if label.is_some() && description.is_some() {
        4.0
    } else {
        0.0
    };
    let description_size = description
        .as_ref()
        .map_or(Vec2::ZERO, |galley| galley.size());
    let text_width = label_size.x.max(description_size.x);
    let first_line = label
        .as_ref()
        .and_then(|galley| galley.rows.first().map(|row| row.height()))
        .unwrap_or(layout.indicator.y);
    let line = layout
        .line_height
        .unwrap_or(first_line)
        .max(layout.indicator.y);
    // Centre the label's first line and the indicator on one line.
    let label_top = (line - first_line) / 2.0;
    let text_height = label_top + label_size.y + description_gap + description_size.y;
    let size = vec2(
        layout.indicator.x
            + if has_text {
                layout.gap + text_width
            } else {
                0.0
            },
        line.max(text_height),
    );
    let (rect, response) = match id {
        Some(id) => {
            let (_, rect) = ui.allocate_space(size);
            (rect, ui.interact(rect, id, sense))
        }
        None => ui.allocate_exact_size(size, sense),
    };

    let indicator_left = if layout.label_first && has_text {
        rect.right() - layout.indicator.x
    } else {
        rect.left()
    };
    let indicator = Rect::from_min_size(
        pos2(
            indicator_left,
            rect.top() + (line - layout.indicator.y) / 2.0,
        ),
        layout.indicator,
    )
    .round_to_pixels(ui.pixels_per_point());
    let text_left = if layout.label_first {
        rect.left()
    } else {
        rect.left() + layout.indicator.x + layout.gap
    };
    let label_pos = pos2(text_left, rect.top() + label_top);
    let description_pos = pos2(text_left, label_pos.y + label_size.y + description_gap);
    Row {
        response,
        indicator,
        label: label.map(|galley| (label_pos, galley)),
        description: description.map(|galley| (description_pos, galley)),
    }
}

/// Paints a row's label and description.
pub(crate) fn paint_text(painter: &Painter, row: &Row, label: Color32, theme: &Theme) {
    if let Some((pos, galley)) = &row.label {
        painter.galley_with_override_text_color(*pos, galley.clone(), label);
    }
    if let Some((pos, galley)) = &row.description {
        painter.galley_with_override_text_color(*pos, galley.clone(), theme.muted_foreground);
    }
}

/// The label text of a row, for accessibility.
pub(crate) fn label_text(label: Option<&WidgetText>) -> String {
    label
        .map(|label| label.text().to_owned())
        .unwrap_or_default()
}

impl egui::Widget for Checkbox<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let side = indicator_size(self.size);
        let enabled = ui.is_enabled() && !self.disabled;
        let label_text = label_text(self.label.as_ref());
        let layout = RowLayout {
            indicator: Vec2::splat(side),
            text_size: self.size.text_size(),
            gap: 8.0,
            label_first: false,
            line_height: None,
        };
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let mut row = allocate_row(ui, &layout, self.label, self.description, None, sense);

        if row.response.clicked() {
            *self.checked = toggled(*self.checked, self.indeterminate);
            row.response.mark_changed();
        }
        let checked = *self.checked;
        let indeterminate = self.indeterminate;
        // Without `selected`, egui reports a checkbox as mixed.
        row.response.widget_info(|| {
            if indeterminate {
                WidgetInfo::labeled(Role::CheckBox, enabled, &label_text)
            } else {
                WidgetInfo::selected(Role::CheckBox, enabled, checked, &label_text)
            }
        });

        let rect = row.response.rect;
        if !ui.is_rect_visible(rect) {
            return row.response;
        }

        let filled = checked || indeterminate;
        let look = look(&theme, filled, !enabled);
        let painter = ui.painter_at(rect.expand(4.0));
        let radius = theme.radius.min(4.0);
        painter.rect(
            row.indicator,
            CornerRadius::from(radius),
            look.background,
            Stroke::new(1.0, look.border),
            StrokeKind::Inside,
        );
        let shown = ui
            .ctx()
            .animate_bool_responsive(row.response.id.with("mark"), filled);
        if shown > 0.0 {
            let mark = if indeterminate {
                Mark::Dash
            } else {
                Mark::Check
            };
            let mark_rect =
                Rect::from_center_size(row.indicator.center(), Vec2::splat(mark_size(self.size)));
            paint_mark(&painter, mark_rect, mark, with_opacity(look.mark, shown));
        }
        paint_text(&painter, &row, look.label, &theme);
        if row.response.has_focus() {
            paint::focus_ring(&painter, rect, theme.radius * 0.5, &theme);
        }
        row.response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unchecked_box_is_outlined_with_the_input_colour() {
        let light = Theme::light();
        let unchecked = look(&light, false, false);
        assert_eq!(unchecked.border, light.input);
        assert_eq!(unchecked.background, light.background);
        assert_eq!(unchecked.label, light.foreground);
        let dark = Theme::dark();
        assert_eq!(
            look(&dark, false, false).background,
            with_opacity(dark.input, 0.3)
        );
    }

    #[test]
    fn a_checked_box_fills_with_the_primary_colour() {
        let theme = Theme::light();
        let checked = look(&theme, true, false);
        assert_eq!(checked.background, theme.primary.background);
        assert_eq!(checked.border, theme.primary.background);
        assert_eq!(checked.mark, theme.primary.foreground);
    }

    #[test]
    fn a_disabled_box_fades_by_half_and_mutes_its_label() {
        let theme = Theme::dark();
        let checked = look(&theme, true, true);
        assert_eq!(
            checked.background,
            with_opacity(theme.primary.background, 0.5)
        );
        assert_eq!(checked.mark, with_opacity(theme.primary.foreground, 0.5));
        assert_eq!(checked.label, theme.muted_foreground);
        let unchecked = look(&theme, false, true);
        assert_eq!(unchecked.border, with_opacity(theme.input, 0.5));
    }

    #[test]
    fn clicking_flips_the_value_and_the_mixed_state_checks() {
        assert!(toggled(false, false));
        assert!(!toggled(true, false));
        assert!(toggled(false, true));
        assert!(toggled(true, true));
    }

    #[test]
    fn the_box_grows_with_the_size() {
        assert_eq!(indicator_size(Size::XSmall), 12.0);
        assert_eq!(indicator_size(Size::Medium), 16.0);
        assert_eq!(mark_size(Size::Medium), 12.0);
        assert_eq!(mark_size(Size::Large), 14.0);
    }

    #[test]
    fn an_unlabelled_checkbox_is_just_its_box() {
        let mut rect = Rect::NOTHING;
        let mut checked = false;
        crate::test_ui(|ui| {
            rect = ui.add(Checkbox::without_label(&mut checked)).rect;
        });
        assert_eq!(rect.size(), Vec2::splat(16.0));
    }

    #[test]
    fn a_label_sits_eight_points_after_the_box() {
        let mut row_width = 0.0;
        let mut text_width = 0.0;
        let mut checked = false;
        crate::test_ui(|ui| {
            row_width = ui
                .add(Checkbox::new(&mut checked, "Remember me").small())
                .rect
                .width();
            text_width = WidgetText::from("Remember me")
                .into_galley(
                    ui,
                    Some(TextWrapMode::Extend),
                    f32::INFINITY,
                    FontId::proportional(14.0),
                )
                .size()
                .x;
        });
        assert_eq!(row_width, 14.0 + 8.0 + text_width);
    }

    #[test]
    fn a_description_adds_a_line_under_the_label() {
        let mut plain = 0.0;
        let mut described = 0.0;
        let mut checked = false;
        crate::test_ui(|ui| {
            plain = ui.add(Checkbox::new(&mut checked, "Updates")).rect.height();
            described = ui
                .add(Checkbox::new(&mut checked, "Updates").description("When idle."))
                .rect
                .height();
        });
        assert!(described > plain + 12.0, "{described} vs {plain}");
    }

    #[test]
    fn a_long_label_wraps_in_a_narrow_column() {
        let mut height = 0.0;
        let mut checked = false;
        crate::test_ui(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width(120.0);
                height = ui
                    .add(Checkbox::new(
                        &mut checked,
                        "Notify me when a new device signs in to my account",
                    ))
                    .rect
                    .height();
            });
        });
        assert!(height > 40.0, "{height}");
    }
}
