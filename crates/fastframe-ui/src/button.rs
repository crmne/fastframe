//! One button, drawn by a style, as in SwiftUI.
//!
//! A [`Button`] says what it is: its label and icon, its [`ButtonRole`]
//! (what pressing it does), its [`Tint`] and its [`Size`]. A
//! [`ButtonStyle`] decides how it looks. The built-in styles in
//! [`button_styles`] draw gpui-kit's buttons; an app can write its own and
//! set it for one button with [`Button::style`] or for every button in a
//! part of the window with [`UiExt::button_style`](crate::UiExt::button_style).

use std::borrow::Cow;
use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::{
    Color32, CornerRadius, Galley, Image, Painter, Rect, Response, Role, Sense, Stroke, StrokeKind,
    Ui, Vec2, WidgetInfo, WidgetText,
};

use crate::color::with_opacity;
use crate::{ControlSizes, ControlState, Size, Tokens, environment, paint, tokens};

/// A button's padding, `padding`, or three quarters of it in whole points
/// when `compact`, so its label lands on the pixel grid.
#[must_use]
pub(crate) fn compact_padding(padding: f32, compact: bool) -> f32 {
    if compact {
        (padding * 0.75).round()
    } else {
        padding
    }
}

/// What pressing a button does, which its style may show and dialogs act
/// on, like SwiftUI's `ButtonRole`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonRole {
    /// An ordinary action. The default.
    #[default]
    Normal,
    /// The main action of its group, such as a dialog's OK: the built-in
    /// styles draw it in the [`Tint::Primary`] colour.
    Primary,
    /// Deletes or discards something: drawn in [`Tint::Danger`].
    Destructive,
    /// Closes without acting, such as a dialog's Cancel.
    Cancel,
}

impl ButtonRole {
    /// The tint a button with this role takes when it names none.
    #[must_use]
    pub fn tint(self) -> Option<Tint> {
        match self {
            Self::Primary => Some(Tint::Primary),
            Self::Destructive => Some(Tint::Danger),
            Self::Normal | Self::Cancel => None,
        }
    }
}

/// One of the theme's colours to draw a button in, like SwiftUI's
/// `.tint(_:)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tint {
    /// The theme's primary colour.
    Primary,
    /// The quiet secondary colour.
    Secondary,
    /// Red, for destructive actions.
    Danger,
    /// The warning colour.
    Warning,
    /// The success colour.
    Success,
    /// The info colour.
    Info,
}

impl Tint {
    /// The theme's colours for this tint: its background, hover, active and
    /// foreground, for a style of your own.
    #[must_use]
    pub fn fill(self, theme: &crate::Colors) -> crate::Fill {
        match self {
            Self::Primary => theme.primary,
            Self::Secondary => theme.secondary,
            Self::Danger => theme.danger,
            Self::Warning => theme.warning,
            Self::Success => theme.success,
            Self::Info => theme.info,
        }
    }
}

/// How round a button's corners are, from the look's radius.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Rounded {
    /// Square corners.
    None,
    /// Half the look's radius.
    Small,
    /// The look's radius. The default.
    #[default]
    Medium,
    /// Twice the look's radius.
    Large,
    /// Fully round: a pill, or a circle for an icon-only button.
    Full,
    /// This many points.
    Points(f32),
}

/// The colours to draw one button in, instead of its style's, with
/// [`Button::colors`]: for a button whose colours are its own, such as an
/// icon on a call screen or a header over album art.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, play: egui::Image<'static>) {
/// use egui::Color32;
/// use fastframe_ui::{Button, ButtonColors, Rounded};
///
/// // A 56-point round play button, white on green.
/// let green = Color32::from_rgb(30, 215, 96);
/// ui.add(
///     Button::icon_only(play)
///         .tooltip("Play")
///         .height(56.0)
///         .icon_size(24.0)
///         .rounded(Rounded::Full)
///         .colors(ButtonColors {
///             background: green,
///             foreground: Color32::BLACK,
///             hover_background: green.gamma_multiply(0.9),
///             hover_foreground: Color32::BLACK,
///         }),
/// );
/// # }
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonColors {
    /// The background at rest. Transparent for a frameless button.
    pub background: Color32,
    /// The text and icon at rest.
    pub foreground: Color32,
    /// The background while hovered, pressed or selected.
    pub hover_background: Color32,
    /// The text and icon while hovered, pressed or selected.
    pub hover_foreground: Color32,
}

impl ButtonColors {
    /// The background and foreground for a button in `state`: the hover
    /// pair while it is hovered, pressed or selected (where a [`Fill`]
    /// picked by [`ControlState::fill`] takes its active colour for pressed
    /// and selected, these colours have none), both at half strength while
    /// disabled.
    ///
    /// [`Fill`]: crate::Fill
    #[must_use]
    pub fn for_state(&self, state: ControlState) -> (Color32, Color32) {
        let (fill, text) = if state.enabled && (state.hovered || state.pressed || state.selected) {
            (self.hover_background, self.hover_foreground)
        } else {
            (self.background, self.foreground)
        };
        if state.enabled {
            (fill, text)
        } else {
            (with_opacity(fill, 0.5), with_opacity(text, 0.5))
        }
    }
}

/// Draws a [`Button`], like SwiftUI's `ButtonStyle`.
///
/// The button does everything else: it measures its label, takes its
/// space, follows the pointer and keyboard, and tells screen readers what
/// it is. The style is handed all of that in a [`ButtonConfiguration`] and
/// paints it.
///
/// ```
/// use egui::{Color32, Stroke};
/// use fastframe_ui::{ButtonConfiguration, ButtonStyle};
///
/// /// A pill that fills in when hovered.
/// struct Pill;
///
/// impl ButtonStyle for Pill {
///     fn paint(&self, ui: &egui::Ui, button: &ButtonConfiguration<'_>) {
///         let theme = button.tokens();
///         let hovered = button.state.hovered || button.state.pressed;
///         let (fill, text) = if hovered {
///             (theme.primary.background, theme.primary.foreground)
///         } else {
///             (Color32::TRANSPARENT, theme.primary.background)
///         };
///         let radius = button.rect.height() / 2.0;
///         button.painter().rect_filled(button.rect, radius, fill);
///         button.painter().rect_stroke(
///             button.rect,
///             radius,
///             Stroke::new(1.0, theme.primary.background),
///             egui::StrokeKind::Inside,
///         );
///         button.paint_content(ui, text, false);
///     }
/// }
/// ```
pub trait ButtonStyle: Send + Sync + std::any::Any {
    /// Paints the button: its background, its content (usually with
    /// [`ButtonConfiguration::paint_content`]) and its focus ring.
    fn paint(&self, ui: &Ui, button: &ButtonConfiguration<'_>);

    /// The space left and right of a labelled button's content, in points:
    /// the look's padding for `size` ([`ControlSizes::paddings`](crate::ControlSizes::paddings)), three
    /// quarters of it when `compact`, in whole points. An icon-only button
    /// is always square.
    fn padding(&self, controls: &ControlSizes, size: Size, compact: bool) -> f32 {
        compact_padding(controls.paddings[size], compact)
    }

    /// The pointer to show over the button while it can be pressed.
    fn cursor(&self) -> Option<egui::CursorIcon> {
        None
    }

    /// The font the label is measured and laid out in, for a button of
    /// `size` drawn in `tint`. The look's text size for `size`, regular,
    /// by default.
    fn font(
        &self,
        ctx: &egui::Context,
        theme: &Tokens,
        size: Size,
        tint: Option<Tint>,
    ) -> egui::FontId {
        let _ = (ctx, tint);
        egui::FontId::proportional(theme.shape.controls.text_sizes[size])
    }

    /// Whether the halves of a split
    /// [`DropdownButton`](crate::DropdownButton) read as one button, with no
    /// fill, border or line between them. Then the chevron sits the look's
    /// gap from the label, as in a whole dropdown button; otherwise the
    /// caret is a square of its own. `false` by default; the built-in
    /// ghost, link and plain styles say `true`.
    fn seamless_split(&self) -> bool {
        false
    }

    /// Whether an icon-only button whose app gives it an icon size
    /// ([`Button::icon_size`]) and no height is as tall (and as wide) as
    /// its icon with the look's padding for its size round it, half on
    /// each side, rather than the look's height for its size. `false` by
    /// default; [`button_styles::FramelessIcon`] says `true`.
    fn fits_icon(&self) -> bool {
        false
    }

    /// The line between the halves of a split
    /// [`DropdownButton`](crate::DropdownButton), if the style draws one.
    fn split_divider(&self, theme: &Tokens, button: &ButtonConfiguration<'_>) -> Option<Color32> {
        let _ = (theme, button);
        None
    }
}

/// Everything a [`ButtonStyle`] needs to draw one button.
pub struct ButtonConfiguration<'a> {
    /// Where the button is.
    pub rect: Rect,
    /// Its widget id, the one its [`Response`](egui::Response) carries:
    /// for registering the control with something of the app's own, such
    /// as a focus outline it draws itself.
    pub id: egui::Id,
    /// What pressing it does.
    pub role: ButtonRole,
    /// The colour to draw it in: the one it names, or its role's.
    pub tint: Option<Tint>,
    /// Its size.
    pub size: Size,
    /// What it is doing: selected when it is the current choice or a
    /// toggle that is on.
    pub state: ControlState,
    /// It is busy: it shows a spinner and ignores presses.
    pub loading: bool,
    /// The radius its corners ask for, from [`Button::rounded`].
    pub corner_radius: f32,
    /// The colours it asks to be drawn in, from [`Button::colors`]; the
    /// style's own when `None`. [`paint_colors`](Self::paint_colors) draws
    /// them.
    pub colors: Option<ButtonColors>,
    tokens: Arc<Tokens>,
    painter: Painter,
    pixels_per_point: f32,
    label: Option<Arc<Galley>>,
    icon: Option<Image<'a>>,
    glyph: Option<Glyph>,
    content_width: f32,
    gap: f32,
    shift: f32,
    corners: Corners,
    edges: Edges,
    chevron: bool,
    icon_size: f32,
}

impl<'a> std::fmt::Debug for ButtonConfiguration<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ButtonConfiguration")
            .finish_non_exhaustive()
    }
}

impl ButtonConfiguration<'_> {
    /// The tokens the button is drawn with, the ones
    /// [`tokens`](crate::tokens) gives, looked up once for the button:
    /// a style reads them here rather than looking them up again.
    #[must_use]
    pub fn tokens(&self) -> &Tokens {
        &self.tokens
    }

    /// A painter clipped to the button, with room for a focus ring.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        &self.painter
    }

    /// The label, laid out in the button's font.
    #[must_use]
    pub fn label(&self) -> Option<&Arc<Galley>> {
        self.label.as_ref()
    }

    /// Whether it shows an icon (or a spinner while loading).
    #[must_use]
    pub fn has_icon(&self) -> bool {
        self.icon.is_some() || self.glyph.is_some() || self.loading
    }

    /// The corners to round, so a button inside a
    /// [`ButtonGroup`](crate::ButtonGroup) squares the ones it shares.
    #[must_use]
    pub fn corners(&self, radius: f32) -> CornerRadius {
        self.corners.radius(radius)
    }

    /// Fills the button's shape and, with `border`, outlines it, leaving
    /// out the edges a [`ButtonGroup`](crate::ButtonGroup) shares between
    /// buttons.
    pub fn paint_frame(&self, radius: f32, fill: Color32, border: Option<Color32>) {
        let rect = self.rect;
        let painter = &self.painter;
        let corner_radius = self.corners.radius(radius);
        let stroke = border.map_or(Stroke::NONE, |color| Stroke::new(1.0, color));
        // A ghost or link button at rest has neither: no shape for it.
        let filled = fill != Color32::TRANSPARENT;
        if self.edges == Edges::ALL {
            if filled || border.is_some() {
                painter.rect(rect, corner_radius, fill, stroke, StrokeKind::Inside);
            }
            return;
        }
        if filled {
            painter.rect_filled(rect, corner_radius, fill);
        }
        if border.is_some() {
            // Push the missing edges out of the clip, so the drawn ones
            // keep their rounded corners.
            let edges = self.edges;
            let outset = |on: bool| if on { 0.0 } else { 2.0 };
            let stroke_rect = Rect::from_min_max(
                rect.min - Vec2::new(outset(edges.left), outset(edges.top)),
                rect.max + Vec2::new(outset(edges.right), outset(edges.bottom)),
            );
            painter
                .with_clip_rect(rect.intersect(painter.clip_rect()))
                .rect_stroke(stroke_rect, corner_radius, stroke, StrokeKind::Inside);
        }
    }

    /// The theme's focus ring around the button, while it has focus from the keyboard.
    pub fn paint_focus_ring(&self, theme: &Tokens, radius: f32) {
        if self.state.keyboard_focused {
            paint::focus_ring(&self.painter, self.rect, radius, theme);
        }
    }

    /// Paints the button in the colours it asks for with
    /// [`Button::colors`], if it asks: its fill with `radius` corners and
    /// no border, its content, and its focus ring. Returns whether it did,
    /// so a style draws its own look otherwise:
    ///
    /// ```
    /// # use fastframe_ui::{ButtonConfiguration, ButtonStyle};
    /// # struct Mine;
    /// impl ButtonStyle for Mine {
    ///     fn paint(&self, ui: &egui::Ui, button: &ButtonConfiguration<'_>) {
    ///         if button.paint_colors(ui, button.tokens(), button.corner_radius) {
    ///             return;
    ///         }
    ///         // ...the style's own look.
    ///     }
    /// }
    /// ```
    pub fn paint_colors(&self, ui: &Ui, theme: &Tokens, radius: f32) -> bool {
        let Some(colors) = self.colors else {
            return false;
        };
        let (fill, text) = colors.for_state(self.state);
        self.paint_frame(radius, fill, None);
        self.paint_content(ui, text, false);
        self.paint_focus_ring(theme, radius);
        true
    }

    /// Paints the icon (or spinner) and label where they go, in `color`,
    /// the label underlined when `underline`.
    pub fn paint_content(&self, ui: &Ui, color: Color32, underline: bool) {
        self.paint_content_offset(ui, color, underline, Vec2::ZERO);
    }

    /// [`paint_content`](Self::paint_content) moved by `offset`, for a
    /// style whose face moves, such as a key that sinks while pressed.
    pub fn paint_content_offset(&self, ui: &Ui, color: Color32, underline: bool, offset: Vec2) {
        let rect = self.rect.translate(offset);
        let painter = &self.painter;
        let icon_size = Vec2::splat(self.icon_size);
        let start = rect.center().x - self.content_width / 2.0 + self.shift;
        let mut x = start;
        if self.chevron {
            let chevron = Rect::from_min_size(
                egui::pos2(
                    start + self.content_width - icon_size.x,
                    rect.center().y - icon_size.y / 2.0,
                ),
                icon_size,
            )
            .round_to_pixels(self.pixels_per_point);
            crate::dropdown_button::caret(painter, chevron, color);
        }
        if self.has_icon() {
            // On the pixel grid, so an icon an odd number of points wide
            // stays sharp.
            let icon_rect = Rect::from_min_size(
                egui::pos2(x, rect.center().y - icon_size.y / 2.0),
                icon_size,
            )
            .round_to_pixels(self.pixels_per_point);
            let has_label = self.label.is_some();
            let trailing =
                has_label && !self.loading && self.glyph.is_some_and(|glyph| glyph.trailing);
            if trailing {
                let text_width = self.label.as_ref().map_or(0.0, |galley| galley.size().x);
                let icon_rect = icon_rect.translate(Vec2::new(text_width + self.gap, 0.0));
                if let Some(glyph) = self.glyph {
                    (glyph.paint)(painter, icon_rect, color);
                }
            } else {
                if self.loading {
                    paint::spinner(ui, painter, icon_rect, color);
                } else if let Some(icon) = &self.icon {
                    icon.clone().tint(color).paint_at(ui, icon_rect);
                } else if let Some(glyph) = self.glyph {
                    (glyph.paint)(painter, icon_rect, color);
                }
                x += icon_size.x + if has_label { self.gap } else { 0.0 };
            }
        }
        if let Some(galley) = &self.label {
            let position = egui::pos2(x, paint::text_top(ui.ctx(), rect.center().y, galley));
            let text_rect = Rect::from_min_size(position, galley.size());
            painter.galley_with_override_text_color(position, galley.clone(), color);
            if underline {
                let y = text_rect.bottom() - 1.0;
                painter.hline(text_rect.x_range(), y, Stroke::new(1.0, color));
            }
        }
    }
}

/// The styles that draw gpui-kit's buttons.
///
/// Each reads the button's [`Tint`], which its [`ButtonRole`] gives when
/// the button names none.
pub mod button_styles {
    use egui::{Color32, Rect, Stroke, StrokeKind, Vec2};

    use super::{
        ButtonConfiguration, ButtonRole, ButtonStyle, Scheme, Tint, paint_scheme, split_divider,
    };
    use crate::color::with_opacity;
    use crate::{ControlSizes, Size, Tokens, TypeStyle, Weight, paint};

    /// gpui-kit's standard button, and the default: outlined, or filled
    /// with its tint.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Standard;

    /// An outline with a faint wash of its tint, and the tint's colour for
    /// its text. Untinted, just the outline.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Outline;

    /// No fill until hovered, for toolbars and quiet actions.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Ghost;

    /// An underlined link, with no padding.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Link;

    /// Plain text that dims while pressed, with no padding.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Plain;

    /// A pill, rounded to its height with a semibold label: filled with
    /// the primary colour for the primary action (tinted
    /// [`Tint::Primary`] or in the [`ButtonRole::Primary`] role), outlined
    /// in muted ink that turns to the text colour under the pointer
    /// otherwise. Extracted from ZapFast's and Spotifast's main buttons.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Pill;

    /// The button's icon bare, with no frame, at the button's icon size
    /// (its [`icon_size`](crate::Button::icon_size), else the look's for
    /// its [`Size`]): in `color`, in `hover` under the pointer or with
    /// focus, half as strong while disabled, and a little smaller while
    /// pressed. The image is drawn into that square, so its own size does
    /// not matter. Each one carries its colours, so it is set per button
    /// with [`Button::style`](crate::Button::style) rather than in a look.
    /// Extracted from ZapFast's and Spotifast's icon buttons.
    ///
    /// An icon-only button given an icon size and no height is as tall
    /// and as wide as the icon with the look's padding for its size round
    /// it ([`ControlSizes::paddings`](crate::ControlSizes::paddings), half
    /// on each side), at any icon size; with no icon size it is the look's
    /// height for its size, as other buttons are.
    ///
    /// ```
    /// # fn ui(ui: &mut egui::Ui, add: egui::Image<'static>, close: egui::Image<'static>) {
    /// use egui::Color32;
    /// use fastframe_ui::{Button, button_styles::FramelessIcon};
    ///
    /// static BARE: FramelessIcon = FramelessIcon {
    ///     color: Color32::GRAY,
    ///     hover: Color32::WHITE,
    /// };
    /// // A 22-point icon with the look's padding round it.
    /// ui.add(Button::icon_only(add).icon_size(22.0).style(&BARE));
    /// // An 18-point icon in a 30-point square.
    /// ui.add(Button::icon_only(close).icon_size(18.0).height(30.0).style(&BARE));
    /// # }
    /// ```
    #[derive(Clone, Copy, Debug)]
    pub struct FramelessIcon {
        /// Its colour at rest.
        pub color: Color32,
        /// Its colour under the pointer or with focus.
        pub hover: Color32,
    }

    /// How much a pressed [`FramelessIcon`] shrinks.
    const PRESSED_SCALE: f32 = 0.92;

    fn tinted(tint: Option<Tint>) -> Scheme {
        tint.map_or(Scheme::Default, Scheme::from)
    }

    impl ButtonStyle for Standard {
        fn paint(&self, ui: &egui::Ui, button: &ButtonConfiguration<'_>) {
            paint_scheme(ui, button, tinted(button.tint), false);
        }

        fn split_divider(
            &self,
            theme: &Tokens,
            button: &ButtonConfiguration<'_>,
        ) -> Option<Color32> {
            split_divider(theme, tinted(button.tint), button.state.enabled)
        }
    }

    impl ButtonStyle for Outline {
        fn paint(&self, ui: &egui::Ui, button: &ButtonConfiguration<'_>) {
            paint_scheme(ui, button, tinted(button.tint), true);
        }
    }

    impl ButtonStyle for Ghost {
        fn seamless_split(&self) -> bool {
            true
        }

        fn paint(&self, ui: &egui::Ui, button: &ButtonConfiguration<'_>) {
            paint_scheme(ui, button, Scheme::Ghost, false);
        }
    }

    impl ButtonStyle for Link {
        fn seamless_split(&self) -> bool {
            true
        }

        fn paint(&self, ui: &egui::Ui, button: &ButtonConfiguration<'_>) {
            paint_scheme(ui, button, Scheme::Link, false);
        }

        fn padding(&self, _: &ControlSizes, _: Size, _: bool) -> f32 {
            0.0
        }

        fn cursor(&self) -> Option<egui::CursorIcon> {
            Some(egui::CursorIcon::PointingHand)
        }
    }

    impl ButtonStyle for Plain {
        fn seamless_split(&self) -> bool {
            true
        }

        fn paint(&self, ui: &egui::Ui, button: &ButtonConfiguration<'_>) {
            paint_scheme(ui, button, Scheme::Text, false);
        }

        fn padding(&self, _: &ControlSizes, _: Size, _: bool) -> f32 {
            0.0
        }

        fn cursor(&self) -> Option<egui::CursorIcon> {
            Some(egui::CursorIcon::PointingHand)
        }
    }

    impl ButtonStyle for Pill {
        fn paint(&self, ui: &egui::Ui, button: &ButtonConfiguration<'_>) {
            let theme = button.tokens();
            let radius = button.rect.height() / 2.0;
            if button.paint_colors(ui, theme, radius) {
                return;
            }
            let state = button.state;
            let hovered = state.enabled && state.hovered;
            let primary = button.tint == Some(Tint::Primary) || button.role == ButtonRole::Primary;
            let text = if primary {
                let fill = if hovered {
                    theme.primary.hover
                } else {
                    theme.primary.background
                };
                button.paint_frame(radius, fill, None);
                theme.primary.foreground
            } else {
                let edge = if hovered {
                    theme.foreground
                } else {
                    theme.muted_foreground
                };
                button.painter().rect_stroke(
                    button.rect,
                    radius,
                    Stroke::new(1.0, edge),
                    StrokeKind::Inside,
                );
                theme.foreground
            };
            let text = if state.enabled {
                text
            } else {
                with_opacity(text, 0.5)
            };
            button.paint_focus_ring(theme, radius);
            button.paint_content(ui, text, false);
        }

        fn font(
            &self,
            ctx: &egui::Context,
            theme: &Tokens,
            size: Size,
            _tint: Option<Tint>,
        ) -> egui::FontId {
            TypeStyle::new(theme.shape.controls.text_sizes[size], Weight::SemiBold).font_id(ctx)
        }
    }

    impl FramelessIcon {
        /// The icon's colour in `state`.
        pub(super) fn tint(&self, state: crate::ControlState) -> Color32 {
            if !state.enabled {
                with_opacity(self.color, 0.5)
            } else if state.hovered || state.focused {
                self.hover
            } else {
                self.color
            }
        }
    }

    impl ButtonStyle for FramelessIcon {
        fn paint(&self, ui: &egui::Ui, button: &ButtonConfiguration<'_>) {
            let state = button.state;
            let size = if state.pressed && state.enabled {
                button.icon_size * PRESSED_SCALE
            } else {
                button.icon_size
            };
            let rect = Rect::from_center_size(button.rect.center(), Vec2::splat(size));
            if let Some(icon) = &button.icon {
                icon.clone().tint(self.tint(state)).paint_at(ui, rect);
            }
            if state.keyboard_focused {
                paint::focus_ring(
                    button.painter(),
                    button.rect,
                    button.corner_radius,
                    button.tokens(),
                );
            }
        }

        fn fits_icon(&self) -> bool {
            true
        }
    }
}

/// gpui-kit's colour schemes, which the built-in styles draw with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Scheme {
    #[default]
    Default,
    Primary,
    Secondary,
    Danger,
    Warning,
    Success,
    Info,
    Ghost,
    Link,
    Text,
}

impl From<Tint> for Scheme {
    fn from(tint: Tint) -> Self {
        match tint {
            Tint::Primary => Self::Primary,
            Tint::Secondary => Self::Secondary,
            Tint::Danger => Self::Danger,
            Tint::Warning => Self::Warning,
            Tint::Success => Self::Success,
            Tint::Info => Self::Info,
        }
    }
}

/// Paints `button` in gpui-kit's `scheme`, outlined when `outline`.
fn paint_scheme(ui: &Ui, button: &ButtonConfiguration<'_>, scheme: Scheme, outline: bool) {
    let theme = button.tokens();
    if button.paint_colors(ui, theme, button.corner_radius) {
        return;
    }
    let s = button.state;
    let state = if !s.enabled {
        State::Disabled
    } else if s.selected {
        State::Selected
    } else if button.loading {
        State::Normal
    } else if s.pressed {
        State::Active
    } else if s.hovered {
        State::Hovered
    } else {
        State::Normal
    };
    let mut look = look(theme, scheme, outline, state);
    if button.loading {
        look = Look {
            background: with_opacity(look.background, 0.6),
            border: with_opacity(look.border, 0.6),
            foreground: with_opacity(look.foreground, 0.6),
            ..look
        };
    }
    if let Some(color) = tinted_text(theme, scheme, button.tint, s) {
        look.foreground = color;
    }
    let bordered = scheme == Scheme::Default || outline;
    button.paint_frame(
        button.corner_radius,
        look.background,
        bordered.then_some(look.border),
    );
    button.paint_focus_ring(theme, button.corner_radius);
    button.paint_content(ui, look.foreground, look.underline);
}

/// The text colour of a text-only scheme (ghost, link, plain) with a
/// tint: the tint's colour, so a destructive ghost or link still reads as
/// destructive, as a destructive borderless button does in SwiftUI. `None`
/// keeps the scheme's own colour.
fn tinted_text(
    theme: &Tokens,
    scheme: Scheme,
    tint: Option<Tint>,
    state: ControlState,
) -> Option<Color32> {
    let text_only = matches!(scheme, Scheme::Ghost | Scheme::Link | Scheme::Text);
    let tint = tint.filter(|tint| *tint != Tint::Secondary)?;
    if !text_only || !state.enabled {
        return None;
    }
    let color = tint.fill(theme).background;
    Some(if state.pressed && scheme == Scheme::Text {
        with_opacity(color, 0.7)
    } else {
        color
    })
}

/// The line between a filled split button's halves, which share one fill
/// and no border: the text colour at 35% (Solco). Bordered and plain
/// schemes have none.
pub(crate) fn split_divider(theme: &Tokens, scheme: Scheme, enabled: bool) -> Option<Color32> {
    if matches!(
        scheme,
        Scheme::Default | Scheme::Ghost | Scheme::Link | Scheme::Text
    ) {
        return None;
    }
    let state = if enabled {
        State::Normal
    } else {
        State::Disabled
    };
    Some(with_opacity(
        look(theme, scheme, false, state).foreground,
        0.35,
    ))
}

/// A clickable button with a label, an icon, or both.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Button, ButtonRole, Size, Tint, UiExt, button_styles};
///
/// if ui.add(Button::primary("Save")).clicked() {}
/// ui.add(Button::new("Delete").role(ButtonRole::Destructive).size(Size::Small));
/// ui.add(Button::new("Archive").style(&button_styles::Outline));
/// ui.add(Button::new("Deploy").tint(Tint::Success));
/// ui.add(Button::new("Syncing").loading(true));
///
/// // Every button in here, unless it picks its own style.
/// ui.button_style(button_styles::Ghost, |ui| {
///     ui.add(Button::new("Cut"));
///     ui.add(Button::new("Copy"));
/// });
/// # }
/// ```
#[must_use = "add it with `ui.add(button)`"]
pub struct Button<'a> {
    label: Option<WidgetText>,
    icon: Option<Image<'a>>,
    role: ButtonRole,
    tint: Option<Tint>,
    style: Option<&'a (dyn ButtonStyle + 'static)>,
    size: Option<Size>,
    rounded: Rounded,
    selected: bool,
    disabled: bool,
    loading: bool,
    compact: bool,
    min_width: f32,
    corners: Corners,
    edges: Edges,
    glyph: Option<Glyph>,
    leading: Option<f32>,
    trailing: Option<f32>,
    accessibility_label: Option<Cow<'a, str>>,
    tooltip: Option<WidgetText>,
    chevron: bool,
    height: Option<f32>,
    icon_size: Option<f32>,
    colors: Option<ButtonColors>,
}

impl<'a> std::fmt::Debug for Button<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Button").finish_non_exhaustive()
    }
}

/// Which corners of a button are rounded, for a button inside a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Corners {
    pub(crate) top_left: bool,
    pub(crate) top_right: bool,
    pub(crate) bottom_left: bool,
    pub(crate) bottom_right: bool,
}

impl Corners {
    pub(crate) const ALL: Self = Self {
        top_left: true,
        top_right: true,
        bottom_left: true,
        bottom_right: true,
    };

    fn radius(self, radius: f32) -> CornerRadius {
        let r = |on: bool| if on { radius } else { 0.0 };
        CornerRadius {
            nw: r(self.top_left).round() as u8,
            ne: r(self.top_right).round() as u8,
            sw: r(self.bottom_left).round() as u8,
            se: r(self.bottom_right).round() as u8,
        }
    }
}

/// Which edges of a bordered button draw their border, so buttons in a
/// group share one line between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Edges {
    pub(crate) left: bool,
    pub(crate) top: bool,
    pub(crate) right: bool,
    pub(crate) bottom: bool,
}

impl Edges {
    pub(crate) const ALL: Self = Self {
        left: true,
        top: true,
        right: true,
        bottom: true,
    };
}

/// An icon drawn with the painter into a square, in the given colour.
pub(crate) type GlyphFn = fn(&egui::Painter, Rect, Color32);

/// A painted icon in place of an image, before or after the label.
#[derive(Clone, Copy)]
struct Glyph {
    paint: GlyphFn,
    trailing: bool,
}

/// The style a button draws with: its own, or the one around it.
pub(crate) type ResolvedStyle<'a> = environment::Styled<'a, dyn ButtonStyle>;

impl<'a> Button<'a> {
    /// A button with a label.
    pub fn new(label: impl Into<WidgetText>) -> Self {
        Self {
            label: Some(label.into()),
            ..Self::empty()
        }
    }

    /// A button for the main action: [`ButtonRole::Primary`].
    pub fn primary(label: impl Into<WidgetText>) -> Self {
        Self::new(label).role(ButtonRole::Primary)
    }

    /// A button that deletes or discards: [`ButtonRole::Destructive`].
    pub fn destructive(label: impl Into<WidgetText>) -> Self {
        Self::new(label).role(ButtonRole::Destructive)
    }

    /// A button drawn with [`button_styles::Ghost`].
    pub fn ghost(label: impl Into<WidgetText>) -> Self {
        Self::new(label).style(&button_styles::Ghost)
    }

    /// A square button showing only an icon. Give it a
    /// [`tooltip`](Self::tooltip) or an
    /// [`accessibility_label`](Self::accessibility_label), so screen
    /// readers have a name to announce.
    pub fn icon_only(icon: impl Into<Image<'a>>) -> Self {
        Self {
            icon: Some(icon.into()),
            ..Self::empty()
        }
    }

    /// A square button showing only a painted icon.
    pub(crate) fn glyph_only(paint: GlyphFn) -> Self {
        Self {
            glyph: Some(Glyph {
                paint,
                trailing: false,
            }),
            ..Self::empty()
        }
    }

    fn empty() -> Self {
        Self {
            label: None,
            icon: None,
            role: ButtonRole::Normal,
            tint: None,
            style: None,
            size: None,
            rounded: Rounded::Medium,
            selected: false,
            disabled: false,
            loading: false,
            compact: false,
            min_width: 0.0,
            corners: Corners::ALL,
            edges: Edges::ALL,
            glyph: None,
            leading: None,
            trailing: None,
            accessibility_label: None,
            tooltip: None,
            chevron: false,
            height: None,
            icon_size: None,
            colors: None,
        }
    }

    /// The name screen readers announce, for a button whose label does
    /// not say what it does, or that has none
    /// ([`icon_only`](Self::icon_only)).
    pub fn accessibility_label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Text shown in a [`Tooltip`](crate::Tooltip) while the pointer rests
    /// on it. With no label or
    /// [`accessibility_label`](Self::accessibility_label), it is also the
    /// name screen readers announce, so an icon-only button has one.
    pub fn tooltip(mut self, text: impl Into<WidgetText>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// The name screen readers announce: the label, `label` once it is
    /// laid out, else the accessibility label, else the tooltip's text.
    fn accessible_name(&self, label: Option<&str>) -> String {
        if let Some(label) = label.or_else(|| self.label.as_ref().map(WidgetText::text)) {
            return label.to_owned();
        }
        self.accessibility_label
            .as_deref()
            .map(str::to_owned)
            .or_else(|| self.tooltip.as_ref().map(|text| text.text().to_owned()))
            .unwrap_or_default()
    }

    /// What pressing it does.
    pub fn role(mut self, role: ButtonRole) -> Self {
        self.role = role;
        self
    }

    /// The colour to draw it in, instead of its role's.
    pub fn tint(mut self, tint: Tint) -> Self {
        self.tint = Some(tint);
        self
    }

    /// Draws it with `style` instead of the style set around it.
    pub fn style(mut self, style: &'a (dyn ButtonStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// The size, instead of the one set around it with
    /// [`UiExt::control_size`](crate::UiExt::control_size).
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// This many points tall, instead of its size's height: a circle of any
    /// size with [`Rounded::Full`] and [`icon_only`](Self::icon_only). Its
    /// text, padding and gaps stay its [`Size`]'s.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Draws its icon (and chevron) this many points across, instead of
    /// its size's icon size.
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = Some(size);
        self
    }

    /// Draws it in these colours instead of its style's: its fill and text,
    /// and the pair it takes while hovered, pressed or selected. The
    /// built-in styles then draw a plain shape with no border, in the
    /// style's corners and font; disabled, it fades to half.
    pub fn colors(mut self, colors: ButtonColors) -> Self {
        self.colors = Some(colors);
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

    /// How round the corners are.
    pub fn rounded(mut self, rounded: Rounded) -> Self {
        self.rounded = rounded;
        self
    }

    /// An icon before the label.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Draws the button pressed in, for a toggle or the current choice.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Greys the button out and ignores clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows a spinner, dims the button and ignores clicks while `true`.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// A chevron after the content, for a button that opens a menu or a
    /// list, as a [`DropdownButton`](crate::DropdownButton)'s caret: in the
    /// text colour at 75%, the look's gap after the label or icon.
    pub fn chevron(mut self) -> Self {
        self.chevron = true;
        self
    }

    /// Tighter padding, for toolbars.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// At least this wide, in points.
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    /// Rounds only these corners, for a button inside a group.
    pub(crate) fn corners(mut self, corners: Corners) -> Self {
        self.corners = corners;
        self
    }

    /// Borders only these edges, for a button inside a group.
    pub(crate) fn edges(mut self, edges: Edges) -> Self {
        self.edges = edges;
        self
    }

    /// The space before and after the content, instead of the style's
    /// padding on that side, for the halves of a split
    /// [`DropdownButton`](crate::DropdownButton), which together measure
    /// as one button with its chevron.
    pub(crate) fn padding_sides(mut self, leading: Option<f32>, trailing: Option<f32>) -> Self {
        self.leading = leading;
        self.trailing = trailing;
        self
    }

    /// A painted icon instead of an image: before the label, or after it
    /// when `trailing`.
    pub(crate) fn glyph(mut self, paint: GlyphFn, trailing: bool) -> Self {
        self.glyph = Some(Glyph { paint, trailing });
        self
    }

    /// Whether the button leaves its look to the style around it and has
    /// no tint, so a toolbar may give it its own quiet style.
    pub(crate) fn has_default_look(&self) -> bool {
        self.style.is_none() && self.resolved_tint().is_none()
    }

    /// The role, tint, style and size, for a control built from this
    /// button that matches it.
    pub(crate) fn look_parts(
        &self,
    ) -> (
        ButtonRole,
        Option<Tint>,
        Option<&'a (dyn ButtonStyle + 'static)>,
        Option<Size>,
    ) {
        (self.role, self.tint, self.style, self.size)
    }

    /// Takes the role, tint, style and size [`Self::look_parts`] gave.
    pub(crate) fn with_look_parts(
        mut self,
        (role, tint, style, size): (
            ButtonRole,
            Option<Tint>,
            Option<&'a (dyn ButtonStyle + 'static)>,
            Option<Size>,
        ),
    ) -> Self {
        self.role = role;
        self.tint = tint;
        self.style = style;
        self.size = size;
        self
    }

    /// Its height and icon size: its own, or its size's. An icon-only
    /// button in a style that fits its icon ([`ButtonStyle::fits_icon`])
    /// is its own icon size and the look's padding tall.
    fn measures(&self, style: &dyn ButtonStyle, controls: &ControlSizes, size: Size) -> (f32, f32) {
        let height = self.height.unwrap_or_else(|| match self.icon_size {
            Some(icon) if self.label.is_none() && !self.chevron && style.fits_icon() => {
                icon + controls.paddings[size]
            }
            _ => controls.heights[size],
        });
        (
            height,
            self.icon_size.unwrap_or_else(|| controls.icon_sizes[size]),
        )
    }

    fn resolved_tint(&self) -> Option<Tint> {
        self.tint.or_else(|| self.role.tint())
    }

    pub(crate) fn resolved_size(&self, ctx: &egui::Context) -> Size {
        self.size
            .or_else(|| environment::control_size(ctx))
            .unwrap_or_default()
    }

    /// The style it draws with: its own, the one set around it, or
    /// [`button_styles::Standard`].
    pub(crate) fn resolved_style(&self, ctx: &egui::Context) -> ResolvedStyle<'a> {
        environment::style::<environment::ButtonStyleKey>(ctx, self.style, &button_styles::Standard)
    }

    /// The width and height the button takes, before any `min_width` a
    /// group adds.
    pub(crate) fn desired_size(&self, ui: &Ui) -> Vec2 {
        let size = self.resolved_size(ui.ctx());
        let theme = tokens(ui.ctx());
        let controls = theme.shape.controls;
        let style = self.resolved_style(ui.ctx());
        let font = style.font(ui.ctx(), &theme, size, self.resolved_tint());
        let width = self.label.as_ref().map(|label| {
            label
                .clone()
                .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, font)
                .size()
                .x
        });
        let layout = self.layout(&*style, &controls, size, width);
        Vec2::new(layout.width, self.measures(&*style, &controls, size).0)
    }

    /// The configuration a style would draw this button with in `rect`,
    /// at rest, for a control that asks the style about it.
    pub(crate) fn configuration(&self, ui: &Ui, rect: Rect) -> ButtonConfiguration<'a> {
        let size = self.resolved_size(ui.ctx());
        let theme = tokens(ui.ctx());
        let style = self.resolved_style(ui.ctx());
        let (height, icon_size) = self.measures(&*style, &theme.shape.controls, size);
        ButtonConfiguration {
            rect,
            id: ui.next_auto_id(),
            role: self.role,
            tint: self.resolved_tint(),
            size,
            state: ControlState {
                enabled: ui.is_enabled() && !self.disabled,
                selected: self.selected,
                ..ControlState::default()
            },
            loading: self.loading,
            corner_radius: corner_radius(&theme, self.rounded, height),
            tokens: theme,
            painter: ui.painter().clone(),
            pixels_per_point: ui.pixels_per_point(),
            label: None,
            icon: None,
            glyph: None,
            content_width: 0.0,
            gap: 0.0,
            shift: 0.0,
            corners: self.corners,
            edges: self.edges,
            chevron: self.chevron,
            icon_size,
            colors: self.colors,
        }
    }

    fn layout(
        &self,
        style: &dyn ButtonStyle,
        controls: &ControlSizes,
        size: Size,
        text_width: Option<f32>,
    ) -> ButtonLayout {
        let (height, icon_size) = self.measures(style, controls, size);
        let has_label = text_width.is_some();
        let has_icon = self.icon.is_some() || self.glyph.is_some() || self.loading;
        let sided = self.leading.is_some() || self.trailing.is_some() || self.chevron;
        let (leading, trailing) = if has_label || sided {
            let padding = style.padding(controls, size, self.compact);
            (
                self.leading.unwrap_or(padding),
                self.trailing.unwrap_or(padding),
            )
        } else {
            (0.0, 0.0)
        };
        let gap = controls.gaps[size];
        let chevron = match (self.chevron, has_icon || has_label) {
            (false, _) => 0.0,
            (true, true) => gap + icon_size,
            (true, false) => icon_size,
        };
        let content_width = text_width.unwrap_or(0.0)
            + if has_icon { icon_size } else { 0.0 }
            + if has_icon && has_label { gap } else { 0.0 }
            + chevron;
        // Whole points, so the next control starts on the pixel grid.
        let width = if has_label || sided {
            (content_width + leading + trailing)
                .ceil()
                .max(self.min_width)
        } else {
            height.max(self.min_width)
        };
        ButtonLayout {
            width,
            content_width,
            gap,
            shift: (leading - trailing) / 2.0,
        }
    }
}

/// Where a button's content goes.
struct ButtonLayout {
    width: f32,
    content_width: f32,
    gap: f32,
    /// How far right of the middle the content sits, when one side has
    /// more padding than the other.
    shift: f32,
}

/// The colours a button draws with in one state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Look {
    pub(crate) background: Color32,
    pub(crate) border: Color32,
    pub(crate) foreground: Color32,
    pub(crate) underline: bool,
}

/// A button's state, as gpui-kit styles it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Normal,
    Hovered,
    Active,
    Selected,
    Disabled,
}

/// The colours of `variant` in `state`, following gpui-kit's
/// `Scheme` styles.
pub(crate) fn look(theme: &crate::Colors, variant: Scheme, outline: bool, state: State) -> Look {
    use Scheme as V;
    let transparent = Color32::TRANSPARENT;
    let fills = &theme.button;
    let fill = match variant {
        V::Default => Some(fills.default),
        V::Primary => Some(fills.primary),
        V::Secondary => Some(fills.secondary),
        V::Danger => Some(fills.danger),
        V::Warning => Some(fills.warning),
        V::Success => Some(fills.success),
        V::Info => Some(fills.info),
        V::Ghost | V::Link | V::Text => None,
    };
    // The status colour an outlined button tints itself with.
    let status = match variant {
        V::Primary => Some(theme.primary),
        V::Secondary => Some(theme.secondary),
        V::Danger => Some(theme.danger),
        V::Warning => Some(theme.warning),
        V::Success => Some(theme.success),
        V::Info => Some(theme.info),
        V::Default | V::Ghost | V::Link | V::Text => None,
    };
    let outline_background = |state: State| match (variant, status) {
        (V::Default, _) => match state {
            State::Hovered => fills.default.hover,
            State::Active | State::Selected => fills.default.active,
            _ => transparent,
        },
        (_, Some(status)) => match state {
            State::Hovered => with_opacity(status.hover, 0.2),
            State::Active | State::Selected => with_opacity(status.active, 0.4),
            _ => with_opacity(status.background, 0.1),
        },
        _ => transparent,
    };
    let text = match variant {
        V::Default => fills.default.foreground,
        V::Secondary if outline => theme.secondary.foreground,
        V::Primary | V::Danger | V::Warning | V::Success | V::Info if outline => {
            status.map_or(theme.foreground, |status| outline_ink(theme, status))
        }
        V::Primary | V::Secondary | V::Danger | V::Warning | V::Success | V::Info => {
            fill.map_or(theme.foreground, |fill| fill.foreground)
        }
        V::Ghost => theme.secondary.foreground,
        V::Link => theme.link.rest,
        V::Text => with_opacity(theme.foreground, 0.9),
    };
    let border = match variant {
        V::Default => theme.input,
        V::Secondary => theme.border,
        V::Primary => theme.primary.background,
        V::Danger | V::Warning | V::Success | V::Info => {
            let status = status.map_or(transparent, |status| status.background);
            if outline {
                with_opacity(status, 0.4)
            } else {
                fill.map_or(transparent, |fill| fill.background)
            }
        }
        V::Ghost | V::Link | V::Text => transparent,
    };
    let underline = variant == V::Link;

    match state {
        State::Normal => Look {
            background: if outline {
                outline_background(State::Normal)
            } else {
                fill.map_or(transparent, |fill| fill.background)
            },
            border,
            foreground: text,
            underline,
        },
        State::Hovered => Look {
            background: if outline && fill.is_some() {
                outline_background(State::Hovered)
            } else {
                match variant {
                    V::Ghost => {
                        if theme.dark {
                            with_opacity(theme.accent, 0.5)
                        } else {
                            theme.accent
                        }
                    }
                    V::Link | V::Text => transparent,
                    _ => fill.map_or(transparent, |fill| fill.hover),
                }
            },
            border,
            foreground: match variant {
                V::Link => theme.link.hover,
                V::Text => theme.foreground,
                V::Ghost => theme.accent_foreground,
                _ => text,
            },
            underline,
        },
        State::Active => Look {
            background: if outline && fill.is_some() {
                outline_background(State::Active)
            } else {
                match variant {
                    V::Ghost => fills.default.active,
                    V::Link | V::Text => transparent,
                    _ => fill.map_or(transparent, |fill| fill.active),
                }
            },
            border,
            foreground: match variant {
                V::Link => theme.link.active,
                V::Text => with_opacity(theme.foreground, 0.7),
                _ => text,
            },
            underline,
        },
        State::Selected => {
            if outline {
                let active = look(theme, variant, true, State::Active);
                Look {
                    foreground: text,
                    ..active
                }
            } else {
                match (variant, held_fill(theme, variant)) {
                    // Held down: the solid fill, darker in light and
                    // lighter in dark, never a pale wash.
                    (_, Some(solid)) => Look {
                        background: solid.selected(theme.dark),
                        border: if variant == V::Default {
                            border
                        } else {
                            solid.selected(theme.dark)
                        },
                        foreground: solid.foreground,
                        underline,
                    },
                    (V::Ghost, None) => Look {
                        background: theme.secondary.active,
                        border,
                        foreground: text,
                        underline,
                    },
                    _ => Look {
                        background: transparent,
                        border,
                        foreground: match variant {
                            V::Link => theme.link.active,
                            _ => with_opacity(theme.foreground, 0.7),
                        },
                        underline,
                    },
                }
            }
        }
        State::Disabled => {
            let foreground = with_opacity(theme.muted_foreground, 0.5);
            let (background, border) = if outline {
                (
                    with_opacity(outline_background(State::Normal), 0.5),
                    with_opacity(border, 0.5),
                )
            } else {
                match variant {
                    V::Default => (
                        with_opacity(fills.default.background, 0.5),
                        with_opacity(theme.input, 0.5),
                    ),
                    V::Secondary => (fills.secondary.background, fills.secondary.background),
                    V::Ghost | V::Link | V::Text => (transparent, transparent),
                    _ => {
                        let base = fill.map_or(transparent, |fill| fill.background);
                        (with_opacity(base, 0.15), with_opacity(base, 0.15))
                    }
                }
            };
            Look {
                background,
                border,
                foreground,
                underline,
            }
        }
    }
}

/// An outlined button's text: its status colour, or a shade deeper
/// where that would not read on the wash it shows while pressed.
fn outline_ink(theme: &crate::Colors, status: crate::Fill) -> Color32 {
    use crate::color::{blend, readable};
    let page = blend(Color32::BLACK, theme.background);
    let pressed = blend(page, with_opacity(status.active, 0.4));
    readable(
        blend(page, status.background),
        pressed,
        crate::ContrastIssue::TEXT,
    )
}

/// The solid fill a selected button of `variant` is held down in: the
/// button's own fill when it is opaque, else its status colour's (a
/// tinted button gpui-kit draws as a wash), with the page under an
/// untinted one's see-through fill. `None` for the text-only schemes.
pub(crate) fn held_fill(theme: &crate::Colors, variant: Scheme) -> Option<crate::Fill> {
    use Scheme as V;
    let fills = &theme.button;
    let (fill, status) = match variant {
        V::Default => {
            let fill = fills.default;
            return Some(crate::Fill {
                background: crate::color::blend(theme.background, fill.background),
                ..fill
            });
        }
        V::Primary => (fills.primary, theme.primary),
        V::Secondary => (fills.secondary, theme.secondary),
        V::Danger => (fills.danger, theme.danger),
        V::Warning => (fills.warning, theme.warning),
        V::Success => (fills.success, theme.success),
        V::Info => (fills.info, theme.info),
        V::Ghost | V::Link | V::Text => return None,
    };
    Some(if fill.background.a() == u8::MAX {
        fill
    } else {
        status
    })
}

fn corner_radius(theme: &Tokens, rounded: Rounded, height: f32) -> f32 {
    match rounded {
        Rounded::None => 0.0,
        Rounded::Small => theme.shape.radius * 0.5,
        Rounded::Medium => theme.shape.radius,
        Rounded::Large => theme.shape.radius * 2.0,
        Rounded::Full => height / 2.0,
        Rounded::Points(points) => points,
    }
}

/// A button measured, before it is placed.
struct Measured<'a> {
    theme: Arc<Tokens>,
    size: Size,
    style: ResolvedStyle<'a>,
    height: f32,
    icon_size: f32,
    galley: Option<Arc<Galley>>,
    layout: ButtonLayout,
    enabled: bool,
    interactive: bool,
}

impl Measured<'_> {
    fn size(&self) -> Vec2 {
        Vec2::new(self.layout.width, self.height)
    }

    fn sense(&self) -> Sense {
        if self.interactive {
            Sense::click()
        } else {
            Sense::hover()
        }
    }
}

impl<'a> Button<'a> {
    /// Draws the button at its own size, centred in `rect`, without
    /// taking space in `ui`'s layout or making a Ui for it, and senses it
    /// as `id`: for a button placed by hand, such as one in a table's
    /// [painted](crate::Column::painted) cell named by the cell's id
    /// ([`TableCell::id`](crate::TableCell::id)). Give `id` a salt for
    /// each button in one place.
    ///
    /// ```
    /// # fn ui(ui: &mut egui::Ui, rect: egui::Rect) {
    /// use fastframe_ui::Button;
    ///
    /// let id = ui.scope_id().with("more");
    /// if Button::new("More").show_at(ui, id, rect).clicked() {
    ///     // ...
    /// }
    /// # }
    /// ```
    pub fn show_at(mut self, ui: &Ui, id: egui::Id, rect: Rect) -> Response {
        let measured = self.measure(ui);
        let rect = Rect::from_center_size(rect.center(), measured.size());
        let response = ui.interact(rect, id, measured.sense());
        self.draw(ui, measured, rect, response)
    }

    /// [`show_at`](Self::show_at), sensing the whole of `cell`: the button
    /// is painted at its own size centred in `cell`, but its response
    /// (hover, clicks, focus, the tooltip's anchor) covers the cell, so a
    /// click at the cell's edge presses it. It is what `ui.add(button)`
    /// gives in a Ui that fills `cell` with
    /// [`Layout::centered_and_justified`](egui::Layout::centered_and_justified),
    /// pixel for pixel, without making that Ui: for a button smaller than
    /// the cell it sits in, such as a transport's or a table row's icon.
    ///
    /// ```
    /// # fn ui(ui: &mut egui::Ui, cell: egui::Rect, heart: egui::Image<'static>) {
    /// use fastframe_ui::Button;
    ///
    /// let id = ui.scope_id().with("like");
    /// let like = Button::icon_only(heart).tooltip("Like");
    /// if like.show_in_cell(ui, id, cell).clicked() {
    ///     // ...
    /// }
    /// # }
    /// ```
    pub fn show_in_cell(mut self, ui: &Ui, id: egui::Id, cell: Rect) -> Response {
        let measured = self.measure(ui);
        // As a centred, justified layout places it (on egui's grid of
        // 1/32 point), so it senses the same rect and lands on the same
        // pixels.
        let cell = cell.round_ui();
        let rect = egui::Align2::CENTER_CENTER
            .align_size_within_rect(measured.size(), cell)
            .round_ui();
        let response = ui.interact(cell, id, measured.sense());
        self.draw(ui, measured, rect, response)
    }

    /// Lays the button's label out, taking it, and works out its size.
    fn measure(&mut self, ui: &Ui) -> Measured<'a> {
        let theme = tokens(ui.ctx());
        let size = self.resolved_size(ui.ctx());
        let style = self.resolved_style(ui.ctx());
        let (height, icon_size) = self.measures(&*style, &theme.shape.controls, size);
        let font = style.font(ui.ctx(), &theme, size, self.resolved_tint());

        let galley = self.label.take().map(|label| {
            crate::bidi::reorder(label.into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                font,
            ))
        });
        let layout = self.layout(
            &*style,
            &theme.shape.controls,
            size,
            galley.as_ref().map(|galley| galley.size().x),
        );
        let enabled = ui.is_enabled() && !self.disabled;
        Measured {
            theme,
            size,
            style,
            height,
            icon_size,
            galley,
            layout,
            enabled,
            interactive: enabled && !self.loading,
        }
    }

    /// Names, paints and tips the button placed at `rect`.
    fn draw(mut self, ui: &Ui, measured: Measured<'_>, rect: Rect, response: Response) -> Response {
        let Measured {
            theme,
            size,
            style,
            height,
            icon_size,
            galley,
            layout:
                ButtonLayout {
                    content_width,
                    gap,
                    shift,
                    ..
                },
            enabled,
            interactive,
        } = measured;

        // Named only when asked: most frames have no screen reader.
        response.widget_info(|| {
            let label = galley.as_ref().map(|galley| galley.text());
            let mut info = WidgetInfo::labeled(Role::Button, enabled, self.accessible_name(label));
            info.selected = self.selected.then_some(true);
            info
        });
        let response = match self.tooltip.take() {
            Some(text) => crate::Tooltip::new(text).show(response),
            None => response,
        };

        if !ui.is_rect_visible(rect) {
            return response;
        }
        // Painted on whole pixels wherever the layout put it (centred in a
        // row of a fractional height), so its edges stay sharp.
        let pixels_per_point = ui.pixels_per_point();
        let rect = rect.round_to_pixels(pixels_per_point);
        let focused = response.has_focus();

        let configuration = ButtonConfiguration {
            rect,
            id: response.id,
            role: self.role,
            tint: self.resolved_tint(),
            size,
            state: ControlState {
                hovered: response.hovered(),
                pressed: response.is_pointer_button_down_on(),
                selected: self.selected,
                enabled,
                focused,
                // `keyboard_focused`, without asking for focus again.
                keyboard_focused: focused && crate::focus::keyboard_active(ui.ctx()),
            },
            loading: self.loading,
            corner_radius: corner_radius(&theme, self.rounded, height),
            tokens: theme,
            painter: ui.painter_at(rect.expand(4.0)),
            pixels_per_point,
            label: galley,
            icon: self.icon,
            glyph: self.glyph,
            content_width,
            gap,
            shift,
            corners: self.corners,
            edges: self.edges,
            chevron: self.chevron,
            icon_size,
            colors: self.colors,
        };
        style.paint(ui, &configuration);

        match style.cursor() {
            Some(cursor) if interactive => response.on_hover_cursor(cursor),
            _ => response,
        }
    }
}

impl egui::Widget for Button<'_> {
    fn ui(mut self, ui: &mut Ui) -> Response {
        let measured = self.measure(ui);
        let (rect, response) = ui.allocate_exact_size(measured.size(), measured.sense());
        self.draw(ui, measured, rect, response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bare icon takes its hover colour under the pointer or with focus,
    /// and fades while disabled.
    #[test]
    fn a_bare_icon_lights_up_and_fades_with_its_state() {
        let bare = button_styles::FramelessIcon {
            color: Color32::GRAY,
            hover: Color32::WHITE,
        };
        let rest = ControlState {
            enabled: true,
            ..ControlState::default()
        };
        assert_eq!(bare.tint(rest), Color32::GRAY);
        let hovered = ControlState {
            hovered: true,
            ..rest
        };
        assert_eq!(bare.tint(hovered), Color32::WHITE);
        let focused = ControlState {
            focused: true,
            ..rest
        };
        assert_eq!(bare.tint(focused), Color32::WHITE);
        let disabled = ControlState::default();
        assert!(bare.tint(disabled).a() < Color32::GRAY.a());
    }

    /// A bare icon is drawn at the button's icon size, its own or the
    /// look's for its size, whatever size its image says, and shrinks a
    /// little while pressed.
    #[test]
    fn a_bare_icon_takes_the_buttons_icon_size() {
        static BARE: button_styles::FramelessIcon = button_styles::FramelessIcon {
            color: Color32::GRAY,
            hover: Color32::WHITE,
        };
        /// The sides of the images painted, a pass after the pointer
        /// comes over the button and presses it or not.
        fn drawn(button: fn() -> Button<'static>, press: bool) -> Vec<f32> {
            let ctx = egui::Context::default();
            let mut sides = Vec::new();
            for pass in 0..3 {
                let at = egui::pos2(15.0, 15.0);
                let events = match pass {
                    1 => vec![egui::Event::PointerMoved(at)],
                    2 if press => vec![egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    _ => Vec::new(),
                };
                let input = egui::RawInput {
                    events,
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    ui.add(button().style(&BARE));
                });
                output.textures_delta.clear();
                sides = output
                    .shapes
                    .into_iter()
                    .filter_map(|clipped| match clipped.shape {
                        egui::Shape::Rect(rect) if rect.brush.is_some() => Some(rect.rect.width()),
                        _ => None,
                    })
                    .collect();
            }
            sides
        }
        fn icon() -> Button<'static> {
            let texture =
                egui::load::SizedTexture::new(egui::TextureId::Managed(0), Vec2::splat(64.0));
            Button::icon_only(Image::from_texture(texture))
        }
        assert_eq!(drawn(|| icon().icon_size(18.0).height(30.0), false), [18.0]);
        let look = Tokens::light().shape.controls.icon_sizes[Size::Medium];
        assert_eq!(drawn(icon, false), [look]);
        let pressed = drawn(|| icon().icon_size(20.0), true);
        assert_eq!(pressed.len(), 1);
        assert!(pressed[0] < 20.0, "{pressed:?}");
    }

    /// Buttons keep the arrow pointer, as on macOS, and only the styles
    /// that read as links (links and plain text) ask for the pointing hand.
    #[test]
    fn only_link_like_buttons_ask_for_the_pointing_hand() {
        let bare = button_styles::FramelessIcon {
            color: Color32::GRAY,
            hover: Color32::WHITE,
        };
        let arrows: [&dyn ButtonStyle; 5] = [
            &button_styles::Standard,
            &button_styles::Outline,
            &button_styles::Ghost,
            &button_styles::Pill,
            &bare,
        ];
        for style in arrows {
            assert_eq!(style.cursor(), None);
        }
        let hand = Some(egui::CursorIcon::PointingHand);
        assert_eq!(button_styles::Link.cursor(), hand);
        assert_eq!(button_styles::Plain.cursor(), hand);
    }

    /// A pill's label is the look's control text size, and a look can
    /// put it in place of a built-in style.
    #[test]
    fn a_pill_takes_the_looks_text_size() {
        let ctx = egui::Context::default();
        let theme = Tokens::light();
        let font = button_styles::Pill.font(&ctx, &theme, Size::Medium, None);
        assert!((font.size - theme.shape.controls.text_sizes[Size::Medium]).abs() < f32::EPSILON);
        let _look = crate::Look::shadcn().replace(button_styles::Standard, button_styles::Pill);
    }

    #[test]
    fn a_primary_button_uses_the_primary_fill() {
        let theme = Tokens::light();
        let normal = look(&theme, Scheme::Primary, false, State::Normal);
        assert_eq!(normal.background, theme.button.primary.background);
        assert_eq!(normal.foreground, theme.button.primary.foreground);
        let hovered = look(&theme, Scheme::Primary, false, State::Hovered);
        assert_eq!(hovered.background, theme.button.primary.hover);
        let active = look(&theme, Scheme::Primary, false, State::Active);
        assert_eq!(active.background, theme.button.primary.active);
    }

    #[test]
    fn an_outlined_status_button_tints_faintly() {
        let theme = Tokens::light();
        let normal = look(&theme, Scheme::Danger, true, State::Normal);
        assert_eq!(
            normal.background,
            with_opacity(theme.danger.background, 0.1)
        );
        assert_eq!(normal.border, with_opacity(theme.danger.background, 0.4));
        // The danger colour, a shade deeper where it would not read on the
        // pressed wash.
        let pressed = look(&theme, Scheme::Danger, true, State::Active);
        assert_eq!(normal.foreground, pressed.foreground);
        let page = theme.background;
        let on = crate::color::blend(page, pressed.background);
        assert!(crate::contrast_ratio(pressed.foreground, on) >= 4.5);
    }

    #[test]
    fn a_selected_button_is_held_down_solid() {
        for theme in [Tokens::light(), Tokens::dark()] {
            for scheme in [
                Scheme::Default,
                Scheme::Primary,
                Scheme::Danger,
                Scheme::Warning,
            ] {
                let rest = look(&theme, scheme, false, State::Normal);
                let selected = look(&theme, scheme, false, State::Selected);
                assert_eq!(selected.background.a(), u8::MAX, "{scheme:?}");
                assert_ne!(selected.background, rest.background, "{scheme:?}");
                assert!(
                    crate::contrast_ratio(selected.foreground, selected.background) >= 4.5,
                    "{scheme:?}"
                );
            }
            // Light theme: the danger fill held darker; dark: lighter.
            let danger = held_fill(&theme, Scheme::Danger).unwrap();
            let held = look(&theme, Scheme::Danger, false, State::Selected).background;
            assert_eq!(held, danger.selected(theme.dark));
            let (rest, held) = (
                crate::color::luminance(danger.background),
                crate::color::luminance(held),
            );
            assert_eq!(held > rest, theme.dark);
        }
    }

    #[test]
    fn a_ghost_button_fills_only_when_hovered() {
        let light = Tokens::light();
        assert_eq!(
            look(&light, Scheme::Ghost, false, State::Normal).background,
            Color32::TRANSPARENT
        );
        assert_eq!(
            look(&light, Scheme::Ghost, false, State::Hovered).background,
            light.accent
        );
        let dark = Tokens::dark();
        assert_eq!(
            look(&dark, Scheme::Ghost, false, State::Hovered).background,
            with_opacity(dark.accent, 0.5)
        );
    }

    #[test]
    fn a_disabled_button_greys_its_text() {
        let theme = Tokens::dark();
        for scheme in [Scheme::Default, Scheme::Primary, Scheme::Ghost] {
            let disabled = look(&theme, scheme, false, State::Disabled);
            assert_eq!(
                disabled.foreground,
                with_opacity(theme.muted_foreground, 0.5)
            );
        }
    }

    #[test]
    fn only_links_underline() {
        let theme = Tokens::light();
        assert!(look(&theme, Scheme::Link, false, State::Normal).underline);
        assert!(!look(&theme, Scheme::Text, false, State::Normal).underline);
    }

    #[test]
    fn corner_radius_follows_the_theme() {
        let theme = Tokens::light();
        assert_eq!(
            corner_radius(&theme, Rounded::Medium, 32.0),
            theme.shape.radius
        );
        assert_eq!(corner_radius(&theme, Rounded::Full, 32.0), 16.0);
        assert_eq!(corner_radius(&theme, Rounded::None, 32.0), 0.0);
    }

    #[test]
    fn a_button_is_as_tall_as_its_size() {
        let mut heights = Vec::new();
        crate::test_ui(|ui| {
            for size in [Size::XSmall, Size::Small, Size::Medium] {
                heights.push(ui.add(Button::new("Save").size(size)).rect.height());
            }
        });
        assert_eq!(heights, vec![24.0, 32.0, 36.0]);
    }

    #[test]
    fn a_role_gives_its_tint_unless_the_button_names_one() {
        assert_eq!(Button::primary("Save").resolved_tint(), Some(Tint::Primary));
        assert_eq!(
            Button::destructive("Delete").resolved_tint(),
            Some(Tint::Danger)
        );
        assert_eq!(
            Button::destructive("Delete")
                .tint(Tint::Warning)
                .resolved_tint(),
            Some(Tint::Warning)
        );
        assert_eq!(
            Button::new("Close")
                .role(ButtonRole::Cancel)
                .resolved_tint(),
            None
        );
    }

    /// Records the configurations it is asked to paint.
    struct Recorder(std::sync::Mutex<Vec<(Option<Tint>, Size)>>);

    impl ButtonStyle for &'static Recorder {
        fn paint(&self, _: &Ui, button: &ButtonConfiguration<'_>) {
            self.0.lock().unwrap().push((button.tint, button.size));
        }
    }

    #[test]
    fn the_style_and_size_around_a_button_reach_it_and_its_own_win() {
        use crate::UiExt;
        static AROUND: Recorder = Recorder(std::sync::Mutex::new(Vec::new()));
        static OWN: Recorder = Recorder(std::sync::Mutex::new(Vec::new()));
        let own: &'static Recorder = &OWN;
        crate::test_ui(|ui| {
            ui.control_size(Size::Small, |ui| {
                ui.button_style(&AROUND, |ui| {
                    ui.add(Button::primary("Save"));
                    ui.add(Button::new("Mine").style(&own).size(Size::Large));
                });
            });
            ui.add(Button::new("Outside").style(&own));
        });
        assert_eq!(
            *AROUND.0.lock().unwrap(),
            vec![(Some(Tint::Primary), Size::Small)]
        );
        assert_eq!(
            *OWN.0.lock().unwrap(),
            vec![(None, Size::Large), (None, Size::Medium)]
        );
    }

    #[test]
    fn a_tinted_text_only_button_takes_its_tints_colour() {
        let theme = Tokens::light();
        let enabled = ControlState {
            enabled: true,
            ..ControlState::default()
        };
        for scheme in [Scheme::Ghost, Scheme::Link, Scheme::Text] {
            assert_eq!(
                tinted_text(&theme, scheme, Some(Tint::Danger), enabled),
                Some(theme.danger.background)
            );
            assert_eq!(tinted_text(&theme, scheme, None, enabled), None);
            assert_eq!(
                tinted_text(&theme, scheme, Some(Tint::Danger), ControlState::default()),
                None,
                "a disabled one greys out as any other"
            );
        }
        assert_eq!(
            tinted_text(&theme, Scheme::Default, Some(Tint::Danger), enabled),
            None
        );
    }

    /// Records the states it is asked to paint.
    struct States(std::sync::Mutex<Vec<ControlState>>);

    impl ButtonStyle for &'static States {
        fn paint(&self, _: &Ui, button: &ButtonConfiguration<'_>) {
            self.0.lock().unwrap().push(button.state);
        }
    }

    /// A button focused after a click has focus but shows no ring; once a
    /// key is pressed, it shows one.
    #[test]
    fn a_button_shows_its_focus_only_after_the_keyboard() {
        use crate::focus::testing::key;
        static SEEN: States = States(std::sync::Mutex::new(Vec::new()));
        let style: &'static States = &SEEN;
        let ctx = egui::Context::default();
        for events in [vec![], vec![], vec![key(egui::Key::A)]] {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let response = ui.add(Button::new("Save").style(&style));
                if !response.has_focus() {
                    response.request_focus();
                }
            });
            output.textures_delta.clear();
        }
        let seen: Vec<(bool, bool)> = SEEN
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|state| (state.focused, state.keyboard_focused))
            .collect();
        assert_eq!(seen, [(false, false), (true, false), (true, true)]);
    }

    /// Records the primary colour of the tokens it is handed.
    struct Primaries(std::sync::Mutex<Vec<Color32>>);

    impl ButtonStyle for &'static Primaries {
        fn paint(&self, _: &Ui, button: &ButtonConfiguration<'_>) {
            self.0
                .lock()
                .unwrap()
                .push(button.tokens().primary.background);
        }
    }

    /// A style is handed the tokens of the look and appearance the button
    /// is drawn in, the ones `tokens` gives.
    #[test]
    fn a_style_gets_the_tokens_the_button_is_drawn_with() {
        static SEEN: Primaries = Primaries(std::sync::Mutex::new(Vec::new()));
        let style: &'static Primaries = &SEEN;
        let ctx = egui::Context::default();
        crate::set_look(
            &ctx,
            crate::Look::fastframe().with_theme(crate::Theme::rose()),
        );
        let mut expected = Vec::new();
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            ctx.set_theme(theme);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                expected.push(tokens(ui.ctx()).primary.background);
                ui.add(Button::new("Save").style(&style));
            });
            output.textures_delta.clear();
        }
        assert_ne!(expected[0], expected[1]);
        assert_eq!(*SEEN.0.lock().unwrap(), expected);
    }

    /// Records the ids it is asked to paint.
    struct Ids(std::sync::Mutex<Vec<egui::Id>>);

    impl ButtonStyle for &'static Ids {
        fn paint(&self, _: &Ui, button: &ButtonConfiguration<'_>) {
            self.0.lock().unwrap().push(button.id);
        }
    }

    #[test]
    fn a_style_gets_the_buttons_widget_id() {
        static SEEN: Ids = Ids(std::sync::Mutex::new(Vec::new()));
        let style: &'static Ids = &SEEN;
        let mut ids = Vec::new();
        crate::test_ui(|ui| {
            ids.push(ui.add(Button::new("Save").style(&style)).id);
            ids.push(ui.add(Button::new("Open").style(&style)).id);
        });
        assert_eq!(*SEEN.0.lock().unwrap(), ids);
    }

    /// The names screen readers hear for buttons built different ways.
    fn spoken(add: impl Fn(&mut Ui) -> Response) -> Option<String> {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut id = egui::Id::NULL;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| id = add(ui).id);
        output.textures_delta.clear();
        let update = output
            .platform_output
            .accesskit_update
            .expect("accesskit is on");
        update
            .nodes
            .iter()
            .find(|(node, _)| *node == id.accesskit_id())
            .and_then(|(_, node)| node.label().map(str::to_owned))
    }

    #[test]
    fn an_icon_only_button_is_named_by_its_tooltip_or_label() {
        let icon = || egui::Image::new("bytes://search.svg");
        assert_eq!(
            spoken(|ui| ui.add(Button::icon_only(icon()).tooltip("Search"))),
            Some("Search".to_owned())
        );
        assert_eq!(
            spoken(|ui| {
                ui.add(
                    Button::icon_only(icon())
                        .tooltip("Search (Ctrl+F)")
                        .accessibility_label("Search"),
                )
            }),
            Some("Search".to_owned())
        );
        // A visible label is what it says.
        assert_eq!(
            spoken(|ui| ui.add(Button::new("Save").tooltip("Save the draft"))),
            Some("Save".to_owned())
        );
        // Placed by hand, too.
        assert_eq!(
            spoken(|ui| {
                let rect = Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(120.0, 40.0));
                Button::new("More").show_at(ui, ui.scope_id().with("more"), rect)
            }),
            Some("More".to_owned())
        );
    }

    /// A chevron measures as a dropdown button's caret does, and keeps an
    /// icon before the label.
    #[test]
    fn a_chevron_follows_the_content() {
        crate::test_ui(|ui| {
            let theme = crate::tokens(ui.ctx());
            let controls = theme.shape.controls;
            let (gap, icon) = (
                controls.gaps[Size::Medium],
                controls.icon_sizes[Size::Medium],
            );
            let dropdown = crate::DropdownButton::new(Button::new("Open"))
                .show(ui, |menu| {
                    menu.item("CSV");
                })
                .response
                .rect
                .width();
            let chevron = ui.add(Button::new("Open").chevron()).rect.width();
            assert_eq!(chevron, dropdown);
            let image = || egui::Image::new("bytes://folder.svg");
            let plain = ui.add(Button::new("Open").icon(image())).rect.width();
            let with = ui
                .add(Button::new("Open").icon(image()).chevron())
                .rect
                .width();
            assert_eq!(with - plain, gap + icon);
            // An icon alone with a chevron is padded like a labelled one.
            let alone = ui.add(Button::icon_only(image()).chevron()).rect.width();
            let padding = controls.paddings[Size::Medium];
            assert_eq!(alone, (2.0 * icon + gap + 2.0 * padding).ceil());
        });
    }

    /// A bare icon button the app gives an icon size is that icon with the
    /// look's padding round it (ZapFast's 22-point icon in a 34-point
    /// button), past the look's heights; one with no icon size, or a
    /// height of its own, and a framed icon button keep today's sizes.
    #[test]
    fn a_bare_icon_button_fits_the_icon_the_app_sizes() {
        static BARE: button_styles::FramelessIcon = button_styles::FramelessIcon {
            color: Color32::GRAY,
            hover: Color32::WHITE,
        };
        crate::test_ui(|ui| {
            let controls = tokens(ui.ctx()).shape.controls;
            let icon = || Button::icon_only(egui::Image::new("bytes://plus.svg")).style(&BARE);
            for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                for side in [13.0, 16.0, 22.0, 40.0] {
                    let rect = ui.add(icon().icon_size(side).size(size)).rect;
                    let fitted = side + controls.paddings[size];
                    assert_eq!(rect.size(), Vec2::splat(fitted), "{size:?} {side}");
                }
                let rect = ui.add(icon().size(size)).rect;
                assert_eq!(rect.size(), Vec2::splat(controls.heights[size]));
            }
            let rect = ui.add(icon().icon_size(18.0).height(30.0)).rect;
            assert_eq!(rect.size(), Vec2::splat(30.0));
            let ghost = Button::icon_only(egui::Image::new("bytes://plus.svg"))
                .style(&button_styles::Ghost)
                .icon_size(22.0);
            let side = controls.heights[Size::Medium];
            assert_eq!(ui.add(ghost).rect.size(), Vec2::splat(side));
        });
    }

    /// Round icon buttons at the sizes the apps draw them, outside the
    /// look's four heights.
    #[test]
    fn a_button_takes_a_height_of_its_own() {
        crate::test_ui(|ui| {
            for side in [32.0, 36.0, 40.0, 44.0, 48.0, 56.0, 72.0] {
                let rect = ui
                    .add(
                        Button::icon_only(egui::Image::new("bytes://play.svg"))
                            .height(side)
                            .icon_size(side / 2.0)
                            .rounded(Rounded::Full),
                    )
                    .rect;
                assert_eq!(rect.size(), Vec2::splat(side));
            }
            let labelled = ui.add(Button::new("Play").height(44.0)).rect;
            assert_eq!(labelled.height(), 44.0);
        });
    }

    /// A ghost button at rest, in every look, paints no transparent frame:
    /// nothing at all but its label.
    #[test]
    fn a_ghost_button_at_rest_paints_no_frame() {
        for look in [
            crate::Look::shadcn(),
            crate::Look::fastframe(),
            crate::Look::studio(),
            crate::Look::signal(),
        ] {
            let ctx = egui::Context::default();
            crate::set_look(&ctx, look.clone());
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.add(Button::ghost("Play"));
            });
            output.textures_delta.clear();
            let blank = output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Rect(rect)
                    if rect.fill == Color32::TRANSPARENT && rect.stroke.width == 0.0)
            });
            assert!(!blank, "{}", look.name());
        }
    }

    /// The colours a button asks for are what every look's built-in
    /// styles fill it with, at rest and hovered.
    #[test]
    fn a_button_drawn_in_its_own_colours() {
        let colors = ButtonColors {
            background: Color32::from_rgb(1, 2, 3),
            foreground: Color32::from_rgb(4, 5, 6),
            hover_background: Color32::from_rgb(7, 8, 9),
            hover_foreground: Color32::from_rgb(10, 11, 12),
        };
        for look in [
            crate::Look::shadcn(),
            crate::Look::fastframe(),
            crate::Look::studio(),
            crate::Look::signal(),
        ] {
            for style in [
                &button_styles::Standard as &'static dyn ButtonStyle,
                &button_styles::Ghost,
                &button_styles::Link,
            ] {
                let ctx = egui::Context::default();
                crate::set_look(&ctx, look.clone());
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    ui.add(Button::primary("Play").style(style).colors(colors));
                });
                output.textures_delta.clear();
                let filled = output.shapes.iter().any(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Rect(rect) if rect.fill == colors.background && rect.stroke.width == 0.0)
                });
                assert!(filled, "{}", look.name());
            }
        }
        let hovered = ControlState {
            enabled: true,
            hovered: true,
            ..ControlState::default()
        };
        assert_eq!(
            colors.for_state(hovered),
            (colors.hover_background, colors.hover_foreground)
        );
        assert_eq!(
            colors.for_state(ControlState::default()),
            (
                with_opacity(colors.background, 0.5),
                with_opacity(colors.foreground, 0.5)
            )
        );
    }

    #[test]
    fn links_and_plain_buttons_have_no_padding() {
        crate::test_ui(|ui| {
            let link = Button::new("Retry").style(&button_styles::Link);
            let standard = Button::new("Retry");
            assert!(link.desired_size(ui).x < standard.desired_size(ui).x);
        });
    }

    /// A button shown at a rect is as big as one laid out, centred in the
    /// rect, takes no space in the layout, senses as the id it was given,
    /// clicks and is named for screen readers.
    #[test]
    fn a_button_shown_at_a_rect_is_centred_there_and_clicks() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let place = Rect::from_min_size(egui::pos2(100.0, 100.0), Vec2::new(120.0, 60.0));
        let id = egui::Id::unique("save-at");
        let frame = |events: Vec<egui::Event>| {
            let mut shown = None;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..egui::RawInput::default()
                },
                |ui| {
                    let laid_out = ui.add(Button::new("Save")).rect;
                    let cursor = ui.cursor().min;
                    let at = Button::new("Save").show_at(ui, id, place);
                    shown = Some((laid_out, cursor, ui.cursor().min, at));
                },
            );
            output.textures_delta.clear();
            (shown.expect("the frame ran"), output.platform_output)
        };
        let ((laid_out, before, after, at), platform) = frame(Vec::new());
        assert_eq!(at.id, id);
        assert_eq!(at.rect.size(), laid_out.size());
        assert!((at.rect.center() - place.center()).length() < 0.01);
        assert_eq!(before, after, "it took no space");
        let named = platform
            .accesskit_update
            .expect("accesskit is on")
            .nodes
            .iter()
            .find(|(node, _)| *node == id.accesskit_id())
            .and_then(|(_, node)| node.label().map(str::to_owned));
        assert_eq!(named.as_deref(), Some("Save"));

        let pos = place.center();
        let press = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(pos)]);
        let ((.., clicked), _) = frame(vec![press(true), press(false)]);
        assert!(clicked.clicked());
    }

    /// The pointer events of one frame, at `at`: none, moving there,
    /// pressing there, or letting go there.
    fn pointer(step: usize, at: egui::Pos2) -> Vec<egui::Event> {
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        match step {
            0 => Vec::new(),
            1 => vec![egui::Event::PointerMoved(at)],
            2 => vec![press(true)],
            _ => vec![press(false)],
        }
    }

    /// An icon that needs no loader.
    fn texture_icon() -> Image<'static> {
        let texture = egui::load::SizedTexture::new(egui::TextureId::Managed(0), Vec2::splat(64.0));
        Image::from_texture(texture)
    }

    /// A 28-point ghost icon button, as in Spotifast's transport.
    fn transport_button() -> Button<'static> {
        Button::icon_only(texture_icon())
            .height(28.0)
            .icon_size(16.0)
            .style(&button_styles::Ghost)
    }

    /// Records the rects it is asked to paint and whether each was hovered.
    struct Placed(std::sync::Mutex<Vec<(Rect, bool)>>);

    impl ButtonStyle for &'static Placed {
        fn paint(&self, _: &Ui, button: &ButtonConfiguration<'_>) {
            self.0
                .lock()
                .unwrap()
                .push((button.rect, button.state.hovered));
        }
    }

    /// A button shown in a cell is painted at its own size centred in
    /// the cell, but senses the whole cell: hovered and clicked at the
    /// cell's edge, outside the button's shape.
    #[test]
    fn a_button_shown_in_a_cell_senses_the_whole_cell() {
        static SEEN: Placed = Placed(std::sync::Mutex::new(Vec::new()));
        let style: &'static Placed = &SEEN;
        let ctx = egui::Context::default();
        let cell = Rect::from_min_size(egui::pos2(100.0, 100.0), Vec2::new(29.0, 36.0));
        let id = egui::Id::unique("play");
        let edge = cell.min + Vec2::splat(0.5);
        let mut responses = Vec::new();
        for step in 0..4 {
            let input = egui::RawInput {
                events: pointer(step, edge),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let button = transport_button().style(&style);
                responses.push(button.show_in_cell(ui, id, cell));
            });
            output.textures_delta.clear();
        }
        let seen = SEEN.0.lock().unwrap().clone();
        assert_eq!(seen.len(), 4);
        for (painted, _) in &seen {
            assert_eq!(painted.size(), Vec2::splat(28.0));
            assert!(cell.contains_rect(*painted), "{painted:?}");
            assert!((painted.center() - cell.center()).length() <= 0.5);
            assert!(!painted.contains(edge), "the edge is off the button");
        }
        assert!(!seen[0].1, "at rest");
        assert!(seen[1].1, "hovered from the cell's edge");
        for response in &responses {
            assert_eq!(response.id, id);
            assert_eq!(response.rect, cell, "it senses the whole cell");
        }
        assert!(!responses[2].clicked());
        assert!(responses[3].clicked(), "clicked at the cell's edge");
    }

    /// What four frames showed: the shapes painted, and the response's
    /// rect, whether it was hovered, held down and clicked.
    type Frames = Vec<(Vec<egui::epaint::ClippedShape>, Rect, bool, bool, bool)>;

    /// Four frames, at rest, then hovered, pressed and let go at `at`.
    fn four_frames(
        pixels_per_point: f32,
        at: egui::Pos2,
        mut show: impl FnMut(&mut Ui) -> Response,
    ) -> Frames {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(pixels_per_point);
        (0..4)
            .map(|step| {
                let input = egui::RawInput {
                    events: pointer(step, at),
                    ..Default::default()
                };
                let mut response = None;
                let mut output = ctx.run_ui(input, |ui| response = Some(show(ui)));
                output.textures_delta.clear();
                let response = response.expect("the frame ran");
                (
                    output.shapes,
                    response.rect,
                    response.hovered(),
                    response.is_pointer_button_down_on(),
                    response.clicked(),
                )
            })
            .collect()
    }

    /// A button shown in a cell paints exactly what `ui.add` paints in a
    /// centred, justified child Ui filling the cell (Spotifast's
    /// `heart_cell`), at rest, hovered, pressed and clicked from the
    /// cell's edge, and senses the same rect, on whole and fractional
    /// pixels.
    #[test]
    fn a_button_shown_in_a_cell_paints_as_one_in_a_centred_ui() {
        static FRAMELESS: button_styles::FramelessIcon = button_styles::FramelessIcon {
            color: Color32::GRAY,
            hover: Color32::WHITE,
        };
        type Make = fn() -> Button<'static>;
        let at = |x: f32, y: f32, width: f32, height: f32| {
            Rect::from_min_size(egui::pos2(x, y), Vec2::new(width, height))
        };
        let cases: [(Make, Rect); 4] = [
            (transport_button, at(100.0, 100.0, 29.0, 36.0)),
            (transport_button, at(40.3, 71.7, 29.0, 36.0)),
            (
                || Button::new("Like").style(&button_styles::Ghost).small(),
                at(12.0, 300.25, 120.0, 56.0),
            ),
            (
                || {
                    Button::icon_only(texture_icon())
                        .size(Size::Small)
                        .icon_size(16.0)
                        .style(&FRAMELESS)
                },
                at(500.0, 20.5, 36.0, 56.0),
            ),
        ];
        for pixels_per_point in [1.0, 1.5] {
            for (index, (make, cell)) in cases.into_iter().enumerate() {
                let edge = egui::pos2(cell.left() + 1.0, cell.center().y);
                let laid_out = four_frames(pixels_per_point, edge, |ui| {
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cell).layout(
                        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                    ));
                    child.add(make())
                });
                let id = egui::Id::unique("cell");
                let shown = four_frames(pixels_per_point, edge, |ui| {
                    make().show_in_cell(ui, id, cell)
                });
                let case = format!("case {index} at {pixels_per_point}x");
                assert!(!shown[0].0.is_empty(), "{case}: it painted");
                assert_eq!(shown, laid_out, "{case}");
                assert!(shown[1].2 && shown[2].3 && shown[3].4, "{case}");
            }
        }
        // The hover highlight fills the button's shape, not the cell.
        let (make, cell) = cases[0];
        let edge = egui::pos2(cell.left() + 1.0, cell.center().y);
        let id = egui::Id::unique("cell");
        let hovered = &four_frames(1.0, edge, |ui| make().show_in_cell(ui, id, cell))[1];
        let fills: Vec<Rect> = hovered
            .0
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                // Not the icon's image, a textured rect.
                egui::Shape::Rect(rect)
                    if rect.fill != Color32::TRANSPARENT && rect.brush.is_none() =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .collect();
        assert!(!fills.is_empty(), "a hovered ghost fills");
        for fill in fills {
            assert_eq!(fill.size(), Vec2::splat(28.0), "{fill:?}");
        }
    }
}
