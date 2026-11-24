//! Radio buttons and radio groups in gpui-kit's look: a small circle that
//! fills with the primary colour and shows a check mark.

use egui::{
    CornerRadius, EventFilter, Id, Key, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, WidgetText,
};

use crate::checkbox::{
    Mark, RowLayout, allocate_row, indicator_size, input_background, label_text, mark_size,
    paint_mark, paint_text,
};
use crate::color::with_opacity;
use crate::{Size, Theme, paint, theme};

/// One radio button, with a label and an optional description.
///
/// On its own it reports clicks and leaves the choice to the caller, as
/// egui's `RadioButton` does. Inside a [`RadioGroup`] the group sets
/// whether it is checked and handles the choice and the arrow keys.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::Radio;
///
/// let mut yearly = false;
/// if ui.add(Radio::new(!yearly, "Monthly")).clicked() {
///     yearly = false;
/// }
/// if ui.add(Radio::new(yearly, "Yearly")).clicked() {
///     yearly = true;
/// }
/// # }
/// ```
#[must_use = "add it with `ui.add(radio)`"]
pub struct Radio {
    checked: bool,
    label: Option<WidgetText>,
    description: Option<WidgetText>,
    size: Size,
    disabled: bool,
}

impl Radio {
    /// A radio button with a label after it.
    pub fn new(checked: bool, label: impl Into<WidgetText>) -> Self {
        Self {
            checked,
            label: Some(label.into()),
            description: None,
            size: Size::Medium,
            disabled: false,
        }
    }

    /// Supporting text under the label, in the muted colour.
    pub fn description(mut self, description: impl Into<WidgetText>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The size: a 12, 14, 16 or 18 point circle.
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

    /// Greys the radio button out and ignores clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn show(self, ui: &mut Ui, id: Option<Id>) -> Response {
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
        let row = allocate_row(ui, &layout, self.label, self.description, id, sense);
        let checked = self.checked;
        row.response
            .widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, checked, &label_text));

        let rect = row.response.rect;
        if !ui.is_rect_visible(rect) {
            return row.response;
        }
        let look = look(&theme, checked, !enabled);
        let painter = ui.painter_at(rect.expand(4.0));
        // Round unless the theme squares every corner, as gpui-kit's
        // `rounded_full_style`.
        let radius = if theme.radius > 0.0 { side / 2.0 } else { 0.0 };
        painter.rect(
            row.indicator,
            CornerRadius::from(radius),
            look.background,
            Stroke::new(1.0, look.border),
            StrokeKind::Inside,
        );
        let shown = ui
            .ctx()
            .animate_bool_responsive(row.response.id.with("mark"), checked);
        if shown > 0.0 {
            let mark_rect =
                Rect::from_center_size(row.indicator.center(), Vec2::splat(mark_size(self.size)));
            paint_mark(
                &painter,
                mark_rect,
                Mark::Check,
                with_opacity(look.mark, shown),
            );
        }
        paint_text(&painter, &row, look.label, &theme);
        if row.response.has_focus() {
            paint::focus_ring(&painter, rect, theme.radius * 0.5, &theme);
        }
        row.response
    }
}

impl From<&str> for Radio {
    fn from(label: &str) -> Self {
        Self::new(false, label)
    }
}

impl From<String> for Radio {
    fn from(label: String) -> Self {
        Self::new(false, label)
    }
}

impl egui::Widget for Radio {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui, None)
    }
}

/// The colours of a radio button, following gpui-kit's `Radio`.
pub(crate) fn look(theme: &Theme, checked: bool, disabled: bool) -> crate::checkbox::Look {
    let primary = theme.primary.background;
    let (border, background) = if checked {
        (primary, primary)
    } else {
        (theme.input, input_background(theme))
    };
    let mark = theme.primary.foreground;
    if disabled {
        crate::checkbox::Look {
            background: if checked {
                with_opacity(primary, 0.5)
            } else {
                background
            },
            border: with_opacity(border, 0.5),
            mark: with_opacity(mark, 0.5),
            label: theme.muted_foreground,
        }
    } else {
        crate::checkbox::Look {
            background,
            border,
            mark,
            label: theme.foreground,
        }
    }
}

/// A set of radio buttons bound to one value: choosing one sets it.
///
/// While one of its buttons has focus, the arrow keys choose the next or
/// previous enabled option, wrapping round, and move focus with it.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Radio, RadioGroup};
///
/// #[derive(PartialEq)]
/// enum Delivery { Standard, Express, Pickup }
///
/// let mut delivery = Delivery::Standard;
/// let response = ui.add(
///     RadioGroup::new(&mut delivery)
///         .option(Delivery::Standard, "Standard delivery")
///         .option(Delivery::Express, Radio::from("Express delivery").description("Next business day."))
///         .option(Delivery::Pickup, Radio::from("Store pickup").disabled(true)),
/// );
/// if response.changed() {
///     // save the choice
/// }
/// # }
/// ```
#[must_use = "add it with `ui.add(group)`"]
pub struct RadioGroup<'a, T> {
    value: &'a mut T,
    options: Vec<(T, Radio)>,
    horizontal: bool,
    size: Option<Size>,
    disabled: bool,
}

impl<'a, T: PartialEq> RadioGroup<'a, T> {
    /// A vertical group bound to `value`.
    pub fn new(value: &'a mut T) -> Self {
        Self {
            value,
            options: Vec::new(),
            horizontal: false,
            size: None,
            disabled: false,
        }
    }

    /// Adds an option: a label, or a [`Radio`] with a description or
    /// disabled. The group decides whether it is checked.
    pub fn option(mut self, value: T, radio: impl Into<Radio>) -> Self {
        self.options.push((value, radio.into()));
        self
    }

    /// Lays the options out in a row, wrapping when it runs out of room.
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }

    /// The size of every option.
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// Greys out every option and ignores clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// The option the arrow keys move to from `from`: `delta` enabled options
/// on, wrapping round. `None` when no other option is enabled.
pub(crate) fn step_selection(enabled: &[bool], from: usize, delta: isize) -> Option<usize> {
    let len = enabled.len() as isize;
    if len == 0 || delta == 0 {
        return None;
    }
    let mut index = from as isize;
    for _ in 0..len {
        index = (index + delta.signum()).rem_euclid(len);
        if enabled[index as usize] {
            return (index as usize != from).then_some(index as usize);
        }
    }
    None
}

/// Which way the pressed arrow keys move a radio group's choice.
fn arrow_delta(ui: &Ui) -> isize {
    ui.input(|input| {
        let forward = input.num_presses(Key::ArrowDown) + input.num_presses(Key::ArrowRight);
        let back = input.num_presses(Key::ArrowUp) + input.num_presses(Key::ArrowLeft);
        forward as isize - back as isize
    })
}

impl<T: PartialEq> egui::Widget for RadioGroup<'_, T> {
    fn ui(self, ui: &mut Ui) -> Response {
        let group_id = ui.next_auto_id().with("fastframe_radio_group");
        let group_enabled = ui.is_enabled() && !self.disabled;
        let enabled: Vec<bool> = self
            .options
            .iter()
            .map(|(_, radio)| group_enabled && !radio.disabled)
            .collect();
        let item_id = |index: usize| group_id.with(index);
        let mut selected = self
            .options
            .iter()
            .position(|(value, _)| value == &*self.value);
        let mut changed = false;

        // The arrow keys, read before drawing so the new choice paints now.
        let focused = (0..self.options.len())
            .find(|&index| ui.memory(|memory| memory.has_focus(item_id(index))));
        if let Some(focused) = focused {
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    item_id(focused),
                    EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                );
            });
            if let Some(next) = step_selection(&enabled, focused, arrow_delta(ui)) {
                ui.memory_mut(|memory| memory.request_focus(item_id(next)));
                changed |= selected != Some(next);
                selected = Some(next);
            }
        }

        let size = self.size;
        let disabled = self.disabled;
        let horizontal = self.horizontal;
        let mut responses = Vec::with_capacity(self.options.len());
        let mut values = Vec::with_capacity(self.options.len());
        let add_options = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(12.0);
            for (index, (value, mut radio)) in self.options.into_iter().enumerate() {
                if let Some(size) = size {
                    radio.size = size;
                }
                radio.disabled |= disabled;
                radio.checked = selected == Some(index);
                let response = radio.show(ui, Some(item_id(index)));
                if response.clicked() && selected != Some(index) {
                    selected = Some(index);
                    changed = true;
                }
                responses.push(response);
                values.push(value);
            }
        };
        let inner = if horizontal {
            ui.horizontal_wrapped(add_options).response
        } else {
            ui.vertical(add_options).response
        };

        let mut response = responses.into_iter().fold(inner, |all, item| all | item);
        if changed && let Some(index) = selected {
            *self.value = values.swap_remove(index);
            response.mark_changed();
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checked_radio_fills_with_the_primary_colour() {
        let theme = Theme::light();
        let checked = look(&theme, true, false);
        assert_eq!(checked.background, theme.primary.background);
        assert_eq!(checked.border, theme.primary.background);
        let unchecked = look(&theme, false, false);
        assert_eq!(unchecked.border, theme.input);
        assert_eq!(unchecked.background, theme.background);
    }

    #[test]
    fn a_disabled_radio_fades_by_half() {
        let theme = Theme::dark();
        let checked = look(&theme, true, true);
        assert_eq!(
            checked.background,
            with_opacity(theme.primary.background, 0.5)
        );
        assert_eq!(checked.label, theme.muted_foreground);
        let unchecked = look(&theme, false, true);
        assert_eq!(unchecked.background, input_background(&theme));
        assert_eq!(unchecked.border, with_opacity(theme.input, 0.5));
    }

    #[test]
    fn arrows_step_to_the_next_enabled_option_and_wrap() {
        let enabled = [true, false, true, true];
        assert_eq!(step_selection(&enabled, 0, 1), Some(2));
        assert_eq!(step_selection(&enabled, 3, 1), Some(0));
        assert_eq!(step_selection(&enabled, 0, -1), Some(3));
        assert_eq!(step_selection(&enabled, 2, -1), Some(0));
    }

    #[test]
    fn arrows_stay_put_when_nothing_else_is_enabled() {
        assert_eq!(step_selection(&[true, false], 0, 1), None);
        assert_eq!(step_selection(&[], 0, 1), None);
        assert_eq!(step_selection(&[true, true], 0, 0), None);
    }

    #[test]
    fn a_vertical_group_stacks_options_twelve_points_apart() {
        let mut rects = Vec::new();
        crate::test_ui(|ui| {
            let mut value = 0;
            let response = ui.add(
                RadioGroup::new(&mut value)
                    .option(0, "One")
                    .option(1, "Two"),
            );
            rects.push(response.rect);
        });
        let height = rects[0].height();
        assert!(height >= 16.0 * 2.0 + 12.0, "{height}");
    }

    #[test]
    fn a_radio_is_as_tall_as_its_label_line() {
        let mut height = 0.0;
        crate::test_ui(|ui| {
            height = ui.add(Radio::new(true, "Monthly").xsmall()).rect.height();
        });
        assert!((12.0..20.0).contains(&height), "{height}");
    }
}
