//! The app shell, as SwiftUI's `NavigationSplitView` and `.inspector`: a
//! sidebar, a content column and an optional detail column that fold
//! away in turn as the window narrows, and a trailing inspector shown or
//! hidden by a binding. Built from [`Sidebar`], [`ResizeHandle`] and
//! [`ResizablePanelGroup`].

use egui::{Align, IdSalt, Layout, Rect, Response, Sense, Ui, UiBuilder, pos2, vec2};

use crate::alert::icons;
use crate::{
    Button, ResizableAxis, ResizablePanel, ResizablePanelGroup, ResizeHandle, Sidebar,
    SidebarCollapsible, SidebarFold, SidebarSide, SidebarUi,
};

/// A column of a [`SplitView`], handed to its closure to fill.
pub enum SplitColumn<'a, 'u> {
    /// The sidebar, filled as a [`Sidebar`] is.
    Sidebar(&'a mut SidebarUi<'u>),
    /// The content column: the list the sidebar's choice shows.
    Content(&'a mut Ui),
    /// The detail column: the item chosen in the content column.
    Detail(&'a mut Ui),
}

impl<'a, 'u> std::fmt::Debug for SplitColumn<'a, 'u> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SplitColumn").finish_non_exhaustive()
    }
}

/// What a [`SplitView`] keeps between frames: whether the sidebar is
/// folded, its width, and which column a narrow window shows. Keep one in
/// your state.
#[derive(Clone, Debug, PartialEq)]
pub struct SplitViewState {
    fold: SidebarFold,
    sidebar_width: Option<f32>,
    compact: bool,
    showing_detail: bool,
}

impl Default for SplitViewState {
    fn default() -> Self {
        Self {
            fold: SidebarFold::default(),
            sidebar_width: None,
            compact: false,
            showing_detail: true,
        }
    }
}

impl SplitViewState {
    /// Whether the sidebar shows folded, by the person or by a narrow
    /// window.
    #[must_use]
    pub fn sidebar_collapsed(&self) -> bool {
        self.fold.is_collapsed()
    }

    /// Folds an open sidebar or opens a folded one, for a
    /// [`SidebarToggleButton`](crate::SidebarToggleButton).
    pub fn toggle_sidebar(&mut self) {
        self.fold.toggle();
    }

    /// Whether the window is too narrow for the content and detail columns
    /// side by side, so it shows one of them.
    #[must_use]
    pub fn is_compact(&self) -> bool {
        self.compact
    }

    /// Shows the detail column in a narrow window: call it when something
    /// is chosen in the content column.
    pub fn show_detail(&mut self) {
        self.showing_detail = true;
    }

    /// Goes back to the content column in a narrow window, as the detail
    /// column's Back button does.
    pub fn show_content(&mut self) {
        self.showing_detail = false;
    }

    /// Whether a narrow window shows the detail column rather than the
    /// content column.
    #[must_use]
    pub fn showing_detail(&self) -> bool {
        self.showing_detail
    }
}

/// What a [`SplitView`] did this frame.
#[derive(Debug)]
pub struct SplitViewResponse {
    /// The whole view.
    pub response: Response,
    /// Whether the sidebar showed folded.
    pub sidebar_collapsed: bool,
    /// Whether the window was too narrow for content and detail side by
    /// side.
    pub compact: bool,
}

/// A sidebar, a content column and an optional detail column, like
/// SwiftUI's `NavigationSplitView` on a desktop.
///
/// As the window narrows, the sidebar folds first (back again when it
/// widens, unless the person folded it themselves), then the content and
/// detail columns stop sharing the width and the view shows one of them:
/// the detail column, with a Back button to the content column. The
/// person resizes the sidebar by its edge and the columns by the line
/// between them.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, state: &mut fastframe_ui::SplitViewState) {
/// use fastframe_ui::{SidebarMenuItem, SidebarToggleButton, SplitColumn, SplitView};
///
/// if ui.add(SidebarToggleButton::new(state.sidebar_collapsed())).clicked() {
///     state.toggle_sidebar();
/// }
/// SplitView::new("mail", state).detail(true).show(ui, |column| match column {
///     SplitColumn::Sidebar(nav) => {
///         nav.content(|nav| {
///             nav.item(SidebarMenuItem::new("Inbox").active(true));
///         });
///     }
///     SplitColumn::Content(ui) => {
///         ui.label("Messages");
///     }
///     SplitColumn::Detail(ui) => {
///         ui.label("The message");
///     }
/// });
/// # }
/// ```
#[must_use = "show it with `.show(ui, |column| ...)`"]
#[derive(Debug)]
pub struct SplitView<'a> {
    salt: IdSalt,
    state: &'a mut SplitViewState,
    sidebar_width: f32,
    sidebar_range: (f32, f32),
    collapsible: SidebarCollapsible,
    content_width: f32,
    content_range: (f32, f32),
    detail: bool,
    detail_min: f32,
}

impl<'a> SplitView<'a> {
    /// A sidebar and a content column, keeping what it remembers in
    /// `state`.
    pub fn new(
        id_salt: impl std::hash::Hash + std::fmt::Debug,
        state: &'a mut SplitViewState,
    ) -> Self {
        Self {
            salt: IdSalt::new(id_salt),
            state,
            sidebar_width: 240.0,
            sidebar_range: (180.0, 400.0),
            collapsible: SidebarCollapsible::Offcanvas,
            content_width: 320.0,
            content_range: (240.0, 560.0),
            detail: false,
            detail_min: 320.0,
        }
    }

    /// Adds the detail column after the content column.
    pub fn detail(mut self, detail: bool) -> Self {
        self.detail = detail;
        self
    }

    /// The sidebar's width until the person drags its edge (240 points),
    /// and the least and greatest they may drag it to (180 to 400).
    pub fn sidebar_width(mut self, width: f32, range: std::ops::RangeInclusive<f32>) -> Self {
        self.sidebar_width = width;
        self.sidebar_range = (*range.start(), range.end().max(*range.start()));
        self
    }

    /// What the sidebar folds to: nothing (the default, as SwiftUI's) or
    /// an icon rail.
    pub fn sidebar_collapsible(mut self, collapsible: SidebarCollapsible) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// The content column's width beside a detail column until the person
    /// drags the line between them (320 points), and its least and
    /// greatest (240 to 560).
    pub fn content_width(mut self, width: f32, range: std::ops::RangeInclusive<f32>) -> Self {
        self.content_width = width;
        self.content_range = (*range.start(), range.end().max(*range.start()));
        self
    }

    /// The detail column's least width (320 points). Below the content
    /// column's least width and this, the view shows one of them.
    pub fn detail_min_width(mut self, width: f32) -> Self {
        self.detail_min = width;
        self
    }

    /// Shows the view in the available space, calling `add` for each
    /// column it shows.
    pub fn show(self, ui: &mut Ui, mut add: impl FnMut(SplitColumn<'_, '_>)) -> SplitViewResponse {
        let id = ui.make_persistent_id(self.salt);
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::hover());
        let state = self.state;
        let (min, max) = self.sidebar_range;
        let sidebar_width = state
            .sidebar_width
            .unwrap_or(self.sidebar_width)
            .clamp(min, max);
        let columns = self.content_range.0 + if self.detail { self.detail_min } else { 0.0 };
        state.fold.fold_below(rect.width(), sidebar_width + columns);
        let collapsed = state.fold.is_collapsed();
        let open_sidebar = if collapsed { 0.0 } else { sidebar_width };
        state.compact = self.detail && rect.width() - open_sidebar < columns;

        let mut row = ui.new_child(
            UiBuilder::new()
                .id_salt(id)
                .max_rect(rect)
                .layout(Layout::left_to_right(Align::Min)),
        );
        row.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let sidebar = Sidebar::new(id.with("sidebar"))
            .width(sidebar_width)
            .collapsible(self.collapsible)
            .collapsed(collapsed)
            .show(&mut row, |nav| add(SplitColumn::Sidebar(nav)));
        let edge = sidebar.response.rect.right();
        if !collapsed {
            let line = Rect::from_min_max(pos2(edge - 1.0, rect.top()), pos2(edge, rect.bottom()));
            let handle = ResizeHandle::new(id.with("sidebar-edge"), ResizableAxis::Horizontal)
                .label("Resize sidebar")
                .value(sidebar_width)
                .show(&mut row, line);
            let delta =
                handle.drag_delta().x + ResizeHandle::key_delta(&handle, ResizableAxis::Horizontal);
            if delta != 0.0 {
                state.sidebar_width = Some((sidebar_width + delta).clamp(min, max));
            }
        }

        let rest = Rect::from_min_max(pos2(edge, rect.top()), rect.max);
        let mut columns_ui = row.new_child(
            UiBuilder::new()
                .id_salt(id.with("columns"))
                .max_rect(rest)
                .layout(Layout::top_down(Align::Min)),
        );
        if self.detail {
            let compact = state.compact;
            let showing_detail = state.showing_detail;
            let mut back = false;
            ResizablePanelGroup::horizontal(id.with("columns"))
                .panel(
                    ResizablePanel::new()
                        .size(self.content_width)
                        .size_range(self.content_range.0..=self.content_range.1)
                        .visible(!compact || !showing_detail),
                )
                .panel(
                    ResizablePanel::new()
                        .size_range(self.detail_min..=f32::INFINITY)
                        .visible(!compact || showing_detail),
                )
                .show(&mut columns_ui, |ui, index| {
                    if index == 0 {
                        add(SplitColumn::Content(ui));
                    } else {
                        if compact {
                            let button = Button::ghost("Back")
                                .glyph(icons::chevron_left, false)
                                .small();
                            back = ui.add(button).clicked();
                        }
                        add(SplitColumn::Detail(ui));
                    }
                });
            if back {
                state.show_content();
            }
        } else {
            add(SplitColumn::Content(&mut columns_ui));
        }

        SplitViewResponse {
            response,
            sidebar_collapsed: collapsed,
            compact: state.compact,
        }
    }
}

/// Which part of a view with an [`Inspector`] is being filled.
pub enum InspectorPane<'a> {
    /// The view the inspector sits beside.
    Main(&'a mut Ui),
    /// The inspector.
    Inspector(&'a mut Ui),
}

impl<'a> std::fmt::Debug for InspectorPane<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InspectorPane").finish_non_exhaustive()
    }
}

/// A trailing panel beside a view, shown while its binding is true, like
/// SwiftUI's `.inspector(isPresented:)`: it slides in from the trailing
/// edge in the sidebar's colours, and the person resizes it by its edge.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, shown: &mut bool) {
/// use fastframe_ui::{Inspector, InspectorPane, SidebarSide, SidebarToggleButton};
///
/// if ui.add(SidebarToggleButton::new(!*shown).side(SidebarSide::Right)).clicked() {
///     *shown = !*shown;
/// }
/// Inspector::new("properties", *shown).show(ui, |pane| match pane {
///     InspectorPane::Main(ui) => {
///         ui.label("The document");
///     }
///     InspectorPane::Inspector(ui) => {
///         ui.label("Its properties");
///     }
/// });
/// # }
/// ```
#[must_use = "show it with `.show(ui, |pane| ...)`"]
#[derive(Debug)]
pub struct Inspector {
    salt: IdSalt,
    shown: bool,
    width: f32,
    range: (f32, f32),
}

impl Inspector {
    /// An inspector, shown while `shown` is true.
    pub fn new(id_salt: impl egui::AsIdSalt, shown: bool) -> Self {
        Self {
            salt: IdSalt::new(id_salt),
            shown,
            width: 280.0,
            range: (220.0, 420.0),
        }
    }

    /// Its width until the person drags its edge (280 points), and the
    /// least and greatest they may drag it to (220 to 420).
    pub fn width(mut self, width: f32, range: std::ops::RangeInclusive<f32>) -> Self {
        self.width = width;
        self.range = (*range.start(), range.end().max(*range.start()));
        self
    }

    /// Shows the view and the inspector beside it in the available space.
    pub fn show(self, ui: &mut Ui, mut add: impl FnMut(InspectorPane<'_>)) -> Response {
        let id = ui.make_persistent_id(self.salt).with("fastframe-inspector");
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::hover());
        let (min, max) = self.range;
        let width_id = id.with("width");
        let width = ui
            .data(|data| data.get_temp::<f32>(width_id))
            .unwrap_or(self.width)
            .clamp(min, max);
        let mut row = ui.new_child(
            UiBuilder::new()
                .id_salt(id)
                .max_rect(rect)
                .layout(Layout::right_to_left(Align::Min)),
        );
        row.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let panel = Sidebar::new(id.with("panel"))
            .side(SidebarSide::Right)
            .collapsible(SidebarCollapsible::Offcanvas)
            .collapsed(!self.shown)
            .width(width)
            .show(&mut row, |nav| {
                let theme = crate::tokens(nav.ui().ctx());
                let inner = nav.ui().max_rect().shrink(12.0);
                let mut content = nav.ui().new_child(
                    UiBuilder::new()
                        .max_rect(inner)
                        .layout(Layout::top_down(Align::Min)),
                );
                content.visuals_mut().override_text_color = Some(theme.sidebar.foreground);
                add(InspectorPane::Inspector(&mut content));
            });
        let edge = panel.response.rect.left();
        if self.shown && panel.response.rect.width() >= width - 0.5 {
            let line = Rect::from_min_max(pos2(edge, rect.top()), pos2(edge + 1.0, rect.bottom()));
            let handle = ResizeHandle::new(id.with("edge"), ResizableAxis::Horizontal)
                .label("Resize inspector")
                .value(width)
                .show(&mut row, line);
            let delta =
                handle.drag_delta().x + ResizeHandle::key_delta(&handle, ResizableAxis::Horizontal);
            if delta != 0.0 {
                let width = (width - delta).clamp(min, max);
                ui.data_mut(|data| data.insert_temp(width_id, width));
            }
        }
        let main = Rect::from_min_max(rect.min, pos2(edge, rect.bottom()));
        let mut main_ui = row.new_child(
            UiBuilder::new()
                .id_salt(id.with("main"))
                .max_rect(main)
                .layout(Layout::top_down(Align::Min)),
        );
        main_ui.set_clip_rect(main.intersect(ui.clip_rect()));
        add(InspectorPane::Main(&mut main_ui));
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(width: f32, state: &mut SplitViewState) -> Vec<&'static str> {
        let mut columns = Vec::new();
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 600.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(raw, |ui| {
            columns.clear();
            let _ = SplitView::new("split", state)
                .detail(true)
                .show(ui, |column| {
                    columns.push(match column {
                        SplitColumn::Sidebar(_) => "sidebar",
                        SplitColumn::Content(_) => "content",
                        SplitColumn::Detail(_) => "detail",
                    });
                });
        });
        output.textures_delta.clear();
        columns
    }

    #[test]
    fn a_wide_window_shows_all_three_columns() {
        let mut state = SplitViewState::default();
        assert_eq!(shown(1400.0, &mut state), ["sidebar", "content", "detail"]);
        assert!(!state.sidebar_collapsed());
        assert!(!state.is_compact());
    }

    #[test]
    fn the_sidebar_folds_first_then_the_columns_take_turns() {
        let mut state = SplitViewState::default();
        let _ = shown(700.0, &mut state);
        assert!(state.sidebar_collapsed());
        assert!(!state.is_compact());
        let _ = shown(480.0, &mut state);
        assert!(state.is_compact());
        assert!(state.showing_detail());
        state.show_content();
        assert_eq!(shown(480.0, &mut state), ["sidebar", "content"]);
        let _ = shown(1400.0, &mut state);
        assert!(
            !state.sidebar_collapsed(),
            "it opens again as the window widens"
        );
    }
}
