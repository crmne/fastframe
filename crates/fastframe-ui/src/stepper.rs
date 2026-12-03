//! Steppers: numbered steps joined by lines, with every step up to the
//! current one filled, as gpui-kit's `Stepper`.

use std::sync::Arc;

use egui::{
    Color32, CornerRadius, Galley, Image, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo,
    WidgetText, pos2, vec2,
};

use crate::alert::icons;
use crate::{Size, Tokens, paint, tokens};

/// The space under each step of a vertical stepper, in points, as
/// gpui-kit's story pads them.
const VERTICAL_STEP_GAP: f32 = 32.0;

/// The gap between an indicator and the line joining it to the next.
const LINE_GAP: f32 = 4.0;

/// A row (or column) of steps, each a round indicator with a label,
/// joined by lines. Steps up to and including the current one fill with
/// the primary colour, as do the lines between them. Clicking a step
/// makes it current.
///
/// The response is marked changed when the current step changes.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, step: &mut usize) {
/// use fastframe_ui::{Stepper, StepperItem};
///
/// ui.add(
///     Stepper::new(step)
///         .item(StepperItem::new("Account"))
///         .item(StepperItem::new("Shipping"))
///         .item(StepperItem::new("Payment")),
/// );
/// # }
/// ```
#[must_use = "add it with `ui.add(stepper)`"]
#[derive(Debug)]
pub struct Stepper<'a> {
    current: &'a mut usize,
    items: Vec<StepperItem<'a>>,
    vertical: bool,
    text_center: bool,
    size: Size,
    disabled: bool,
    checks: bool,
}

/// One step of a [`Stepper`].
#[derive(Debug)]
#[must_use = "add it to a stepper with `.item(item)`"]
pub struct StepperItem<'a> {
    label: WidgetText,
    description: Option<WidgetText>,
    icon: Option<Image<'a>>,
    disabled: bool,
    loading: bool,
    failed: bool,
}

impl<'a> StepperItem<'a> {
    /// A step labelled `label`.
    pub fn new(label: impl Into<WidgetText>) -> Self {
        Self {
            label: label.into(),
            description: None,
            icon: None,
            disabled: false,
            loading: false,
            failed: false,
        }
    }

    /// A line of description under the label.
    pub fn description(mut self, description: impl Into<WidgetText>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// An icon in the indicator instead of the step's number.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Stops this step from being clicked.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows a spinner in the indicator while the step is under way.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Marks the step as failed: a cross on the danger colour.
    pub fn failed(mut self, failed: bool) -> Self {
        self.failed = failed;
        self
    }
}

impl<'a> Stepper<'a> {
    /// A stepper whose current step, from 0, is `current`.
    pub fn new(current: &'a mut usize) -> Self {
        Self {
            current,
            items: Vec::new(),
            vertical: false,
            text_center: false,
            size: Size::Medium,
            disabled: false,
            checks: false,
        }
    }

    /// Adds a step.
    pub fn item(mut self, item: StepperItem<'a>) -> Self {
        self.items.push(item);
        self
    }

    /// Adds several steps.
    pub fn items(mut self, items: impl IntoIterator<Item = StepperItem<'a>>) -> Self {
        self.items.extend(items);
        self
    }

    /// Stacks the steps top to bottom, labels beside their indicators,
    /// when `vertical`.
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    /// Centres each label under its indicator, the steps sharing the
    /// width evenly. Horizontal steppers only.
    pub fn text_center(mut self, center: bool) -> Self {
        self.text_center = center;
        self
    }

    /// The size: the indicator is 8, 18, 24 or 32 points across, and an
    /// extra small one shows no number.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Stops every step from being clicked.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows a tick instead of the number in steps before the current one.
    pub fn completed_checks(mut self, checks: bool) -> Self {
        self.checks = checks;
        self
    }
}

/// Where a step stands relative to the current one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StepState {
    /// Before the current step: filled, and the line after it too.
    Completed,
    /// The current step: filled.
    Current,
    /// After the current step: unfilled, and hovers when clickable.
    Upcoming,
}

pub(crate) fn step_state(step: usize, current: usize) -> StepState {
    match step.cmp(&current) {
        std::cmp::Ordering::Less => StepState::Completed,
        std::cmp::Ordering::Equal => StepState::Current,
        std::cmp::Ordering::Greater => StepState::Upcoming,
    }
}

/// The indicator's diameter at each size.
pub(crate) fn indicator_size(size: Size) -> f32 {
    match size {
        Size::XSmall => 8.0,
        Size::Small => 18.0,
        Size::Medium => 24.0,
        Size::Large => 32.0,
    }
}

/// The thickness of the joining lines at each size.
fn line_width(size: Size) -> f32 {
    match size {
        Size::XSmall => 1.5,
        Size::Large => 3.0,
        Size::Small | Size::Medium => 2.0,
    }
}

/// The text size of the labels and numbers: one size down from the
/// stepper's, as gpui-kit's `input_text_size(size.smaller())`.
fn text_size(size: Size) -> f32 {
    match size {
        Size::XSmall | Size::Small => 12.0,
        Size::Medium | Size::Large => 14.0,
    }
}

/// An indicator's fill and number colour.
pub(crate) fn indicator_colors(
    theme: &Tokens,
    state: StepState,
    hovered: bool,
    pressed: bool,
    failed: bool,
) -> (Color32, Color32) {
    if failed {
        return (theme.danger.background, theme.danger.foreground);
    }
    match state {
        StepState::Completed | StepState::Current => {
            (theme.primary.background, theme.primary.foreground)
        }
        StepState::Upcoming => {
            let fill = if pressed {
                theme.secondary.active
            } else if hovered {
                theme.secondary.hover
            } else {
                theme.secondary.background
            };
            (fill, theme.secondary.foreground)
        }
    }
}

/// A step laid out: its texts and the size of its label block.
struct Step<'a> {
    icon: Option<Image<'a>>,
    disabled: bool,
    loading: bool,
    failed: bool,
    label: Arc<Galley>,
    description: Option<Arc<Galley>>,
    text: Vec2,
}

impl egui::Widget for Stepper<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        let count = self.items.len();
        let current = *self.current;
        let icon = indicator_size(self.size);
        let font = egui::FontId::proportional(text_size(self.size));
        let width = ui.available_width();
        let vertical = self.vertical;
        let center = self.text_center && !vertical;
        let enabled = ui.is_enabled() && !self.disabled;
        let wrap = Some(egui::TextWrapMode::Wrap);

        // How wide each step's text may be.
        let text_room = if vertical {
            (width - icon - 8.0).max(1.0)
        } else if count > 0 {
            (width / count as f32).max(1.0)
        } else {
            width
        };
        let steps: Vec<Step<'_>> = self
            .items
            .into_iter()
            .map(|item| {
                let label =
                    crate::bidi::reorder(item.label.into_galley(ui, wrap, text_room, font.clone()));
                let description = item.description.map(|text| {
                    crate::bidi::reorder(text.into_galley(ui, wrap, text_room, font.clone()))
                });
                let text = vec2(
                    label
                        .size()
                        .x
                        .max(description.as_ref().map_or(0.0, |d| d.size().x)),
                    label.size().y + description.as_ref().map_or(0.0, |d| d.size().y),
                );
                Step {
                    icon: item.icon,
                    disabled: item.disabled,
                    loading: item.loading,
                    failed: item.failed,
                    label,
                    description,
                    text,
                }
            })
            .collect();

        // The slots each step takes, and the rect of its trigger.
        let mut slots = Vec::with_capacity(count);
        let total = if vertical {
            let mut y = 0.0;
            for (index, step) in steps.iter().enumerate() {
                let height = icon.max(step.text.y);
                let gap = if index + 1 < count {
                    VERTICAL_STEP_GAP
                } else {
                    0.0
                };
                slots.push(Rect::from_min_size(pos2(0.0, y), vec2(width, height + gap)));
                y += height + gap;
            }
            vec2(width, y)
        } else {
            let height = steps
                .iter()
                .map(|step| icon + 4.0 + step.text.y)
                .fold(icon, f32::max);
            let widths = horizontal_widths(
                width,
                &steps
                    .iter()
                    .map(|step| step.text.x.max(icon))
                    .collect::<Vec<_>>(),
                center,
            );
            let mut x = 0.0;
            for item_width in widths {
                slots.push(Rect::from_min_size(pos2(x, 0.0), vec2(item_width, height)));
                x += item_width;
            }
            vec2(if center || count > 1 { width } else { x }, height)
        };
        let (rect, mut response) = ui.allocate_exact_size(total.ceil(), Sense::hover());
        response.widget_info(|| WidgetInfo::new(Role::List));
        let origin = rect.min.to_vec2();
        let mut clicked = None;

        for (index, (step, slot)) in steps.into_iter().zip(&slots).enumerate() {
            let slot = slot.translate(origin);
            let state = step_state(index, current);
            let trigger_width = if vertical {
                icon + 8.0 + step.text.x
            } else {
                step.text.x.max(icon)
            };
            let trigger_height = if vertical {
                icon.max(step.text.y)
            } else {
                icon + 4.0 + step.text.y
            };
            let trigger_left = if center {
                slot.center().x - trigger_width / 2.0
            } else {
                slot.left()
            };
            let trigger = Rect::from_min_size(
                pos2(trigger_left, slot.top()),
                vec2(trigger_width, trigger_height),
            );
            let indicator = if vertical || !center {
                Rect::from_min_size(slot.min, Vec2::splat(icon))
            } else {
                Rect::from_min_size(
                    pos2(slot.center().x - icon / 2.0, slot.top()),
                    Vec2::splat(icon),
                )
            };

            let step_enabled = enabled && !step.disabled;
            let sense = if step_enabled {
                Sense::click()
            } else {
                Sense::hover()
            };
            let trigger_response = ui.interact(trigger, response.id.with(index), sense);
            let label_text = step.label.text().to_owned();
            trigger_response.widget_info(|| {
                let mut info = WidgetInfo::labeled(
                    Role::Button,
                    step_enabled,
                    format!("Step {}: {label_text}", index + 1),
                );
                info.selected = Some(state == StepState::Current);
                info
            });
            if trigger_response.clicked() {
                clicked = Some(index);
            }

            // The line to the next step.
            if index + 1 < count {
                let thickness = line_width(self.size);
                let color = if state == StepState::Completed {
                    theme.primary.background
                } else {
                    theme.border
                };
                let line = if vertical {
                    Rect::from_min_max(
                        pos2(slot.left() + icon / 2.0, slot.top() + icon + LINE_GAP),
                        pos2(
                            slot.left() + icon / 2.0 + thickness,
                            slot.bottom() - LINE_GAP,
                        ),
                    )
                } else if center {
                    let next_center = slot.right() + slots[index + 1].width() / 2.0;
                    Rect::from_min_max(
                        pos2(
                            slot.center().x + icon / 2.0 + LINE_GAP,
                            slot.top() + icon / 2.0,
                        ),
                        pos2(
                            next_center - icon / 2.0 - LINE_GAP,
                            slot.top() + icon / 2.0 + thickness,
                        ),
                    )
                } else {
                    Rect::from_min_max(
                        pos2(slot.left() + icon + LINE_GAP, slot.top() + icon / 2.0),
                        pos2(slot.right() - LINE_GAP, slot.top() + icon / 2.0 + thickness),
                    )
                };
                if line.is_positive() {
                    ui.painter().rect_filled(line, CornerRadius::ZERO, color);
                }
            }

            let interactive = step_enabled && state == StepState::Upcoming;
            let (fill, ink) = indicator_colors(
                &theme,
                state,
                interactive && trigger_response.hovered(),
                interactive && trigger_response.is_pointer_button_down_on(),
                step.failed,
            );
            let painter = ui.painter();
            painter.circle_filled(indicator.center(), icon / 2.0, fill);
            if crate::keyboard_focused(&trigger_response) {
                paint::focus_ring(painter, indicator, icon / 2.0, &theme);
            }
            let glyph = indicator.shrink(icon * 0.2);
            if self.size == Size::XSmall {
                // Too small for a number.
            } else if step.loading {
                paint::spinner(ui, painter, glyph, ink);
            } else if step.failed {
                icons::x(painter, glyph, ink);
            } else if self.checks && state == StepState::Completed {
                icons::check(painter, glyph, ink);
            } else if let Some(image) = step.icon {
                let side = (icon * 0.6).round();
                image.tint(ink).paint_at(
                    ui,
                    Rect::from_center_size(indicator.center(), Vec2::splat(side)),
                );
            } else {
                let number = painter.layout_no_wrap((index + 1).to_string(), font.clone(), ink);
                let position = paint::centred_text_pos(ui.ctx(), indicator, &number);
                painter.galley(position, number, ink);
            }

            let text_color = theme.foreground;
            let (mut text_pos, align_center) = if vertical {
                (pos2(indicator.right() + 8.0, slot.top()), false)
            } else {
                (pos2(trigger.left(), indicator.bottom() + 4.0), center)
            };
            let place = |galley: &Arc<Galley>, pos: egui::Pos2| {
                if align_center {
                    pos2(slot.center().x - galley.size().x / 2.0, pos.y)
                } else {
                    pos
                }
            };
            let label_height = step.label.size().y;
            painter.galley_with_override_text_color(
                place(&step.label, text_pos),
                step.label,
                text_color,
            );
            text_pos.y += label_height;
            if let Some(description) = step.description {
                painter.galley_with_override_text_color(
                    place(&description, text_pos),
                    description,
                    text_color,
                );
            }
            if step_enabled {
                trigger_response.on_hover_cursor(egui::CursorIcon::PointingHand);
            }
        }

        if let Some(step) = clicked
            && step != current
        {
            *self.current = step;
            response.mark_changed();
        }
        response
    }
}

/// The widths of a horizontal stepper's steps: every step but the last
/// shares the room the last leaves, as gpui-kit's `flex_1`; with centred
/// text they all share the width evenly.
pub(crate) fn horizontal_widths(width: f32, content: &[f32], center: bool) -> Vec<f32> {
    let count = content.len();
    if count == 0 {
        return Vec::new();
    }
    if center {
        return vec![width / count as f32; count];
    }
    if count == 1 {
        return content.to_vec();
    }
    let last = content[count - 1];
    let share = ((width - last) / (count - 1) as f32).max(0.0);
    let mut widths = vec![share; count - 1];
    widths.push(last);
    widths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_before_the_current_one_are_completed() {
        assert_eq!(step_state(0, 2), StepState::Completed);
        assert_eq!(step_state(2, 2), StepState::Current);
        assert_eq!(step_state(3, 2), StepState::Upcoming);
    }

    #[test]
    fn filled_steps_use_the_primary_colour() {
        let theme = Tokens::light();
        for state in [StepState::Completed, StepState::Current] {
            assert_eq!(
                indicator_colors(&theme, state, false, false, false).0,
                theme.primary.background
            );
        }
        let upcoming = indicator_colors(&theme, StepState::Upcoming, false, false, false);
        assert_eq!(
            upcoming,
            (theme.secondary.background, theme.secondary.foreground)
        );
        assert_eq!(
            indicator_colors(&theme, StepState::Upcoming, true, false, false).0,
            theme.secondary.hover
        );
        assert_eq!(
            indicator_colors(&theme, StepState::Current, false, false, true).0,
            theme.danger.background
        );
    }

    #[test]
    fn steps_share_the_room_the_last_leaves() {
        assert_eq!(
            horizontal_widths(300.0, &[40.0, 40.0, 60.0], false),
            vec![120.0, 120.0, 60.0]
        );
        assert_eq!(
            horizontal_widths(300.0, &[40.0, 40.0, 60.0], true),
            vec![100.0, 100.0, 100.0]
        );
        assert_eq!(horizontal_widths(300.0, &[40.0], false), vec![40.0]);
        assert!(horizontal_widths(300.0, &[], false).is_empty());
    }

    #[test]
    fn indicators_follow_the_size() {
        assert_eq!(indicator_size(Size::XSmall), 8.0);
        assert_eq!(indicator_size(Size::Medium), 24.0);
        assert_eq!(indicator_size(Size::Large), 32.0);
    }

    #[test]
    fn a_horizontal_stepper_spans_the_width() {
        let mut rect = Rect::NOTHING;
        crate::test_ui(|ui| {
            ui.set_width(400.0);
            let mut step = 1;
            rect = ui
                .add(
                    Stepper::new(&mut step)
                        .item(StepperItem::new("One"))
                        .item(StepperItem::new("Two"))
                        .item(StepperItem::new("Three")),
                )
                .rect;
        });
        assert_eq!(rect.width(), 400.0);
        assert!(rect.height() > 24.0);
    }

    #[test]
    fn a_vertical_stepper_leaves_room_between_steps() {
        let mut height = 0.0;
        crate::test_ui(|ui| {
            let mut step = 0;
            height = ui
                .add(
                    Stepper::new(&mut step)
                        .vertical(true)
                        .item(StepperItem::new("One"))
                        .item(StepperItem::new("Two")),
                )
                .rect
                .height();
        });
        assert_eq!(height, 24.0 * 2.0 + VERTICAL_STEP_GAP);
    }
}
