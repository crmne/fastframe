//! The pieces of the default checkbox that other controls share: its
//! colours and check mark, and the row that lays an indicator (a box,
//! circle or track) out beside a label, for
//! [`toggle_styles`](crate::toggle_styles) and radios.

use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::{
    Color32, FontId, Galley, Id, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, TextWrapMode,
    Ui, Vec2, WidgetText, pos2, vec2,
};

use crate::color::with_opacity;
use crate::{Size, Tokens};

/// The colours a checkbox or radio indicator draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Look {
    pub(crate) background: Color32,
    pub(crate) border: Color32,
    pub(crate) mark: Color32,
    pub(crate) label: Color32,
}

/// The colours one part of a control paints at rest: its fill, then the
/// lines drawn over it (a border, a rim, a lip), [`Color32::TRANSPARENT`]
/// where there are fewer. Someone sees the part by whichever of them
/// stands furthest off what is round it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    pub(crate) fill: Color32,
    pub(crate) lines: [Color32; 2],
}

impl Part {
    /// A part of one colour.
    pub(crate) const fn fill(fill: Color32) -> Self {
        Self {
            fill,
            lines: [Color32::TRANSPARENT; 2],
        }
    }

    /// A part filled with `fill` and outlined with `line`.
    pub(crate) const fn outlined(fill: Color32, line: Color32) -> Self {
        Self {
            fill,
            lines: [line, Color32::TRANSPARENT],
        }
    }
}

/// What a look paints a checkbox's and a switch's parts with at rest, so
/// [`Colors::contrast_issues`](crate::Colors::contrast_issues) can hold
/// what someone must see to use them to WCAG's 3:1 (1.4.11): the box
/// while unchecked and the track while off on the page, and the thumb on
/// the track. Checked, the box and the track take the toggle's fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IndicatorColors {
    /// An unchecked box: its well and border.
    pub(crate) unchecked: Part,
    /// A switch's track while off.
    pub(crate) track: Part,
    /// A switch's thumb, off or on.
    pub(crate) thumb: Part,
}

/// An input's background: the page in light themes, a faint wash
/// of the input border in dark ones.
pub(crate) fn input_background(theme: &Tokens) -> Color32 {
    if theme.dark {
        with_opacity(theme.input, 0.3)
    } else {
        theme.background
    }
}

/// The colours of a checkbox that is `filled` (checked or mixed) or not,
/// as the default checkbox draws them, filled with `fill` (the primary colour
/// unless the toggle has a tint).
pub(crate) fn look(theme: &Tokens, fill: crate::Fill, filled: bool, disabled: bool) -> Look {
    let primary = fill.background;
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
            mark: with_opacity(fill.foreground, 0.5),
            label: theme.muted_foreground,
        }
    } else {
        Look {
            background,
            border,
            mark: fill.foreground,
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

/// Paints Lucide's check or minus icon, as the default checkbox draws them,
/// filling `rect` (a 24-unit view box with a 2-unit stroke).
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
/// optional label and description: the default checkbox, radio and switch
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
        crate::bidi::reorder(text.into_galley(ui, Some(wrap), width, FontId::proportional(size)))
    };
    let label = label.map(|text| galley(text, layout.text_size));
    // Descriptions are set in 12-point text (`text_xs`).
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unchecked_box_is_outlined_with_the_input_colour() {
        let light = Tokens::light();
        let unchecked = look(&light, light.primary, false, false);
        assert_eq!(unchecked.border, light.input);
        assert_eq!(unchecked.background, light.background);
        assert_eq!(unchecked.label, light.foreground);
        let dark = Tokens::dark();
        assert_eq!(
            look(&dark, dark.primary, false, false).background,
            with_opacity(dark.input, 0.3)
        );
    }

    #[test]
    fn a_checked_box_fills_with_the_primary_colour() {
        let theme = Tokens::light();
        let checked = look(&theme, theme.primary, true, false);
        assert_eq!(checked.background, theme.primary.background);
        assert_eq!(checked.border, theme.primary.background);
        assert_eq!(checked.mark, theme.primary.foreground);
    }

    #[test]
    fn a_disabled_box_fades_by_half_and_mutes_its_label() {
        let theme = Tokens::dark();
        let checked = look(&theme, theme.primary, true, true);
        assert_eq!(
            checked.background,
            with_opacity(theme.primary.background, 0.5)
        );
        assert_eq!(checked.mark, with_opacity(theme.primary.foreground, 0.5));
        assert_eq!(checked.label, theme.muted_foreground);
        let unchecked = look(&theme, theme.primary, false, true);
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
}
