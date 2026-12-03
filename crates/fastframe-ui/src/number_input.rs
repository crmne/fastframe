//! A number field with step buttons, in the shadcn look.

use std::borrow::Cow;

use egui::emath::Numeric;
use egui::{
    Align, CornerRadius, Key, Layout, Rect, Response, Role, Sense, Shape, Ui, UiBuilder, Vec2,
    WidgetInfo, pos2, vec2,
};

use crate::button::Rounded;
use crate::color::with_opacity;
use crate::input::{
    Input, InputKind, InputState, InputStyle, field_radius, glyphs, input_height, input_styles,
    paint_frame, resolve_style,
};
use crate::keys::consume_plain_key;
use crate::{Size, environment, tokens};

/// Which way a step moves a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StepAction {
    Increment,
    Decrement,
}

/// How many digits follow the decimal point in `value`.
fn fraction_digits(value: &str) -> usize {
    value.split('.').nth(1).map_or(0, |fraction| fraction.len())
}

/// gpui-kit's `step_value`: `value` moved one `step` up or down and kept
/// within `min` and `max`, with as many decimals as the value, the step or
/// the bound it stopped at. An empty or unreadable value steps from zero.
/// `None` when the step would not move the value, at a bound.
pub(crate) fn step_value(
    value: &str,
    action: StepAction,
    step: f64,
    min: Option<f64>,
    max: Option<f64>,
) -> Option<String> {
    let current = value.trim().parse::<f64>().ok();
    let mut new_value = match action {
        StepAction::Increment => current.unwrap_or(0.0) + step,
        StepAction::Decrement => current.unwrap_or(0.0) - step,
    };
    let mut digits = fraction_digits(value).max(fraction_digits(&step.to_string()));
    if let Some(min) = min
        && new_value < min
    {
        new_value = min;
        digits = digits.max(fraction_digits(&min.to_string()));
    }
    if let Some(max) = max
        && new_value > max
    {
        new_value = max;
        digits = digits.max(fraction_digits(&max.to_string()));
    }
    if let Some(current) = current {
        let moved = match action {
            StepAction::Increment => new_value > current,
            StepAction::Decrement => new_value < current,
        };
        if !moved {
            return None;
        }
    }
    Some(format!("{new_value:.digits$}"))
}

/// `value` as the field shows it: at least as many decimals as `step`, and
/// up to six of its own, without trailing zeros past the step's.
pub(crate) fn format_number(value: f64, step: f64) -> String {
    let digits = fraction_digits(&step.to_string());
    let own = fraction_digits(&value.to_string()).min(6);
    let mut text = format!("{value:.*}", digits.max(own));
    if text.contains('.') {
        while text.ends_with('0') && fraction_digits(&text) > digits {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    text
}

/// `value` kept within `min` and `max`.
fn clamp(value: f64, min: Option<f64>, max: Option<f64>) -> f64 {
    let value = min.map_or(value, |min| value.max(min));
    max.map_or(value, |max| value.min(max))
}

/// What a key pressed in the field does: Up steps up, Down steps down.
pub(crate) fn key_action(key: Key) -> Option<StepAction> {
    match key {
        Key::ArrowUp => Some(StepAction::Increment),
        Key::ArrowDown => Some(StepAction::Decrement),
        _ => None,
    }
}

type GetSet<'a> = Box<dyn FnMut(Option<f64>) -> f64 + 'a>;

/// A number field with a minus button before it and a plus button after
/// it: gpui-kit's `NumberInput`. Up and Down step the value from the
/// keyboard; typing a number sets it, kept within the range when the field
/// loses focus. Unlike egui's `DragValue`, dragging does nothing.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, quantity: &mut u32, tempo: &mut f64) {
/// use fastframe_ui::NumberInput;
///
/// ui.add(NumberInput::new(quantity).range(0.0..=99.0));
/// ui.add(NumberInput::new(tempo).range(20.0..=300.0).step(0.5).end_text("BPM"));
/// # }
/// ```
#[must_use = "add it with `ui.add(number_input)`"]
pub struct NumberInput<'a> {
    get_set: GetSet<'a>,
    integral: bool,
    min: Option<f64>,
    max: Option<f64>,
    step: f64,
    size: Option<Size>,
    style: Option<&'a (dyn InputStyle + 'static)>,
    placeholder: egui::WidgetText,
    label: Option<Cow<'a, str>>,
    id_salt: Option<egui::IdSalt>,
    disabled: bool,
    stepper: bool,
    focus_ring: bool,
    width: Option<f32>,
    prefix: Option<egui::WidgetText>,
    suffix: Option<egui::WidgetText>,
}

impl<'a> std::fmt::Debug for NumberInput<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NumberInput").finish_non_exhaustive()
    }
}

impl<'a> NumberInput<'a> {
    /// A field editing `value`, any of Rust's number types. Integers step
    /// by one and show no decimals.
    pub fn new<N: Numeric>(value: &'a mut N) -> Self {
        let (min, max) = if N::INTEGRAL {
            (Some(N::MIN.to_f64()), Some(N::MAX.to_f64()))
        } else {
            (None, None)
        };
        Self {
            get_set: Box::new(move |set| {
                if let Some(set) = set {
                    *value = N::from_f64(set);
                }
                value.to_f64()
            }),
            integral: N::INTEGRAL,
            min,
            max,
            step: 1.0,
            size: None,
            style: None,
            placeholder: egui::WidgetText::default(),
            label: None,
            id_salt: None,
            disabled: false,
            stepper: true,
            focus_ring: true,
            width: None,
            prefix: None,
            suffix: None,
        }
    }

    /// Keeps the value within `range`.
    pub fn range(mut self, range: std::ops::RangeInclusive<f64>) -> Self {
        self.min = Some(*range.start());
        self.max = Some(*range.end());
        self
    }

    /// How far a button or an arrow key moves the value. One by default.
    pub fn step(mut self, step: f64) -> Self {
        if step.is_finite() && step > 0.0 {
            self.step = if self.integral {
                step.round().max(1.0)
            } else {
                step
            };
        }
        self
    }

    /// The size, instead of the one set around it with
    /// [`UiExt::control_size`](crate::UiExt::control_size).
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// Shorthand for [`Size::Small`].
    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    /// The muted hint shown while the field is empty.
    pub fn placeholder(mut self, placeholder: impl Into<egui::WidgetText>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The name screen readers announce for the field.
    pub fn accessibility_label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Names the field's state.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }

    /// Greys the field out and ignores input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// With `false`, shows no step buttons; the arrow keys still step.
    pub fn stepper(mut self, stepper: bool) -> Self {
        self.stepper = stepper;
        self
    }

    /// Draws its frame with `style` instead of the style set around it,
    /// such as [`input_styles::Plain`] for no box.
    pub fn style(mut self, style: &'a (dyn InputStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// With `false`, draws no ring when the field has focus.
    pub fn focus_ring(mut self, focus_ring: bool) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// This wide, in points. Without it the field fills the width
    /// available.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Muted text before the number, such as a currency sign.
    pub fn start_text(mut self, text: impl Into<egui::WidgetText>) -> Self {
        self.prefix = Some(text.into());
        self
    }

    /// Muted text after the number, such as a unit.
    pub fn end_text(mut self, text: impl Into<egui::WidgetText>) -> Self {
        self.suffix = Some(text.into());
        self
    }

    fn set(&mut self, value: f64) -> bool {
        let old = (self.get_set)(None);
        let value = if self.integral { value.round() } else { value };
        let new = (self.get_set)(Some(value));
        new != old
    }
}

impl egui::Widget for NumberInput<'_> {
    fn ui(mut self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        let size = self
            .size
            .or_else(|| environment::control_size(ui.ctx()))
            .unwrap_or_default();
        let mut shared = None;
        let style = resolve_style(self.style, &mut shared, ui.ctx());
        let inset = style.inset();
        let enabled = ui.is_enabled() && !self.disabled;
        let height = input_height(ui.ctx(), size);
        let button_width = match size {
            Size::XSmall | Size::Small => 24.0,
            Size::Medium | Size::Large => 32.0,
        };
        let width = self
            .width
            .unwrap_or_else(|| ui.available_width())
            .max(height + 2.0 * button_width);
        let (rect, outer) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let id = self
            .id_salt
            .map_or(outer.id, |salt| ui.make_persistent_id(salt));
        let field_id = id.with("field");
        let edit_id = field_id.with("edit");
        let buffer_key = id.with("buffer");
        let background = ui.painter().add(Shape::Noop);

        let value = (self.get_set)(None);
        let focused_before = enabled && ui.memory(|memory| memory.has_focus(edit_id));
        let mut buffer = if focused_before {
            ui.data(|data| data.get_temp::<String>(buffer_key))
                .unwrap_or_else(|| format_number(value, self.step))
        } else {
            format_number(value, self.step)
        };
        let mut changed = false;
        let mut step = |this: &mut Self, buffer: &mut String, action: StepAction| {
            if let Some(text) = step_value(buffer, action, this.step, this.min, this.max) {
                *buffer = text;
                if let Ok(value) = buffer.parse::<f64>() {
                    changed |= this.set(value);
                }
            }
        };

        if focused_before {
            for key in [Key::ArrowUp, Key::ArrowDown] {
                if ui.input_mut(|input| consume_plain_key(input, key))
                    && let Some(action) = key_action(key)
                {
                    step(&mut self, &mut buffer, action);
                }
            }
        }

        let radius = field_radius(&theme, Rounded::Medium, height);
        let button_radius = (radius - inset).max(0.0);
        let mut field_rect = rect;
        if self.stepper {
            let can = |action| step_value(&buffer, action, self.step, self.min, self.max).is_some();
            let can_decrement = can(StepAction::Decrement);
            let can_increment = can(StepAction::Increment);
            let decrement = Rect::from_min_size(rect.min, vec2(button_width, height));
            let increment = Rect::from_min_size(
                pos2(rect.right() - button_width, rect.top()),
                vec2(button_width, height),
            );
            field_rect = Rect::from_min_max(
                pos2(decrement.right(), rect.top()),
                pos2(increment.left(), rect.bottom()),
            );
            for (button, action, label, glyph, corners) in [
                (
                    decrement,
                    StepAction::Decrement,
                    "Decrement",
                    glyphs::minus as crate::button::GlyphFn,
                    CornerRadius {
                        nw: button_radius as u8,
                        sw: button_radius as u8,
                        ne: 0,
                        se: 0,
                    },
                ),
                (
                    increment,
                    StepAction::Increment,
                    "Increment",
                    glyphs::plus,
                    CornerRadius {
                        nw: 0,
                        sw: 0,
                        ne: button_radius as u8,
                        se: button_radius as u8,
                    },
                ),
            ] {
                let active = enabled
                    && match action {
                        StepAction::Decrement => can_decrement,
                        StepAction::Increment => can_increment,
                    };
                let response = ui.interact(
                    button,
                    id.with(label),
                    if active { Sense::CLICK } else { Sense::hover() },
                );
                response.widget_info(|| WidgetInfo::labeled(Role::Button, active, label));
                let fill = if !active {
                    None
                } else if response.is_pointer_button_down_on() {
                    Some(with_opacity(theme.input, 0.6))
                } else if response.hovered() {
                    Some(with_opacity(theme.input, 0.4))
                } else {
                    None
                };
                if let Some(fill) = fill {
                    ui.painter()
                        .rect_filled(button.shrink(inset), corners, fill);
                }
                let color = if active {
                    theme.secondary.foreground
                } else {
                    with_opacity(theme.muted_foreground, 0.5)
                };
                let icon = Rect::from_center_size(
                    button.center(),
                    Vec2::splat(theme.shape.controls.icon_sizes[size]),
                );
                glyph(ui.painter(), icon, color);
                if response.clicked() {
                    step(&mut self, &mut buffer, action);
                    ui.memory_mut(|memory| memory.request_focus(edit_id));
                }
            }
        }

        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(id.with("text"))
                .max_rect(field_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        let mut input = Input::new(&mut buffer)
            .id(field_id)
            .style(&input_styles::Plain)
            .size(size)
            .align(Align::Center)
            .width(field_rect.width())
            .placeholder(self.placeholder.clone())
            .disabled(!enabled);
        if let Some(prefix) = self.prefix.take() {
            input = input.start_text(prefix);
        }
        if let Some(suffix) = self.suffix.take() {
            input = input.end_text(suffix);
        }
        if let Some(label) = self.label.clone() {
            input = input.accessibility_label(label);
        }
        let mut response = input.show(&mut child).response;
        if response.changed()
            && let Ok(typed) = buffer.trim().parse::<f64>()
        {
            changed |= self.set(typed);
        }
        let focused = enabled && response.has_focus();
        if focused {
            ui.data_mut(|data| data.insert_temp(buffer_key, buffer.clone()));
        } else {
            ui.data_mut(|data| data.remove::<String>(buffer_key));
        }
        if response.lost_focus() {
            let current = (self.get_set)(None);
            changed |= self.set(clamp(current, self.min, self.max));
        }

        let value = (self.get_set)(None);
        let (min, max, step) = (self.min, self.max, self.step);
        ui.ctx().accesskit_node_builder(edit_id, |node| {
            node.set_role(egui::accesskit::Role::SpinButton);
            node.set_numeric_value(value);
            node.set_numeric_value_step(step);
            if let Some(min) = min {
                node.set_min_numeric_value(min);
            }
            if let Some(max) = max {
                node.set_max_numeric_value(max);
            }
        });

        let state = InputState {
            hovered: enabled && ui.rect_contains_pointer(rect),
            focused,
            enabled,
            invalid: false,
        };
        paint_frame(
            ui,
            style,
            background,
            rect,
            InputKind::Number,
            size,
            state,
            radius,
            self.focus_ring,
        );
        if changed {
            response.mark_changed();
        }
        response.with_new_rect(rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some(value: &str) -> Option<String> {
        Some(value.to_owned())
    }

    #[test]
    fn steps_like_gpui_kit() {
        use StepAction::{Decrement, Increment};
        assert_eq!(step_value("", Increment, 1.0, None, None), some("1"));
        assert_eq!(step_value("", Decrement, 1.0, None, None), some("-1"));
        assert_eq!(step_value("-", Increment, 1.0, None, None), some("1"));
        assert_eq!(step_value("1", Increment, 1.0, None, None), some("2"));
        assert_eq!(step_value("-2", Increment, 1.0, None, None), some("-1"));
        assert_eq!(step_value("0.1", Increment, 0.2, None, None), some("0.3"));
        assert_eq!(step_value("0.3", Decrement, 0.1, None, None), some("0.2"));
        assert_eq!(step_value("1.25", Increment, 1.0, None, None), some("2.25"));
        assert_eq!(step_value("", Increment, 1.0, Some(10.0), None), some("10"));
        assert_eq!(step_value("", Decrement, 1.0, Some(10.0), None), some("10"));
        assert_eq!(
            step_value("99.5", Increment, 1.0, None, Some(100.0)),
            some("100.0")
        );
        assert_eq!(
            step_value("1000", Decrement, 1.0, None, Some(100.0)),
            some("100")
        );
        assert_eq!(
            step_value("1", Decrement, 1.0, Some(0.25), None),
            some("0.25")
        );
        assert_eq!(step_value("10", Decrement, 1.0, Some(10.0), None), None);
        assert_eq!(step_value("100", Increment, 1.0, None, Some(100.0)), None);
        assert_eq!(step_value("5", Decrement, 1.0, Some(10.0), None), None);
        assert_eq!(step_value("1000", Increment, 1.0, None, Some(100.0)), None);
    }

    #[test]
    fn numbers_show_the_steps_decimals_and_their_own() {
        assert_eq!(format_number(3.0, 1.0), "3");
        assert_eq!(format_number(3.0, 0.5), "3.0");
        assert_eq!(format_number(1.25, 1.0), "1.25");
        assert_eq!(format_number(0.1 + 0.2, 0.1), "0.3");
        assert_eq!(format_number(-2.5, 0.25), "-2.50");
    }

    #[test]
    fn the_arrow_keys_step() {
        assert_eq!(key_action(Key::ArrowUp), Some(StepAction::Increment));
        assert_eq!(key_action(Key::ArrowDown), Some(StepAction::Decrement));
        assert_eq!(key_action(Key::ArrowLeft), None);
    }

    #[test]
    fn typed_values_are_kept_in_range() {
        assert_eq!(clamp(120.0, Some(0.0), Some(100.0)), 100.0);
        assert_eq!(clamp(-5.0, Some(0.0), None), 0.0);
        assert_eq!(clamp(50.0, None, None), 50.0);
    }

    #[test]
    fn an_integer_field_rounds_what_it_sets() {
        let mut value = 3_u32;
        let mut input = NumberInput::new(&mut value);
        assert!(input.set(4.6));
        drop(input);
        assert_eq!(value, 5);
    }

    #[test]
    fn a_number_input_is_as_tall_as_a_field() {
        let mut height = 0.0;
        crate::test_ui(|ui| {
            let mut value = 1.0_f64;
            height = ui
                .add(NumberInput::new(&mut value).width(160.0))
                .rect
                .height();
        });
        assert_eq!(height, 36.0);
    }

    #[test]
    fn only_plain_arrows_step_a_focused_field() {
        let ctx = egui::Context::default();
        let mut value = 5.0_f64;
        let run = |events: Vec<egui::Event>, value: &mut f64| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            crate::input::test_frame(&ctx, input, |ui| {
                ui.add(NumberInput::new(value).id_salt("strict").width(160.0));
                let edit = ui
                    .make_persistent_id(egui::IdSalt::new("strict"))
                    .with("field")
                    .with("edit");
                if !ui.memory(|memory| memory.has_focus(edit)) {
                    ui.memory_mut(|memory| memory.request_focus(edit));
                }
            });
        };
        let press = crate::keys::press;
        run(vec![], &mut value);
        run(vec![], &mut value);
        run(
            vec![press(Key::ArrowUp, egui::Modifiers::SHIFT)],
            &mut value,
        );
        run(vec![press(Key::ArrowUp, egui::Modifiers::ALT)], &mut value);
        assert_eq!(value, 5.0);
        run(vec![press(Key::ArrowUp, egui::Modifiers::NONE)], &mut value);
        assert_eq!(value, 6.0);
    }
}
