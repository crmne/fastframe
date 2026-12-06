//! Dockable tabbed panels for [fastframe-ui](https://docs.rs/fastframe-ui),
//! as in an IDE: drag a tab onto another panel to move it there, onto a
//! panel's edge to split it, or out of the window to float it; drag the
//! lines between panels to resize them.
//!
//! [egui_dock](https://docs.rs/egui_dock) does the docking; this crate
//! draws it in the fastframe-ui theme. Keep an [`DockState`] (which tabs
//! there are and how the panels split) in your app, implement
//! [`TabViewer`] to say what each tab is called and shows, and show it with
//! [`Dock`]:
//!
//! ```
//! use fastframe_ui_dock::{Dock, DockState, NodeIndex, TabViewer};
//!
//! struct Files;
//!
//! impl TabViewer for Files {
//!     type Tab = String;
//!
//!     fn id(&mut self, tab: &mut String) -> egui::Id {
//!         egui::Id::unique(tab.as_str())
//!     }
//!
//!     fn title(&mut self, tab: &mut String) -> egui::WidgetText {
//!         tab.as_str().into()
//!     }
//!
//!     fn ui(&mut self, ui: &mut egui::Ui, tab: &mut String) {
//!         ui.label(format!("The contents of {tab}"));
//!     }
//! }
//!
//! // Once, when the app starts:
//! let mut state = DockState::new(vec!["main.rs".to_owned(), "lib.rs".to_owned()]);
//! state
//!     .main_surface_mut()
//!     .split_right(NodeIndex::root(), 0.7, vec!["Outline".to_owned()]);
//!
//! // Every frame:
//! # egui::__run_test_ui(|ui| {
//! Dock::new(&mut state).show(ui, &mut Files);
//! # });
//! ```
//!
//! As in fastframe-ui, the dock says what it holds and a [`DockStyle`]
//! decides how it looks: set one for a dock with [`Dock::style`], or for
//! every dock in a part of the window with [`DockUiExt::dock_style`].
//! Everything else egui_dock offers is one call away with [`Dock::area`].

#![warn(missing_debug_implementations)]

use std::sync::Arc;

use egui::Ui;
use fastframe_ui::environment::{self, Key};
use fastframe_ui::{Size, Tokens, tokens};

pub use egui_dock;
pub use egui_dock::{DockArea, DockState, NodeIndex, SurfaceIndex, TabIndex, TabViewer};

/// Decides how a [`Dock`] looks, like fastframe-ui's `ButtonStyle` decides
/// how a button looks.
///
/// egui_dock draws the tabs, the bars, the drop targets and the lines
/// between panels from one [`egui_dock::Style`]: a style builds it from
/// the theme and the control size, once a frame. Start from a built-in
/// style's and change what you need:
///
/// ```
/// use fastframe_ui::{Size, Tokens};
/// use fastframe_ui_dock::{DockStyle, dock_styles, egui_dock};
///
/// /// The standard look with the panels' lines in the primary colour.
/// struct Wired;
///
/// impl DockStyle for Wired {
///     fn dock_style(&self, theme: &Tokens, size: Size) -> egui_dock::Style {
///         let mut style = dock_styles::Standard.dock_style(theme, size);
///         style.separator.color_idle = theme.primary.background;
///         style.separator.width = 2.0;
///         style
///     }
/// }
/// ```
pub trait DockStyle: Send + Sync + std::any::Any {
    /// egui_dock's style for this theme, with tab bars as tall as `size`.
    fn dock_style(&self, theme: &Tokens, size: Size) -> egui_dock::Style;
}

/// The dock styles that come with the crate.
pub mod dock_styles {
    use egui::{CornerRadius, Margin, Stroke};
    use egui_dock::{
        ButtonsStyle, LeafHighlighting, OverlayStyle, SeparatorStyle, Style, TabBarStyle,
        TabBodyStyle, TabInteractionStyle, TabStyle,
    };
    use fastframe_ui::{Size, Tokens};

    use super::DockStyle;

    /// fastframe-ui's tab bar: tabs on a tinted bar, the chosen one lifted
    /// to the page with lines at its sides, as `TabBar`'s default variant
    /// draws them. The default.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Standard;

    /// Round tabs on the page's background, the chosen one filled with the
    /// secondary colour, and no lines under the tabs: lighter, for docks
    /// with few panels.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Pill;

    /// The fastframe look's dock (`Look::fastframe`): the tab bar on the
    /// panel colour, as tall as a control one size smaller than the
    /// dock's, the chosen tab lifted onto the page's colour with its name
    /// in the ink, the rest in the secondary colour, and hairlines between
    /// panes. An app sets it for its look with
    /// `look.replace(dock_styles::Standard, ..)`.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Fastframe;

    /// The Signal look's dock (`Look::signal`): the tab bar a sunken
    /// tray as tall as a control one size smaller than the dock's, the
    /// chosen tab standing in it on the page's colour with its name in
    /// the ink, the rest in the secondary colour, the keyboard's tab ringed
    /// in the signal. An app sets it for its look with
    /// `look.replace(dock_styles::Standard, ..)`.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Signal;

    /// The Studio look's dock (`Look::studio`): square tabs on the panel
    /// colour at the look's control height, the chosen one on the page's
    /// colour edged by seams, the rest in the secondary colour and lit a
    /// step under the pointer, and seams between panes. An app sets
    /// it for its look with
    /// `look.replace(dock_styles::Standard, ..)`.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Studio;

    /// The parts both styles share: the lines between panels, the drop
    /// targets, the close and add buttons and the panels' bodies.
    fn base(theme: &Tokens, size: Size) -> Style {
        let quiet = theme.muted_foreground;
        let strong = theme.foreground;
        let hover = theme.accent;
        let edge = theme.border;
        Style {
            dock_area_padding: None,
            main_surface_border_stroke: Stroke::NONE,
            main_surface_border_rounding: CornerRadius::ZERO,
            buttons: ButtonsStyle {
                close_tab_color: quiet,
                close_tab_active_color: strong,
                close_tab_bg_fill: hover,
                add_tab_color: quiet,
                add_tab_active_color: strong,
                add_tab_bg_fill: hover,
                add_tab_border_color: edge,
                close_all_tabs_color: quiet,
                close_all_tabs_active_color: strong,
                close_all_tabs_bg_fill: hover,
                close_all_tabs_border_color: edge,
                close_all_tabs_disabled_color: theme.muted,
                collapse_tabs_color: quiet,
                collapse_tabs_active_color: strong,
                collapse_tabs_bg_fill: hover,
                collapse_tabs_border_color: edge,
                minimize_window_color: quiet,
                minimize_window_active_color: strong,
                minimize_window_bg_fill: hover,
                minimize_window_border_color: edge,
                show_tab_bar_color: quiet,
                show_tab_bar_active_color: strong,
                ..ButtonsStyle::default()
            },
            separator: SeparatorStyle {
                width: 1.0,
                color_idle: edge,
                color_hovered: theme.ring,
                color_dragged: theme.primary.background,
                ..SeparatorStyle::default()
            },
            tab_bar: TabBarStyle {
                bg_fill: theme.tab.bar,
                height: theme.shape.controls.heights[size],
                // The first tab starts where the panel's content does.
                inner_margin: Margin::symmetric(inset(theme), 0),
                corner_radius: CornerRadius::ZERO,
                hline_color: edge,
                // Tabs that do not fit scroll with the wheel, as
                // fastframe-ui's tab bar does. egui_dock's bar for them
                // takes 7.5 points off the top of the panel, off the
                // pixel grid, in egui's colours rather than the theme's.
                show_scroll_bar_on_overflow: false,
                ..TabBarStyle::default()
            },
            tab: TabStyle::default(),
            overlay: OverlayStyle {
                selection_color: theme.primary.background.gamma_multiply(0.25),
                button_color: theme.muted_foreground,
                button_border_stroke: Stroke::new(1.0, theme.border),
                hovered_leaf_highlight: LeafHighlighting {
                    color: theme.primary.background.gamma_multiply(0.08),
                    corner_radius: CornerRadius::same(radius(theme.shape.radius)),
                    stroke: Stroke::new(1.0, theme.primary.background.gamma_multiply(0.5)),
                    expansion: 0.0,
                },
                ..OverlayStyle::default()
            },
        }
    }

    /// The look's content inset, as a margin: how far a panel's tabs and
    /// content sit in from its sides.
    fn inset(theme: &Tokens) -> i8 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a look's content inset is a few points"
        )]
        let points = theme.shape.metrics.content_inset.clamp(0.0, 127.0).round() as i8;
        points
    }

    fn body(theme: &Tokens) -> TabBodyStyle {
        TabBodyStyle {
            // The content inset, so a panel's content lines up with its
            // first tab and with the window's other panes.
            inner_margin: Margin::same(inset(theme)),
            stroke: Stroke::NONE,
            corner_radius: CornerRadius::ZERO,
            bg_fill: theme.background,
            hidden_tab_bar_drag_height: None,
        }
    }

    /// The height of a tab bar whose tabs round their top corners by the
    /// look's radius: a control one size smaller than the dock's, so the
    /// corners read in proportion to the tab, as on a small button.
    fn rounded_tab_height(theme: &Tokens, size: Size) -> f32 {
        let smaller = match size {
            Size::XSmall | Size::Small => Size::XSmall,
            Size::Medium => Size::Small,
            Size::Large => Size::Medium,
        };
        theme.shape.controls.heights[smaller]
    }

    fn radius(points: f32) -> u8 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "theme radii are a few points"
        )]
        let points = points.clamp(0.0, 255.0).round() as u8;
        points
    }

    impl DockStyle for Standard {
        fn dock_style(&self, theme: &Tokens, size: Size) -> Style {
            let mut style = base(theme, size);
            let tab = |bg_fill, text_color, outline_color| TabInteractionStyle {
                outline_color,
                corner_radius: CornerRadius::ZERO,
                bg_fill,
                text_color,
            };
            let clear = egui::Color32::TRANSPARENT;
            let chosen = tab(theme.tab.active, theme.tab.active_foreground, theme.border);
            let other = tab(clear, theme.tab.foreground, clear);
            style.tab = TabStyle {
                active: chosen.clone(),
                focused: chosen,
                active_with_kb_focus: tab(
                    theme.tab.active,
                    theme.tab.active_foreground,
                    theme.ring,
                ),
                focused_with_kb_focus: tab(
                    theme.tab.active,
                    theme.tab.active_foreground,
                    theme.ring,
                ),
                inactive: other,
                hovered: tab(clear, theme.foreground, clear),
                inactive_with_kb_focus: tab(clear, theme.foreground, theme.ring),
                tab_body: body(theme),
                hline_below_active_tab_name: false,
                spacing: 0.0,
                minimum_width: None,
            };
            style
        }
    }

    impl DockStyle for Fastframe {
        fn dock_style(&self, theme: &Tokens, size: Size) -> Style {
            let mut style = base(theme, size);
            style.tab_bar.height = rounded_tab_height(theme, size);
            style.tab_bar.bg_fill = theme.sidebar.background;
            style.tab_bar.hline_color = theme.border;
            let round = CornerRadius {
                nw: radius(theme.shape.radius),
                ne: radius(theme.shape.radius),
                sw: 0,
                se: 0,
            };
            let tab = |bg_fill, text_color, outline_color| TabInteractionStyle {
                outline_color,
                corner_radius: round,
                bg_fill,
                text_color,
            };
            let clear = egui::Color32::TRANSPARENT;
            let chosen = tab(theme.background, theme.foreground, theme.border);
            style.tab = TabStyle {
                active: chosen.clone(),
                focused: chosen,
                active_with_kb_focus: tab(theme.background, theme.foreground, theme.ring),
                focused_with_kb_focus: tab(theme.background, theme.foreground, theme.ring),
                inactive: tab(clear, theme.muted_foreground, clear),
                hovered: tab(clear, theme.foreground, clear),
                inactive_with_kb_focus: tab(clear, theme.foreground, theme.ring),
                tab_body: body(theme),
                hline_below_active_tab_name: false,
                spacing: 2.0,
                minimum_width: None,
            };
            style
        }
    }

    impl DockStyle for Signal {
        fn dock_style(&self, theme: &Tokens, size: Size) -> Style {
            let mut style = base(theme, size);
            style.tab_bar.height = rounded_tab_height(theme, size);
            style.tab_bar.bg_fill = theme.tab.bar_segmented;
            style.tab_bar.hline_color = theme.border;
            let round = CornerRadius {
                nw: radius(theme.shape.radius),
                ne: radius(theme.shape.radius),
                sw: 0,
                se: 0,
            };
            let tab = |bg_fill, text_color, outline_color| TabInteractionStyle {
                outline_color,
                corner_radius: round,
                bg_fill,
                text_color,
            };
            let clear = egui::Color32::TRANSPARENT;
            let chosen = tab(theme.background, theme.foreground, theme.border);
            style.tab = TabStyle {
                active: chosen.clone(),
                focused: chosen,
                active_with_kb_focus: tab(theme.background, theme.foreground, theme.ring),
                focused_with_kb_focus: tab(theme.background, theme.foreground, theme.ring),
                inactive: tab(clear, theme.muted_foreground, clear),
                hovered: tab(clear, theme.foreground, clear),
                inactive_with_kb_focus: tab(clear, theme.foreground, theme.ring),
                tab_body: body(theme),
                hline_below_active_tab_name: false,
                spacing: 2.0,
                minimum_width: None,
            };
            style
        }
    }

    impl DockStyle for Studio {
        fn dock_style(&self, theme: &Tokens, size: Size) -> Style {
            let mut style = base(theme, size);
            style.tab_bar.height = theme.shape.controls.heights[size] + 2.0;
            style.tab_bar.bg_fill = theme.sidebar.background;
            style.tab_bar.hline_color = theme.border;
            style.tab_bar.corner_radius = CornerRadius::ZERO;
            let tab = |bg_fill, text_color, outline_color| TabInteractionStyle {
                outline_color,
                corner_radius: CornerRadius::ZERO,
                bg_fill,
                text_color,
            };
            let clear = egui::Color32::TRANSPARENT;
            let chosen = tab(theme.background, theme.foreground, theme.border);
            style.tab = TabStyle {
                active: chosen.clone(),
                focused: chosen,
                active_with_kb_focus: tab(theme.background, theme.foreground, theme.ring),
                focused_with_kb_focus: tab(theme.background, theme.foreground, theme.ring),
                inactive: tab(clear, theme.muted_foreground, clear),
                hovered: tab(theme.secondary.hover, theme.foreground, clear),
                inactive_with_kb_focus: tab(clear, theme.foreground, theme.ring),
                tab_body: body(theme),
                hline_below_active_tab_name: false,
                spacing: 0.0,
                minimum_width: None,
            };
            style
        }
    }

    impl DockStyle for Pill {
        fn dock_style(&self, theme: &Tokens, size: Size) -> Style {
            let mut style = base(theme, size);
            style.tab_bar.bg_fill = theme.background;
            style.tab_bar.hline_color = egui::Color32::TRANSPARENT;
            style.tab_bar.inner_margin = Margin::symmetric(inset(theme), 3);
            let round = CornerRadius::same(radius(theme.shape.radius));
            let tab = |bg_fill, text_color, outline_color| TabInteractionStyle {
                outline_color,
                corner_radius: round,
                bg_fill,
                text_color,
            };
            let clear = egui::Color32::TRANSPARENT;
            let chosen = tab(
                theme.secondary.background,
                theme.secondary.foreground,
                clear,
            );
            style.tab = TabStyle {
                active: chosen,
                focused: tab(theme.secondary.active, theme.secondary.foreground, clear),
                active_with_kb_focus: tab(
                    theme.secondary.background,
                    theme.secondary.foreground,
                    theme.ring,
                ),
                focused_with_kb_focus: tab(
                    theme.secondary.active,
                    theme.secondary.foreground,
                    theme.ring,
                ),
                inactive: tab(clear, theme.muted_foreground, clear),
                hovered: tab(theme.secondary.hover, theme.foreground, clear),
                inactive_with_kb_focus: tab(clear, theme.foreground, theme.ring),
                tab_body: body(theme),
                hline_below_active_tab_name: false,
                spacing: 4.0,
                minimum_width: None,
            };
            style
        }
    }
}

/// `style` with no padding at the sides of a tab's content, for a pane
/// that holds a list, a tree or a table: their rows already sit in from
/// the edge, by as much as the dock pads a pane, so padded again their
/// text would start twice as far in as the tab's title. Return it from
/// [`TabViewer::tab_style_override`] for those tabs:
///
/// ```
/// # use fastframe_ui_dock::{TabViewer, egui_dock::TabStyle};
/// # struct Panes;
/// # impl TabViewer for Panes {
/// #     type Tab = &'static str;
/// #     fn id(&mut self, tab: &mut Self::Tab) -> egui::Id { egui::Id::new(*tab) }
/// #     fn title(&mut self, tab: &mut Self::Tab) -> egui::WidgetText { (*tab).into() }
/// #     fn ui(&mut self, _ui: &mut egui::Ui, _tab: &mut Self::Tab) {}
/// fn tab_style_override(&self, tab: &Self::Tab, style: &TabStyle) -> Option<TabStyle> {
///     (*tab == "Outline").then(|| fastframe_ui_dock::flush_sides(style))
/// }
/// # }
/// ```
pub fn flush_sides(style: &egui_dock::TabStyle) -> egui_dock::TabStyle {
    let mut style = style.clone();
    style.tab_body.inner_margin.left = 0;
    style.tab_body.inner_margin.right = 0;
    style
}

/// The key of the [`DockStyle`] set around a point, so an app's
/// [`Look`](fastframe_ui::Look) can give one:
/// `look.replace(dock_styles::Standard, ..)`.
#[derive(Debug)]
pub struct DockStyleKey;

impl Key for DockStyleKey {
    type Value = Arc<dyn DockStyle>;
    const NAME: &'static str = "fastframe-ui-dock-env-dock-style";
}

impl environment::StyleKey for DockStyleKey {
    type Style = dyn DockStyle;

    fn type_of(style: &Self::Style) -> std::any::TypeId {
        let style: &dyn std::any::Any = style;
        style.type_id()
    }
}

impl<S: DockStyle> environment::Holds<S> for DockStyleKey {
    fn hold(style: S) -> Arc<dyn DockStyle> {
        Arc::new(style)
    }
}

impl environment::BuiltInStyle for dock_styles::Standard {
    type Key = DockStyleKey;
}

impl environment::BuiltInStyle for dock_styles::Pill {
    type Key = DockStyleKey;
}

/// Sets the dock style for a part of the window.
pub trait DockUiExt {
    /// Draws every [`Dock`] inside `add_contents` that does not choose a
    /// style of its own with [`Dock::style`].
    fn dock_style<R>(
        &mut self,
        style: impl DockStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;
}

impl DockUiExt for Ui {
    fn dock_style<R>(
        &mut self,
        style: impl DockStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        environment::with::<DockStyleKey, R>(self, Arc::new(style), add_contents)
    }
}

/// Dockable tabbed panels, filling the space they are given, drawn in the
/// fastframe-ui theme.
///
/// Tabs can be closed (the [`TabViewer`] decides which with
/// `is_closeable`), dragged to another panel, split off to a side of one,
/// or floated in a window of their own; right-clicking a tab offers the
/// same. The dock fills the [`Ui`] it is shown in, so give it a sized
/// area, such as a central panel.
#[must_use = "show it with `.show(ui, &mut viewer)`"]
pub struct Dock<'a, Tab> {
    area: DockArea<'a, Tab>,
    style: Option<&'a (dyn DockStyle + 'static)>,
    size: Option<Size>,
    salt: Option<egui::IdSalt>,
}

impl<Tab> std::fmt::Debug for Dock<'_, Tab> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Dock")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl<'a, Tab> Dock<'a, Tab> {
    /// A dock showing `state`, with close buttons on its tabs.
    pub fn new(state: &'a mut DockState<Tab>) -> Self {
        Self {
            area: DockArea::new(state)
                .show_close_buttons(true)
                .show_leaf_collapse_buttons(false)
                .show_leaf_close_all_buttons(false),
            style: None,
            size: None,
            salt: None,
        }
    }

    /// Draws it with `style` instead of the style set around it.
    pub fn style(mut self, style: &'a (dyn DockStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// How tall its tab bars are. By default, the control size set around
    /// it, or [`Size::Medium`].
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// Whether tabs have close buttons (they do by default).
    pub fn close_buttons(mut self, show: bool) -> Self {
        self.area = self.area.show_close_buttons(show);
        self
    }

    /// Whether tab bars end with a + button, which calls
    /// `TabViewer::on_add` (they do not by default).
    pub fn add_buttons(mut self, show: bool) -> Self {
        self.area = self.area.show_add_buttons(show);
        self
    }

    /// Tells two docks in the same window apart.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.salt = Some(egui::IdSalt::new(salt));
        self
    }

    /// Any other egui_dock option, such as which splits are allowed or
    /// whether tabs can be dragged at all.
    pub fn area(mut self, configure: impl FnOnce(DockArea<'a, Tab>) -> DockArea<'a, Tab>) -> Self {
        self.area = configure(self.area);
        self
    }

    /// Shows the dock, filling `ui`, with `viewer` drawing the tabs.
    pub fn show(self, ui: &mut Ui, viewer: &mut impl TabViewer<Tab = Tab>) {
        let Self {
            area,
            style,
            size,
            salt,
        } = self;
        let theme = tokens(ui.ctx());
        let size = size
            .or_else(|| fastframe_ui::environment::control_size(ui.ctx()))
            .unwrap_or_default();
        let dock_style =
            environment::style::<DockStyleKey>(ui.ctx(), style, &dock_styles::Standard)
                .dock_style(&theme, size);
        let id = ui.make_persistent_id(salt.unwrap_or_else(|| egui::IdSalt::new("fastframe_dock")));
        area.id(id).style(dock_style).show_inside(ui, viewer);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    struct Viewer {
        drawn: Vec<String>,
    }

    impl TabViewer for Viewer {
        type Tab = String;

        fn id(&mut self, tab: &mut String) -> egui::Id {
            egui::Id::unique(tab.as_str())
        }

        fn title(&mut self, tab: &mut String) -> egui::WidgetText {
            tab.as_str().into()
        }

        fn ui(&mut self, _ui: &mut Ui, tab: &mut String) {
            self.drawn.push(tab.clone());
        }
    }

    #[test]
    fn a_flush_pane_drops_only_its_side_padding() {
        let mut style = egui_dock::TabStyle::default();
        style.tab_body.inner_margin = egui::Margin::same(20);
        let flush = flush_sides(&style);
        assert_eq!(
            flush.tab_body.inner_margin,
            egui::Margin {
                left: 0,
                right: 0,
                top: 20,
                bottom: 20
            }
        );
        assert_eq!(flush.tab_body.bg_fill, style.tab_body.bg_fill);
    }

    fn state() -> DockState<String> {
        let mut state = DockState::new(vec!["one".to_owned(), "two".to_owned()]);
        state
            .main_surface_mut()
            .split_right(NodeIndex::root(), 0.5, vec!["three".to_owned()]);
        state
    }

    fn frame(add: impl FnMut(&mut Ui)) {
        let mut add = add;
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| add(ui));
        output.textures_delta.clear();
    }

    #[test]
    fn it_shows_each_panels_chosen_tab() {
        let mut state = state();
        let mut viewer = Viewer { drawn: Vec::new() };
        frame(|ui| Dock::new(&mut state).show(ui, &mut viewer));
        assert_eq!(viewer.drawn, ["one", "three"]);
    }

    #[test]
    fn built_in_styles_use_the_theme_and_size() {
        let theme = Tokens::dark();
        let standard = dock_styles::Standard.dock_style(&theme, Size::Small);
        assert_eq!(
            standard.tab_bar.height,
            theme.shape.controls.heights[Size::Small]
        );
        assert_eq!(standard.tab_bar.bg_fill, theme.tab.bar);
        assert_eq!(standard.tab.active.bg_fill, theme.tab.active);
        assert_eq!(standard.tab.tab_body.bg_fill, theme.background);
        let inset = theme.shape.metrics.content_inset;
        assert_eq!(f32::from(standard.tab_bar.inner_margin.left), inset);
        assert_eq!(f32::from(standard.tab.tab_body.inner_margin.left), inset);
        assert_eq!(standard.separator.color_idle, theme.border);
        let pill = dock_styles::Pill.dock_style(&theme, Size::Medium);
        assert_eq!(pill.tab.active.bg_fill, theme.secondary.background);
        assert_eq!(pill.tab_bar.bg_fill, theme.background);
    }

    #[test]
    fn each_looks_tab_bar_is_as_tall_as_its_corners_allow() {
        use fastframe_ui::Look;
        // (look, dock style, tab bar height, tab corner radius) at the
        // default size: the rounded tabs of fastframe and Signal stand a
        // small control tall, so their top corners read in proportion.
        let looks: [(Look, &dyn DockStyle, f32, u8); 4] = [
            (Look::shadcn(), &dock_styles::Standard, 36.0, 0),
            (Look::fastframe(), &dock_styles::Fastframe, 32.0, 8),
            (Look::signal(), &dock_styles::Signal, 32.0, 6),
            (Look::studio(), &dock_styles::Studio, 34.0, 0),
        ];
        for (look, dock, height, radius) in looks {
            for dark in [false, true] {
                let style = dock.dock_style(&look.tokens(dark), Size::Medium);
                assert_eq!(style.tab_bar.height, height, "{}", look.name());
                assert_eq!(style.tab.active.corner_radius.nw, radius, "{}", look.name());
            }
        }
        let fastframe = Look::fastframe().tokens(false);
        let small = dock_styles::Fastframe.dock_style(&fastframe, Size::Small);
        assert_eq!(
            small.tab_bar.height,
            fastframe.shape.controls.heights[Size::XSmall]
        );
    }

    /// A panel with more tabs than fit scrolls them with the wheel and
    /// keeps its whole height: no scroll bar under the tabs, in any look.
    #[test]
    fn overflowing_tabs_draw_no_scroll_bar() {
        let styles: [&dyn DockStyle; 5] = [
            &dock_styles::Standard,
            &dock_styles::Pill,
            &dock_styles::Fastframe,
            &dock_styles::Signal,
            &dock_styles::Studio,
        ];
        for dark in [false, true] {
            let theme = if dark {
                Tokens::dark()
            } else {
                Tokens::light()
            };
            for style in styles {
                for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                    let style = style.dock_style(&theme, size);
                    assert!(!style.tab_bar.show_scroll_bar_on_overflow);
                }
            }
        }
    }

    #[test]
    fn a_docks_own_style_wins_over_the_environment_and_the_control_size_applies() {
        static OWN: AtomicUsize = AtomicUsize::new(0);
        static AROUND: AtomicUsize = AtomicUsize::new(0);
        static SIZE: std::sync::Mutex<Option<Size>> = std::sync::Mutex::new(None);
        struct Counting(&'static AtomicUsize);
        impl DockStyle for Counting {
            fn dock_style(&self, theme: &Tokens, size: Size) -> egui_dock::Style {
                self.0.fetch_add(1, Ordering::Relaxed);
                if let Ok(mut seen) = SIZE.lock() {
                    *seen = Some(size);
                }
                dock_styles::Standard.dock_style(theme, size)
            }
        }
        let own = Counting(&OWN);
        let mut state = state();
        let mut viewer = Viewer { drawn: Vec::new() };
        frame(|ui| {
            ui.dock_style(Counting(&AROUND), |ui| {
                Dock::new(&mut state).style(&own).show(ui, &mut viewer);
            });
        });
        assert_eq!(
            (OWN.load(Ordering::Relaxed), AROUND.load(Ordering::Relaxed)),
            (1, 0)
        );
        frame(|ui| {
            fastframe_ui::UiExt::control_size(ui, Size::Small, |ui| {
                ui.dock_style(Counting(&AROUND), |ui| {
                    Dock::new(&mut state).show(ui, &mut viewer);
                });
            });
        });
        assert_eq!(AROUND.load(Ordering::Relaxed), 1);
        assert_eq!(SIZE.lock().ok().and_then(|size| *size), Some(Size::Small));
    }
}
