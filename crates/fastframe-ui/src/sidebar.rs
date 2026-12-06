//! A navigation sidebar: a header, labelled groups of menu items with
//! icons, badges and sub-items, a footer, and folding to an icon rail, in
//! the theme's `sidebar_*` colours.
//!
//! The rail shows each item's badge over its icon with a ring of the
//! sidebar's colour, and names the item and its shortcut in a tooltip
//! (Solco's and ZapFast's rails). [`SidebarFold`] folds the sidebar while
//! the window is narrow and brings it back when it widens (Solco), and
//! [`Sidebar::yield_to_page`] gives up width while the page beside it needs
//! the room (Spotifast).

use std::borrow::Cow;
use std::f32::consts::FRAC_PI_2;

use egui::emath::GuiRounding as _;
use egui::{
    Align, Color32, CornerRadius, FontId, Id, Image, Key, Layout, Painter, Pos2, Rect, Response,
    Role, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo, WidgetText, pos2, vec2,
};

use crate::alert::{icons, weighted_font};
use crate::color::with_opacity;
use crate::keys::consume_plain_key;
use crate::resizable::yield_width;
use crate::{Button, Tokens, Tooltip, TooltipPlacement, paint, tokens};

/// Something an item draws into its own row, such as a suffix.
type AddContents<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

/// The default sidebar width, in points.
const DEFAULT_WIDTH: f32 = 255.0;
/// The icon rail's width.
const COLLAPSED_WIDTH: f32 = 48.0;

/// Which edge of the window a sidebar sits on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SidebarSide {
    /// The left edge, bordered on its right. The default.
    #[default]
    Left,
    /// The right edge, bordered on its left.
    Right,
}

/// What a collapsed sidebar becomes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SidebarCollapsible {
    /// A 48-point rail of icons. The default.
    #[default]
    Icon,
    /// Nothing: it slides out of the window.
    Offcanvas,
    /// It never collapses.
    None,
}

/// A sidebar's width and placement for one state, as the default layout
/// sets them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SidebarLayout {
    /// The width the sidebar draws at.
    pub(crate) sidebar_width: f32,
    /// The width the space it takes ends at.
    pub(crate) target_width: f32,
    /// Whether it shows as an icon rail.
    pub(crate) icon_collapsed: bool,
    /// Whether the sidebar sits against the end of the space it takes, so
    /// it slides out the right way.
    pub(crate) align_end: bool,
}

pub(crate) fn sidebar_layout(
    collapsible: SidebarCollapsible,
    collapsed: bool,
    width: f32,
    side: SidebarSide,
) -> SidebarLayout {
    let collapsed = collapsed && collapsible != SidebarCollapsible::None;
    let icon_collapsed = collapsed && collapsible == SidebarCollapsible::Icon;
    let target_width = match (collapsible, collapsed) {
        (SidebarCollapsible::Icon, true) => COLLAPSED_WIDTH,
        (SidebarCollapsible::Offcanvas, true) => 0.0,
        _ => width,
    };
    SidebarLayout {
        sidebar_width: if icon_collapsed {
            COLLAPSED_WIDTH
        } else {
            width
        },
        target_width,
        icon_collapsed,
        align_end: match collapsible {
            SidebarCollapsible::Offcanvas => side == SidebarSide::Left,
            _ => side == SidebarSide::Right,
        },
    }
}

/// Folds a sidebar while the window is narrow, as Solco does: crossing
/// below the width folds an open sidebar, crossing back opens it again, and
/// only crossing does either, so the person's own choice stands.
///
/// ```
/// use fastframe_ui::SidebarFold;
///
/// let mut fold = SidebarFold::default();
/// fold.fold_below(800.0, 940.0);
/// assert!(fold.is_collapsed());
/// fold.fold_below(1200.0, 940.0);
/// assert!(!fold.is_collapsed());
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SidebarFold {
    collapsed: bool,
    folded_by_width: bool,
    narrow: Option<bool>,
}

impl SidebarFold {
    /// A fold the person left open or collapsed.
    pub fn new(collapsed: bool) -> Self {
        Self {
            collapsed,
            ..Self::default()
        }
    }

    /// Folds the sidebar when `width` drops below `threshold` and opens it
    /// when the width reaches it again. Call it every frame with the
    /// window's width.
    pub fn fold_below(&mut self, width: f32, threshold: f32) {
        // A point of slack, for windows a fraction under at some scales.
        let narrow = width < threshold - 1.0;
        if self.narrow != Some(narrow) {
            self.narrow = Some(narrow);
            self.folded_by_width = narrow && !self.collapsed;
        }
    }

    /// Whether the sidebar shows collapsed.
    pub fn is_collapsed(&self) -> bool {
        self.collapsed || self.folded_by_width
    }

    /// Whether the person collapsed it, as opposed to a narrow window: the
    /// value to save between sessions.
    pub fn chosen(&self) -> bool {
        self.collapsed
    }

    /// Opens a collapsed sidebar, for good, or collapses an open one, as
    /// the toggle button does.
    pub fn toggle(&mut self) {
        if self.is_collapsed() {
            self.collapsed = false;
            self.folded_by_width = false;
        } else {
            self.collapsed = true;
        }
    }
}

/// What a sidebar shared between its regions while it is shown.
struct Shared {
    id: Id,
    collapsed: bool,
    rect: Rect,
    /// The top of what is still free, below the header.
    top: f32,
    /// The footer's height, from the last frame.
    footer: f32,
    footer_drawn: Option<f32>,
    theme: std::sync::Arc<Tokens>,
    /// Whether any item had an icon on the frame before: then an item
    /// without one keeps the icon's column, so every label starts in one
    /// line.
    icons: bool,
    /// Whether any item has had an icon on this frame.
    saw_icon: bool,
}

/// The regions and items of a [`Sidebar`] being shown.
pub struct SidebarUi<'u> {
    ui: &'u mut Ui,
    shared: &'u mut Shared,
}

impl<'u> std::fmt::Debug for SidebarUi<'u> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SidebarUi").finish_non_exhaustive()
    }
}

/// A navigation sidebar along a window's edge.
///
/// Its closure fills the header, the scrolling content and the footer, in
/// any order; the footer sits at the bottom.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, collapsed: &mut bool, page: &mut usize) {
/// use fastframe_ui::{Sidebar, SidebarHeader, SidebarMenuItem};
///
/// Sidebar::new("nav").collapsed(*collapsed).show(ui, |nav| {
///     nav.header(|nav| {
///         nav.add_header(SidebarHeader::new("Acme").subtitle("Enterprise"));
///     });
///     nav.content(|nav| {
///         nav.group("Platform", |nav| {
///             for (index, label) in ["Inbox", "Drafts"].into_iter().enumerate() {
///                 let item = SidebarMenuItem::new(label).active(*page == index);
///                 if nav.item(item).clicked() {
///                     *page = index;
///                 }
///             }
///         });
///     });
/// });
/// # }
/// ```
#[must_use = "show it with `sidebar.show(ui, |nav| ...)`"]
#[derive(Debug)]
pub struct Sidebar {
    id_salt: egui::IdSalt,
    width: f32,
    min_width: f32,
    page_min_width: Option<f32>,
    side: SidebarSide,
    collapsible: SidebarCollapsible,
    collapsed: bool,
    bordered: bool,
}

/// What a [`Sidebar`] did this frame.
#[derive(Debug)]
pub struct SidebarResponse<R> {
    /// The space the sidebar takes.
    pub response: Response,
    /// What the closure returned.
    pub inner: R,
    /// The width it drew at this frame, while open.
    pub width: f32,
    /// Whether it is narrower than asked for, giving the page room.
    pub yielding: bool,
}

impl Sidebar {
    /// A 255-point sidebar on the left that folds to an icon rail.
    pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
        Self {
            id_salt: egui::IdSalt::new(id_salt),
            width: DEFAULT_WIDTH,
            min_width: 160.0,
            page_min_width: None,
            side: SidebarSide::Left,
            collapsible: SidebarCollapsible::Icon,
            collapsed: false,
            bordered: true,
        }
    }

    /// The width while open, in points.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Gives up width, down to `min_width` (160 points by default), while
    /// the page beside it would be narrower than `page_min_width`. The
    /// width asked for comes back once there is room.
    pub fn yield_to_page(mut self, page_min_width: f32) -> Self {
        self.page_min_width = Some(page_min_width);
        self
    }

    /// The least width [`Sidebar::yield_to_page`] shrinks it to.
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    /// Which edge it sits on.
    pub fn side(mut self, side: SidebarSide) -> Self {
        self.side = side;
        self
    }

    /// What it becomes when collapsed.
    pub fn collapsible(mut self, collapsible: SidebarCollapsible) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// Shows it collapsed. Folding and opening animate, unless the app
    /// asks for reduced motion.
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    /// Leaves out the border on its inner edge.
    pub fn borderless(mut self) -> Self {
        self.bordered = false;
        self
    }

    /// Shows the sidebar down the available height.
    pub fn show<R>(
        self,
        ui: &mut Ui,
        add: impl FnOnce(&mut SidebarUi<'_>) -> R,
    ) -> SidebarResponse<R> {
        let theme = tokens(ui.ctx());
        let id = ui
            .make_persistent_id(self.id_salt)
            .with("fastframe-sidebar");
        let available = ui.available_rect_before_wrap();
        let (width, yielding) = match self.page_min_width {
            Some(page) => yield_width(
                self.width,
                self.min_width.min(self.width)..=self.width,
                available.width() - page,
            ),
            None => (self.width, false),
        };
        let layout = sidebar_layout(self.collapsible, self.collapsed, width, self.side);
        let open_layout = sidebar_layout(self.collapsible, false, width, self.side);
        let seconds = crate::Speed::Standard.seconds(ui);
        let t = ui.ctx().animate_bool_with_time_and_easing(
            id.with("fold"),
            layout.target_width != open_layout.target_width,
            seconds,
            egui::emath::easing::cubic_in_out,
        );
        let closed_target = sidebar_layout(self.collapsible, true, width, self.side).target_width;
        let space = egui::lerp(open_layout.target_width..=closed_target, t);
        if t > 0.0 && t < 1.0 {
            ui.ctx().request_repaint();
        }
        let (space_rect, response) =
            ui.allocate_exact_size(vec2(space, available.height()), Sense::hover());
        let space_rect = space_rect.round_to_pixels(ui.pixels_per_point());
        let gone = self.collapsible == SidebarCollapsible::Offcanvas && self.collapsed && t >= 1.0;
        let left = if layout.align_end {
            space_rect.right() - layout.sidebar_width
        } else {
            space_rect.left()
        };
        let rect = Rect::from_min_size(
            pos2(left, space_rect.top()),
            vec2(layout.sidebar_width, space_rect.height()),
        )
        .round_to_pixels(ui.pixels_per_point());

        let footer = ui
            .ctx()
            .data(|data| data.get_temp::<f32>(id.with("footer")))
            .unwrap_or(0.0);
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(id)
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min)),
        );
        child.set_clip_rect(space_rect.intersect(ui.clip_rect()));
        if gone {
            child.set_invisible();
        }
        let painter = child.painter();
        painter.rect_filled(rect, 0.0, theme.sidebar.background);
        if self.bordered {
            let x = match self.side {
                SidebarSide::Left => rect.right() - 0.5,
                SidebarSide::Right => rect.left() + 0.5,
            };
            painter.vline(x, rect.y_range(), Stroke::new(1.0, theme.sidebar.border));
        }
        child.visuals_mut().override_text_color = Some(theme.sidebar.foreground);

        let icons_id = id.with("icons");
        let icons = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(icons_id))
            .unwrap_or(false);
        let sidebar_fill = theme.sidebar.background;
        let mut shared = Shared {
            id,
            collapsed: layout.icon_collapsed,
            rect,
            top: rect.top(),
            footer,
            footer_drawn: None,
            theme,
            icons,
            saw_icon: false,
        };
        // What the sidebar holds cuts itself out of the sidebar's colour.
        let inner = crate::environment::with::<crate::environment::BackdropKey, _>(
            &mut child,
            sidebar_fill,
            |child| {
                add(&mut SidebarUi {
                    ui: child,
                    shared: &mut shared,
                })
            },
        );
        if shared.saw_icon != icons {
            ui.ctx()
                .data_mut(|data| data.insert_temp(icons_id, shared.saw_icon));
            ui.ctx()
                .request_discard("fastframe-ui sidebar labels moved to the icon column");
        }
        let drawn = shared.footer_drawn.unwrap_or(0.0);
        if (drawn - footer).abs() > 0.5 {
            ui.ctx()
                .data_mut(|data| data.insert_temp(id.with("footer"), drawn));
            ui.ctx()
                .request_discard("fastframe-ui sidebar footer moved");
        }
        SidebarResponse {
            response,
            inner,
            width,
            yielding,
        }
    }
}

impl SidebarUi<'_> {
    /// Whether the sidebar shows as an icon rail, for content that should
    /// show less there.
    pub fn is_collapsed(&self) -> bool {
        self.shared.collapsed
    }

    /// The `Ui` of the region being filled, for content of the app's own.
    pub fn ui(&mut self) -> &mut Ui {
        self.ui
    }

    fn padding(&self) -> f32 {
        if self.shared.collapsed {
            8.0
        } else {
            self.shared.theme.shape.metrics.sidebar_row.inset
        }
    }

    fn region<R>(&mut self, rect: Rect, add: impl FnOnce(&mut SidebarUi<'_>) -> R) -> (R, Rect) {
        let mut child = self.ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min)),
        );
        let space = crate::theme::spacing(child.ctx());
        child.spacing_mut().item_spacing.y = space.small;
        let inner = add(&mut SidebarUi {
            ui: &mut child,
            shared: self.shared,
        });
        (inner, child.min_rect())
    }

    /// The header at the top: as far in from the edges as the rows' fills
    /// (the look's [`sidebar_row`](crate::Metrics::sidebar_row) inset, 8
    /// points in shadcn's), 8 on the rail.
    pub fn header<R>(&mut self, add: impl FnOnce(&mut SidebarUi<'_>) -> R) -> R {
        let padding = self.padding();
        let top_padding = padding;
        let rect = Rect::from_min_max(
            pos2(
                self.shared.rect.left() + padding,
                self.shared.top + top_padding,
            ),
            pos2(
                self.shared.rect.right() - padding,
                self.shared.rect.bottom(),
            ),
        );
        let (inner, drawn) = self.region(rect, add);
        self.shared.top = drawn.bottom().max(rect.top());
        inner
    }

    /// The footer at the bottom, as far in as the header.
    pub fn footer<R>(&mut self, add: impl FnOnce(&mut SidebarUi<'_>) -> R) -> R {
        let padding = self.padding();
        let bottom = self.shared.rect.bottom() - padding;
        let top = bottom - self.shared.footer;
        let rect = Rect::from_min_max(
            pos2(self.shared.rect.left() + padding, top),
            pos2(
                self.shared.rect.right() - padding,
                self.shared.rect.bottom(),
            ),
        );
        let (inner, drawn) = self.region(rect, add);
        let pad_top = if self.shared.collapsed { 8.0 } else { 0.0 };
        self.shared.footer_drawn = Some(drawn.height() + pad_top);
        inner
    }

    /// The scrolling content between the header and the footer: groups
    /// the look's [`sidebar_group_gap`](crate::Metrics::sidebar_group_gap)
    /// apart.
    pub fn content<R>(&mut self, add: impl FnOnce(&mut SidebarUi<'_>) -> R) -> R {
        let padding = self.padding();
        let footer = self.shared.footer
            + if self.shared.footer > 0.0 {
                padding
            } else {
                0.0
            };
        let rect = Rect::from_min_max(
            pos2(self.shared.rect.left(), self.shared.top),
            pos2(self.shared.rect.right(), self.shared.rect.bottom() - footer),
        );
        let mut child = self.ui.new_child(UiBuilder::new().max_rect(rect));
        let shared = &mut *self.shared;
        let inner = egui::ScrollArea::vertical()
            .id_salt(shared.id.with("content"))
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                let margin = egui::Margin::same(padding as i8);
                egui::Frame::new()
                    .inner_margin(margin)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y =
                            shared.theme.shape.metrics.sidebar_group_gap;
                        add(&mut SidebarUi { ui, shared })
                    })
                    .inner
            })
            .inner;
        self.shared.top = rect.bottom();
        inner
    }

    /// A group of items under a muted 12-point label, which the rail hides.
    pub fn group<R>(
        &mut self,
        label: impl Into<WidgetText>,
        add: impl FnOnce(&mut SidebarUi<'_>) -> R,
    ) -> R {
        self.group_with_suffix(label, |_| {}, add)
    }

    /// A group with something at the end of its label row, such as a
    /// small "New project" button. The rail hides both.
    pub fn group_with_suffix<R>(
        &mut self,
        label: impl Into<WidgetText>,
        suffix: impl FnOnce(&mut Ui),
        add: impl FnOnce(&mut SidebarUi<'_>) -> R,
    ) -> R {
        let collapsed = self.shared.collapsed;
        let theme = self.shared.theme.clone();
        let shared = &mut *self.shared;
        self.ui
            .vertical(|ui| {
                ui.spacing_mut().item_spacing.y = theme.shape.metrics.sidebar_row_gap;
                if !collapsed {
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
                    let inner = rect.shrink2(vec2(theme.shape.metrics.sidebar_row.padding.x, 0.0));
                    let mut row = ui.new_child(
                        UiBuilder::new()
                            .max_rect(inner)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    let label: WidgetText = label.into();
                    let color = with_opacity(theme.sidebar.foreground, 0.7);
                    let section = theme.shape.type_scale.section;
                    if section.uppercase {
                        // A look that sets its section captions in
                        // capitals sets the sidebar's group labels so too.
                        let galley = section.layout(row.ctx(), label.text(), color);
                        row.add(egui::Label::new(galley).selectable(false));
                    } else {
                        row.add(
                            egui::Label::new(crate::bidi::label_text(
                                &row,
                                egui::RichText::new(label.text())
                                    .font(theme.shape.type_scale.caption.font_id(row.ctx()))
                                    .color(color),
                                egui::TextWrapMode::Truncate,
                            ))
                            .selectable(false)
                            .truncate(),
                        );
                    }
                    let mut end = row.new_child(
                        UiBuilder::new()
                            .max_rect(inner)
                            .layout(Layout::right_to_left(Align::Center)),
                    );
                    suffix(&mut end);
                }
                add(&mut SidebarUi { ui, shared })
            })
            .inner
    }

    /// The header or footer row: a [`SidebarHeader`] in the rail's form
    /// when the sidebar is collapsed.
    pub fn add_header(&mut self, header: SidebarHeader<'_>) -> Response {
        let collapsed = self.shared.collapsed;
        header.show(self.ui, collapsed, &self.shared.theme)
    }

    /// A menu item. Click it, or focus it and press Enter or Space.
    pub fn item(&mut self, item: SidebarMenuItem<'_>) -> Response {
        let collapsed = self.shared.collapsed;
        let theme = self.shared.theme.clone();
        let indent = self.icon_column(&item);
        item.show(self.ui, collapsed, &theme, None, indent).0
    }

    /// Whether `item`, without an icon of its own, keeps the icon's
    /// column because other items have one; and notes whether it has one.
    fn icon_column(&mut self, item: &SidebarMenuItem<'_>) -> bool {
        let has_icon = item.icon.is_some();
        self.shared.saw_icon |= has_icon;
        !has_icon && self.shared.icons
    }

    /// A menu item with sub-items under it, folding open with its caret,
    /// with Right and Left while it has focus, or with a click when
    /// [`SidebarMenuItem::click_to_open`] or
    /// [`SidebarMenuItem::click_to_toggle`] say so. The rail shows only the
    /// item.
    pub fn submenu<R>(
        &mut self,
        item: SidebarMenuItem<'_>,
        add: impl FnOnce(&mut SidebarUi<'_>) -> R,
    ) -> SidebarSubmenuResponse<R> {
        // The item and its sub-items are one row of the menu, as shadcn's
        // `SidebarMenuItem` holds its `SidebarMenuSub`: the sub-items hang
        // right under the item, not the gap between the menu's rows (or a
        // content's groups) below it.
        let shared = &mut *self.shared;
        self.ui
            .vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                SidebarUi { ui, shared }.submenu_rows(item, add)
            })
            .inner
    }

    /// [`Self::submenu`]'s item and sub-items, in a `Ui` that stacks them
    /// without a gap.
    fn submenu_rows<R>(
        &mut self,
        item: SidebarMenuItem<'_>,
        add: impl FnOnce(&mut SidebarUi<'_>) -> R,
    ) -> SidebarSubmenuResponse<R> {
        let collapsed = self.shared.collapsed;
        let theme = self.shared.theme.clone();
        let open_id = self.ui.scope_id().with(("submenu", item.label.text()));
        let mut open = self
            .ui
            .ctx()
            .data(|data| data.get_temp::<bool>(open_id))
            .unwrap_or(item.default_open);
        let indent = self.icon_column(&item);
        let (response, toggled) = item.show(self.ui, collapsed, &theme, Some(open), indent);
        if toggled {
            open = !open;
        }
        if response.has_focus() {
            self.ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    response.id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        ..Default::default()
                    },
                );
            });
            self.ui.input_mut(|input| {
                if consume_plain_key(input, Key::ArrowRight) {
                    open = true;
                }
                if consume_plain_key(input, Key::ArrowLeft) {
                    open = false;
                }
            });
        }
        self.ui
            .ctx()
            .data_mut(|data| data.insert_temp(open_id, open));
        self.ui
            .ctx()
            .accesskit_node_builder(response.id, |node| node.set_expanded(open && !collapsed));
        let inner = if open && !collapsed {
            let shared = &mut *self.shared;
            let top = self.ui.cursor().top();
            let inner = self
                .ui
                .horizontal(|ui| {
                    ui.add_space(14.0);
                    let line_x = ui.cursor().left();
                    ui.add_space(10.0);
                    let inner = ui
                        .vertical(|ui| {
                            let space = crate::theme::spacing(ui.ctx());
                            ui.add_space(space.xxsmall);
                            let space = crate::theme::spacing(ui.ctx());
                            ui.spacing_mut().item_spacing.y = space.xsmall;
                            // Sub-items start their text on the guide's
                            // inset alone (shadcn's `SidebarMenuSubButton`
                            // has no icon column), which puts it under
                            // the item's label, not an icon's width
                            // further in. One with an icon draws it.
                            let icons = std::mem::replace(&mut shared.icons, false);
                            let inner = add(&mut SidebarUi { ui, shared });
                            shared.icons = icons;
                            let space = crate::theme::spacing(ui.ctx());
                            ui.add_space(space.xxsmall);
                            inner
                        })
                        .inner;
                    (inner, line_x)
                })
                .inner;
            let bottom = self.ui.min_rect().bottom();
            self.ui.painter().vline(
                inner.1 + 0.5,
                top..=bottom,
                Stroke::new(1.0, theme.sidebar.border),
            );
            Some(inner.0)
        } else {
            None
        };
        SidebarSubmenuResponse {
            response,
            open,
            inner,
        }
    }
}

/// What a [`SidebarUi::submenu`] did this frame.
#[derive(Debug)]
pub struct SidebarSubmenuResponse<R> {
    /// The item's row.
    pub response: Response,
    /// Whether its sub-items show.
    pub open: bool,
    /// What the sub-items' closure returned, when they showed.
    pub inner: Option<R>,
}

/// One row of a sidebar: an icon, a label, a badge or other suffix, and
/// on the rail its icon alone, named in a tooltip.
///
/// ```
/// # fn ui(nav: &mut fastframe_ui::SidebarUi<'_>) {
/// use fastframe_ui::SidebarMenuItem;
///
/// nav.item(SidebarMenuItem::new("Inbox").badge(3).shortcut("Ctrl+1").active(true));
/// # }
/// ```
#[must_use = "add it with `nav.item(item)`"]
pub struct SidebarMenuItem<'a> {
    label: WidgetText,
    icon: Option<Image<'a>>,
    active: bool,
    disabled: bool,
    badge: Option<usize>,
    badge_color: Option<Color32>,
    shortcut: Option<Cow<'a, str>>,
    suffix: Option<AddContents<'a>>,
    default_open: bool,
    click_to_open: bool,
    click_to_toggle: bool,
}

impl<'a> std::fmt::Debug for SidebarMenuItem<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SidebarMenuItem").finish_non_exhaustive()
    }
}

impl<'a> SidebarMenuItem<'a> {
    /// An item labelled `label`.
    pub fn new(label: impl Into<WidgetText>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            active: false,
            disabled: false,
            badge: None,
            badge_color: None,
            shortcut: None,
            suffix: None,
            default_open: false,
            click_to_open: false,
            click_to_toggle: false,
        }
    }

    /// A 16-point icon before the label, tinted with the text.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Marks the current page: medium text on the accent fill.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Greys the item out and ignores clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A count at the end of the row, and over the icon on the rail;
    /// nothing for zero, "99+" above 99.
    pub fn badge(mut self, count: usize) -> Self {
        self.badge = Some(count);
        self
    }

    /// The badge's colour, instead of the default red.
    pub fn badge_color(mut self, color: Color32) -> Self {
        self.badge_color = Some(color);
        self
    }

    /// A shortcut the rail's tooltip names after the label.
    pub fn shortcut(mut self, shortcut: impl Into<Cow<'a, str>>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// Something at the end of the row, such as a switch, hidden on the
    /// rail.
    pub fn suffix(mut self, suffix: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.suffix = Some(Box::new(suffix));
        self
    }

    /// For a submenu: whether its sub-items show at first.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// For a submenu: a click on the row opens it too.
    pub fn click_to_open(mut self, click_to_open: bool) -> Self {
        self.click_to_open = click_to_open;
        self
    }

    /// For a submenu: a click on the row opens or closes it.
    pub fn click_to_toggle(mut self, click_to_toggle: bool) -> Self {
        self.click_to_toggle = click_to_toggle;
        self
    }

    /// Draws the row; returns its response and whether the submenu caret
    /// (or the row, by its click rules) asked to toggle.
    fn show(
        self,
        ui: &mut Ui,
        collapsed: bool,
        theme: &Tokens,
        open: Option<bool>,
        icon_column: bool,
    ) -> (Response, bool) {
        let enabled = ui.is_enabled() && !self.disabled;
        let width = ui.available_width();
        let row = theme.shape.metrics.sidebar_row;
        let height = if collapsed { 32.0 } else { row.height };
        let size = if collapsed {
            vec2(height, height)
        } else {
            vec2(width, height)
        };
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        let rect = rect.round_to_pixels(ui.pixels_per_point());
        let text = self.label.text().to_owned();
        let active = self.active;
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::TreeItem, enabled, &text);
            info.selected = Some(active);
            info
        });

        // The caret of a submenu, which toggles without a click on the row.
        let caret_rect = Rect::from_center_size(
            pos2(rect.right() - row.padding.x - 10.0, rect.center().y),
            Vec2::splat(20.0),
        );
        let caret = (open.is_some() && !collapsed).then(|| {
            ui.interact(caret_rect, response.id.with("caret"), sense)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
        });
        let caret_clicked = caret.as_ref().is_some_and(Response::clicked);
        let mut toggled = caret_clicked;
        if response.clicked()
            && !caret_clicked
            && let Some(open) = open
            && (self.click_to_toggle || (self.click_to_open && !open))
        {
            toggled = true;
        }

        let look = item_look(theme, active, enabled, response.hovered() && !caret_clicked);
        let painter = ui.painter();
        let radius = row.radius.resolve(theme, rect.height());
        if look.background != Color32::TRANSPARENT {
            painter.rect_filled(rect, CornerRadius::from(radius), look.background);
        }
        if crate::keyboard_focused(&response) {
            paint::focus_ring(painter, rect, radius, theme);
        }
        let icon_size = Vec2::splat(16.0);
        let mut x = rect.left() + row.padding.x;
        let icon_rect = if collapsed {
            Rect::from_center_size(rect.center(), icon_size)
        } else {
            Rect::from_min_size(pos2(x, rect.center().y - 8.0), icon_size)
        };
        if let Some(icon) = self.icon {
            icon.tint(look.foreground).paint_at(ui, icon_rect);
            if !collapsed {
                x += 16.0 + 8.0;
            }
        } else if icon_column && !collapsed {
            x += 16.0 + 8.0;
        }
        let badge = self
            .badge
            .and_then(|count| crate::badge::count_text(count, 99));
        let badge_color = self.badge_color.unwrap_or(theme.hues.red);
        if collapsed {
            if let Some(badge) = &badge {
                rail_badge(
                    ui.painter(),
                    icon_rect.center(),
                    badge,
                    badge_color,
                    theme.sidebar.background,
                );
            }
            let mut tooltip = Tooltip::new(text.clone()).placement(TooltipPlacement::Right);
            if let Some(shortcut) = self.shortcut {
                tooltip = tooltip.shortcut(shortcut);
            }
            let response = tooltip.show(response);
            return (response, false);
        }

        let mut right = rect.right() - row.padding.x;
        if let Some(caret) = &caret {
            let open = open.unwrap_or(false);
            if caret.hovered() {
                ui.painter().rect_filled(
                    caret_rect,
                    CornerRadius::from(theme.shape.radius),
                    if theme.dark {
                        with_opacity(theme.accent, 0.5)
                    } else {
                        theme.accent
                    },
                );
            }
            let seconds = crate::Speed::Quick.seconds(ui);
            let turn = ui.ctx().animate_bool_with_time(caret.id, open, seconds);
            icons::chevron_rotated(
                ui.painter(),
                Rect::from_center_size(caret_rect.center(), Vec2::splat(16.0)),
                look.foreground,
                -FRAC_PI_2 * (1.0 - turn),
            );
            right = caret_rect.left() - 8.0;
        }
        if let Some(suffix) = self.suffix {
            let mut end = ui.new_child(
                UiBuilder::new()
                    .max_rect(Rect::from_min_max(
                        pos2(x, rect.top()),
                        pos2(right, rect.bottom()),
                    ))
                    .layout(Layout::right_to_left(Align::Center)),
            );
            suffix(&mut end);
            right = end.min_rect().left() - 8.0;
        }
        if let Some(badge) = &badge {
            let width = count_pill(
                ui.painter(),
                pos2(right, rect.center().y),
                badge,
                badge_color,
            );
            right -= width + 8.0;
        }
        let body = crate::tokens(ui.ctx()).shape.type_scale.body.size;
        let font = if active {
            weighted_font(ui.ctx(), body, "inter-medium")
        } else {
            FontId::proportional(body)
        };
        let galley = crate::bidi::reorder(ui.painter().layout(
            text,
            font,
            look.foreground,
            (right - x).max(0.0),
        ));
        let galley = if galley.size().y > 20.0 {
            truncated(ui, &self.label, right - x, look.foreground, active)
        } else {
            galley
        };
        ui.painter().galley(
            pos2(
                x,
                crate::paint::text_top(ui.ctx(), rect.center().y, &galley),
            )
            .round(),
            galley,
            look.foreground,
        );
        (response, toggled)
    }
}

fn truncated(
    ui: &Ui,
    label: &WidgetText,
    width: f32,
    color: Color32,
    medium: bool,
) -> std::sync::Arc<egui::Galley> {
    let body = crate::tokens(ui.ctx()).shape.type_scale.body.size;
    let font = if medium {
        weighted_font(ui.ctx(), body, "inter-medium")
    } else {
        FontId::proportional(body)
    };
    let mut job = egui::text::LayoutJob::simple_singleline(label.text().to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    crate::bidi::reorder(ui.fonts_mut(|fonts| fonts.layout_job(job)))
}

/// The colours of a sidebar row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ItemLook {
    pub(crate) background: Color32,
    pub(crate) foreground: Color32,
}

/// The default sidebar item: the accent fill when active, 80 % of it under
/// the pointer, muted text when disabled.
pub(crate) fn item_look(
    theme: &crate::Colors,
    active: bool,
    enabled: bool,
    hovered: bool,
) -> ItemLook {
    if !enabled {
        ItemLook {
            background: if active {
                theme.sidebar.accent
            } else {
                Color32::TRANSPARENT
            },
            foreground: theme.muted_foreground,
        }
    } else if active {
        ItemLook {
            background: theme.sidebar.accent,
            foreground: theme.sidebar.accent_foreground,
        }
    } else if hovered {
        ItemLook {
            background: with_opacity(theme.sidebar.accent, 0.8),
            foreground: theme.sidebar.accent_foreground,
        }
    } else {
        ItemLook {
            background: Color32::TRANSPARENT,
            foreground: theme.sidebar.foreground,
        }
    }
}

/// A count pill ending at `end`, centred on its y, as a
/// [`Badge`](crate::Badge) draws a count: a circle for one digit, padded
/// for more, its text in the badge's colour for the fill. Returns its
/// width.
fn count_pill(painter: &Painter, end: Pos2, text: &str, color: Color32) -> f32 {
    let galley = painter.layout_no_wrap(
        text.to_owned(),
        FontId::proportional(10.0),
        crate::badge::ink(color),
    );
    let ppp = painter.pixels_per_point();
    let width = crate::badge::count_width(galley.size().x, 16.0);
    let rect = count_pill_rect(end, galley.size().x, ppp);
    painter.rect_filled(rect, CornerRadius::from(8.0), color);
    // The badge's own text colour, as a Badge picks it for the fill.
    painter.galley(
        crate::paint::centred_text_pos(painter.ctx(), rect, &galley),
        galley,
        crate::badge::ink(color),
    );
    width
}

/// Where a count pill for text `text_width` wide ends at `end`, on whole
/// pixels at `pixels_per_point`.
fn count_pill_rect(end: Pos2, text_width: f32, pixels_per_point: f32) -> Rect {
    let size = vec2(crate::badge::count_width(text_width, 16.0), 16.0);
    Rect::from_min_size(pos2(end.x - size.x, end.y - size.y / 2.0), size)
        .round_to_pixels(pixels_per_point)
}

/// Where a rail badge sits over an icon centred at `center`: just right of
/// the centre and above it, moved left as far as a longer count needs to
/// stay inside the 48-point rail (Solco's `rail_badge_rect`).
pub(crate) fn rail_badge_rect(center: Pos2, text_width: f32) -> Rect {
    let height = 14.0;
    let width = crate::badge::count_width(text_width, height);
    // The rail's edge is 24 points from the icon's centre; leave the ring.
    let reach = 24.0 - 1.0 - 1.5;
    let left = (center.x + 1.0).min(center.x + reach - width);
    Rect::from_min_size(pos2(left, center.y - 13.0), vec2(width, height))
}

/// A count over the top right of a rail icon, cut out of it by a ring of
/// the sidebar's colour.
fn rail_badge(painter: &Painter, center: Pos2, text: &str, color: Color32, ring: Color32) {
    let galley = painter.layout_no_wrap(
        text.to_owned(),
        FontId::proportional(10.0),
        crate::badge::ink(color),
    );
    let ppp = painter.pixels_per_point();
    let rect = rail_badge_rect(center, galley.size().x).round_to_pixels(ppp);
    painter.rect_filled(rect.expand(1.5), CornerRadius::from(8.5), ring);
    painter.rect_filled(rect, CornerRadius::from(7.0), color);
    // The badge's own text colour, as a Badge picks it for the fill.
    painter.galley(
        crate::paint::centred_text_pos(painter.ctx(), rect, &galley),
        galley,
        crate::badge::ink(color),
    );
}

/// The row at the top or bottom of a sidebar, its header or footer: a
/// 32-point icon tile, a title and a subtitle, and an up-down chevron
/// saying it opens a menu. On the rail it shows the icon alone.
///
/// Open a menu from its response, for instance with
/// [`Response::context_menu`] or a popup of your own.
#[must_use = "add it with `nav.add_header(header)`"]
#[derive(Debug)]
pub struct SidebarHeader<'a> {
    title: WidgetText,
    subtitle: Option<WidgetText>,
    icon: Option<Image<'a>>,
    tile: Option<Color32>,
    chevron: bool,
    selected: bool,
}

impl<'a> SidebarHeader<'a> {
    /// A row titled `title`.
    pub fn new(title: impl Into<WidgetText>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            icon: None,
            tile: None,
            chevron: true,
            selected: false,
        }
    }

    /// Smaller text under the title, such as the plan or the account.
    pub fn subtitle(mut self, subtitle: impl Into<WidgetText>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// An icon, 16 points, before the title.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Puts the icon on a 32-point tile of this colour, with the icon in
    /// white, the way a company logo shows.
    pub fn tile(mut self, color: Color32) -> Self {
        self.tile = Some(color);
        self
    }

    /// Leaves out the up-down chevron.
    pub fn no_chevron(mut self) -> Self {
        self.chevron = false;
        self
    }

    /// Draws it on the accent fill, as while its menu is open.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn show(self, ui: &mut Ui, collapsed: bool, theme: &Tokens) -> Response {
        let enabled = ui.is_enabled();
        let has_tile = self.tile.is_some();
        let row_height = if has_tile || self.subtitle.is_some() {
            48.0
        } else {
            32.0
        };
        let size = if collapsed {
            Vec2::splat(32.0)
        } else {
            vec2(ui.available_width(), row_height)
        };
        let (rect, response) = ui.allocate_exact_size(
            size,
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let rect = rect.round_to_pixels(ui.pixels_per_point());
        let title = self.title.text().to_owned();
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &title));
        let lit = enabled && (self.selected || response.hovered());
        let foreground = if lit {
            theme.sidebar.accent_foreground
        } else {
            theme.sidebar.foreground
        };
        let painter = ui.painter();
        if lit {
            painter.rect_filled(
                rect,
                CornerRadius::from(theme.shape.radius),
                theme.sidebar.accent,
            );
        }
        if crate::keyboard_focused(&response) {
            paint::focus_ring(painter, rect, theme.shape.radius, theme);
        }
        if collapsed {
            if let Some(icon) = self.icon {
                icon.tint(foreground)
                    .paint_at(ui, Rect::from_center_size(rect.center(), Vec2::splat(16.0)));
            }
            return Tooltip::new(title)
                .placement(TooltipPlacement::Right)
                .show(response);
        }
        let mut x = rect.left() + 8.0;
        if let Some(icon) = self.icon {
            let tile = Rect::from_min_size(pos2(x, rect.center().y - 16.0), Vec2::splat(32.0));
            let tint = match self.tile {
                Some(color) => {
                    painter.rect_filled(tile, CornerRadius::from(theme.shape.radius), color);
                    Color32::WHITE
                }
                None => foreground,
            };
            let side = 16.0;
            icon.tint(tint)
                .paint_at(ui, Rect::from_center_size(tile.center(), Vec2::splat(side)));
            x = if has_tile { tile.right() } else { x + side } + 8.0;
        }
        let mut right = rect.right() - 8.0;
        if self.chevron {
            let chevron =
                Rect::from_min_size(pos2(right - 16.0, rect.center().y - 8.0), Vec2::splat(16.0));
            chevrons_up_down(ui.painter(), chevron, foreground);
            right = chevron.left() - 8.0;
        }
        let title_font = theme.shape.type_scale.body.font_id(ui.ctx());
        let title_galley = {
            let mut job = egui::text::LayoutJob::simple_singleline(title, title_font, foreground);
            job.wrap = egui::text::TextWrapping::truncate_at_width((right - x).max(0.0));
            crate::bidi::reorder(ui.fonts_mut(|fonts| fonts.layout_job(job)))
        };
        let subtitle_galley = self.subtitle.map(|subtitle| {
            let mut job = egui::text::LayoutJob::simple_singleline(
                subtitle.text().to_owned(),
                theme.shape.type_scale.subheadline.font_id(ui.ctx()),
                foreground,
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width((right - x).max(0.0));
            crate::bidi::reorder(ui.fonts_mut(|fonts| fonts.layout_job(job)))
        });
        let total = title_galley.size().y + subtitle_galley.as_ref().map_or(0.0, |g| g.size().y);
        let mut y = (rect.center().y - total / 2.0).round();
        let title_height = title_galley.size().y;
        ui.painter().galley(pos2(x, y), title_galley, foreground);
        y += title_height;
        if let Some(subtitle) = subtitle_galley {
            ui.painter().galley(pos2(x, y), subtitle, foreground);
        }
        response
    }
}

/// Lucide's `chevrons-up-down`.
fn chevrons_up_down(painter: &Painter, rect: Rect, color: Color32) {
    let at = |x: f32, y: f32| {
        pos2(
            rect.left() + x / 24.0 * rect.width(),
            rect.top() + y / 24.0 * rect.height(),
        )
    };
    let stroke = Stroke::new((rect.width() / 12.0).max(1.0), color);
    painter.line(vec![at(7.0, 15.0), at(12.0, 20.0), at(17.0, 15.0)], stroke);
    painter.line(vec![at(7.0, 9.0), at(12.0, 4.0), at(17.0, 9.0)], stroke);
}

/// Lucide's panel icons: a framed panel with a bar on one side and a
/// chevron saying which way it moves.
fn panel_glyph(painter: &Painter, rect: Rect, color: Color32, bar_left: bool, chevron_left: bool) {
    let at = |x: f32, y: f32| {
        pos2(
            rect.left() + x / 24.0 * rect.width(),
            rect.top() + y / 24.0 * rect.height(),
        )
    };
    let stroke = Stroke::new((rect.width() / 12.0).max(1.0), color);
    painter.rect_stroke(
        Rect::from_min_max(at(3.0, 3.0), at(21.0, 21.0)),
        CornerRadius::from(rect.width() * 2.0 / 24.0),
        stroke,
        egui::StrokeKind::Middle,
    );
    let (bar, (from, to)) = if bar_left {
        (9.0, (13.0, 17.0))
    } else {
        (15.0, (7.0, 11.0))
    };
    painter.line_segment([at(bar, 3.0), at(bar, 21.0)], stroke);
    let (tip, back) = if chevron_left { (from, to) } else { (to, from) };
    painter.line(vec![at(back, 9.0), at(tip, 12.0), at(back, 15.0)], stroke);
}

fn panel_left_open(painter: &Painter, rect: Rect, color: Color32) {
    panel_glyph(painter, rect, color, true, false);
}

fn panel_left_close(painter: &Painter, rect: Rect, color: Color32) {
    panel_glyph(painter, rect, color, true, true);
}

fn panel_right_open(painter: &Painter, rect: Rect, color: Color32) {
    panel_glyph(painter, rect, color, false, true);
}

fn panel_right_close(painter: &Painter, rect: Rect, color: Color32) {
    panel_glyph(painter, rect, color, false, false);
}

/// The button that folds and opens a sidebar: a small ghost button with
/// Lucide's panel icon for the side and the state.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, collapsed: &mut bool) {
/// use fastframe_ui::SidebarToggleButton;
///
/// if ui.add(SidebarToggleButton::new(*collapsed)).clicked() {
///     *collapsed = !*collapsed;
/// }
/// # }
/// ```
#[must_use = "add it with `ui.add(button)`"]
#[derive(Debug)]
pub struct SidebarToggleButton {
    collapsed: bool,
    side: SidebarSide,
}

impl SidebarToggleButton {
    /// A button for a sidebar that is `collapsed` or open.
    pub fn new(collapsed: bool) -> Self {
        Self {
            collapsed,
            side: SidebarSide::Left,
        }
    }

    /// The side the sidebar is on.
    pub fn side(mut self, side: SidebarSide) -> Self {
        self.side = side;
        self
    }
}

impl egui::Widget for SidebarToggleButton {
    fn ui(self, ui: &mut Ui) -> Response {
        let glyph = match (self.side, self.collapsed) {
            (SidebarSide::Left, true) => panel_left_open,
            (SidebarSide::Left, false) => panel_left_close,
            (SidebarSide::Right, true) => panel_right_open,
            (SidebarSide::Right, false) => panel_right_close,
        };
        let label = if self.collapsed {
            "Expand sidebar"
        } else {
            "Collapse sidebar"
        };
        let response = ui.add(
            Button::glyph_only(glyph)
                .style(&crate::button_styles::Ghost)
                .small(),
        );
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
        Tooltip::new(label).show(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sidebar row's count pill and a rail's count badge put their
    /// digits' ink in the middle, whether the font's ink sits high, even
    /// or low in its line box, as Segoe UI's and Inter's differ.
    #[test]
    fn sidebar_counts_centre_on_their_digits_in_any_font() {
        for shift in [-0.12, 0.0, 0.12] {
            for ppp in [1.0, 2.0] {
                let ctx = crate::paint::testing::context_with_ink_shifted(shift, ppp);
                for text in ["3", "12", "99+"] {
                    let mut rects = Vec::new();
                    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                        let painter = ui.painter();
                        let end = pos2(200.0, 50.0);
                        count_pill(painter, end, text, Color32::RED);
                        let width = painter
                            .layout_no_wrap(
                                text.to_owned(),
                                FontId::proportional(10.0),
                                Color32::WHITE,
                            )
                            .size()
                            .x;
                        rects.push(count_pill_rect(end, width, ppp));
                        let icon = pos2(40.0, 100.0);
                        rail_badge(painter, icon, text, Color32::RED, Color32::BLACK);
                        rects.push(rail_badge_rect(icon, width).round_to_pixels(ppp));
                    });
                    output.textures_delta.clear();
                    let texts = crate::paint::testing::text_ink(&output.shapes);
                    assert_eq!(texts.len(), 2, "{texts:?}");
                    for (what, ((pos, ink), rect)) in ["count pill", "rail badge"]
                        .iter()
                        .zip(texts.into_iter().zip(rects))
                    {
                        crate::paint::testing::assert_count_centred(
                            pos,
                            ink,
                            rect,
                            ppp,
                            &format!("{what} {text:?}, ink shifted {shift}, {ppp}x"),
                        );
                    }
                }
            }
        }
    }

    /// A count pill lands on the screen's pixels, not on whole points: at
    /// twice the density it keeps a half-point edge.
    #[test]
    fn a_count_pill_sits_on_whole_pixels_at_any_density() {
        let end = pos2(100.5, 50.25);
        let sharp = count_pill_rect(end, 6.0, 2.0);
        assert_eq!(sharp.right(), 100.5);
        assert_eq!(sharp.height(), 16.0);
        let odd = count_pill_rect(pos2(100.3, 50.1), 6.0, 1.5);
        for edge in [odd.left(), odd.right(), odd.top(), odd.bottom()] {
            let pixels = edge * 1.5;
            assert!((pixels - pixels.round()).abs() < 1e-3, "{edge}");
        }
    }

    #[test]
    fn an_icon_sidebar_collapses_to_a_48_point_rail() {
        let layout = sidebar_layout(SidebarCollapsible::Icon, true, 240.0, SidebarSide::Left);
        assert!(layout.icon_collapsed);
        assert_eq!(layout.target_width, 48.0);
        assert_eq!(layout.sidebar_width, 48.0);
        assert!(!layout.align_end);
    }

    #[test]
    fn an_offcanvas_sidebar_slides_out_toward_its_edge() {
        let layout = sidebar_layout(
            SidebarCollapsible::Offcanvas,
            true,
            240.0,
            SidebarSide::Left,
        );
        assert!(!layout.icon_collapsed);
        assert_eq!(layout.target_width, 0.0);
        assert_eq!(layout.sidebar_width, 240.0);
        assert!(layout.align_end);
        let right = sidebar_layout(
            SidebarCollapsible::Offcanvas,
            true,
            240.0,
            SidebarSide::Right,
        );
        assert!(!right.align_end);
    }

    #[test]
    fn a_sidebar_that_never_collapses_ignores_collapsed() {
        let layout = sidebar_layout(SidebarCollapsible::None, true, 240.0, SidebarSide::Left);
        assert_eq!(layout.target_width, 240.0);
        assert!(!layout.icon_collapsed);
    }

    #[test]
    fn a_narrow_window_folds_only_on_crossing() {
        let mut fold = SidebarFold::default();
        fold.fold_below(1200.0, 940.0);
        assert!(!fold.is_collapsed());
        fold.fold_below(900.0, 940.0);
        assert!(fold.is_collapsed());
        // Opened by hand while narrow, it stays open.
        fold.toggle();
        assert!(!fold.is_collapsed());
        fold.fold_below(890.0, 940.0);
        assert!(!fold.is_collapsed());
        // Collapsed by hand, widening leaves it collapsed.
        fold.toggle();
        fold.fold_below(1200.0, 940.0);
        assert!(fold.is_collapsed());
        assert!(fold.chosen());
    }

    #[test]
    fn item_colours_match_the_default_look() {
        let theme = Tokens::light();
        let active = item_look(&theme, true, true, false);
        assert_eq!(active.background, theme.sidebar.accent);
        assert_eq!(active.foreground, theme.sidebar.accent_foreground);
        let hovered = item_look(&theme, false, true, true);
        assert_eq!(hovered.background, with_opacity(theme.sidebar.accent, 0.8));
        let disabled = item_look(&theme, false, false, true);
        assert_eq!(disabled.background, Color32::TRANSPARENT);
        assert_eq!(disabled.foreground, theme.muted_foreground);
    }

    #[test]
    fn a_rail_badge_stays_inside_the_rail() {
        let center = pos2(24.0, 50.0);
        let short = rail_badge_rect(center, 6.0);
        assert_eq!(short.left(), 25.0);
        let long = rail_badge_rect(center, 18.0);
        assert!(long.right() <= 48.0 - 1.5, "{long:?}");
    }

    /// An item without an icon, in a sidebar whose other items have one,
    /// starts its label in the same line as theirs.
    #[test]
    fn labels_line_up_past_the_icon_column() {
        let ctx = egui::Context::default();
        let mut lefts = std::collections::HashMap::new();
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                Sidebar::new("nav").show(ui, |nav| {
                    nav.content(|nav| {
                        let icon = egui::Image::new(egui::ImageSource::Uri("bytes://icon".into()));
                        nav.group("Mailboxes", |nav| {
                            nav.item(SidebarMenuItem::new("Inbox").icon(icon));
                        });
                        nav.group("Labels", |nav| {
                            nav.item(SidebarMenuItem::new("Family"));
                        });
                    });
                });
            });
            output.textures_delta.clear();
            let mut stack: Vec<egui::Shape> = output
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect();
            while let Some(shape) = stack.pop() {
                match shape {
                    egui::Shape::Vec(shapes) => stack.extend(shapes),
                    egui::Shape::Text(text) => {
                        lefts.insert(text.galley.text().to_owned(), text.pos.x);
                    }
                    _ => {}
                }
            }
        }
        assert_eq!(lefts.get("Inbox"), lefts.get("Family"), "{lefts:?}");
    }

    #[test]
    fn a_submenus_items_hang_under_its_label() {
        for look in [crate::Look::shadcn, crate::Look::studio] {
            let ctx = egui::Context::default();
            crate::set_look(&ctx, look());
            let mut lefts = std::collections::HashMap::new();
            let mut rows = (Rect::NOTHING, Rect::NOTHING);
            for _ in 0..3 {
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    Sidebar::new("nav").show(ui, |nav| {
                        nav.content(|nav| {
                            let icon =
                                egui::Image::new(egui::ImageSource::Uri("bytes://icon".into()));
                            let shown = nav.submenu(
                                SidebarMenuItem::new("General")
                                    .icon(icon)
                                    .default_open(true),
                                |nav| nav.item(SidebarMenuItem::new("Startup")).rect,
                            );
                            rows = (shown.response.rect, shown.inner.unwrap_or(Rect::NOTHING));
                        });
                    });
                });
                output.textures_delta.clear();
                let mut stack: Vec<egui::Shape> = output
                    .shapes
                    .into_iter()
                    .map(|clipped| clipped.shape)
                    .collect();
                while let Some(shape) = stack.pop() {
                    match shape {
                        egui::Shape::Vec(shapes) => stack.extend(shapes),
                        egui::Shape::Text(text) => {
                            lefts.insert(text.galley.text().to_owned(), text.pos.x);
                        }
                        _ => {}
                    }
                }
            }
            // shadcn's `SidebarMenuSub`: 14 points to the guide, 10 past
            // it, then the sub-button's own padding, which puts the text
            // under the item's label (past its 16-point icon and 8-point
            // gap); and only its 2-point `py-0.5` below the item, not the
            // content's gap between groups.
            assert_eq!(lefts.get("General"), lefts.get("Startup"), "{lefts:?}");
            let space = crate::theme::spacing(&ctx);
            assert_eq!(rows.1.top() - rows.0.bottom(), space.xxsmall);
        }
    }

    #[test]
    fn rows_are_the_looks_height_and_32_on_the_rail() {
        let mut heights = Vec::new();
        for collapsed in [false, true] {
            crate::test_ui(|ui| {
                ui.set_height(400.0);
                Sidebar::new("nav").collapsed(collapsed).show(ui, |nav| {
                    nav.content(|nav| {
                        heights.push(nav.item(SidebarMenuItem::new("Inbox")).rect.size());
                    });
                });
            });
        }
        // shadcn's `SidebarMenuButton h-8`.
        assert_eq!(heights[0].y, 32.0);
        assert_eq!(heights[1], Vec2::splat(32.0));
    }

    #[test]
    fn a_yielding_sidebar_gives_the_page_room() {
        let mut shown = None;
        crate::test_ui(|ui| {
            ui.set_width(600.0);
            shown = Some(
                Sidebar::new("nav")
                    .width(300.0)
                    .yield_to_page(400.0)
                    .show(ui, |_| {}),
            );
        });
        let shown = shown.unwrap();
        assert!(shown.yielding);
        assert_eq!(shown.width, 200.0);
    }

    #[test]
    fn only_plain_arrows_fold_a_submenu() {
        let ctx = egui::Context::default();
        let run = |events: Vec<egui::Event>| {
            let mut out = (Id::NULL, false);
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            crate::input::test_frame(&ctx, input, |ui| {
                ui.set_height(400.0);
                Sidebar::new("strict").show(ui, |nav| {
                    nav.content(|nav| {
                        let shown = nav.submenu(SidebarMenuItem::new("Projects"), |nav| {
                            nav.item(SidebarMenuItem::new("Design"));
                        });
                        if !shown.response.has_focus() {
                            shown.response.request_focus();
                        }
                        out = (shown.response.id, shown.open);
                    });
                });
            });
            out.1
        };
        let press = crate::keys::press;
        run(vec![]);
        assert!(!run(vec![]));
        for modifiers in [egui::Modifiers::SHIFT, egui::Modifiers::ALT] {
            run(vec![press(Key::ArrowRight, modifiers)]);
            assert!(!run(vec![]), "{modifiers:?}");
        }
        run(vec![press(Key::ArrowRight, egui::Modifiers::NONE)]);
        assert!(run(vec![]));
        run(vec![press(Key::ArrowLeft, egui::Modifiers::SHIFT)]);
        assert!(run(vec![]));
        run(vec![press(Key::ArrowLeft, egui::Modifiers::NONE)]);
        assert!(!run(vec![]));
    }
}
