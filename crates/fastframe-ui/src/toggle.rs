//! One toggle, drawn by a style, as in SwiftUI.
//!
//! A [`Toggle`] says what it is: the `bool` it turns on and off, its label,
//! whether it is mixed, its [`Tint`] and its [`Size`]. A [`ToggleStyle`]
//! decides how it looks. The built-in styles in [`toggle_styles`] draw
//! gpui-kit's switch, checkbox and toggle button; an app can write its own
//! and set it for one toggle with [`Toggle::style`] or for every toggle in a
//! part of the window with [`UiExt::toggle_style`](crate::UiExt::toggle_style).

use std::borrow::Cow;
use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::{
    Color32, FontId, Galley, Image, Painter, Pos2, Rect, Response, Role, Sense, TextWrapMode, Ui,
    Vec2, WidgetInfo, WidgetText, pos2, vec2,
};

use crate::checkbox::{RowLayout, allocate_row, indicator_size, toggled};
use crate::environment;
use crate::{ControlState, Size, Tint, Tokens, paint, tokens};

/// Draws a [`Toggle`], like SwiftUI's `ToggleStyle`.
///
/// The toggle does everything else: it lays out its label beside the
/// space [`ToggleStyle::layout`] asks for, takes that space, flips its
/// value when clicked or when Space or Enter is pressed while it has
/// focus, animates, and tells screen readers what it is. The style is
/// handed all of that in a [`ToggleConfiguration`] and paints it.
///
/// ```
/// use egui::Stroke;
/// use fastframe_ui::{ToggleConfiguration, ToggleStyle};
///
/// /// A round dot that fills in while on.
/// struct Dot;
///
/// impl ToggleStyle for Dot {
///     fn paint(&self, ui: &egui::Ui, toggle: &ToggleConfiguration<'_>) {
///         let theme = fastframe_ui::tokens(ui.ctx());
///         let centre = toggle.indicator.center();
///         let radius = toggle.indicator.width() / 2.0;
///         let painter = toggle.painter();
///         painter.circle_stroke(centre, radius - 0.5, Stroke::new(1.0, theme.input));
///         painter.circle_filled(centre, radius * 0.6 * toggle.progress, theme.primary.background);
///         toggle.paint_label(ui, theme.foreground);
///         toggle.paint_focus_ring(&theme, toggle.indicator, radius);
///     }
/// }
/// ```
pub trait ToggleStyle: Send + Sync + std::any::Any {
    /// Paints the toggle: its indicator or background, its label (usually
    /// with [`ToggleConfiguration::paint_label`]) and its focus ring.
    fn paint(&self, ui: &Ui, toggle: &ToggleConfiguration<'_>);

    /// The space the style draws in and where the label goes. A square
    /// indicator as big as a checkbox's by default.
    fn layout(&self, size: Size) -> ToggleLayout {
        ToggleLayout::Indicator {
            size: Vec2::splat(indicator_size(size)),
            line_height: None,
        }
    }

    /// What screen readers call the toggle. A checkbox by default.
    fn role(&self) -> Role {
        Role::CheckBox
    }
}

/// How a [`ToggleStyle`] lays a toggle out, from its
/// [`ToggleStyle::layout`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ToggleLayout {
    /// An indicator, such as a box or a track, with the label and any
    /// description eight points after it (or before it, with
    /// [`Toggle::label_first`]). The whole row is clickable, and the
    /// label wraps to the width it is given.
    Indicator {
        /// The indicator's size.
        size: Vec2,
        /// The height of the label's first line, which the indicator
        /// centres on. `None` takes the text's own line height.
        line_height: Option<f32>,
    },
    /// The icon and label centred in a button, at least as wide as it is
    /// tall. A description is not shown. Its height, text and icon sizes
    /// and the gap between icon and label are the look's
    /// ([`ControlSizes`](crate::ControlSizes)), so it lines up with the
    /// buttons beside it.
    Button {
        /// The space left and right of its content.
        padding: f32,
    },
}

/// Everything a [`ToggleStyle`] needs to draw one toggle.
pub struct ToggleConfiguration<'a> {
    /// The whole toggle, label included.
    pub rect: Rect,
    /// Its widget id, the one its [`Response`](egui::Response) carries:
    /// for registering the control with something of the app's own, such
    /// as a focus outline it draws itself.
    pub id: egui::Id,
    /// The indicator the style asked for with
    /// [`ToggleLayout::Indicator`], or the whole button.
    pub indicator: Rect,
    /// Whether it is on.
    pub is_on: bool,
    /// Whether it shows the mixed state, for a toggle over a group whose
    /// items are only partly on.
    pub mixed: bool,
    /// How far it has moved towards on (or mixed), from 0 to 1, over
    /// egui's animation time.
    pub progress: f32,
    /// The colour it asks to be drawn in while on, if any.
    pub tint: Option<Tint>,
    /// Its size.
    pub size: Size,
    /// What it is doing: selected while it is on.
    pub state: ControlState,
    painter: Painter,
    label: Option<(Pos2, Arc<Galley>)>,
    description: Option<(Pos2, Arc<Galley>)>,
    icon: Option<(Rect, Image<'a>)>,
}

impl<'a> std::fmt::Debug for ToggleConfiguration<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToggleConfiguration")
            .finish_non_exhaustive()
    }
}

impl ToggleConfiguration<'_> {
    /// A painter clipped to the toggle, with room for a focus ring.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        &self.painter
    }

    /// The label, laid out where it goes.
    #[must_use]
    pub fn label(&self) -> Option<&Arc<Galley>> {
        self.label.as_ref().map(|(_, galley)| galley)
    }

    /// The colours of `tint`, or of the primary colour when the toggle
    /// names none.
    #[must_use]
    pub fn fill(&self, theme: &Tokens) -> crate::Fill {
        self.tint.map_or(theme.primary, |tint| tint.fill(theme))
    }

    /// Paints the icon and label in `color`, and the description under the
    /// label in the muted colour.
    pub fn paint_label(&self, ui: &Ui, color: Color32) {
        self.paint_label_offset(ui, color, Vec2::ZERO);
    }

    /// [`paint_label`](Self::paint_label) moved by `offset`, for a style
    /// whose face moves, such as a key that sinks while on.
    pub fn paint_label_offset(&self, ui: &Ui, color: Color32, offset: Vec2) {
        if let Some((rect, icon)) = &self.icon {
            icon.clone()
                .tint(color)
                .paint_at(ui, rect.translate(offset));
        }
        if let Some((pos, galley)) = &self.label {
            self.painter
                .galley_with_override_text_color(*pos + offset, galley.clone(), color);
        }
        if let Some((pos, galley)) = &self.description {
            let muted = tokens(ui.ctx()).muted_foreground;
            self.painter
                .galley_with_override_text_color(*pos, galley.clone(), muted);
        }
    }

    /// The theme's focus ring around `rect`, while the toggle has focus from the keyboard.
    pub fn paint_focus_ring(&self, theme: &Tokens, rect: Rect, radius: f32) {
        if self.state.keyboard_focused {
            paint::focus_ring(&self.painter, rect, radius, theme);
        }
    }
}

/// The styles that draw gpui-kit's toggles.
pub mod toggle_styles {
    use egui::{CornerRadius, Rect, Role, Stroke, StrokeKind, Vec2, pos2};

    use super::{ToggleConfiguration, ToggleLayout, ToggleStyle, button_look, switch_look};
    use crate::checkbox::{Mark, indicator_size, mark_size, paint_mark};
    use crate::color::with_opacity;
    use crate::{Size, tokens};

    /// gpui-kit's switch, and the default: a pill track whose thumb slides
    /// across when it turns on, in the primary colour or the toggle's
    /// tint. A 24 by 14 (`Small`), 32 by 18 (`Medium`) or 44
    /// by 24 (`Large`) point track, shadcn's; `XSmall` draws as `Small`.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Switch;

    /// gpui-kit's checkbox: a small square that fills with the primary
    /// colour (or the toggle's tint) and shows a check mark, or a dash
    /// when mixed. A 12, 14, 16 or 18 point box.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Checkbox;

    /// gpui-kit's toggle button: no fill or border until hovered, and
    /// washed with the accent colour while on. 20, 24, 32 or 36 points
    /// tall.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Button;

    /// [`Button`] with a border on the background while off.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct OutlineButton;

    impl ToggleStyle for Switch {
        fn paint(&self, ui: &egui::Ui, toggle: &ToggleConfiguration<'_>) {
            let theme = tokens(ui.ctx());
            let (track, thumb) = super::switch_metrics(toggle.size);
            let tint = toggle.tint.map(|tint| tint.fill(&theme).background);
            let look = switch_look(&theme, toggle.is_on, tint, !toggle.state.enabled);
            let painter = toggle.painter();
            let radius = super::track_radius(&theme, track.y);
            painter.rect(
                toggle.indicator,
                CornerRadius::from(radius),
                look.track,
                Stroke::NONE,
                StrokeKind::Inside,
            );
            let thumb_rect = Rect::from_min_size(
                pos2(
                    toggle.indicator.left() + super::thumb_offset(toggle.size, toggle.progress),
                    toggle.indicator.center().y - thumb / 2.0,
                ),
                Vec2::splat(thumb),
            );
            painter.rect_filled(
                thumb_rect,
                CornerRadius::from(radius.min(thumb / 2.0)),
                look.thumb,
            );
            toggle.paint_label(ui, look.label);
            // The ring hugs the track, so the label stays outside it.
            toggle.paint_focus_ring(&theme, toggle.indicator, radius);
        }

        fn layout(&self, size: Size) -> ToggleLayout {
            let (track, _) = super::switch_metrics(size);
            ToggleLayout::Indicator {
                size: track,
                line_height: Some(track.y),
            }
        }

        fn role(&self) -> Role {
            Role::Switch
        }
    }

    impl ToggleStyle for Checkbox {
        fn paint(&self, ui: &egui::Ui, toggle: &ToggleConfiguration<'_>) {
            let theme = tokens(ui.ctx());
            let filled = toggle.is_on || toggle.mixed;
            let look =
                crate::checkbox::look(&theme, toggle.fill(&theme), filled, !toggle.state.enabled);
            let painter = toggle.painter();
            let radius = theme.shape.radius.min(4.0);
            painter.rect(
                toggle.indicator,
                CornerRadius::from(radius),
                look.background,
                Stroke::new(1.0, look.border),
                StrokeKind::Inside,
            );
            if toggle.progress > 0.0 {
                let mark = if toggle.mixed {
                    Mark::Dash
                } else {
                    Mark::Check
                };
                let mark_rect = Rect::from_center_size(
                    toggle.indicator.center(),
                    Vec2::splat(mark_size(toggle.size)),
                );
                paint_mark(
                    painter,
                    mark_rect,
                    mark,
                    with_opacity(look.mark, toggle.progress),
                );
            }
            toggle.paint_label(ui, look.label);
            toggle.paint_focus_ring(&theme, toggle.rect, theme.shape.radius * 0.5);
        }

        fn layout(&self, size: Size) -> ToggleLayout {
            ToggleLayout::Indicator {
                size: Vec2::splat(indicator_size(size)),
                line_height: None,
            }
        }
    }

    /// Paints [`Button`] or, when `outline`, [`OutlineButton`].
    fn paint_button(ui: &egui::Ui, toggle: &ToggleConfiguration<'_>, outline: bool) {
        let theme = tokens(ui.ctx());
        let look = button_look(
            &theme,
            outline,
            toggle.is_on,
            toggle.tint.map(|tint| tint.fill(&theme)),
            toggle.state.hovered,
            !toggle.state.enabled,
        );
        toggle.painter().rect(
            toggle.rect,
            CornerRadius::from(theme.shape.radius),
            look.background,
            if outline {
                Stroke::new(1.0, look.border)
            } else {
                Stroke::NONE
            },
            StrokeKind::Inside,
        );
        toggle.paint_label(ui, look.foreground);
        toggle.paint_focus_ring(&theme, toggle.rect, theme.shape.radius);
    }

    impl ToggleStyle for Button {
        fn paint(&self, ui: &egui::Ui, toggle: &ToggleConfiguration<'_>) {
            paint_button(ui, toggle, false);
        }

        fn layout(&self, size: Size) -> ToggleLayout {
            super::button_layout(size)
        }

        fn role(&self) -> Role {
            Role::Button
        }
    }

    impl ToggleStyle for OutlineButton {
        fn paint(&self, ui: &egui::Ui, toggle: &ToggleConfiguration<'_>) {
            paint_button(ui, toggle, true);
        }

        fn layout(&self, size: Size) -> ToggleLayout {
            super::button_layout(size)
        }

        fn role(&self) -> Role {
            Role::Button
        }
    }
}

/// A switch's track size and thumb side, in points: shadcn's tracks
/// (`ui/switch.tsx`, 32 by 18; `sm` 24 by 14), the thumb inset 2 all
/// round.
pub(crate) fn switch_metrics(size: Size) -> (Vec2, f32) {
    match size {
        Size::XSmall | Size::Small => (vec2(24.0, 14.0), 10.0),
        Size::Medium => (vec2(32.0, 18.0), 14.0),
        Size::Large => (vec2(44.0, 24.0), 20.0),
    }
}

/// The gap between a switch's thumb and its track's edge.
const SWITCH_INSET: f32 = 2.0;

/// The colours a switch draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SwitchLook {
    pub(crate) track: Color32,
    pub(crate) thumb: Color32,
    pub(crate) label: Color32,
}

/// The colours of a switch, following gpui-kit's `Switch`: `tint` in place
/// of the primary colour while on. Disabled, only the track fades: the
/// thumb keeps its colour.
pub(crate) fn switch_look(
    theme: &Tokens,
    on: bool,
    tint: Option<Color32>,
    disabled: bool,
) -> SwitchLook {
    let track = if on {
        tint.unwrap_or(theme.primary.background)
    } else {
        theme.controls.switch
    };
    SwitchLook {
        track: if disabled {
            crate::color::with_opacity(track, 0.5)
        } else {
            track
        },
        thumb: theme.controls.switch_thumb,
        label: if disabled {
            theme.muted_foreground
        } else {
            theme.foreground
        },
    }
}

/// What the default styles paint an unchecked box, an off track and a
/// thumb with, as [`crate::checkbox::look`] and [`switch_look`] give them.
pub(crate) fn indicator_colors(theme: &Tokens) -> crate::checkbox::IndicatorColors {
    use crate::checkbox::Part;
    let unchecked = crate::checkbox::look(theme, theme.primary, false, false);
    let switch = switch_look(theme, false, None, false);
    crate::checkbox::IndicatorColors {
        unchecked: Part::outlined(unchecked.background, unchecked.border),
        track: Part::fill(switch.track),
        thumb: Part::fill(switch.thumb),
    }
}

/// A switch track's corner radius: a pill unless the look's corners are
/// sharper than four points, then the look's radius.
pub(crate) fn track_radius(theme: &Tokens, height: f32) -> f32 {
    if theme.shape.radius >= 4.0 {
        height / 2.0
    } else {
        theme.shape.radius
    }
}

/// How far a switch's thumb sits from the track's left edge at progress
/// `t` (0 off, 1 on).
pub(crate) fn thumb_offset(size: Size, t: f32) -> f32 {
    let (track, thumb) = switch_metrics(size);
    SWITCH_INSET + (track.x - thumb - 2.0 * SWITCH_INSET) * t.clamp(0.0, 1.0)
}

/// A toggle button's layout from gpui-kit: narrower padding than a
/// button's, as tall as one.
pub(crate) fn button_layout(size: Size) -> ToggleLayout {
    let padding = match size {
        Size::XSmall => 2.0,
        Size::Small => 4.0,
        Size::Medium => 8.0,
        Size::Large => 12.0,
    };
    ToggleLayout::Button { padding }
}

/// The colours a toggle button draws with in one state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ButtonLook {
    pub(crate) background: Color32,
    pub(crate) border: Color32,
    pub(crate) foreground: Color32,
}

/// The colours of a toggle button, following gpui-kit's `Toggle`: the
/// accent wash when hovered, held down (darker in light, lighter in dark)
/// when on, or the tint's colours when on, if it has one, and the background with a border when outlined. Disabled, the
/// content fades by half (shadcn/ui's `opacity-50`) and the hover goes
/// away.
pub(crate) fn button_look(
    theme: &crate::Colors,
    outline: bool,
    on: bool,
    tint: Option<crate::Fill>,
    hovered: bool,
    disabled: bool,
) -> ButtonLook {
    let border = if outline {
        theme.border
    } else {
        Color32::TRANSPARENT
    };
    let (background, foreground) = match tint {
        Some(fill) if on => (fill.background, fill.foreground),
        // On is held down: clearly darker than the hover in light, lighter
        // in dark.
        _ if on => (
            crate::color::held(theme.accent, theme.dark, theme.accent_foreground),
            theme.accent_foreground,
        ),
        _ if hovered && !disabled => (theme.accent, theme.accent_foreground),
        _ if outline => (theme.background, theme.foreground),
        _ => (Color32::TRANSPARENT, theme.foreground),
    };
    ButtonLook {
        background,
        border,
        foreground: if disabled {
            crate::color::with_opacity(foreground, 0.5)
        } else {
            foreground
        },
    }
}

crate::environment::style_key!(
    /// The key of the [`ToggleStyle`] set around a point, for a
    /// [`Look`](crate::Look).
    ToggleStyleKey,
    ToggleStyle,
    "fastframe-ui-env-toggle-style"
);

/// Draws every toggle `add_contents` draws with `style`, for
/// [`UiExt::toggle_style`](crate::UiExt::toggle_style).
pub(crate) fn with_style<R>(
    ui: &mut Ui,
    style: Arc<dyn ToggleStyle>,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    environment::with::<ToggleStyleKey, R>(ui, style, add_contents)
}

/// The style a toggle draws with: its own, or the one around it.
type ResolvedStyle<'a> = crate::environment::Styled<'a, dyn ToggleStyle>;

/// A control that turns something on and off, bound to a `bool`, like
/// SwiftUI's `Toggle`.
///
/// Clicking it, or pressing Space or Enter while it has focus, flips the
/// value and marks the response changed. Its style draws it: a switch
/// unless it or the area around it chooses another of [`toggle_styles`]
/// or a style of your own.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, star: egui::ImageSource<'static>) {
/// use fastframe_ui::{Toggle, toggle_styles};
///
/// let mut airplane = false;
/// if ui.add(Toggle::new(&mut airplane, "Airplane mode")).changed() {
///     // apply the setting
/// }
/// let mut updates = true;
/// ui.add(
///     Toggle::new(&mut updates, "Automatic updates")
///         .description("Download updates when the application is idle.")
///         .style(&toggle_styles::Checkbox),
/// );
/// let mut favourite = false;
/// ui.add(Toggle::icon_only(&mut favourite, star, "Favourite").style(&toggle_styles::Button));
/// # }
/// ```
#[must_use = "add it with `ui.add(toggle)`"]
pub struct Toggle<'a> {
    on: &'a mut bool,
    label: Option<WidgetText>,
    description: Option<WidgetText>,
    icon: Option<Image<'a>>,
    /// The name an unlabelled toggle gives assistive technology.
    name: Cow<'a, str>,
    mixed: bool,
    label_first: bool,
    tint: Option<Tint>,
    style: Option<&'a (dyn ToggleStyle + 'static)>,
    size: Option<Size>,
    disabled: bool,
}

impl<'a> std::fmt::Debug for Toggle<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Toggle").finish_non_exhaustive()
    }
}

impl<'a> Toggle<'a> {
    /// A toggle with a label. An empty label is no label: the toggle
    /// takes no room for it, as [`Toggle::without_label`] does.
    pub fn new(on: &'a mut bool, label: impl Into<WidgetText>) -> Self {
        let label: WidgetText = label.into();
        Self {
            label: (!label.is_empty()).then_some(label),
            ..Self::without_label(on)
        }
    }

    /// A toggle with no visible label, for when the content around it
    /// names it. Give it a [`Response::on_hover_text`] or a nearby label.
    pub fn without_label(on: &'a mut bool) -> Self {
        Self {
            on,
            label: None,
            description: None,
            icon: None,
            name: Cow::Borrowed(""),
            mixed: false,
            label_first: false,
            tint: None,
            style: None,
            size: None,
            disabled: false,
        }
    }

    /// A toggle showing only an icon, for the button styles. `name` is what
    /// assistive technology announces.
    pub fn icon_only(
        on: &'a mut bool,
        icon: impl Into<Image<'a>>,
        name: impl Into<Cow<'a, str>>,
    ) -> Self {
        Self {
            icon: Some(icon.into()),
            name: name.into(),
            ..Self::without_label(on)
        }
    }

    /// An icon before the label, which the button styles show.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Supporting text under the label, in the muted colour, which the
    /// indicator styles show.
    pub fn description(mut self, description: impl Into<WidgetText>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Shows the mixed state whatever the value: a checkbox shows a dash.
    /// For a toggle over a group whose items are only partly on. Clicking
    /// it turns it on.
    pub fn mixed(mut self, mixed: bool) -> Self {
        self.mixed = mixed;
        self
    }

    /// Puts the label before the indicator instead of after it.
    pub fn label_first(mut self) -> Self {
        self.label_first = true;
        self
    }

    /// The colour to draw it in while on, instead of the primary colour.
    pub fn tint(mut self, tint: Tint) -> Self {
        self.tint = Some(tint);
        self
    }

    /// Draws it with `style` instead of the style set around it.
    pub fn style(mut self, style: &'a (dyn ToggleStyle + 'static)) -> Self {
        self.style = Some(style);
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

    /// Shorthand for [`Size::XSmall`].
    pub fn xsmall(self) -> Self {
        self.size(Size::XSmall)
    }

    /// Shorthand for [`Size::Large`].
    pub fn large(self) -> Self {
        self.size(Size::Large)
    }

    /// Fades the toggle and ignores clicks, keeping the value visible.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn resolved_size(&self, ctx: &egui::Context) -> Size {
        self.size
            .or_else(|| environment::control_size(ctx))
            .unwrap_or_default()
    }

    /// The style it draws with: its own, the one set around it, or
    /// [`toggle_styles::Switch`].
    fn resolved_style(&self, ctx: &egui::Context) -> ResolvedStyle<'a> {
        environment::style::<ToggleStyleKey>(ctx, self.style, &toggle_styles::Switch)
    }
}

/// A toggle laid out and allocated, before its style paints it.
struct Placed<'a> {
    response: Response,
    indicator: Rect,
    label: Option<(Pos2, Arc<Galley>)>,
    description: Option<(Pos2, Arc<Galley>)>,
    icon: Option<(Rect, Image<'a>)>,
}

impl<'a> Toggle<'a> {
    /// Lays the toggle out as `layout` asks and takes its space.
    fn place(
        ui: &mut Ui,
        layout: ToggleLayout,
        size: Size,
        parts: (Option<WidgetText>, Option<WidgetText>, Option<Image<'a>>),
        label_first: bool,
        sense: Sense,
    ) -> Placed<'a> {
        let (label, description, icon) = parts;
        match layout {
            ToggleLayout::Indicator {
                size: indicator,
                line_height,
            } => {
                let row_layout = RowLayout {
                    indicator,
                    text_size: tokens(ui.ctx()).shape.controls.text_sizes[size],
                    gap: 8.0,
                    label_first,
                    line_height,
                };
                let row = allocate_row(ui, &row_layout, label, description, None, sense);
                Placed {
                    response: row.response,
                    indicator: row.indicator,
                    label: row.label,
                    description: row.description,
                    icon: None,
                }
            }
            ToggleLayout::Button { padding } => {
                let controls = tokens(ui.ctx()).shape.controls;
                let height = controls.heights[size];
                let icon_size = controls.icon_sizes[size];
                let icon_gap = controls.gaps[size];
                let text_size = controls.text_sizes[size];
                let galley = label.map(|label| {
                    crate::bidi::reorder(label.into_galley(
                        ui,
                        Some(TextWrapMode::Extend),
                        f32::INFINITY,
                        FontId::proportional(text_size),
                    ))
                });
                let text_width = galley.as_ref().map_or(0.0, |galley| galley.size().x);
                let icon_width = if icon.is_some() { icon_size } else { 0.0 };
                let gap = if galley.is_some() && icon.is_some() {
                    icon_gap
                } else {
                    0.0
                };
                let content_width = text_width + icon_width + gap;
                // An icon alone is square, as an icon-only button is.
                let width = if galley.is_some() {
                    (content_width + 2.0 * padding).ceil().max(height)
                } else {
                    height
                };
                let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
                let mut x = rect.center().x - content_width / 2.0;
                let icon = icon.map(|icon| {
                    let icon_rect = Rect::from_min_size(
                        pos2(x, rect.center().y - icon_size / 2.0),
                        Vec2::splat(icon_size),
                    )
                    .round_to_pixels(ui.pixels_per_point());
                    x += icon_size + icon_gap;
                    (icon_rect, icon)
                });
                let label = galley.map(|galley| {
                    let y = paint::text_top(ui.ctx(), rect.center().y, &galley);
                    (pos2(x, y), galley)
                });
                Placed {
                    response,
                    indicator: rect,
                    label,
                    description: None,
                    icon,
                }
            }
        }
    }
}

impl egui::Widget for Toggle<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let size = self.resolved_size(ui.ctx());
        let style = self.resolved_style(ui.ctx());
        let layout = style.layout(size);
        let role = style.role();
        let enabled = ui.is_enabled() && !self.disabled;
        let name = self
            .label
            .as_ref()
            .map_or(self.name, |label| Cow::Owned(label.text().to_owned()));
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let mut placed = Self::place(
            ui,
            layout,
            size,
            (self.label, self.description, self.icon),
            self.label_first,
            sense,
        );
        let response = &mut placed.response;
        if response.clicked() {
            *self.on = toggled(*self.on, self.mixed);
            response.mark_changed();
        }
        let on = *self.on;
        let mixed = self.mixed;
        // Without `selected`, egui reports a checkbox as mixed.
        response.widget_info(|| {
            if mixed && role == Role::CheckBox {
                WidgetInfo::labeled(role, enabled, &name)
            } else {
                WidgetInfo::selected(role, enabled, on, &name)
            }
        });

        let rect = response.rect;
        if !ui.is_rect_visible(rect) {
            return placed.response;
        }
        let progress = ui
            .ctx()
            .animate_bool_responsive(response.id.with("toggle"), on || mixed);
        let configuration = ToggleConfiguration {
            rect,
            id: response.id,
            indicator: placed.indicator,
            is_on: on,
            mixed,
            progress,
            tint: self.tint,
            size,
            state: ControlState::of(response, enabled, on),
            painter: ui.painter_at(rect.expand(4.0)),
            label: placed.label,
            description: placed.description,
            icon: placed.icon,
        };
        style.paint(ui, &configuration);
        placed.response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UiExt;
    use crate::color::with_opacity;

    /// The tracks the switch's documentation gives: shadcn's, with
    /// `XSmall` drawing as `Small` (Solco asked for a small switch and
    /// found it smaller than its own).
    #[test]
    fn a_switch_draws_shadcns_tracks() {
        let tracks = [Size::XSmall, Size::Small, Size::Medium, Size::Large]
            .map(|size| switch_metrics(size).0);
        assert_eq!(
            tracks,
            [
                vec2(24.0, 14.0),
                vec2(24.0, 14.0),
                vec2(32.0, 18.0),
                vec2(44.0, 24.0)
            ]
        );
    }

    #[test]
    fn an_off_switch_uses_the_switch_colour_and_an_on_one_the_primary() {
        let theme = Tokens::light();
        assert_eq!(
            switch_look(&theme, false, None, false).track,
            theme.controls.switch
        );
        assert_eq!(
            switch_look(&theme, true, None, false).track,
            theme.primary.background
        );
        assert_eq!(
            switch_look(&theme, true, None, false).thumb,
            theme.controls.switch_thumb
        );
    }

    #[test]
    fn an_empty_label_takes_no_room() {
        let mut widths = Vec::new();
        crate::test_ui(|ui| {
            let (mut a, mut b) = (false, false);
            let style = &toggle_styles::Checkbox;
            widths.push(ui.add(Toggle::new(&mut a, "").style(style)).rect.width());
            widths.push(
                ui.add(Toggle::without_label(&mut b).style(style))
                    .rect
                    .width(),
            );
        });
        assert_eq!(widths[0], widths[1]);
    }

    /// Records the ids and states it is asked to paint.
    struct Seen(std::sync::Mutex<Vec<(egui::Id, ControlState)>>);

    impl ToggleStyle for &'static Seen {
        fn paint(&self, _: &Ui, toggle: &ToggleConfiguration<'_>) {
            self.0.lock().unwrap().push((toggle.id, toggle.state));
        }
    }

    #[test]
    fn a_style_gets_the_toggles_id_and_keyboard_focus() {
        static SEEN: Seen = Seen(std::sync::Mutex::new(Vec::new()));
        let style: &'static Seen = &SEEN;
        let ctx = egui::Context::default();
        let mut ids = Vec::new();
        for events in [vec![], vec![crate::focus::testing::key(egui::Key::A)]] {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let mut on = false;
                let response = ui.add(Toggle::new(&mut on, "Wi-Fi").style(&style));
                response.request_focus();
                ids.push(response.id);
            });
            output.textures_delta.clear();
        }
        let seen = SEEN.0.lock().unwrap();
        assert_eq!(seen.iter().map(|(id, _)| *id).collect::<Vec<_>>(), ids);
        // Focused by request, then by a key press too.
        assert!(!seen[0].1.keyboard_focused);
        assert!(seen[1].1.focused && seen[1].1.keyboard_focused);
    }

    #[test]
    fn a_tint_replaces_the_primary_only_when_on() {
        let theme = Tokens::dark();
        let green = theme.success.background;
        assert_eq!(switch_look(&theme, true, Some(green), false).track, green);
        assert_eq!(
            switch_look(&theme, false, Some(green), false).track,
            theme.controls.switch
        );
    }

    #[test]
    fn a_disabled_switch_fades_only_its_track() {
        let theme = Tokens::light();
        let disabled = switch_look(&theme, true, None, true);
        assert_eq!(disabled.track, with_opacity(theme.primary.background, 0.5));
        assert_eq!(disabled.thumb, theme.controls.switch_thumb);
        assert_eq!(disabled.label, theme.muted_foreground);
    }

    #[test]
    fn the_thumb_travels_from_inset_to_inset() {
        assert_eq!(thumb_offset(Size::Medium, 0.0), 2.0);
        assert_eq!(thumb_offset(Size::Medium, 1.0), 32.0 - 14.0 - 2.0);
        assert_eq!(thumb_offset(Size::Small, 1.0), 24.0 - 10.0 - 2.0);
        assert_eq!(thumb_offset(Size::Large, 2.0), 44.0 - 20.0 - 2.0);
    }

    #[test]
    fn the_track_is_a_pill_unless_the_theme_is_square() {
        let mut theme = Tokens::light();
        theme.shape.radius = 6.0;
        assert_eq!(track_radius(&theme, 20.0), 10.0);
        theme.shape.radius = 2.0;
        assert_eq!(track_radius(&theme, 20.0), 2.0);
    }

    #[test]
    fn a_toggle_button_washes_when_hovered_and_is_held_down_when_on() {
        let theme = Tokens::light();
        let off = button_look(&theme, false, false, None, false, false);
        assert_eq!(off.background, Color32::TRANSPARENT);
        assert_eq!(off.foreground, theme.foreground);
        let hovered = button_look(&theme, false, false, None, true, false);
        assert_eq!(hovered.background, theme.accent);
        for hovered in [false, true] {
            let on = button_look(&theme, false, true, None, hovered, false);
            // Darker than the hover in light.
            assert!(crate::color::luminance(on.background) < crate::color::luminance(theme.accent));
            assert_eq!(on.foreground, theme.accent_foreground);
        }
        let dark = Tokens::dark();
        let on = button_look(&dark, false, true, None, false, false);
        assert!(crate::color::luminance(on.background) > crate::color::luminance(dark.accent));
        let tinted = button_look(&theme, false, true, Some(theme.success), false, false);
        assert_eq!(tinted.background, theme.success.background);
    }

    #[test]
    fn an_outline_button_sits_on_the_background_with_a_border() {
        let theme = Tokens::dark();
        let off = button_look(&theme, true, false, None, false, false);
        assert_eq!(off.background, theme.background);
        assert_eq!(off.border, theme.border);
    }

    #[test]
    fn a_disabled_button_ignores_hover_and_fades() {
        let theme = Tokens::light();
        let disabled = button_look(&theme, false, false, None, true, true);
        assert_eq!(disabled.background, Color32::TRANSPARENT);
        assert_eq!(disabled.foreground, with_opacity(theme.foreground, 0.5));
    }

    #[test]
    fn an_unlabelled_switch_is_its_track_and_a_checkbox_its_box() {
        let mut sizes = Vec::new();
        let mut checkbox = Vec2::ZERO;
        crate::test_ui(|ui| {
            let mut on = false;
            for size in [Size::Small, Size::Medium, Size::Large] {
                sizes.push(
                    ui.add(Toggle::without_label(&mut on).size(size))
                        .rect
                        .size(),
                );
            }
            checkbox = ui
                .add(Toggle::without_label(&mut on).style(&toggle_styles::Checkbox))
                .rect
                .size();
        });
        assert_eq!(
            sizes,
            vec![vec2(24.0, 14.0), vec2(32.0, 18.0), vec2(44.0, 24.0)]
        );
        assert_eq!(checkbox, Vec2::splat(16.0));
    }

    #[test]
    fn a_label_first_switch_puts_its_track_at_the_end() {
        let mut row = Rect::NOTHING;
        crate::test_ui(|ui| {
            let mut on = true;
            row = ui.add(Toggle::new(&mut on, "Wi-Fi").label_first()).rect;
        });
        assert!(row.width() > 32.0 + 8.0);
        assert_eq!(row.height(), 18.0);
    }

    #[test]
    fn a_checkbox_label_sits_eight_points_after_the_box() {
        let mut row_width = 0.0;
        let mut text_width = 0.0;
        let mut on = false;
        crate::test_ui(|ui| {
            row_width = ui
                .add(
                    Toggle::new(&mut on, "Remember me")
                        .style(&toggle_styles::Checkbox)
                        .small(),
                )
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
        let mut on = false;
        crate::test_ui(|ui| {
            ui.toggle_style(toggle_styles::Checkbox, |ui| {
                plain = ui.add(Toggle::new(&mut on, "Updates")).rect.height();
                described = ui
                    .add(Toggle::new(&mut on, "Updates").description("When idle."))
                    .rect
                    .height();
            });
        });
        assert!(described > plain + 12.0, "{described} vs {plain}");
    }

    #[test]
    fn a_long_label_wraps_in_a_narrow_column() {
        let mut height = 0.0;
        let mut on = false;
        crate::test_ui(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width(120.0);
                height = ui
                    .add(Toggle::new(
                        &mut on,
                        "Notify me when a new device signs in to my account",
                    ))
                    .rect
                    .height();
            });
        });
        assert!(height > 40.0, "{height}");
    }

    #[test]
    fn a_toggle_button_is_as_tall_as_its_size_and_at_least_square() {
        let mut rects = Vec::new();
        crate::test_ui(|ui| {
            let mut on = false;
            ui.toggle_style(toggle_styles::OutlineButton, |ui| {
                for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                    rects.push(ui.add(Toggle::new(&mut on, "B").size(size)).rect);
                }
            });
        });
        let heights: Vec<f32> = rects.iter().map(Rect::height).collect();
        assert_eq!(heights, vec![24.0, 32.0, 36.0, 40.0]);
        assert!(rects.iter().all(|rect| rect.width() >= rect.height()));
    }

    /// Records the configurations it is asked to paint.
    struct Recorder(std::sync::Mutex<Vec<(bool, Size)>>);

    impl ToggleStyle for &'static Recorder {
        fn paint(&self, _: &Ui, toggle: &ToggleConfiguration<'_>) {
            self.0.lock().unwrap().push((toggle.is_on, toggle.size));
        }
    }

    #[test]
    fn the_style_and_size_around_a_toggle_reach_it_and_its_own_win() {
        static AROUND: Recorder = Recorder(std::sync::Mutex::new(Vec::new()));
        static OWN: Recorder = Recorder(std::sync::Mutex::new(Vec::new()));
        let own: &'static Recorder = &OWN;
        crate::test_ui(|ui| {
            ui.control_size(Size::Small, |ui| {
                ui.toggle_style(&AROUND, |ui| {
                    ui.add(Toggle::new(&mut true, "Around"));
                    ui.add(
                        Toggle::new(&mut false, "Mine")
                            .style(&own)
                            .size(Size::Large),
                    );
                });
            });
            ui.add(Toggle::new(&mut false, "Outside").style(&own));
        });
        assert_eq!(*AROUND.0.lock().unwrap(), vec![(true, Size::Small)]);
        assert_eq!(
            *OWN.0.lock().unwrap(),
            vec![(false, Size::Large), (false, Size::Medium)]
        );
    }

    #[test]
    fn clicking_a_mixed_toggle_turns_it_on() {
        assert!(toggled(false, true));
        assert!(toggled(true, true));
        assert!(!toggled(true, false));
    }
}
