//! The parts every interactive control shares, for an app's own widget:
//! taking its space, telling screen readers what it is, working out its
//! state, its focus ring and its tooltip. The app paints the rest.

use std::borrow::Cow;

use egui::emath::GuiRounding as _;
use egui::{Color32, Painter, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo, WidgetText};

use crate::{Fill, paint, tokens};

/// What a control is doing, for whoever paints it. Every component hands
/// its style this one reading (a button, a toggle, a picker's option, a
/// tab, a disclosure's header and a menu row), and [`Control`] hands it to
/// an app's own widget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ControlState {
    /// The pointer is over it.
    pub hovered: bool,
    /// It is being pressed.
    pub pressed: bool,
    /// It is the current choice, or on.
    pub selected: bool,
    /// It can be used.
    pub enabled: bool,
    /// It has focus, however it got it.
    pub focused: bool,
    /// It has focus and the person is using the keyboard, so it shows a
    /// focus ring ([`keyboard_focused`](crate::keyboard_focused)).
    pub keyboard_focused: bool,
}

impl ControlState {
    /// The state `response` reports, for a control that is `enabled` and
    /// `selected`.
    #[must_use]
    pub fn of(response: &Response, enabled: bool, selected: bool) -> Self {
        Self {
            hovered: response.hovered(),
            pressed: response.is_pointer_button_down_on(),
            selected,
            enabled,
            focused: response.has_focus(),
            keyboard_focused: crate::keyboard_focused(response),
        }
    }

    /// The colour of `fill` for this state: its active colour while pressed
    /// or selected, its hover colour while hovered, its background
    /// otherwise and while disabled.
    #[must_use]
    pub fn fill(&self, fill: &Fill) -> Color32 {
        if !self.enabled {
            fill.background
        } else if self.pressed || self.selected {
            fill.active
        } else if self.hovered {
            fill.hover
        } else {
            fill.background
        }
    }
}

/// An interactive control of the app's own, drawn by the app: the
/// helper takes its space, tells screen readers its role and name, works
/// out its state, scrolls it into view when the keyboard moves focus to
/// it, draws the look's focus ring round it while it has keyboard focus,
/// and shows its tooltip. It paints nothing else, so the control looks
/// exactly as the app paints it.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, on: &mut bool) {
/// use fastframe_ui::Control;
///
/// let response = Control::new(egui::vec2(28.0, 28.0), egui::Sense::click())
///     .accessibility_label("Shuffle")
///     .selected(*on)
///     .tooltip("Shuffle")
///     .corner_radius(14.0)
///     .show(ui, |painter, rect, state| {
///         let theme = fastframe_ui::tokens(painter.ctx());
///         let fill = state.fill(&theme.secondary);
///         painter.circle_filled(rect.center(), 14.0, fill);
///     });
/// if response.clicked() {
///     *on = !*on;
/// }
/// # }
/// ```
#[must_use = "show it with `.show(ui, paint)`"]
#[derive(Debug)]
pub struct Control<'a> {
    size: Vec2,
    sense: Sense,
    role: Role,
    label: Cow<'a, str>,
    tooltip: Option<WidgetText>,
    selected: Option<bool>,
    disabled: bool,
    corner_radius: Option<f32>,
    focus_ring: bool,
}

impl<'a> Control<'a> {
    /// A control `size` points big that senses `sense` (usually
    /// [`Sense::click`]): a button to screen readers until
    /// [`role`](Self::role) says otherwise.
    pub fn new(size: impl Into<Vec2>, sense: Sense) -> Self {
        Self {
            size: size.into(),
            sense,
            role: Role::Button,
            label: Cow::Borrowed(""),
            tooltip: None,
            selected: None,
            disabled: false,
            corner_radius: None,
            focus_ring: true,
        }
    }

    /// What screen readers call it: a button (a toggle button once it is
    /// [`selected`](Self::selected)), a switch, a slider...
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// The name screen readers announce. With none, the tooltip's text.
    pub fn accessibility_label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = label.into();
        self
    }

    /// Text shown in a [`Tooltip`](crate::Tooltip) while the pointer rests
    /// on it.
    pub fn tooltip(mut self, text: impl Into<WidgetText>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// It is the current choice, or on: in its state, and to screen
    /// readers.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// It cannot be used: it senses only hovering, and its state says so.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The radius of its corners, which its focus ring follows. The look's
    /// radius by default.
    pub fn corner_radius(mut self, radius: f32) -> Self {
        self.corner_radius = Some(radius);
        self
    }

    /// Whether the helper draws the focus ring (`true`), or the control
    /// draws its own from [`ControlState::keyboard_focused`].
    pub fn focus_ring(mut self, focus_ring: bool) -> Self {
        self.focus_ring = focus_ring;
        self
    }

    /// Takes the control's space and paints it with `paint`, handed a
    /// painter clipped to the control with room for a ring, where the
    /// control is (on whole pixels) and its state.
    pub fn show(self, ui: &mut Ui, paint: impl FnOnce(&Painter, Rect, &ControlState)) -> Response {
        let enabled = ui.is_enabled() && !self.disabled;
        let sense = if enabled { self.sense } else { Sense::hover() };
        let (rect, response) = ui.allocate_exact_size(self.size, sense);
        let name = if self.label.is_empty() {
            Cow::Owned(
                self.tooltip
                    .as_ref()
                    .map_or_else(String::new, |text| text.text().to_owned()),
            )
        } else {
            self.label
        };
        let (role, selected) = (self.role, self.selected);
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(role, enabled, &name);
            info.selected = selected;
            info
        });
        if response.gained_focus() && crate::focus::keyboard_active(ui.ctx()) {
            response.scroll_to_me(None);
        }
        if ui.is_rect_visible(rect) {
            let state = ControlState::of(&response, enabled, selected.unwrap_or(false));
            let rect = rect.round_to_pixels(ui.pixels_per_point());
            let painter = ui.painter_at(rect.expand(4.0));
            paint(&painter, rect, &state);
            if self.focus_ring && state.keyboard_focused {
                let theme = tokens(ui.ctx());
                let radius = self.corner_radius.unwrap_or(theme.shape.radius);
                paint::focus_ring(&painter, rect, radius, &theme);
            }
        }
        match self.tooltip {
            Some(text) => crate::Tooltip::new(text).show(response),
            None => response,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::focus::testing::key;

    /// What one frame of a control draws, and its state.
    fn frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        control: impl Fn() -> Control<'static>,
    ) -> (ControlState, Vec<egui::epaint::ClippedShape>, Response) {
        let mut seen = None;
        let mut response = None;
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let shown = control().show(ui, |painter, rect, state| {
                painter.rect_filled(rect, 0.0, Color32::RED);
                seen = Some(*state);
            });
            response = Some(shown);
        });
        output.textures_delta.clear();
        (
            seen.expect("painted"),
            output.shapes,
            response.expect("shown"),
        )
    }

    #[test]
    fn a_control_paints_only_what_the_app_paints_until_the_keyboard_focuses_it() {
        let ctx = egui::Context::default();
        let control = || Control::new(Vec2::splat(24.0), Sense::click()).corner_radius(12.0);
        let (state, shapes, response) = frame(&ctx, Vec::new(), control);
        assert_eq!(shapes.len(), 1, "only the app's fill");
        assert!(state.enabled && !state.focused);
        // Focused by a click: no ring.
        response.request_focus();
        let (state, shapes, _) = frame(&ctx, Vec::new(), control);
        assert!(state.focused && !state.keyboard_focused);
        assert_eq!(shapes.len(), 1);
        // A key press shows the one ring, the helper's.
        let (state, shapes, _) = frame(&ctx, vec![key(egui::Key::A)], control);
        assert!(state.keyboard_focused);
        assert_eq!(shapes.len(), 2, "the fill and one ring");
    }

    #[test]
    fn a_control_is_named_and_can_be_disabled() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut id = egui::Id::NULL;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            id = Control::new(Vec2::splat(24.0), Sense::click())
                .tooltip("Shuffle")
                .role(Role::Switch)
                .selected(true)
                .disabled(true)
                .show(ui, |_, _, state| {
                    assert!(!state.enabled && state.selected);
                })
                .id;
        });
        output.textures_delta.clear();
        let update = output
            .platform_output
            .accesskit_update
            .expect("accesskit is on");
        let node = update
            .nodes
            .iter()
            .find(|(node, _)| *node == id.accesskit_id())
            .map(|(_, node)| (node.label().map(str::to_owned), node.is_disabled()));
        assert_eq!(node, Some((Some("Shuffle".to_owned()), true)));
    }

    #[test]
    fn a_state_picks_its_fill() {
        let fill = Fill {
            background: Color32::from_gray(1),
            hover: Color32::from_gray(2),
            active: Color32::from_gray(3),
            foreground: Color32::WHITE,
        };
        let rest = ControlState {
            hovered: false,
            pressed: false,
            selected: false,
            enabled: true,
            focused: false,
            keyboard_focused: false,
        };
        assert_eq!(rest.fill(&fill), fill.background);
        let hovered = ControlState {
            hovered: true,
            ..rest
        };
        assert_eq!(hovered.fill(&fill), fill.hover);
        let pressed = ControlState {
            pressed: true,
            ..hovered
        };
        assert_eq!(pressed.fill(&fill), fill.active);
        let disabled = ControlState {
            enabled: false,
            ..pressed
        };
        assert_eq!(disabled.fill(&fill), fill.background);
    }
}
