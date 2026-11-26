//! Tooltips: a short description of a control shown while the pointer
//! rests on it, as gpui-kit's `Tooltip`.

use std::time::Duration;

use egui::emath::TSTransform;
use egui::{
    Align, Color32, CornerRadius, Frame, LayerId, Layout, Order, RectAlign, Response, Shadow,
    Stroke, WidgetText, vec2,
};

use crate::{Tokens, theme};

/// How long the pointer rests on a control before its tooltip shows,
/// unless another tooltip showed moments ago (500 ms, as gpui-kit).
pub(crate) const SHOW_DELAY: f32 = 0.5;

/// How soon after one tooltip hides another shows straight away, so
/// moving along a toolbar does not wait again (300 ms, as gpui-kit).
pub(crate) const GRACE_PERIOD: f32 = 0.3;

/// How far a tooltip slides as it appears, in points.
const ENTER_SLIDE: f32 = 4.0;

/// Which side of its control a tooltip prefers. It moves to the opposite
/// side when it does not fit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TooltipPlacement {
    /// Above, centred. The default.
    #[default]
    Top,
    /// Below, centred.
    Bottom,
    /// To the left, centred.
    Left,
    /// To the right, centred.
    Right,
}

impl TooltipPlacement {
    /// The preferred alignment, then the opposite side.
    fn aligns(self) -> &'static [RectAlign] {
        match self {
            Self::Top => &[RectAlign::TOP, RectAlign::BOTTOM],
            Self::Bottom => &[RectAlign::BOTTOM, RectAlign::TOP],
            Self::Left => &[RectAlign::LEFT, RectAlign::RIGHT],
            Self::Right => &[RectAlign::RIGHT, RectAlign::LEFT],
        }
    }
}

/// A tooltip in gpui-kit's popover frame, with an optional keyboard
/// shortcut beside its text. It shows after the pointer has rested on the
/// control for half a second, at once when another tooltip showed in the
/// last 300 ms, and hides on a press until the pointer moves again.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Button, Tooltip, TooltipPlacement};
///
/// let response = ui.add(Button::new("Search"));
/// Tooltip::new("Search the library").shortcut("Ctrl+K").placement(TooltipPlacement::Bottom).show(response);
/// # }
/// ```
#[must_use = "show it with `tooltip.show(response)`"]
pub struct Tooltip {
    text: WidgetText,
    shortcut: Option<String>,
    placement: TooltipPlacement,
    delay: Option<Duration>,
}

impl Tooltip {
    /// A tooltip saying `text`.
    pub fn new(text: impl Into<WidgetText>) -> Self {
        Self {
            text: text.into(),
            shortcut: None,
            placement: TooltipPlacement::Top,
            delay: None,
        }
    }

    /// A keyboard shortcut shown after the text, such as `Ctrl+K`.
    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// Which side of the control it prefers.
    pub fn placement(mut self, placement: TooltipPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// How long the pointer rests before it shows, instead of 500 ms.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = Some(delay);
        self
    }

    /// Shows the tooltip while `response`'s control is hovered, enabled
    /// or not, and returns the response.
    pub fn show(self, response: Response) -> Response {
        let ctx = response.ctx.clone();
        let hover_id = response.id.with("fastframe-tooltip-since");
        let enter_id = response.id.with("fastframe-tooltip-enter");
        let now = ctx.input(|input| input.time);
        let hovered = response.hovered() || (!response.enabled() && response.contains_pointer());
        let since = if hovered {
            let start = ctx.data_mut(|data| *data.get_temp_mut_or_insert_with(hover_id, || now));
            (now - start) as f32
        } else {
            ctx.data_mut(|data| data.remove::<f64>(hover_id));
            0.0
        };
        let open_last_frame = egui::Tooltip::was_tooltip_open_last_frame(&ctx, response.id);
        let since_last_tooltip = egui::Tooltip::seconds_since_last_tooltip(&ctx);
        let timing = ctx.input(|input| Timing {
            hovered,
            hovered_for: since,
            open_last_frame,
            since_last_tooltip,
            pressed_since_moved: input.pointer.time_since_last_click()
                < input.pointer.time_since_last_movement() + 0.1,
            dragging: input.pointer.is_decidedly_dragging(),
        });
        let delay = self.delay.map_or(SHOW_DELAY, |delay| delay.as_secs_f32());
        let show = match decide(&timing, delay) {
            Decision::Show => true,
            Decision::Hide => false,
            Decision::Wait(seconds) => {
                ctx.request_repaint_after_secs(seconds);
                false
            }
        };

        // Slide in when it first appears, not when it takes over from a
        // tooltip that showed a moment ago.
        // Quick, gpui-kit's 150 ms.
        let animation_time = crate::Speed::Quick.seconds_in(&ctx);
        let switching = !open_last_frame && since_last_tooltip < GRACE_PERIOD;
        let progress = if show && !switching {
            ctx.animate_bool_with_time(enter_id, true, animation_time)
        } else {
            ctx.animate_bool_with_time(enter_id, show, 0.0)
        };
        if !show {
            return response;
        }

        let theme = theme(&ctx);
        let mut tooltip = egui::Tooltip::for_widget(&response);
        tooltip.popup = tooltip
            .popup
            .open(true)
            .frame(frame(&theme))
            .align(self.placement.aligns()[0])
            .align_alternatives(self.placement.aligns())
            .gap(12.0);
        let text = self.text;
        let shortcut = self.shortcut;
        tooltip.show(|ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let space = crate::theme::spacing(ui.ctx());
                ui.spacing_mut().item_spacing.x = space.medium;
                ui.style_mut().override_font_id =
                    Some(theme.shape.text_styles.body.font_id(ui.ctx()));
                ui.add(egui::Label::new(text.color(theme.popover_foreground)));
                if let Some(shortcut) = shortcut {
                    ui.label(
                        egui::RichText::new(shortcut)
                            .font(theme.shape.text_styles.caption.font_id(ui.ctx()))
                            .color(theme.muted_foreground),
                    );
                }
            });
        });
        let eased = 1.0 - (1.0 - progress).powi(3);
        let layer = LayerId::new(Order::Tooltip, egui::Tooltip::tooltip_id(response.id, 0));
        ctx.set_transform_layer(
            layer,
            TSTransform::from_translation(vec2(0.0, ENTER_SLIDE * (1.0 - eased))),
        );
        response
    }
}

/// The popover frame: popover fill, a hairline border, the theme's
/// [`tooltip`](crate::Metrics::tooltip) corners and padding (the radius,
/// 8 by 2 points, in gpui-kit's) and a medium shadow.
fn frame(theme: &Tokens) -> Frame {
    let metrics = theme.shape.metrics.tooltip;
    Frame::new()
        .fill(theme.popover)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::from(metrics.radius.resolve(theme, 0.0)))
        .inner_margin(metrics.margin())
        .shadow(theme.popover_shadow(Shadow {
            offset: [0, 4],
            blur: 6,
            spread: 0,
            color: Color32::from_black_alpha(26),
        }))
}

/// What the pointer and the other tooltips were doing.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Timing {
    pub(crate) hovered: bool,
    pub(crate) hovered_for: f32,
    pub(crate) open_last_frame: bool,
    pub(crate) since_last_tooltip: f32,
    pub(crate) pressed_since_moved: bool,
    pub(crate) dragging: bool,
}

/// Whether to show a tooltip now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Decision {
    Show,
    Hide,
    /// Not yet: look again in this many seconds.
    Wait(f32),
}

/// Shows a tooltip once the pointer has rested on its control for `delay`
/// seconds, at once within the grace period of another, and never while
/// a press or drag is under way.
pub(crate) fn decide(timing: &Timing, delay: f32) -> Decision {
    if !timing.hovered || timing.dragging || timing.pressed_since_moved {
        return Decision::Hide;
    }
    if timing.open_last_frame
        || timing.since_last_tooltip < GRACE_PERIOD
        || timing.hovered_for >= delay
    {
        return Decision::Show;
    }
    Decision::Wait(delay - timing.hovered_for)
}

/// Whether `widget`'s tooltip showed in the last frame.
#[cfg(test)]
fn shown(ctx: &egui::Context, widget: egui::Id) -> bool {
    egui::Tooltip::was_tooltip_open_last_frame(ctx, widget)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resting(hovered_for: f32) -> Timing {
        Timing {
            hovered: true,
            hovered_for,
            since_last_tooltip: f32::INFINITY,
            ..Timing::default()
        }
    }

    #[test]
    fn a_tooltip_waits_for_the_delay() {
        assert_eq!(
            decide(&resting(0.2), SHOW_DELAY),
            Decision::Wait(SHOW_DELAY - 0.2)
        );
        assert_eq!(decide(&resting(0.5), SHOW_DELAY), Decision::Show);
        assert_eq!(decide(&resting(0.0), 0.0), Decision::Show);
    }

    #[test]
    fn a_recent_tooltip_lets_the_next_show_at_once() {
        let timing = Timing {
            since_last_tooltip: 0.1,
            ..resting(0.0)
        };
        assert_eq!(decide(&timing, SHOW_DELAY), Decision::Show);
    }

    #[test]
    fn a_press_or_leaving_hides_it() {
        let pressed = Timing {
            pressed_since_moved: true,
            open_last_frame: true,
            ..resting(1.0)
        };
        assert_eq!(decide(&pressed, SHOW_DELAY), Decision::Hide);
        let left = Timing {
            hovered: false,
            ..resting(1.0)
        };
        assert_eq!(decide(&left, SHOW_DELAY), Decision::Hide);
    }

    #[test]
    fn an_unhovered_control_shows_no_tooltip() {
        let ctx = egui::Context::default();
        let mut id = egui::Id::NULL;
        for _ in 0..2 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let response = ui.button("Save");
                id = response.id;
                let _ = Tooltip::new("Saves the file")
                    .delay(Duration::ZERO)
                    .show(response);
            });
            output.textures_delta.clear();
        }
        assert!(!shown(&ctx, id));
    }
}
