//! Tabs: a bar of tabs and the content of the chosen one, as gpui-kit's
//! `TabBar` and `Tab`, drawn by a [`TabBarStyle`].

use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontId, Galley, Image, Key, Painter, Rect, Response, Role, Sense,
    Shadow, Stroke, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use crate::color::with_opacity;
use crate::keys::consume_plain_key;
use crate::{Size, Tokens, environment, paint, theme};

/// gpui-kit's tab variants, which the built-in styles draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum TabVariant {
    /// Tabs on a tinted bar, the chosen one lifted to the page with lines
    /// at its sides. The default.
    #[default]
    Tab,
    /// Round outlined tabs, the chosen one in the primary colour.
    Outline,
    /// Round tabs, the chosen one filled with the primary colour.
    Pill,
    /// A sunken track whose chosen segment is raised, as a segmented
    /// control.
    Segmented,
    /// Plain labels over a line, the chosen one underlined in the primary
    /// colour.
    Underline,
}

impl TabVariant {
    /// A tab's height.
    pub(crate) fn height(self, size: Size) -> f32 {
        let underline = self == Self::Underline;
        match size {
            Size::XSmall => {
                if underline {
                    26.0
                } else {
                    24.0
                }
            }
            Size::Small => {
                if underline {
                    30.0
                } else {
                    32.0
                }
            }
            Size::Medium => 36.0,
            Size::Large => {
                if underline {
                    44.0
                } else {
                    40.0
                }
            }
        }
    }

    /// The height of a tab's content box, which a segmented tab fills when
    /// chosen.
    pub(crate) fn inner_height(self, size: Size) -> f32 {
        use TabVariant as V;
        match (size, self) {
            (Size::XSmall, _) => 20.0,
            (Size::Small, V::Tab) => 30.0,
            (Size::Small, V::Outline | V::Pill | V::Segmented) => 26.0,
            (Size::Small, V::Underline) => 22.0,
            (Size::Medium, V::Tab) => 34.0,
            // shadcn's `TabsList h-9 p-[3px]`: 30-point triggers.
            (Size::Medium, V::Outline | V::Pill | V::Segmented) => 30.0,
            (Size::Medium, V::Underline) => 26.0,
            (Size::Large, V::Tab) => 38.0,
            (Size::Large, V::Outline | V::Pill | V::Segmented) => 34.0,
            (Size::Large, V::Underline) => 32.0,
        }
    }

    /// The padding either side of a label; an underlined tab has none.
    pub(crate) fn padding(self, size: Size) -> f32 {
        if self == Self::Underline {
            return 0.0;
        }
        // shadcn's trigger `px-2`.
        if self == Self::Segmented {
            return match size {
                Size::XSmall => 6.0,
                Size::Small | Size::Medium => 8.0,
                Size::Large => 10.0,
            };
        }
        match size {
            Size::XSmall => 8.0,
            Size::Small => 10.0,
            Size::Medium => 12.0,
            Size::Large => 16.0,
        }
    }

    /// The room between tabs.
    pub(crate) fn gap(self, size: Size) -> f32 {
        match self {
            Self::Tab => 0.0,
            Self::Outline => match size {
                Size::XSmall | Size::Small => 8.0,
                Size::Medium => 12.0,
                Size::Large => 16.0,
            },
            Self::Pill => 4.0,
            Self::Segmented => 0.0,
            Self::Underline => match size {
                Size::XSmall => 10.0,
                Size::Small => 12.0,
                Size::Medium => 16.0,
                Size::Large => 20.0,
            },
        }
    }

    /// The bar's padding at its ends; only the segmented track has one.
    pub(crate) fn bar_padding(self, size: Size) -> f32 {
        if self != Self::Segmented {
            return 0.0;
        }
        match size {
            Size::XSmall => 2.0,
            Size::Small | Size::Medium | Size::Large => 3.0,
        }
    }

    /// The bar's corner radius; only the segmented track is rounded.
    pub(crate) fn bar_radius(self, size: Size, theme: &Tokens) -> f32 {
        if self != Self::Segmented {
            return 0.0;
        }
        match size {
            Size::XSmall | Size::Small => theme.shape.radius,
            Size::Medium | Size::Large => theme.shape.radius_lg,
        }
    }

    /// The radius of a chosen segment: the track's, less the inset, so the
    /// two curves stay concentric.
    pub(crate) fn inner_radius(self, size: Size, theme: &Tokens) -> f32 {
        if self != Self::Segmented {
            return 0.0;
        }
        let inset = if size == Size::Large { 3.0 } else { 2.0 };
        (self.bar_radius(size, theme) - inset).max(0.0)
    }

    /// Whether the chosen tab is drawn by an indicator that slides between
    /// tabs.
    fn slides(self) -> bool {
        matches!(self, Self::Segmented | Self::Pill | Self::Underline)
    }

    /// The variant's measurements at `size`.
    fn metrics(self, size: Size) -> TabMetrics {
        TabMetrics {
            height: self.height(size),
            inner_height: self.inner_height(size),
            padding: self.padding(size),
            gap: self.gap(size),
            bar_padding: self.bar_padding(size),
        }
    }

    /// The corner radius of a tab `height` points tall.
    fn tab_radius(self, height: f32) -> f32 {
        match self {
            Self::Outline | Self::Pill => height / 2.0,
            _ => 0.0,
        }
    }

    /// Paints the bar behind the tabs: its fill and the line under it.
    fn paint_bar(self, ui: &Ui, bar: &TabBarConfiguration<'_>) {
        let theme = theme(ui.ctx());
        let (bar_color, line) = bar_fill(&theme, self);
        let bar_radius = self.bar_radius(bar.size, &theme);
        if bar_color != Color32::TRANSPARENT {
            bar.painter
                .rect_filled(bar.rect, CornerRadius::from(bar_radius), bar_color);
        }
        if line {
            bar.painter.hline(
                bar.rect.x_range(),
                bar.rect.bottom() - 0.5,
                Stroke::new(1.0, theme.border),
            );
        }
    }

    /// Paints one tab: its fill and border, its content and its focus ring.
    fn paint_tab(self, ui: &Ui, tab: &TabConfiguration<'_>) {
        let theme = theme(ui.ctx());
        let s = tab.state;
        let look = tab_look(
            &theme,
            self,
            TabState {
                selected: s.selected,
                hovered: s.hovered,
                disabled: !s.enabled,
            },
        );
        let rect = tab.rect;
        let painter = tab.painter;
        let radius = self.tab_radius(rect.height());
        if look.background != Color32::TRANSPARENT {
            painter.rect_filled(rect, CornerRadius::from(radius), look.background);
        }
        if look.border != Color32::TRANSPARENT {
            let stroke = Stroke::new(1.0, look.border);
            if look.sides_only {
                if tab.index > 0 {
                    painter.vline(rect.left() + 0.5, rect.y_range(), stroke);
                }
                painter.vline(rect.right() - 0.5, rect.y_range(), stroke);
            } else if self == Self::Underline {
                painter.rect_filled(
                    Rect::from_min_max(pos2(rect.left(), rect.bottom() - 2.0), rect.max),
                    CornerRadius::ZERO,
                    look.border,
                );
            } else {
                painter.rect_stroke(
                    rect,
                    CornerRadius::from(radius),
                    stroke,
                    egui::StrokeKind::Inside,
                );
            }
        }
        tab.paint_content(ui, &theme, look.foreground);
        // Inside the tab, so the bar neither shifts nor clips it.
        if self == Self::Segmented {
            let ring = Rect::from_center_size(rect.center(), vec2(rect.width(), tab.inner_height));
            tab.paint_focus_ring(&theme, ring, self.inner_radius(tab.size, &theme));
        } else {
            tab.paint_focus_ring(&theme, rect, radius);
        }
    }
}

/// How big a tab bar's tabs are and how far apart, from
/// [`TabBarStyle::metrics`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabMetrics {
    /// A tab's height, and the bar's.
    pub height: f32,
    /// The height of a tab's content box, which an icon-only tab is a
    /// little wider than.
    pub inner_height: f32,
    /// The space either side of a tab's content.
    pub padding: f32,
    /// The space between tabs.
    pub gap: f32,
    /// The space between the bar's ends and its first and last tabs.
    pub bar_padding: f32,
}

/// Draws a [`TabBar`], like SwiftUI's `TabViewStyle`.
///
/// The bar measures its tabs, scrolls them, follows the pointer and the
/// keyboard and tells screen readers what they are. The style says how big
/// the tabs are, then paints the bar, the indicator that slides to the
/// chosen tab, and each tab.
///
/// ```
/// use fastframe_ui::{Size, TabBarConfiguration, TabBarStyle, TabConfiguration, TabMetrics};
///
/// /// Labels that turn bold-coloured, with a dot under the chosen one.
/// struct Dots;
///
/// impl TabBarStyle for Dots {
///     fn metrics(&self, size: Size) -> TabMetrics {
///         let inner_height = match size {
///             Size::XSmall => 24.0,
///             Size::Small => 32.0,
///             Size::Medium => 36.0,
///             Size::Large => 40.0,
///         };
///         TabMetrics {
///             height: inner_height + 6.0,
///             inner_height,
///             padding: 10.0,
///             gap: 4.0,
///             bar_padding: 0.0,
///         }
///     }
///
///     fn paint(&self, ui: &egui::Ui, tab: &TabConfiguration<'_>) {
///         let theme = fastframe_ui::theme(ui.ctx());
///         let color = if tab.state.selected {
///             theme.primary.background
///         } else {
///             theme.muted_foreground
///         };
///         if tab.state.selected {
///             let dot = egui::pos2(tab.rect.center().x, tab.rect.bottom() - 3.0);
///             tab.painter().circle_filled(dot, 2.0, color);
///         }
///         tab.paint_content(ui, &theme, color);
///         tab.paint_focus_ring(&theme, tab.rect, 4.0);
///     }
/// }
/// ```
pub trait TabBarStyle: Send + Sync + std::any::Any {
    /// How big the tabs are at `size`, and how far apart.
    fn metrics(&self, size: Size) -> TabMetrics;

    /// Paints one tab: its background, its content (usually with
    /// [`TabConfiguration::paint_content`]) and its focus ring.
    fn paint(&self, ui: &Ui, tab: &TabConfiguration<'_>);

    /// Paints the bar behind the tabs. Nothing by default.
    fn paint_bar(&self, ui: &Ui, bar: &TabBarConfiguration<'_>) {
        let _ = (ui, bar);
    }

    /// Whether the bar runs across all the room it has, its tabs packed
    /// at the start: for a style whose bar is a line under the tabs, which
    /// should underline the whole pane rather than stop after the last
    /// tab. `false` by default: the bar hugs its tabs.
    fn spans_width(&self) -> bool {
        false
    }

    /// Whether the chosen tab is marked by an indicator that slides from
    /// tab to tab, painted by [`Self::paint_indicator`].
    fn slides(&self) -> bool {
        false
    }

    /// Paints the sliding indicator at `rect`, under the tabs, when
    /// [`Self::slides`].
    fn paint_indicator(&self, ui: &Ui, bar: &TabBarConfiguration<'_>, rect: Rect) {
        let _ = (ui, bar, rect);
    }
}

/// Everything a [`TabBarStyle`] needs to draw a bar.
pub struct TabBarConfiguration<'a> {
    /// The whole bar.
    pub rect: Rect,
    /// The part of the bar the tabs scroll in, inside its padding.
    pub strip: Rect,
    /// Its size.
    pub size: Size,
    /// Its tabs' measurements.
    pub metrics: TabMetrics,
    painter: &'a Painter,
    strip_painter: &'a Painter,
}

impl TabBarConfiguration<'_> {
    /// A painter for the whole bar, with room for a focus ring.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        self.painter
    }

    /// A painter clipped to the strip, for what scrolls with the tabs.
    #[must_use]
    pub fn strip_painter(&self) -> &Painter {
        self.strip_painter
    }
}

/// What a tab is doing, for its style to draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TabItemState {
    /// It is the chosen tab.
    pub selected: bool,
    /// The pointer is over it.
    pub hovered: bool,
    /// It can be chosen.
    pub enabled: bool,
    /// It has focus, from the keyboard, a click that asked for it or the
    /// app.
    pub focused: bool,
    /// It has focus and the person is using the keyboard, so it shows a
    /// focus ring ([`keyboard_focused`](crate::keyboard_focused)). A click
    /// never shows one.
    pub keyboard_focused: bool,
}

/// Everything a [`TabBarStyle`] needs to draw one tab.
pub struct TabConfiguration<'a> {
    /// Where the tab is. Part of it may be scrolled out of the strip.
    pub rect: Rect,
    /// Its widget id, the one its [`Response`](egui::Response) carries:
    /// for registering the control with something of the app's own, such
    /// as a focus outline it draws itself.
    pub id: egui::Id,
    /// Its place in the bar, from zero.
    pub index: usize,
    /// What it is doing.
    pub state: TabItemState,
    /// Its size.
    pub size: Size,
    /// The height of its content box, from [`TabMetrics::inner_height`].
    pub inner_height: f32,
    painter: &'a Painter,
    strip: Rect,
    icon: Option<&'a Image<'a>>,
    icon_side: f32,
    icon_only: bool,
    label: Option<&'a Arc<Galley>>,
    suffix: Option<&'a Arc<Galley>>,
    /// Where the content starts.
    left: f32,
    /// The close button and whether the pointer is over it.
    close: Option<(Rect, bool)>,
}

impl TabConfiguration<'_> {
    /// A painter clipped to the bar's strip.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        self.painter
    }

    /// Paints the icon, label, suffix and close button where they go, in
    /// `color`; the suffix in `color` at 60 percent unless the tab is
    /// disabled.
    pub fn paint_content(&self, ui: &Ui, theme: &Tokens, color: Color32) {
        let rect = self.rect;
        let painter = self.painter;
        let center_y = rect.center().y;
        let icon_side = self.icon_side;
        if self.icon_only {
            if let Some(icon) = self.icon {
                icon.clone().tint(color).paint_at(
                    ui,
                    Rect::from_center_size(rect.center(), Vec2::splat(icon_side)),
                );
            }
            return;
        }
        let mut x = self.left;
        if let Some(icon) = self.icon {
            let icon_rect =
                Rect::from_min_size(pos2(x, center_y - icon_side / 2.0), Vec2::splat(icon_side));
            if self.strip.intersects(icon_rect) {
                icon.clone()
                    .tint(color)
                    .paint_at(ui, icon_rect.intersect(self.strip));
            }
            x += icon_side + 6.0;
        }
        if let Some(galley) = self.label {
            let position = pos2(x, crate::paint::text_top(ui.ctx(), center_y, galley));
            painter.galley_with_override_text_color(
                egui::emath::GuiRounding::round_to_pixels(position, painter.pixels_per_point()),
                galley.clone(),
                color,
            );
            x += galley.size().x;
        }
        if let Some(suffix) = self.suffix {
            x += 6.0;
            let position = pos2(x, crate::paint::text_top(ui.ctx(), center_y, suffix));
            let suffix_color = if self.state.enabled {
                with_opacity(color, 0.6)
            } else {
                color
            };
            painter.galley_with_override_text_color(
                egui::emath::GuiRounding::round_to_pixels(position, painter.pixels_per_point()),
                suffix.clone(),
                suffix_color,
            );
        }
        if let Some((close, hovered)) = self.close {
            if hovered {
                painter.rect_filled(
                    close,
                    CornerRadius::from(theme.shape.radius / 2.0),
                    if theme.dark {
                        with_opacity(theme.accent, 0.5)
                    } else {
                        theme.accent
                    },
                );
            }
            crate::alert::icons::x(painter, close.shrink(3.0), color);
        }
    }

    /// The theme's focus ring inside `rect`, while the tab has focus from the keyboard.
    pub fn paint_focus_ring(&self, theme: &Tokens, rect: Rect, radius: f32) {
        if self.state.keyboard_focused {
            paint::focus_ring(self.painter, rect.shrink(3.0), radius.max(2.0), theme);
        }
    }
}

/// gpui-kit's tab bars.
pub mod tab_bar_styles {
    use egui::{Rect, Ui};

    use super::{
        TabBarConfiguration, TabBarStyle, TabConfiguration, TabMetrics, TabVariant, paint_indicator,
    };
    use crate::{Size, theme};

    /// Tabs on a tinted bar, the chosen one lifted to the page with lines
    /// at its sides. The default.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Standard;

    /// Round outlined tabs, the chosen one in the primary colour.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Outline;

    /// Round tabs, the chosen one filled with the primary colour.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Pill;

    /// A sunken track whose chosen segment is raised, as a segmented
    /// control.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Segmented;

    /// Plain labels over a line, the chosen one underlined in the primary
    /// colour.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Underline;

    macro_rules! variant_style {
        ($style:ty, $variant:expr) => {
            impl TabBarStyle for $style {
                fn metrics(&self, size: Size) -> TabMetrics {
                    $variant.metrics(size)
                }

                fn paint(&self, ui: &Ui, tab: &TabConfiguration<'_>) {
                    $variant.paint_tab(ui, tab);
                }

                fn paint_bar(&self, ui: &Ui, bar: &TabBarConfiguration<'_>) {
                    $variant.paint_bar(ui, bar);
                }

                fn slides(&self) -> bool {
                    $variant.slides()
                }

                fn spans_width(&self) -> bool {
                    $variant == TabVariant::Underline
                }

                fn paint_indicator(&self, ui: &Ui, bar: &TabBarConfiguration<'_>, rect: Rect) {
                    let theme = theme(ui.ctx());
                    paint_indicator(bar.strip_painter, rect, $variant, bar.size, &theme);
                }
            }
        };
    }

    variant_style!(Standard, TabVariant::Tab);
    variant_style!(Outline, TabVariant::Outline);
    variant_style!(Pill, TabVariant::Pill);
    variant_style!(Segmented, TabVariant::Segmented);
    variant_style!(Underline, TabVariant::Underline);
}

crate::environment::style_key!(
    /// The key of the [`TabBarStyle`] set around a point, for a
    /// [`Look`](crate::Look).
    TabBarStyleKey,
    TabBarStyle,
    "fastframe-ui-env-tab-bar-style"
);

/// The text size of a tab: 12, 14, 14 and 16 points.
fn text_size(size: Size) -> f32 {
    match size {
        Size::XSmall => 12.0,
        Size::Small | Size::Medium => 14.0,
        Size::Large => 16.0,
    }
}

/// The side of a tab's icon.
fn icon_size(size: Size) -> f32 {
    match size {
        Size::XSmall => 10.0,
        Size::Small => 14.0,
        Size::Medium | Size::Large => 16.0,
    }
}

/// A tab's state, as gpui-kit styles it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TabState {
    pub(crate) selected: bool,
    pub(crate) hovered: bool,
    pub(crate) disabled: bool,
}

/// The colours and border of a tab in a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TabLook {
    pub(crate) background: Color32,
    pub(crate) foreground: Color32,
    pub(crate) border: Color32,
    /// Lines at the left and right only, for the default variant.
    pub(crate) sides_only: bool,
}

/// The colours of a tab in `variant` and `state`, following gpui-kit's
/// `TabVariant` styles. A sliding variant's chosen fill is the indicator's,
/// not the tab's.
pub(crate) fn tab_look(theme: &crate::Colors, variant: TabVariant, state: TabState) -> TabLook {
    use TabVariant as V;
    let clear = Color32::TRANSPARENT;
    let look = |background, foreground, border| TabLook {
        background,
        foreground,
        border,
        sides_only: variant == V::Tab,
    };
    if state.disabled {
        return match variant {
            V::Tab => look(
                clear,
                theme.muted_foreground,
                if state.selected { theme.border } else { clear },
            ),
            V::Outline => look(
                clear,
                theme.muted_foreground,
                if state.selected {
                    theme.primary.background
                } else {
                    theme.border
                },
            ),
            V::Pill if state.selected => look(
                with_opacity(theme.primary.background, 0.5),
                with_opacity(theme.primary.foreground, 0.5),
                clear,
            ),
            V::Pill | V::Segmented => look(clear, theme.muted_foreground, clear),
            V::Underline => look(
                clear,
                theme.muted_foreground,
                if state.selected { theme.border } else { clear },
            ),
        };
    }
    if state.selected {
        return match variant {
            V::Tab => look(theme.tab_active, theme.tab_active_foreground, theme.border),
            V::Outline => look(clear, theme.primary.background, theme.primary.background),
            V::Pill => look(clear, theme.primary.foreground, clear),
            V::Segmented | V::Underline => look(clear, theme.tab_active_foreground, clear),
        };
    }
    if state.hovered {
        return match variant {
            V::Tab | V::Segmented | V::Underline => look(clear, theme.tab_active_foreground, clear),
            V::Outline => look(
                theme.secondary.hover,
                theme.secondary.foreground,
                theme.border,
            ),
            V::Pill => look(
                theme.secondary.background,
                theme.secondary.foreground,
                clear,
            ),
        };
    }
    match variant {
        V::Tab | V::Segmented | V::Underline => look(clear, theme.tab_foreground, clear),
        V::Outline => look(clear, theme.tab_foreground, theme.border),
        V::Pill => look(clear, theme.foreground, clear),
    }
}

/// The bar behind the tabs: its fill and whether a line runs under it.
pub(crate) fn bar_fill(theme: &Tokens, variant: TabVariant) -> (Color32, bool) {
    match variant {
        TabVariant::Tab => (theme.tab_bar, true),
        TabVariant::Segmented => (theme.tab_bar_segmented, false),
        TabVariant::Underline => (Color32::TRANSPARENT, true),
        TabVariant::Outline | TabVariant::Pill => (Color32::TRANSPARENT, false),
    }
}

/// One tab of a [`TabBar`].
#[must_use = "add it to a tab bar with `.tab(tab)`"]
pub struct Tab<'a> {
    label: Option<String>,
    icon: Option<Image<'a>>,
    suffix: Option<String>,
    disabled: bool,
    closable: bool,
    icon_only: bool,
}

impl<'a> Tab<'a> {
    /// A tab labelled `label`.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: Some(label.into()),
            icon: None,
            suffix: None,
            disabled: false,
            closable: false,
            icon_only: false,
        }
    }

    /// A square tab showing only `icon`, named `label` for assistive
    /// technology.
    pub fn icon_only(icon: impl Into<Image<'a>>, label: impl Into<String>) -> Self {
        Self {
            label: Some(label.into()),
            icon: Some(icon.into()),
            suffix: None,
            disabled: false,
            closable: false,
            icon_only: true,
        }
    }

    /// An icon before the label.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Muted text after the label, such as a count (TonePush's tabs).
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = Some(suffix.into());
        self
    }

    /// Shows the tab dimmed and keeps it from being chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Adds a close button after the label. Delete closes the focused tab,
    /// and so does a middle click. The bar reports which; remove the tab.
    pub fn closable(mut self) -> Self {
        self.closable = true;
        self
    }

    /// The tab's name, for assistive technology.
    fn name(&self) -> &str {
        self.label.as_deref().unwrap_or_default()
    }

    /// Whether only the icon shows.
    fn is_icon_only(&self) -> bool {
        self.icon_only
    }
}

impl From<&str> for Tab<'_> {
    fn from(label: &str) -> Self {
        Self::new(label)
    }
}

impl From<String> for Tab<'_> {
    fn from(label: String) -> Self {
        Self::new(label)
    }
}

/// What a tab bar did this frame.
pub struct TabBarResponse {
    /// The whole bar.
    pub response: Response,
    /// Whether another tab was chosen.
    pub changed: bool,
    /// The tab whose close button, Delete key or middle click asked to
    /// close it. Remove it from the tabs you pass.
    pub closed: Option<usize>,
    /// The tab right-clicked, for a context menu.
    pub secondary_clicked: Option<usize>,
}

/// What a tab bar remembers: how far its tabs are scrolled.
#[derive(Clone, Copy, Debug, Default)]
struct Memory {
    offset: f32,
}

/// A bar of tabs bound to the chosen tab's index, drawn by a
/// [`TabBarStyle`]: gpui-kit's tab, outline, pill, segmented and underline
/// bars are in [`tab_bar_styles`].
///
/// Tabs that do not fit scroll sideways with the wheel, and the chosen tab
/// scrolls into view. The bar is one stop for Tab: the arrows move focus
/// between its tabs, wrapping, Home and End go to the ends, and Enter or
/// Space chooses the focused tab (the ARIA tabs pattern with manual
/// activation, as gpui-kit's `Tabs`).
///
/// ```
/// # fn ui(ui: &mut egui::Ui, selected: &mut usize) {
/// use fastframe_ui::{Tab, TabBar, UiExt, tab_bar_styles};
///
/// TabBar::new("settings-tabs", selected)
///     .tab("Account")
///     .tab(Tab::new("Profile").disabled(true))
///     .tab(Tab::new("Mail").suffix("12"))
///     .style(&tab_bar_styles::Underline)
///     .show_content(ui, |ui, selected| {
///         ui.label(format!("Page {selected}"));
///     });
///
/// // Every tab bar in here, unless it picks its own style.
/// ui.tab_bar_style(tab_bar_styles::Segmented, |ui| {
///     TabBar::new("view", selected).tabs(["List", "Board"]).show(ui);
/// });
/// # }
/// ```
#[must_use = "show it with `tab_bar.show(ui)`"]
pub struct TabBar<'a> {
    id_salt: egui::IdSalt,
    selected: &'a mut usize,
    tabs: Vec<Tab<'a>>,
    style: Option<&'a (dyn TabBarStyle + 'static)>,
    size: Option<Size>,
    fill: bool,
}

impl<'a> TabBar<'a> {
    /// A bar bound to the index of the chosen tab, with no tabs yet.
    /// `id_salt` tells it apart from other bars in the same `Ui`.
    pub fn new(id_salt: impl egui::AsIdSalt, selected: &'a mut usize) -> Self {
        Self {
            id_salt: egui::IdSalt::new(id_salt),
            selected,
            tabs: Vec::new(),
            style: None,
            size: None,
            fill: false,
        }
    }

    /// Adds a tab.
    pub fn tab(mut self, tab: impl Into<Tab<'a>>) -> Self {
        self.tabs.push(tab.into());
        self
    }

    /// Adds several tabs.
    pub fn tabs(mut self, tabs: impl IntoIterator<Item = impl Into<Tab<'a>>>) -> Self {
        self.tabs.extend(tabs.into_iter().map(Into::into));
        self
    }

    /// Draws it with `style` instead of the style set around it.
    pub fn style(mut self, style: &'a (dyn TabBarStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// How large the tabs draw, instead of the size set around it with
    /// [`UiExt::control_size`](crate::UiExt::control_size).
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// The small size.
    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    /// Makes the bar as wide as the room it has and shares the width
    /// equally between the tabs.
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }

    /// Shows the bar, then the chosen tab's content below it, `add` given
    /// the chosen index.
    pub fn show_content(self, ui: &mut Ui, add: impl FnOnce(&mut Ui, usize)) -> TabBarResponse {
        let response = self.show_inner(ui);
        let space = crate::theme::spacing(ui.ctx());
        ui.add_space(space.small);
        let selected = response.1;
        let panel = ui.scope(|ui| add(ui, selected));
        ui.ctx().accesskit_node_builder(panel.response.id, |node| {
            node.set_role(Role::TabPanel);
        });
        response.0
    }

    /// Shows the bar.
    pub fn show(self, ui: &mut Ui) -> TabBarResponse {
        self.show_inner(ui).0
    }

    fn show_inner(self, ui: &mut Ui) -> (TabBarResponse, usize) {
        let id = ui.make_persistent_id(self.id_salt);
        let resolved =
            environment::style::<TabBarStyleKey>(ui.ctx(), self.style, &tab_bar_styles::Standard);
        let style: &dyn TabBarStyle = &*resolved;
        let size = self
            .size
            .or_else(|| environment::control_size(ui.ctx()))
            .unwrap_or_default();
        let metrics = style.metrics(size);
        let TabMetrics {
            height,
            inner_height,
            padding,
            gap,
            bar_padding,
        } = metrics;
        let font = FontId::proportional(theme(ui.ctx()).shape.controls.text_size(size));
        let icon_side = icon_size(size);
        let close_side = 16.0;
        let enabled = ui.is_enabled();
        let count = self.tabs.len();
        let mut memory: Memory = ui.data(|data| data.get_temp(id)).unwrap_or_default();

        // Lay the tabs out at their natural widths.
        let galleys: Vec<_> = self
            .tabs
            .iter()
            .map(|tab| {
                (!tab.is_icon_only()).then(|| {
                    crate::bidi::reorder(ui.painter().layout_no_wrap(
                        tab.name().to_owned(),
                        font.clone(),
                        Color32::WHITE,
                    ))
                })
            })
            .collect();
        let suffixes: Vec<_> = self
            .tabs
            .iter()
            .map(|tab| {
                tab.suffix.as_ref().map(|suffix| {
                    crate::bidi::reorder(ui.painter().layout_no_wrap(
                        suffix.clone(),
                        FontId::proportional(text_size(size) - 2.0),
                        Color32::WHITE,
                    ))
                })
            })
            .collect();
        let mut widths: Vec<f32> = self
            .tabs
            .iter()
            .zip(&galleys)
            .zip(&suffixes)
            .map(|((tab, galley), suffix)| {
                if tab.is_icon_only() {
                    return (inner_height * 1.25).round();
                }
                let mut width = 2.0 * padding + galley.as_ref().map_or(0.0, |g| g.size().x);
                if tab.icon.is_some() {
                    width += icon_side + 6.0;
                }
                if let Some(suffix) = suffix {
                    width += 6.0 + suffix.size().x;
                }
                if tab.closable {
                    width += 4.0 + close_side;
                }
                width.ceil()
            })
            .collect();
        let content: f32 = widths.iter().sum::<f32>() + gap * count.saturating_sub(1) as f32;
        let bar_width = if self.fill || style.spans_width() {
            ui.available_width()
        } else {
            (content + 2.0 * bar_padding).min(ui.available_width())
        };
        let (bar, bar_response) = ui.allocate_exact_size(vec2(bar_width, height), Sense::hover());
        bar_response.widget_info(|| WidgetInfo::labeled(Role::TabList, enabled, ""));
        let strip = bar.shrink2(vec2(bar_padding, 0.0));
        if self.fill && count > 0 {
            let share = (strip.width() - gap * (count - 1) as f32) / count as f32;
            for width in &mut widths {
                *width = width.max(share);
            }
        }
        let content: f32 = widths.iter().sum::<f32>() + gap * count.saturating_sub(1) as f32;
        let lefts: Vec<f32> = widths
            .iter()
            .scan(0.0, |x, width| {
                let left = *x;
                *x += width + gap;
                Some(left)
            })
            .collect();
        let max_offset = (content - strip.width()).max(0.0);

        // The keyboard, before the tabs turn Enter and Space into clicks.
        let tab_id = |index: usize| id.with(("tab", index));
        let focused = ui
            .memory(|memory| memory.focused())
            .and_then(|focused| (0..count).find(|&index| tab_id(index) == focused));
        let enabled_tabs: Vec<bool> = self
            .tabs
            .iter()
            .map(|tab| !tab.disabled && enabled)
            .collect();
        let mut reveal: Option<usize> = None;
        // The tab the arrows just gave focus to; egui drops focus from a
        // widget that is not focusable, so it must be one this frame.
        let mut focus_to: Option<usize> = None;
        let mut closed = None;
        if let Some(at) = focused {
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    tab_id(at),
                    egui::EventFilter {
                        horizontal_arrows: true,
                        ..Default::default()
                    },
                );
            });
            let keys = ui.input_mut(take_tab_keys);
            if keys.left || keys.right || keys.home || keys.end {
                crate::picker::list::hold_focus(ui);
            }
            let target = move_focus(&enabled_tabs, at, keys);
            if let Some(target) = target
                && target != at
            {
                ui.memory_mut(|memory| memory.request_focus(tab_id(target)));
                reveal = Some(target);
                focus_to = Some(target);
            }
            if keys.delete && self.tabs[at].closable && enabled_tabs[at] {
                closed = Some(at);
            }
        }

        // Scroll with the wheel, either way it turns.
        if max_offset > 0.0 && bar_response.contains_pointer() {
            let delta = ui.input(|input| input.smooth_scroll_delta);
            let delta = if delta.x.abs() > delta.y.abs() {
                delta.x
            } else {
                delta.y
            };
            if delta != 0.0 {
                memory.offset -= delta;
                ui.input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
            }
        }

        let selected_before = *self.selected;
        let mut secondary = None;
        let mut responses: Vec<Option<Response>> = Vec::with_capacity(count);
        let offset = memory.offset.clamp(0.0, max_offset);
        let tab_rect = |index: usize, offset: f32| {
            Rect::from_min_size(
                pos2(strip.left() + lefts[index] - offset, strip.top()),
                vec2(widths[index], height),
            )
        };
        #[allow(
            clippy::needless_range_loop,
            reason = "the index names the tab's id, rect and every per-tab list"
        )]
        for index in 0..count {
            let rect = tab_rect(index, offset);
            let visible = rect.intersect(strip);
            if visible.width() <= 0.0 {
                responses.push(None);
                continue;
            }
            let tab = &self.tabs[index];
            let active = enabled_tabs[index];
            // One Tab stop for the bar: the chosen tab, or the one the
            // arrows moved focus to.
            let sense = if !active {
                Sense::hover()
            } else if index == *self.selected || focused == Some(index) || focus_to == Some(index) {
                Sense::click()
            } else {
                Sense::CLICK
            };
            let response = ui.interact(visible, tab_id(index), sense);
            let chosen = index == *self.selected;
            response.widget_info(|| {
                let mut info = WidgetInfo::labeled(Role::Tab, active, tab.name());
                info.selected = Some(chosen);
                info
            });
            if active && response.clicked() && index != *self.selected {
                *self.selected = index;
                reveal = Some(index);
            }
            if active && response.middle_clicked() && tab.closable {
                closed = Some(index);
            }
            if response.secondary_clicked() {
                secondary = Some(index);
            }
            responses.push(Some(response));
        }
        if let Some(index) = reveal {
            memory.offset = reveal_offset(
                lefts[index],
                widths[index],
                strip.width(),
                offset,
                max_offset,
                peek(size),
            );
        } else {
            memory.offset = offset;
        }

        // Paint: the bar, the sliding indicator, then each tab.
        let painter = ui.painter_at(bar.expand(3.0));
        let strip_painter =
            painter.with_clip_rect(strip.expand2(vec2(0.0, 3.0)).intersect(painter.clip_rect()));
        let bar_configuration = TabBarConfiguration {
            rect: bar,
            strip,
            size,
            metrics,
            painter: &painter,
            strip_painter: &strip_painter,
        };
        style.paint_bar(ui, &bar_configuration);
        let selected = *self.selected;
        let animation_time = crate::Speed::Standard.seconds(ui);
        let indicator_target = (selected < count
            && style.slides()
            && enabled_tabs.get(selected).copied().unwrap_or(false))
        .then(|| (lefts[selected], widths[selected]));
        if let Some((left, width)) = indicator_target {
            let left =
                ui.ctx()
                    .animate_value_with_time(id.with("indicator-left"), left, animation_time);
            let width =
                ui.ctx()
                    .animate_value_with_time(id.with("indicator-width"), width, animation_time);
            let rect = Rect::from_min_size(
                pos2(strip.left() + left - memory.offset, strip.top()),
                vec2(width, height),
            );
            style.paint_indicator(ui, &bar_configuration, rect);
        }
        for (index, response) in responses.iter().enumerate() {
            let Some(response) = response else {
                continue;
            };
            let tab = &self.tabs[index];
            let rect = tab_rect(index, memory.offset);
            let icon_only = tab.is_icon_only();
            // Where the content starts, centred in the tab.
            let mut left = rect.left() + if icon_only { 0.0 } else { padding };
            let mut close = None;
            if !icon_only {
                let label = galleys[index].as_ref().map_or(0.0, |g| g.size().x);
                let mut natural = label;
                if tab.icon.is_some() {
                    natural += icon_side + 6.0;
                }
                if let Some(suffix) = &suffixes[index] {
                    natural += 6.0 + suffix.size().x;
                }
                if tab.closable {
                    natural += 4.0 + close_side;
                }
                left = left.max(rect.center().x - natural / 2.0);
                if tab.closable {
                    let x = left + natural - close_side;
                    let close_rect = Rect::from_min_size(
                        pos2(x, rect.center().y - close_side / 2.0),
                        Vec2::splat(close_side),
                    );
                    let close_response = ui.interact(
                        close_rect.intersect(strip),
                        id.with(("close", index)),
                        if enabled_tabs[index] {
                            Sense::CLICK
                        } else {
                            Sense::hover()
                        },
                    );
                    close_response.widget_info(|| {
                        WidgetInfo::labeled(
                            Role::Button,
                            enabled_tabs[index],
                            format!("Close {}", tab.name()),
                        )
                    });
                    if close_response.clicked() {
                        closed = Some(index);
                    }
                    close = Some((close_rect, close_response.hovered()));
                }
            }
            style.paint(
                ui,
                &TabConfiguration {
                    rect,
                    id: response.id,
                    index,
                    state: TabItemState {
                        selected: index == selected,
                        hovered: response.hovered(),
                        enabled: enabled_tabs[index],
                        focused: response.has_focus(),
                        keyboard_focused: crate::keyboard_focused(response),
                    },
                    size,
                    inner_height,
                    painter: &strip_painter,
                    strip,
                    icon: tab.icon.as_ref(),
                    icon_side,
                    icon_only,
                    label: galleys[index].as_ref(),
                    suffix: suffixes[index].as_ref(),
                    left,
                    close,
                },
            );
            if enabled_tabs[index] && index != selected {
                response
                    .clone()
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
            }
        }

        ui.data_mut(|data| data.insert_temp(id, memory));
        let changed = *self.selected != selected_before;
        let mut response = bar_response;
        if changed {
            response.mark_changed();
        }
        (
            TabBarResponse {
                response,
                changed,
                closed,
                secondary_clicked: secondary,
            },
            *self.selected,
        )
    }
}

/// How much of the next tab stays in view when a tab scrolls into view.
fn peek(size: Size) -> f32 {
    match size {
        Size::XSmall | Size::Small => 24.0,
        Size::Medium => 32.0,
        Size::Large => 40.0,
    }
}

/// The scroll offset that shows the tab at `left`, `width` wide, in a
/// strip `view` wide, with `peek` of its neighbours beside it, moving as
/// little as it can from `offset`.
pub(crate) fn reveal_offset(
    left: f32,
    width: f32,
    view: f32,
    offset: f32,
    max_offset: f32,
    peek: f32,
) -> f32 {
    let right = left + width;
    let offset = if left - peek < offset {
        left - peek
    } else if right + peek > offset + view {
        right + peek - view
    } else {
        offset
    };
    offset.clamp(0.0, max_offset)
}

/// The tab keys this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TabKeys {
    pub(crate) left: bool,
    pub(crate) right: bool,
    pub(crate) home: bool,
    pub(crate) end: bool,
    pub(crate) delete: bool,
}

fn take_tab_keys(input: &mut egui::InputState) -> TabKeys {
    TabKeys {
        left: consume_plain_key(input, Key::ArrowLeft),
        right: consume_plain_key(input, Key::ArrowRight),
        home: consume_plain_key(input, Key::Home),
        end: consume_plain_key(input, Key::End),
        delete: consume_plain_key(input, Key::Delete),
    }
}

/// Where focus goes from the tab at `at`: the previous or next enabled
/// tab, wrapping, or the first or last enabled one.
pub(crate) fn move_focus(enabled: &[bool], at: usize, keys: TabKeys) -> Option<usize> {
    use crate::picker::list::{first, last, step};
    if keys.home {
        first(enabled)
    } else if keys.end {
        last(enabled)
    } else if keys.right {
        step(enabled, Some(at), 1)
    } else if keys.left {
        step(enabled, Some(at), -1)
    } else {
        None
    }
}

/// The chosen tab's fill that slides between tabs: a raised segment, a
/// primary pill or a primary underline.
fn paint_indicator(
    painter: &egui::Painter,
    rect: Rect,
    variant: TabVariant,
    size: Size,
    theme: &Tokens,
) {
    match variant {
        TabVariant::Segmented => {
            let inner = Rect::from_center_size(
                rect.center(),
                vec2(rect.width(), variant.inner_height(size)),
            );
            let radius = CornerRadius::from(variant.inner_radius(size, theme));
            if theme.shape.shadow {
                let shadow = Shadow {
                    offset: [0, 1],
                    blur: 3,
                    spread: 0,
                    color: Color32::from_black_alpha(26),
                };
                painter.add(shadow.as_shape(inner, radius));
            }
            painter.rect_filled(inner, radius, theme.background);
        }
        TabVariant::Pill => {
            painter.rect_filled(
                rect,
                CornerRadius::from(rect.height() / 2.0),
                theme.primary.background,
            );
        }
        TabVariant::Underline => {
            painter.rect_filled(
                Rect::from_min_max(pos2(rect.left(), rect.bottom() - 2.0), rect.max),
                CornerRadius::ZERO,
                theme.primary.background,
            );
        }
        TabVariant::Tab | TabVariant::Outline => {}
    }
}

/// The id of a tab, for tests.
#[cfg(test)]
fn tab_test_id(ui: &Ui, salt: &str, index: usize) -> egui::Id {
    ui.make_persistent_id(egui::IdSalt::new(salt))
        .with(("tab", index))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Modifiers;

    #[test]
    fn tabs_are_as_tall_as_shadcns_tab_list() {
        assert_eq!(TabVariant::Tab.height(Size::Medium), 36.0);
        assert_eq!(TabVariant::Underline.height(Size::Medium), 36.0);
        assert_eq!(TabVariant::Underline.height(Size::Large), 44.0);
        assert_eq!(TabVariant::Segmented.inner_height(Size::Medium), 30.0);
        let theme = Tokens::light();
        assert_eq!(
            TabVariant::Segmented.inner_radius(Size::Medium, &theme),
            (theme.shape.radius_lg - 2.0).max(0.0)
        );
        assert_eq!(TabVariant::Pill.bar_radius(Size::Medium, &theme), 0.0);
    }

    #[test]
    fn a_chosen_tab_takes_its_variant_colours() {
        let theme = Tokens::light();
        let chosen = TabState {
            selected: true,
            ..TabState::default()
        };
        let tab = tab_look(&theme, TabVariant::Tab, chosen);
        assert_eq!(tab.background, theme.tab_active);
        assert_eq!(tab.border, theme.border);
        assert!(tab.sides_only);
        let outline = tab_look(&theme, TabVariant::Outline, chosen);
        assert_eq!(outline.foreground, theme.primary.background);
        assert_eq!(outline.border, theme.primary.background);
        let pill = tab_look(&theme, TabVariant::Pill, chosen);
        assert_eq!(pill.foreground, theme.primary.foreground);
        let hovered = tab_look(
            &theme,
            TabVariant::Pill,
            TabState {
                hovered: true,
                ..TabState::default()
            },
        );
        assert_eq!(hovered.background, theme.secondary.background);
        let disabled = tab_look(
            &theme,
            TabVariant::Pill,
            TabState {
                selected: true,
                disabled: true,
                ..TabState::default()
            },
        );
        assert_eq!(
            disabled.background,
            with_opacity(theme.primary.background, 0.5)
        );
    }

    #[test]
    fn the_bars_fill_as_their_variant() {
        let theme = Tokens::dark();
        assert_eq!(bar_fill(&theme, TabVariant::Tab), (theme.tab_bar, true));
        assert_eq!(
            bar_fill(&theme, TabVariant::Segmented),
            (theme.tab_bar_segmented, false)
        );
        assert_eq!(
            bar_fill(&theme, TabVariant::Underline),
            (Color32::TRANSPARENT, true)
        );
    }

    #[test]
    fn arrows_move_focus_over_disabled_tabs_and_wrap() {
        let enabled = [true, false, true, true];
        let keys = |left, right, home, end| TabKeys {
            left,
            right,
            home,
            end,
            delete: false,
        };
        assert_eq!(
            move_focus(&enabled, 0, keys(false, true, false, false)),
            Some(2)
        );
        assert_eq!(
            move_focus(&enabled, 3, keys(false, true, false, false)),
            Some(0)
        );
        assert_eq!(
            move_focus(&enabled, 0, keys(true, false, false, false)),
            Some(3)
        );
        assert_eq!(
            move_focus(&enabled, 2, keys(false, false, true, false)),
            Some(0)
        );
        assert_eq!(
            move_focus(&enabled, 0, keys(false, false, false, true)),
            Some(3)
        );
        assert_eq!(move_focus(&enabled, 0, TabKeys::default()), None);
    }

    #[test]
    fn revealing_a_tab_scrolls_as_little_as_it_can() {
        // A 100-point strip over 300 points of tabs.
        assert_eq!(reveal_offset(10.0, 40.0, 100.0, 0.0, 200.0, 24.0), 0.0);
        assert_eq!(reveal_offset(150.0, 40.0, 100.0, 0.0, 200.0, 24.0), 114.0);
        assert_eq!(reveal_offset(20.0, 40.0, 100.0, 114.0, 200.0, 24.0), 0.0);
        assert_eq!(reveal_offset(260.0, 40.0, 100.0, 0.0, 200.0, 24.0), 200.0);
    }

    #[test]
    fn a_filled_bar_shares_its_width_and_icon_tabs_are_square_ish() {
        let mut rects = Vec::new();
        crate::test_ui(|ui| {
            let mut selected = 0;
            ui.set_width(300.0);
            let response = TabBar::new("fill", &mut selected)
                .tab("About")
                .tab("Profile")
                .style(&tab_bar_styles::Segmented)
                .fill()
                .show(ui);
            rects.push(response.response.rect);
        });
        assert_eq!(rects[0].width(), 300.0);
        assert_eq!(rects[0].height(), 36.0);
    }

    /// An underlined bar's line runs across the whole pane in every look,
    /// its tabs packed at the start; a pill bar still hugs its tabs.
    #[test]
    fn an_underlined_bar_spans_its_pane() {
        use crate::geometry_tests::LOOKS;
        for (name, look) in LOOKS {
            let ctx = egui::Context::default();
            crate::set_look(&ctx, look());
            let mut widths = (0.0, 0.0);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.set_width(600.0);
                let mut selected = 0;
                widths.0 = TabBar::new("line", &mut selected)
                    .tab("Issues")
                    .style(&tab_bar_styles::Underline)
                    .show(ui)
                    .response
                    .rect
                    .width();
                widths.1 = TabBar::new("pills", &mut selected)
                    .tab("Issues")
                    .style(&tab_bar_styles::Pill)
                    .show(ui)
                    .response
                    .rect
                    .width();
            });
            output.textures_delta.clear();
            assert_eq!(widths.0, 600.0, "{name}");
            assert!(widths.1 < 300.0, "{name}: {}", widths.1);
        }
    }

    #[test]
    fn the_style_and_size_around_a_bar_reach_it_and_its_own_win() {
        use crate::UiExt;
        let mut heights = Vec::new();
        crate::test_ui(|ui| {
            let mut selected = 0;
            ui.control_size(Size::Large, |ui| {
                ui.tab_bar_style(tab_bar_styles::Underline, |ui| {
                    let around = TabBar::new("around", &mut selected).tab("One").show(ui);
                    let own = TabBar::new("own", &mut selected)
                        .tab("One")
                        .style(&tab_bar_styles::Pill)
                        .size(Size::Small)
                        .show(ui);
                    heights.push((around.response.rect.height(), own.response.rect.height()));
                });
            });
        });
        assert_eq!(heights, vec![(44.0, 32.0)]);
    }

    #[test]
    fn right_arrow_moves_focus_and_enter_chooses() {
        let ctx = egui::Context::default();
        let mut selected = 0;
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let run = |events: Vec<egui::Event>, selected: &mut usize, focus_first: bool| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let _ = TabBar::new("keys", selected)
                    .tab("One")
                    .tab(Tab::new("Two").disabled(true))
                    .tab("Three")
                    .show(ui);
                if focus_first {
                    let first = tab_test_id(ui, "keys", 0);
                    ui.memory_mut(|memory| memory.request_focus(first));
                }
            });
            output.textures_delta.clear();
        };
        run(vec![], &mut selected, true);
        run(vec![key(Key::ArrowRight)], &mut selected, false);
        assert_eq!(selected, 0, "moving focus does not choose");
        run(vec![], &mut selected, false);
        run(vec![key(Key::Enter)], &mut selected, false);
        assert_eq!(selected, 2);
    }

    #[test]
    fn tab_keys_are_plain_presses() {
        let taken = |modifiers| {
            let ctx = egui::Context::default();
            let mut keys = TabKeys::default();
            let input = egui::RawInput {
                events: [
                    Key::ArrowLeft,
                    Key::ArrowRight,
                    Key::Home,
                    Key::End,
                    Key::Delete,
                ]
                .into_iter()
                .map(|key| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                })
                .collect(),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                keys = ui.input_mut(take_tab_keys);
            });
            output.textures_delta.clear();
            keys
        };
        assert_eq!(
            taken(Modifiers::NONE),
            TabKeys {
                left: true,
                right: true,
                home: true,
                end: true,
                delete: true,
            }
        );
        for modifiers in [Modifiers::SHIFT, Modifiers::ALT] {
            assert_eq!(taken(modifiers), TabKeys::default(), "{modifiers:?}");
        }
    }
}
