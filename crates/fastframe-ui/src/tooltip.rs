//! Tooltips: a short description of a control shown while the pointer
//! rests on it, as gpui-kit's `Tooltip`.

use std::time::Duration;

use egui::emath::TSTransform;
use egui::{
    Align, Color32, CornerRadius, Frame, LayerId, Layout, Order, RectAlign, Response, Shadow,
    Stroke, Ui, WidgetText, vec2,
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
#[derive(Debug)]
pub struct Tooltip {
    text: WidgetText,
    shortcut: Option<String>,
    placement: TooltipPlacement,
    delay: Option<Duration>,
    width: Option<f32>,
}

impl Tooltip {
    /// A tooltip saying `text`.
    pub fn new(text: impl Into<WidgetText>) -> Self {
        Self {
            text: text.into(),
            shortcut: None,
            placement: TooltipPlacement::Top,
            delay: None,
            width: None,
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

    /// The widest it grows, in points, before its text wraps onto more
    /// lines (or the width custom content lays out in). Without it, the
    /// text stays on one line up to egui's `tooltip_width`.
    pub fn width(mut self, points: f32) -> Self {
        self.width = Some(points.max(1.0));
        self
    }

    /// Shows the tooltip while `response`'s control is hovered, enabled
    /// or not, and returns the response.
    pub fn show(self, response: Response) -> Response {
        self.show_content(response, None::<fn(&mut Ui)>)
    }

    /// Shows what `add` lays out in the tooltip's frame instead of its
    /// text and shortcut, for more than a line of text: the whole of a
    /// message cut short in a list, say. The text names the tooltip for
    /// screen readers. It shows and hides as [`show`](Self::show) does,
    /// and `add` runs only while it shows.
    ///
    /// ```
    /// # fn ui(ui: &mut egui::Ui, preview: egui::Response, message: &str) {
    /// use fastframe_ui::Tooltip;
    ///
    /// Tooltip::new("Last message").width(360.0).show_with_body(preview, |ui| {
    ///     // Through the bidi hook, as the tooltip's own text is.
    ///     let wrap = egui::TextWrapMode::Wrap;
    ///     let message = fastframe_ui::bidi::label_text(ui, message, wrap);
    ///     ui.add(egui::Label::new(message).wrap());
    /// });
    /// # }
    /// ```
    pub fn show_with_body(self, response: Response, add: impl FnOnce(&mut Ui)) -> Response {
        self.show_content(response, Some(add))
    }

    fn show_content(self, response: Response, add: Option<impl FnOnce(&mut Ui)>) -> Response {
        let ctx = response.ctx.clone();
        let hover_id = response.id.with("fastframe-tooltip-since");
        let enter_id = response.id.with("fastframe-tooltip-enter");
        let hovered = response.hovered() || (!response.enabled() && response.contains_pointer());
        if !hovered {
            // Hidden, as `decide` says of anything not hovered, and ready
            // to slide in again: the rest of the reading is not needed.
            ctx.data_mut(|data| data.remove::<f64>(hover_id));
            ctx.animate_bool_with_time(enter_id, false, 0.0);
            return response;
        }
        let now = ctx.input(|input| input.time);
        let start = ctx.data_mut(|data| *data.get_temp_mut_or_insert_with(hover_id, || now));
        let since = (now - start) as f32;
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
        if let Some(width) = self.width {
            tooltip.popup = tooltip.popup.width(width);
        }
        let text = self.text;
        let shortcut = self.shortcut;
        let width = self.width;
        let Some(add) = add else {
            tooltip.show(|ui| {
                if let Some(width) = width {
                    ui.set_max_width(width);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let space = crate::theme::spacing(ui.ctx());
                    ui.spacing_mut().item_spacing.x = space.medium;
                    ui.style_mut().override_font_id =
                        Some(theme.shape.text_styles.body.font_id(ui.ctx()));
                    let wrap = if width.is_some() {
                        egui::TextWrapMode::Wrap
                    } else {
                        egui::TextWrapMode::Extend
                    };
                    let label = egui::Label::new(crate::bidi::label_text(
                        ui,
                        text.color(theme.popover_foreground),
                        wrap,
                    ));
                    ui.add(if width.is_some() { label.wrap() } else { label });
                    if let Some(shortcut) = shortcut {
                        ui.label(crate::bidi::label_text(
                            ui,
                            egui::RichText::new(shortcut)
                                .font(theme.shape.text_styles.caption.font_id(ui.ctx()))
                                .color(theme.muted_foreground),
                            egui::TextWrapMode::Extend,
                        ));
                    }
                });
            });
            slide_in(&ctx, response.id, progress);
            return response;
        };
        tooltip = tooltip.accessible_name(text.text());
        tooltip.show(|ui| {
            if let Some(width) = width {
                ui.set_max_width(width);
            }
            ui.style_mut().override_font_id = Some(theme.shape.text_styles.body.font_id(ui.ctx()));
            ui.visuals_mut().override_text_color = Some(theme.popover_foreground);
            add(ui);
        });
        slide_in(&ctx, response.id, progress);
        response
    }
}

/// Slides the tooltip of the widget `widget` up into place as `progress`
/// goes from 0 to 1.
fn slide_in(ctx: &egui::Context, widget: egui::Id, progress: f32) {
    let eased = 1.0 - (1.0 - progress).powi(3);
    let layer = LayerId::new(Order::Tooltip, egui::Tooltip::tooltip_id(widget, 0));
    ctx.set_transform_layer(
        layer,
        TSTransform::from_translation(vec2(0.0, ENTER_SLIDE * (1.0 - eased))),
    );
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

    /// The tooltip's rect, after a few frames with the pointer resting on
    /// a button it describes; `show` shows it.
    fn tooltip_rect(show: impl Fn(Response)) -> Option<egui::Rect> {
        let ctx = egui::Context::default();
        let mut id = egui::Id::NULL;
        let mut time = 0.0;
        for frame in 0..4 {
            time += 0.1;
            let events = if frame == 0 {
                Vec::new()
            } else {
                vec![egui::Event::PointerMoved(egui::pos2(40.0, 228.0))]
            };
            let input = egui::RawInput {
                events,
                time: Some(time),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(1000.0, 600.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                ui.add_space(200.0);
                let response = ui.add_sized([80.0, 40.0], egui::Button::new("Save"));
                id = response.id;
                show(response);
            });
            output.textures_delta.clear();
        }
        ctx.memory(|memory| memory.area_rect(egui::Tooltip::tooltip_id(id, 0)))
    }

    const LONG: &str = "The whole of a long message that a chat list cut short, \
        shown in full while the pointer rests on it.";

    /// ZapFast's chat rows show the whole last message in a tooltip that
    /// wraps at 360 points.
    #[test]
    fn a_width_wraps_the_text() {
        let wide = tooltip_rect(|response| {
            Tooltip::new(LONG).delay(Duration::ZERO).show(response);
        })
        .expect("the tooltip shows");
        let narrow = tooltip_rect(|response| {
            Tooltip::new(LONG)
                .delay(Duration::ZERO)
                .width(200.0)
                .show(response);
        })
        .expect("the tooltip shows");
        assert!(wide.width() > 240.0, "{wide:?}");
        assert!(narrow.width() <= 240.0, "{narrow:?}");
        assert!(narrow.height() > wide.height(), "{narrow:?} and {wide:?}");
        // A short text keeps its own width.
        let short = tooltip_rect(|response| {
            Tooltip::new("Save")
                .delay(Duration::ZERO)
                .width(360.0)
                .show(response);
        })
        .expect("the tooltip shows");
        assert!(short.width() < 120.0, "{short:?}");
    }

    #[test]
    fn custom_content_fills_the_tooltip() {
        let shown = tooltip_rect(|response| {
            Tooltip::new("Preview")
                .delay(Duration::ZERO)
                .show_with_body(response, |ui| {
                    ui.allocate_exact_size(vec2(150.0, 90.0), egui::Sense::hover());
                });
        })
        .expect("the tooltip shows");
        assert!(
            shown.width() >= 150.0 && shown.height() >= 90.0,
            "{shown:?}"
        );

        // Not hovered: the content is never laid out.
        let ctx = egui::Context::default();
        let mut ran = false;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let response = ui.button("Save");
            Tooltip::new("Preview")
                .delay(Duration::ZERO)
                .show_with_body(response, |_| ran = true);
        });
        output.textures_delta.clear();
        assert!(!ran);
    }

    /// A tooltip shown and left slides in again next time, though an
    /// unhovered control skips the rest of the reading.
    #[test]
    fn a_tooltip_left_slides_in_again() {
        let ctx = egui::Context::default();
        let mut id = egui::Id::NULL;
        for (frame, at) in [(40.0, 228.0), (40.0, 228.0), (40.0, 228.0), (900.0, 20.0)]
            .into_iter()
            .enumerate()
        {
            let input = egui::RawInput {
                events: vec![egui::Event::PointerMoved(egui::pos2(at.0, at.1))],
                time: Some(frame as f64),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(1000.0, 600.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                ui.add_space(200.0);
                let response = ui.add_sized([80.0, 40.0], egui::Button::new("Save"));
                id = response.id;
                let _ = Tooltip::new("Saves the file")
                    .delay(Duration::ZERO)
                    .show(response);
            });
            output.textures_delta.clear();
            if frame == 2 {
                assert!(shown(&ctx, id), "it shows while hovered");
            }
        }
        // Where the slide-in starts from next time: the start, not shown.
        let enter = ctx.animate_bool_with_time(id.with("fastframe-tooltip-enter"), true, 100.0);
        assert_eq!(enter, 0.0);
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
