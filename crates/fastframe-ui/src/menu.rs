//! Menus: dropdown and context menus in the default popup style, with
//! icons, shortcuts, check marks, labels, separators, submenus and the
//! keyboard.
//!
//! The keyboard follows desktop menus: the arrows, Tab, Home and End move
//! through the rows, Right opens a submenu and Left or Escape closes it,
//! Enter or Space chooses a row, and typed letters jump to the next row
//! that starts with them (ZapFast's type-ahead: it reads what was typed,
//! so it works on any keyboard layout). As in macOS and GTK menus, the
//! keyboard passes over disabled rows, unless a row asks to be
//! [focusable](MenuItem::focusable). A menu reads its keys before the
//! rest of the app does, so a letter typed into a menu never reaches a
//! shortcut behind it.
//!
//! A menu is an egui popup: it is open while egui's popup memory holds its
//! id, so `egui::Popup::is_any_open` and `egui::Popup::is_id_open` see it,
//! `egui::Popup::close_id` closes it, and opening another popup closes it.
//! [`Menu::open_at`] opens one from code at a point the app chooses, for
//! example on a secondary click the app read over a whole row.

use std::borrow::Cow;
use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::layers::ShapeIdx;
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Color32, CornerRadius, Event, FocusDirection, FontId, Frame, Galley, Id, Image, InnerResponse,
    Key, KeyboardShortcut, Margin, Modifiers, Painter, Pos2, Rect, Response, Role, ScrollArea,
    Sense, Shape, Stroke, Ui, UiBuilder, UiKind, Vec2, WidgetInfo, accesskit, os::OperatingSystem,
    pos2, vec2,
};

use crate::alert::icons;
use crate::button::ButtonRole;
use crate::color::with_opacity;
use crate::keys::{consume_exact_key, consume_plain_key};
use crate::popover::{
    area_size, forget_overlay, mark_expanded, note_overlay, place, pressed_outside, show_area,
    surface_frame,
};
use crate::{ControlState, Kbd, PopoverPlacement, Size, Tokens, environment, tokens};

/// Draws a [`Menu`]: its frame and its rows, as SwiftUI's `MenuStyle`
/// draws a menu.
///
/// The menu lays its rows out, places itself and its submenus, follows the
/// pointer and the keyboard, and tells screen readers what each row is.
/// The style gives the frame around the rows and paints each row.
///
/// ```
/// use fastframe_ui::{MenuItemColors, MenuItemConfiguration, MenuStyle};
///
/// /// Rows that highlight in the primary colour, their icons a shade
/// /// quieter than their labels.
/// struct Bold;
///
/// impl MenuStyle for Bold {
///     fn paint(&self, ui: &egui::Ui, item: &MenuItemConfiguration<'_>) {
///         let theme = fastframe_ui::tokens(ui.ctx());
///         if item.highlighted && item.state.enabled {
///             item.paint_highlight(theme.primary.background);
///         }
///         let color = self.foreground(&theme, item);
///         item.paint_content(
///             ui,
///             MenuItemColors {
///                 icon: color.gamma_multiply(0.7),
///                 ..MenuItemColors::new(color, theme.muted_foreground)
///             },
///         );
///     }
///
///     fn foreground(&self, theme: &fastframe_ui::Tokens, item: &MenuItemConfiguration<'_>) -> egui::Color32 {
///         if item.highlighted && item.state.enabled {
///             theme.primary.foreground
///         } else {
///             theme.foreground
///         }
///     }
/// }
/// ```
pub trait MenuStyle: Send + Sync + std::any::Any {
    /// Paints one row: its highlight (with
    /// [`MenuItemConfiguration::paint_behind`] or
    /// [`MenuItemConfiguration::paint_highlight`], so it sits under the
    /// content) and its content (usually with
    /// [`MenuItemConfiguration::paint_content`]).
    fn paint(&self, ui: &Ui, item: &MenuItemConfiguration<'_>);

    /// The colour of a row's text and icons. A row drawn by
    /// [`MenuUi::custom`] gives its content this colour, so the style's
    /// highlight reaches it; the default is the built-in menu's.
    fn foreground(&self, theme: &Tokens, item: &MenuItemConfiguration<'_>) -> Color32 {
        row_look(
            theme,
            item.highlighted,
            item.state.enabled,
            item.role == ButtonRole::Destructive,
        )
        .1
    }

    /// The frame around a menu's rows: its fill, edge, corners and shadow.
    /// Its inner margin is not used: the rows sit the look's
    /// [`menu`](crate::Metrics::menu) padding in from the edge. The
    /// popup surface by default.
    fn frame(&self, theme: &Tokens) -> Frame {
        surface_frame(theme)
    }

    /// The height of a row: the look's
    /// [`menu`](crate::Metrics::menu) row height, or its small one in a
    /// small menu.
    fn row_height(&self, theme: &Tokens, small: bool) -> f32 {
        let menu = theme.shape.metrics.menu;
        if small {
            menu.small_row_height
        } else {
            menu.row_height
        }
    }
}

/// What a row shows, laid out by the menu.
struct RowContent<'a> {
    label: Arc<Galley>,
    leading: Option<Leading<'a>>,
    left_check: bool,
    slot: bool,
    hint: Option<Arc<Galley>>,
    trailing: Trailing,
    right_check: bool,
    /// Whether the hint draws on a keycap.
    keycap: bool,
}

/// The colours [`MenuItemConfiguration::paint_content`] draws a row's
/// content in.
///
/// ```
/// use egui::Color32;
/// use fastframe_ui::MenuItemColors;
///
/// // Icons dimmer than the labels beside them.
/// let colors = MenuItemColors {
///     icon: Color32::GRAY,
///     ..MenuItemColors::new(Color32::WHITE, Color32::DARK_GRAY)
/// };
/// assert_eq!(colors.label, Color32::WHITE);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuItemColors {
    /// The label and the check marks.
    pub label: Color32,
    /// The row's icon.
    pub icon: Color32,
    /// The shortcut and the submenu or link arrow.
    pub secondary: Color32,
}

impl MenuItemColors {
    /// The label and its icon in `label`, the shortcut and arrows in
    /// `secondary`.
    #[must_use]
    pub const fn new(label: Color32, secondary: Color32) -> Self {
        Self {
            label,
            icon: label,
            secondary,
        }
    }
}

/// Everything a [`MenuStyle`] needs to draw one row.
pub struct MenuItemConfiguration<'a> {
    /// Where the row is.
    pub rect: Rect,
    /// What choosing it does: [`ButtonRole::Destructive`] for a row that
    /// deletes.
    pub role: ButtonRole,
    /// What it is doing.
    pub state: ControlState,
    /// It has the keyboard focus or the pointer, or its submenu is open:
    /// the row a style highlights.
    pub highlighted: bool,
    /// Its submenu is open.
    pub open: bool,
    /// The menu's size: [`Size::Small`] for a small menu.
    pub size: Size,
    /// The radius a highlight's corners take.
    pub corner_radius: f32,
    /// Whether it is a row of the app's own, drawn by [`MenuUi::custom`],
    /// with no content of the menu's to paint.
    pub custom: bool,
    painter: &'a Painter,
    behind: ShapeIdx,
    content: Option<RowContent<'a>>,
}

impl<'a> std::fmt::Debug for MenuItemConfiguration<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MenuItemConfiguration")
            .finish_non_exhaustive()
    }
}

impl MenuItemConfiguration<'_> {
    /// A painter for anything drawn over the row's content.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        self.painter
    }

    /// Paints `shape` under the row's content. Calling it again replaces
    /// what it painted; pass a [`Shape::Vec`] for several shapes.
    pub fn paint_behind(&self, shape: impl Into<Shape>) {
        self.painter.set(self.behind, shape);
    }

    /// Fills the row with `fill` under its content, with the menu's
    /// corner radius.
    pub fn paint_highlight(&self, fill: Color32) {
        self.paint_behind(Shape::rect_filled(
            self.rect,
            CornerRadius::from(self.corner_radius),
            fill,
        ));
    }

    /// Paints the row's icon, swatch or check mark, label, shortcut, check
    /// mark and submenu or link arrow where they go, in `colors`. A custom
    /// row has none.
    pub fn paint_content(&self, ui: &Ui, colors: MenuItemColors) {
        let Some(content) = &self.content else {
            return;
        };
        let MenuItemColors {
            label: color,
            icon: icon_color,
            secondary,
        } = colors;
        let rect = self.rect;
        let painter = self.painter;
        let menu = tokens(ui.ctx()).shape.metrics.menu;
        let icon = menu.icon;
        let mut x = rect.left() + menu.inset;
        if content.slot {
            let icon_rect =
                Rect::from_min_size(pos2(x, rect.center().y - icon / 2.0), Vec2::splat(icon));
            if let Some(Leading::Icon(icon)) = &content.leading {
                icon.clone().tint(icon_color).paint_at(ui, icon_rect);
            } else if let Some(Leading::Swatch(fill)) = content.leading {
                paint_swatch(painter, icon_rect, fill, self.state.enabled);
            } else if content.left_check {
                icons::check(painter, icon_rect, color);
            }
            x += icon + menu.icon_gap;
        }
        let label = &content.label;
        let label_pos = pos2(x, rect.center().y - label.size().y / 2.0);
        painter.galley_with_override_text_color(label_pos, label.clone(), color);

        let mut right = rect.right() - menu.inset;
        let glyph_rect = |right: f32| {
            Rect::from_min_size(
                pos2(right - icon, rect.center().y - icon / 2.0),
                Vec2::splat(icon),
            )
        };
        match content.trailing {
            Trailing::Chevron => {
                icons::chevron_right(painter, glyph_rect(right), secondary);
                right -= icon + CHEVRON_GAP;
            }
            Trailing::Link => {
                external_link(painter, glyph_rect(right), secondary);
                right -= icon + 6.0;
            }
            Trailing::Nothing => {}
        }
        if let Some(hint) = &content.hint {
            if content.keycap {
                let theme = tokens(ui.ctx());
                let style = theme.shape.keycap;
                let size = crate::kbd::keycap_size(
                    hint.size(),
                    theme.shape.type_scale.caption.size,
                    style,
                );
                let cap =
                    Rect::from_min_size(pos2(right - size.x, rect.center().y - size.y / 2.0), size)
                        .round_to_pixels(ui.pixels_per_point());
                crate::kbd::paint_keycap(painter, &theme, cap, hint.clone(), secondary, style);
                right -= size.x + HINT_GAP;
            } else {
                let pos = pos2(right - hint.size().x, rect.center().y - hint.size().y / 2.0);
                right -= hint.size().x + HINT_GAP;
                painter.galley_with_override_text_color(pos.round(), hint.clone(), secondary);
            }
        }
        if content.right_check {
            icons::check(painter, glyph_rect(right), color);
        }
    }
}

/// The built-in menu styles.
pub mod menu_styles {
    use super::{ButtonRole, MenuItemColors, MenuItemConfiguration, MenuStyle, row_look};
    use crate::color::with_opacity;
    use crate::tokens;

    /// The popup menu, and the default: the popup surface, rows
    /// that highlight in the accent colour, and destructive rows in the
    /// danger colour.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Standard;

    impl MenuStyle for Standard {
        fn paint(&self, ui: &egui::Ui, item: &MenuItemConfiguration<'_>) {
            let theme = tokens(ui.ctx());
            let s = item.state;
            let (background, foreground) = row_look(
                &theme,
                item.highlighted,
                s.enabled,
                item.role == ButtonRole::Destructive,
            );
            item.paint_highlight(background);
            let secondary = if s.enabled {
                theme.muted_foreground
            } else {
                with_opacity(theme.muted_foreground, 0.5)
            };
            item.paint_content(ui, MenuItemColors::new(foreground, secondary));
        }
    }
}

crate::environment::style_key!(
    /// The key of the [`MenuStyle`] set around a point, for a
    /// [`Look`](crate::Look).
    MenuStyleKey,
    MenuStyle,
    "fastframe-ui-env-menu-style"
);

/// The style a menu draws with: its own, or the one set around it.
type ResolvedStyle = crate::environment::Styled<'static, dyn MenuStyle>;

/// The space between a label and the shortcut after it (`gap_3`).
const HINT_GAP: f32 = 12.0;
/// The space between a submenu's label and its chevron (`gap_2`).
const CHEVRON_GAP: f32 = 8.0;
/// The thickness of a separator's line (`h-px`).
const SEPARATOR_LINE: f32 = 1.0;
/// The narrowest a menu draws (8 rem).
const MIN_WIDTH: f32 = 128.0;
/// The widest a menu draws before labels end in an ellipsis (31.25 rem).
const MAX_WIDTH: f32 = 500.0;
/// How far a submenu keeps from the window's edges.
const SUBMENU_MARGIN: f32 = 4.0;

/// A menu: its rows and how it opens. Show it from a trigger with
/// [`Menu::show`], or as a context menu on any response with
/// [`Menu::show_context`]; the closure adds the rows through a
/// [`MenuUi`].
///
/// A menu and its submenus stay inside the window, as in macOS and GTK: a
/// menu with no room below its trigger or point opens above it, a context
/// menu with no room after its point opens before it, and a submenu with
/// no room past its menu opens on the menu's other side; whatever still
/// does not fit slides along the edge, and a menu taller than the window
/// scrolls.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, wrap: &mut bool) {
/// use egui::{Key, KeyboardShortcut, Modifiers};
/// use fastframe_ui::{Button, Menu, MenuItem};
///
/// let trigger = ui.add(Button::new("Edit"));
/// Menu::new().show(&trigger, |menu| {
///     let copy = KeyboardShortcut::new(Modifiers::COMMAND, Key::C);
///     if menu.add(MenuItem::new("Copy").shortcut(copy)).clicked() {
///         // copy
///     }
///     menu.add(MenuItem::new("Paste").disabled(true));
///     menu.separator();
///     menu.checkbox("Wrap lines", wrap);
///     menu.submenu("Share", |menu| {
///         menu.item("Email");
///         menu.item("Messages");
///     });
/// });
///
/// let area = ui.label("Right-click me");
/// Menu::new().show_context(&area, |menu| {
///     menu.item("Rename");
/// });
/// # }
/// ```
#[must_use = "show it with `menu.show(&trigger, |menu| ...)`"]
#[derive(Clone)]
pub struct Menu {
    placement: PopoverPlacement,
    min_width: f32,
    max_width: f32,
    max_height: Option<f32>,
    size: Option<Size>,
    style: Option<&'static (dyn MenuStyle + 'static)>,
    checks_right: bool,
    default_open: bool,
    close_on_click_outside: bool,
    id: Option<Id>,
}

impl std::fmt::Debug for Menu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Menu")
            .field("placement", &self.placement)
            .field("min_width", &self.min_width)
            .field("max_width", &self.max_width)
            .field("max_height", &self.max_height)
            .field("size", &self.size)
            .field("has_style", &self.style.is_some())
            .field("checks_right", &self.checks_right)
            .field("default_open", &self.default_open)
            .field("close_on_click_outside", &self.close_on_click_outside)
            .field("id", &self.id)
            .finish()
    }
}

impl Default for Menu {
    fn default() -> Self {
        Self::new()
    }
}

impl Menu {
    /// A menu that opens below its trigger, lined up with its start.
    pub fn new() -> Self {
        Self {
            placement: PopoverPlacement::BottomStart,
            min_width: MIN_WIDTH,
            max_width: MAX_WIDTH,
            max_height: None,
            size: None,
            style: None,
            checks_right: false,
            default_open: false,
            close_on_click_outside: true,
            id: None,
        }
    }

    /// Which side of the trigger a dropdown menu prefers.
    pub fn placement(mut self, placement: PopoverPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// At least this wide, in points, instead of 128.
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    /// At most this wide, in points, instead of 500: longer labels end in
    /// an ellipsis. A menu is never wider than the window.
    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = width;
        self
    }

    /// Exactly this wide, in points: [`Menu::min_width`] and
    /// [`Menu::max_width`] at once. Its submenus take it too, unless a
    /// [`Submenu`] sets its own.
    pub fn width(self, width: f32) -> Self {
        self.min_width(width).max_width(width)
    }

    /// At most this tall, in points, scrolling beyond it. A menu always
    /// scrolls rather than run past the window.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self
    }

    /// Shorter rows (the look's small row height: 28 points instead of 32
    /// in the default look) with tighter corners: [`Size::Small`].
    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    /// The size: [`Size::Small`] and [`Size::XSmall`] draw a small menu.
    /// Without it, the size set around the menu with
    /// [`UiExt::control_size`](crate::UiExt::control_size).
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// Draws it with `style` instead of the style set around it. A style
    /// is usually a unit struct, so `&MyStyle` lives for the whole program.
    pub fn style(mut self, style: &'static (dyn MenuStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    fn is_small(&self) -> bool {
        matches!(self.size, Some(Size::Small | Size::XSmall))
    }

    /// Draws check marks at the end of their rows instead of before the
    /// label.
    pub fn checks_on_right(mut self) -> Self {
        self.checks_right = true;
        self
    }

    /// Opens it the first time it is shown.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Whether a click outside closes it. On by default. Pass the app's
    /// own state, read each frame, to keep the menu open while something
    /// the app draws beside it is in use, such as a reaction picker next
    /// to a message's menu (ZapFast). Escape, a chosen row, the trigger
    /// and `egui::Popup::close_id` still close it.
    pub fn close_on_click_outside(mut self, close: bool) -> Self {
        self.close_on_click_outside = close;
        self
    }

    /// Keeps its state under `id` instead of one made from the trigger's,
    /// for several menus on one trigger. `id` is also its egui popup id,
    /// for [`Menu::open_at`], `egui::Popup::is_id_open` and
    /// `egui::Popup::close_id`.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// The id given with [`Menu::id`], if any.
    pub(crate) fn given_id(&self) -> Option<Id> {
        self.id
    }

    fn item_height(&self, theme: &Tokens, style: &dyn MenuStyle) -> f32 {
        style.row_height(theme, self.is_small())
    }

    fn radius(&self, theme: &Tokens) -> f32 {
        let radius = theme.shape.radius.min(8.0);
        if self.is_small() {
            radius / 2.0
        } else {
            radius
        }
    }

    /// Shows the menu below `trigger` while it is open. A click on the
    /// trigger, or Enter, Space or the down arrow while it has the focus,
    /// opens it; from the keyboard the first row takes the focus, and the
    /// focus goes back to the trigger when the menu closes.
    pub fn show<R>(self, trigger: &Response, add: impl FnOnce(&mut MenuUi<'_>) -> R) -> Option<R> {
        let rect = trigger.rect;
        self.show_beside(trigger, rect, add)
    }

    /// [`Menu::show`], placed beside `anchor` rather than the trigger's
    /// own rectangle: for a trigger that is part of something larger, such
    /// as the chevron on a card whose menu hangs below the whole card
    /// (TonePush). It follows `anchor` while open, and a click on the
    /// trigger still opens and closes it.
    ///
    /// ```
    /// # fn ui(ui: &mut egui::Ui) {
    /// use fastframe_ui::{Menu, PopoverPlacement};
    ///
    /// let card = ui.group(|ui| ui.label("HX Stomp")).response;
    /// let chevron = ui.button("v");
    /// Menu::new()
    ///     .min_width(card.rect.width())
    ///     .placement(PopoverPlacement::BottomStart)
    ///     .show_beside(&chevron, card.rect, |menu| {
    ///         menu.item("Presets");
    ///     });
    /// # }
    /// ```
    pub fn show_beside<R>(
        self,
        trigger: &Response,
        anchor: Rect,
        add: impl FnOnce(&mut MenuUi<'_>) -> R,
    ) -> Option<R> {
        let ctx = trigger.ctx.clone();
        let id = self.id.unwrap_or_else(|| trigger.id.with("fastframe-menu"));
        let mut state = load(&ctx, id);
        let anchor = Anchor::Rect(anchor);
        follow_popup_memory(&ctx, id, &mut state, trigger.id, anchor);
        if !state.seen {
            state.seen = true;
            if self.default_open {
                let by = OpenedBy::Pointer;
                open(&ctx, id, &mut state, Some(trigger.id), anchor, by);
            }
        }
        if trigger.clicked() {
            if state.open {
                close(&ctx, id, &mut state);
            } else {
                let by = if pointer_clicked(&ctx) {
                    OpenedBy::Pointer
                } else {
                    OpenedBy::Keyboard { last: false }
                };
                open(&ctx, id, &mut state, Some(trigger.id), anchor, by);
            }
        } else if !state.open && trigger.has_focus() {
            let (down, up) = ctx.input_mut(|input| {
                (
                    consume_plain_key(input, Key::ArrowDown),
                    consume_plain_key(input, Key::ArrowUp),
                )
            });
            if down || up {
                ctx.memory_mut(|memory| memory.move_focus(FocusDirection::None));
                let by = OpenedBy::Keyboard { last: up };
                open(&ctx, id, &mut state, Some(trigger.id), anchor, by);
            }
        }
        if state.open && matches!(state.anchor, Some(Anchor::Rect(_))) {
            // Follow the trigger if it moves, unless it opened at a point.
            state.anchor = Some(anchor);
        }
        let inner = run(&self, &ctx, id, state, Some(trigger.rect), add);
        // Whether it is open, only for a screen reader that is listening.
        if ctx.accesskit_node_builder(trigger.id, |_| ()).is_some() {
            mark_expanded(trigger, is_open(&ctx, id), accesskit::HasPopup::Menu);
        }
        inner
    }

    /// Shows the menu as `response`'s context menu: it opens at the
    /// pointer on a secondary click or a long touch, and under the control
    /// on Shift+F10 or the Menu key while it has the focus (TonePush).
    pub fn show_context<R>(
        self,
        response: &Response,
        add: impl FnOnce(&mut MenuUi<'_>) -> R,
    ) -> Option<R> {
        let ctx = response.ctx.clone();
        let id = self
            .id
            .unwrap_or_else(|| response.id.with("fastframe-context-menu"));
        let mut state = load(&ctx, id);
        let below = Anchor::Point(response.rect.left_bottom());
        follow_popup_memory(&ctx, id, &mut state, response.id, below);
        if !state.seen {
            state.seen = true;
            if self.default_open {
                let at = Anchor::Point(response.rect.center());
                open(
                    &ctx,
                    id,
                    &mut state,
                    Some(response.id),
                    at,
                    OpenedBy::Pointer,
                );
            }
        }
        if response.secondary_clicked() || response.long_touched() {
            let at = ctx
                .input(|input| input.pointer.interact_pos())
                .unwrap_or_else(|| response.rect.left_bottom());
            open(
                &ctx,
                id,
                &mut state,
                Some(response.id),
                Anchor::Point(at),
                OpenedBy::Pointer,
            );
        } else if response.has_focus()
            && ctx.input_mut(|input| {
                consume_exact_key(input, Modifiers::SHIFT, Key::F10)
                    || consume_plain_key(input, Key::Menu)
            })
        {
            let gap = tokens(&ctx).shape.metrics.popover_offset;
            let at = Anchor::Point(response.rect.left_bottom() + vec2(0.0, gap));
            let by = OpenedBy::Keyboard { last: false };
            open(&ctx, id, &mut state, Some(response.id), at, by);
        } else if state.open && response.clicked() {
            close(&ctx, id, &mut state);
        }
        run(&self, &ctx, id, state, None, add)
    }

    /// Opens the menu `id` at `pos`, below and after it where there is
    /// room, as a secondary click would: no row takes the focus. The menu
    /// draws from the next [`Menu::show`] or [`Menu::show_context`] given
    /// this [`Menu::id`], and the focus goes back to that call's trigger
    /// when a row is chosen from the keyboard or Escape closes it. A menu
    /// already open at `pos` stays as it is, so asking again every frame
    /// opens it once.
    ///
    /// For a context menu a secondary click anywhere over a row opens,
    /// not only one on the response it is shown on:
    ///
    /// ```
    /// # fn ui(ui: &mut egui::Ui) {
    /// use fastframe_ui::Menu;
    ///
    /// let menu = ui.id().with("row menu");
    /// let row = ui.horizontal(|ui| {
    ///     ui.label("Draft");
    ///     ui.label("12 May");
    /// });
    /// let row = row.response;
    /// let clicked = ui.input(|input| {
    ///     input.pointer.secondary_clicked()
    ///         && input.pointer.interact_pos().is_some_and(|at| row.rect.contains(at))
    /// });
    /// if clicked && let Some(at) = ui.input(|input| input.pointer.interact_pos()) {
    ///     Menu::open_at(ui.ctx(), menu, at);
    /// }
    /// Menu::new().id(menu).show_context(&row, |menu| {
    ///     menu.item("Rename");
    /// });
    /// assert_eq!(egui::Popup::is_id_open(ui.ctx(), menu), clicked);
    /// # }
    /// ```
    pub fn open_at(ctx: &egui::Context, id: Id, pos: Pos2) {
        open_from_code(ctx, id, pos, OpenedBy::Pointer);
    }

    /// [`Menu::open_at`] for a menu the keyboard opens, such as on
    /// Shift+F10 read by the app: its first row takes the focus.
    pub fn open_from_keyboard_at(ctx: &egui::Context, id: Id, pos: Pos2) {
        open_from_code(ctx, id, pos, OpenedBy::Keyboard { last: false });
    }

    /// Moves the open menu `id` to `pos`, placed as [`Menu::open_at`]
    /// places it, keeping its focused row and open submenus. Does nothing
    /// while it is closed, so an app can call it every frame to keep a
    /// menu beside something that moves, such as a message's menu beside
    /// its reaction picker (ZapFast). It takes effect from the next
    /// [`Menu::show`] or [`Menu::show_context`] given this [`Menu::id`].
    pub fn move_to(ctx: &egui::Context, id: Id, pos: Pos2) {
        let mut state = load(ctx, id);
        let anchor = Some(Anchor::Point(pos));
        if !state.open || !egui::Popup::is_id_open(ctx, id) || state.anchor == anchor {
            return;
        }
        state.anchor = anchor;
        store(ctx, id, state);
        // Its submenus follow from where it drew, a frame later.
        ctx.request_repaint();
    }

    /// The screen rectangle of the open menu `id`'s panel, its submenus
    /// aside, for placing something beside it, such as a reaction picker
    /// (ZapFast). Read after [`Menu::show`] or [`Menu::show_context`], it
    /// is where the menu drew this frame; before, where it drew in the
    /// last. In the frame it opens, while egui measures it unseen, it is
    /// where the menu draws from the next frame. None while it is closed
    /// or before it is first shown. Give the menu its id with
    /// [`Menu::id`].
    ///
    /// ```
    /// # fn ui(ui: &mut egui::Ui) {
    /// use fastframe_ui::Menu;
    ///
    /// let id = ui.id().with("message menu");
    /// let message = ui.label("Hello");
    /// Menu::new().id(id).show_context(&message, |menu| {
    ///     menu.item("Reply");
    /// });
    /// if let Some(menu) = Menu::rect(ui.ctx(), id) {
    ///     let picker_at = menu.left_top() - egui::vec2(0.0, 48.0);
    ///     // Draw the picker at `picker_at`.
    /// #   let _ = picker_at;
    /// }
    /// # }
    /// ```
    #[must_use]
    pub fn rect(ctx: &egui::Context, id: Id) -> Option<Rect> {
        if !is_open(ctx, id) {
            return None;
        }
        load(ctx, id)
            .levels
            .first()
            .map(|level| level.rect)
            .filter(|rect| rect.is_positive())
    }
}

/// Opens the menu `id` at `pos` outside a frame of it, with the opener
/// left for its next frame to fill in.
///
/// A menu already open at `pos` is left as it is: opening it again would
/// forget what it learned of its rows (their icon column, its size) and
/// its focus, and lay it out again every frame an app asks.
fn open_from_code(ctx: &egui::Context, id: Id, pos: Pos2, by: OpenedBy) {
    let mut state = load(ctx, id);
    if state.open && egui::Popup::is_id_open(ctx, id) && state.anchor == Some(Anchor::Point(pos)) {
        return;
    }
    state.seen = true;
    open(ctx, id, &mut state, None, Anchor::Point(pos), by);
    store(ctx, id, state);
}

/// Brings `state` in line with egui's popup memory, where the menu is open
/// while it holds `id`: a menu something else closed (the app, or another
/// popup opening) closes, and one opened with `egui::Popup::open_id` opens
/// at the position it was given, or `anchor`, with `opener` taking the
/// focus back.
fn follow_popup_memory(ctx: &egui::Context, id: Id, state: &mut State, opener: Id, anchor: Anchor) {
    // egui's debug option to show everything says nothing about menus.
    if !ctx.memory(|memory| memory.everything_is_visible()) {
        let held = egui::Popup::is_id_open(ctx, id);
        if state.open && !held {
            close(ctx, id, state);
        } else if !state.open && held {
            let anchor = egui::Popup::position_of_id(ctx, id).map_or(anchor, Anchor::Point);
            open(ctx, id, state, Some(opener), anchor, OpenedBy::Pointer);
        }
    }
    if state.open && state.opener.is_none() {
        state.opener = Some(opener);
    }
}

/// Whether the menu `id` is open.
pub(crate) fn is_open(ctx: &egui::Context, id: Id) -> bool {
    load(ctx, id).open && egui::Popup::is_id_open(ctx, id)
}

/// A row in a [`Menu`]: a label with an optional icon, shortcut, check
/// mark or reason it is unavailable.
///
/// A disabled row shows greyed out, ignores clicks, and a screen reader
/// finds it as disabled, but the keyboard passes over it, as in macOS and
/// GTK menus. A [focusable](MenuItem::focusable) one takes the focus, so a
/// screen reader reads it and says why it is unavailable (ZapFast).
#[must_use = "add it with `menu.add(item)`"]
#[derive(Debug)]
pub struct MenuItem<'a> {
    label: Cow<'a, str>,
    leading: Option<Leading<'a>>,
    hint: Option<Hint<'a>>,
    checked: Option<bool>,
    disabled: bool,
    focusable: bool,
    role: ButtonRole,
    keep_open: bool,
    accessible_name: Option<Cow<'a, str>>,
    trailing: Trailing,
    keycap: bool,
}

/// What a row shows before its label, in the menu's icon column.
#[derive(Clone, Debug)]
enum Leading<'a> {
    Icon(Image<'a>),
    Swatch(Color32),
}

/// A row's colour swatch in its icon column `slot`: a rounded square of
/// `fill` three quarters of the column wide, edged a shade darker so a
/// colour as light as the menu still shows, and faded with a disabled
/// row.
fn paint_swatch(painter: &Painter, slot: Rect, fill: Color32, enabled: bool) {
    let side = (slot.width() * 0.75).round();
    let rect = Rect::from_center_size(slot.center(), Vec2::splat(side))
        .round_to_pixels(painter.pixels_per_point());
    let (fill, edge) = crate::color_picker::swatch_look(fill, false, false);
    let opacity = if enabled { 1.0 } else { 0.5 };
    painter.rect(
        rect,
        CornerRadius::from(side / 4.0),
        with_opacity(fill, opacity),
        Stroke::new(1.0, with_opacity(edge, opacity)),
        egui::StrokeKind::Inside,
    );
}

/// A shortcut beside a row's label.
#[derive(Clone, Debug)]
enum Hint<'a> {
    Shortcut(KeyboardShortcut),
    Text(Cow<'a, str>),
}

/// What a row draws at its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Trailing {
    Nothing,
    Chevron,
    Link,
}

impl<'a> MenuItem<'a> {
    /// A row saying `label`.
    pub fn new(label: impl Into<Cow<'a, str>>) -> Self {
        Self {
            label: label.into(),
            leading: None,
            hint: None,
            checked: None,
            disabled: false,
            focusable: false,
            role: ButtonRole::Normal,
            keep_open: false,
            accessible_name: None,
            trailing: Trailing::Nothing,
            keycap: false,
        }
    }

    /// An icon before the label, tinted with the text. It takes the place
    /// of a [swatch](MenuItem::swatch).
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.leading = Some(Leading::Icon(icon.into()));
        self
    }

    /// A swatch of `color` before the label, where an icon goes: a row
    /// that shows a colour, such as Solco's Colour row and the colours in
    /// its submenu. It takes the place of an [icon](MenuItem::icon).
    pub fn swatch(mut self, color: Color32) -> Self {
        self.leading = Some(Leading::Swatch(color));
        self
    }

    /// A keyboard shortcut after the label, written for the platform as
    /// [`Kbd::format`] writes it. Showing it does not bind it.
    pub fn shortcut(mut self, shortcut: KeyboardShortcut) -> Self {
        self.hint = Some(Hint::Shortcut(shortcut));
        self
    }

    /// A shortcut or other hint after the label, as is.
    pub fn shortcut_text(mut self, text: impl Into<Cow<'a, str>>) -> Self {
        self.hint = Some(Hint::Text(text.into()));
        self
    }

    /// Draws its [shortcut](MenuItem::shortcut) on a keycap, as [`Kbd`]
    /// draws one, instead of as plain grey text (TonePush).
    pub fn keycap(mut self) -> Self {
        self.keycap = true;
        self
    }

    /// Makes it a check item, with a check mark while `checked`.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Greys it out and ignores clicks. The keyboard passes over it unless
    /// it is [focusable](MenuItem::focusable).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Lets it take the keyboard focus while disabled, for a row a screen
    /// reader should land on to say why it is unavailable, such as the one
    /// row of a menu opened from the keyboard (ZapFast). It still ignores
    /// clicks. An enabled row always takes the focus.
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }

    /// What choosing it does. The standard style draws a
    /// [`ButtonRole::Destructive`] row in the danger colour.
    pub fn role(mut self, role: ButtonRole) -> Self {
        self.role = role;
        self
    }

    /// Shorthand for [`ButtonRole::Destructive`]: a row that deletes or
    /// discards something.
    pub fn destructive(self) -> Self {
        self.role(ButtonRole::Destructive)
    }

    /// Keeps the menu open when it is chosen, for a toggle the user may
    /// flip several times.
    pub fn keep_open(mut self) -> Self {
        self.keep_open = true;
        self
    }

    /// What a screen reader calls it, instead of its label: say why a
    /// disabled row is unavailable here.
    pub fn accessibility_label(mut self, name: impl Into<Cow<'a, str>>) -> Self {
        self.accessible_name = Some(name.into());
        self
    }
}

impl<'a> From<&'a str> for MenuItem<'a> {
    fn from(label: &'a str) -> Self {
        Self::new(label)
    }
}

impl From<String> for MenuItem<'_> {
    fn from(label: String) -> Self {
        Self::new(label)
    }
}

/// A row that opens a submenu, for [`MenuUi::submenu`]: the row, and how
/// wide the submenu draws when it should not take its menu's widths.
///
/// ```
/// # fn ui(menu: &mut fastframe_ui::MenuUi<'_>) {
/// use fastframe_ui::{MenuItem, Submenu};
///
/// menu.submenu(Submenu::new("Add to playlist").width(240.0), |menu| {
///     menu.item("Road trip");
/// });
/// menu.submenu(Submenu::new(MenuItem::new("Share")).max_width(300.0), |menu| {
///     menu.item("Email");
/// });
/// # }
/// ```
#[must_use = "add it with `menu.submenu(submenu, |menu| ...)`"]
#[derive(Debug)]
pub struct Submenu<'a> {
    item: MenuItem<'a>,
    min_width: Option<f32>,
    max_width: Option<f32>,
}

impl<'a> Submenu<'a> {
    /// A submenu opened from `item`, as wide as its menu allows.
    pub fn new(item: impl Into<MenuItem<'a>>) -> Self {
        Self {
            item: item.into(),
            min_width: None,
            max_width: None,
        }
    }

    /// At least this wide, in points, instead of its menu's
    /// [`min_width`](Menu::min_width).
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = Some(width);
        self
    }

    /// At most this wide, in points, instead of its menu's
    /// [`max_width`](Menu::max_width): longer labels end in an ellipsis.
    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = Some(width);
        self
    }

    /// Exactly this wide, in points.
    pub fn width(self, width: f32) -> Self {
        self.min_width(width).max_width(width)
    }
}

impl<'a> From<MenuItem<'a>> for Submenu<'a> {
    fn from(item: MenuItem<'a>) -> Self {
        Self::new(item)
    }
}

impl<'a> From<&'a str> for Submenu<'a> {
    fn from(label: &'a str) -> Self {
        Self::new(label)
    }
}

impl From<String> for Submenu<'_> {
    fn from(label: String) -> Self {
        Self::new(label)
    }
}

/// Adds rows to an open [`Menu`].
pub struct MenuUi<'a> {
    ui: &'a mut Ui,
    build: &'a mut Build,
    depth: usize,
    level: Id,
    /// The widest this level draws, in points.
    max_width: f32,
    slot: bool,
    separator: bool,
    labels: Vec<String>,
}

impl<'a> std::fmt::Debug for MenuUi<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MenuUi").finish_non_exhaustive()
    }
}

impl MenuUi<'_> {
    /// A plain row; returns its response, clicked when chosen.
    pub fn item<'t>(&mut self, label: impl Into<Cow<'t, str>>) -> Response {
        self.add(MenuItem::new(label))
    }

    /// A row; returns its response, clicked when chosen. Choosing a row
    /// closes the menu unless it [keeps it open](MenuItem::keep_open).
    pub fn add(&mut self, item: MenuItem<'_>) -> Response {
        let keep_open = item.keep_open;
        let response = self.row(item);
        if response.clicked() {
            self.chosen(keep_open);
        }
        response
    }

    /// A check row that flips `checked` when chosen.
    pub fn checkbox<'t>(&mut self, label: impl Into<Cow<'t, str>>, checked: &mut bool) -> Response {
        let mut response = self.add(MenuItem::new(label).checked(*checked));
        if response.clicked() {
            *checked = !*checked;
            response.mark_changed();
        }
        response
    }

    /// A row that opens `url` when chosen, with an external link icon.
    pub fn link<'t>(&mut self, label: impl Into<Cow<'t, str>>, url: impl ToString) -> Response {
        let mut item = MenuItem::new(label);
        item.trailing = Trailing::Link;
        let response = self.add(item);
        if response.clicked() {
            self.ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
        response
    }

    /// A muted heading row that cannot be chosen. In a menu whose rows
    /// have an icon column it lines up with the rows' labels, as a macOS
    /// menu's section heading does.
    pub fn label<'t>(&mut self, text: impl Into<Cow<'t, str>>) {
        self.flush_separator();
        let text = text.into();
        let theme = tokens(self.ui.ctx());
        let menu = theme.shape.metrics.menu;
        let indent = if self.slot {
            menu.icon + menu.icon_gap
        } else {
            0.0
        };
        let max = (self.max_width - 2.0 * menu.padding - 2.0 * menu.inset - indent).max(0.0);
        let galley = elided(
            self.ui.painter(),
            &text,
            label_font(&theme, self.ui.ctx()),
            theme.muted_foreground,
            max,
        );
        let desired = 2.0 * menu.inset + indent + galley.size().x;
        self.note_width(desired);
        let width = self.row_width(desired);
        let (rect, response) = self
            .ui
            .allocate_exact_size(vec2(width, menu.label_height), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
        if let Some(level) = self.build.levels.get_mut(self.depth) {
            level.drawn = true;
        }
        if self.ui.is_rect_visible(rect) {
            let pos = pos2(
                rect.left() + menu.inset + indent,
                crate::paint::text_top(self.ui.ctx(), rect.center().y, &galley),
            );
            self.ui
                .painter()
                .galley_with_override_text_color(pos, galley, theme.muted_foreground);
        }
    }

    /// A heading row that says what the menu acts on: `title` in the
    /// look's headline style and, when given, a quieter `aside` at the
    /// row's end, such as a tone's pedal or a pedal's state ("HX Stomp",
    /// "connected"). It cannot be chosen; follow it with a
    /// [separator](MenuUi::separator) to set it off from the rows. A long
    /// title ends in an ellipsis before the aside.
    ///
    /// The title starts at the row's start even in a menu whose rows have
    /// an icon column: it heads the whole menu, as a popover's title does,
    /// rather than a group of its rows (Solco, TonePush). A
    /// [label](MenuUi::label) heads a group, so it lines up with the rows'
    /// labels.
    pub fn header<'t>(&mut self, title: impl Into<Cow<'t, str>>, aside: Option<&str>) {
        self.flush_separator();
        let title = title.into();
        let ctx = self.ui.ctx().clone();
        let theme = tokens(&ctx);
        let menu = theme.shape.metrics.menu;
        let painter = self.ui.painter().clone();
        let aside = aside.map(|aside| {
            painter.layout_no_wrap(
                aside.to_owned(),
                label_font(&theme, &ctx),
                theme.muted_foreground,
            )
        });
        let aside_width = aside
            .as_ref()
            .map_or(0.0, |aside| HINT_GAP + aside.size().x);
        let fixed = 2.0 * menu.inset + aside_width;
        let galley = elided(
            &painter,
            &title,
            theme.shape.type_scale.headline.font_id(&ctx),
            theme.foreground,
            (self.max_width - 2.0 * menu.padding - fixed).max(0.0),
        );
        let desired = fixed + galley.size().x;
        self.note_width(desired);
        let width = self.row_width(desired);
        let (rect, response) = self
            .ui
            .allocate_exact_size(vec2(width, menu.label_height), Sense::hover());
        let name = match &aside {
            Some(aside) => format!("{title}, {}", aside.text()),
            None => title.into_owned(),
        };
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
        if let Some(level) = self.build.levels.get_mut(self.depth) {
            level.drawn = true;
        }
        if !self.ui.is_rect_visible(rect) {
            return;
        }
        let pos = pos2(
            rect.left() + menu.inset,
            crate::paint::text_top(&ctx, rect.center().y, &galley),
        );
        painter.galley_with_override_text_color(pos, galley, theme.foreground);
        if let Some(aside) = aside {
            let pos = pos2(
                rect.right() - menu.inset - aside.size().x,
                crate::paint::text_top(&ctx, rect.center().y, &aside),
            );
            painter.galley_with_override_text_color(pos.round(), aside, theme.muted_foreground);
        }
    }

    /// Rows that scroll on their own, at most `max_height` points tall,
    /// while the rows around them stay put: a long list of playlists or
    /// presets in a menu of fixed size (Spotifast, TonePush). The keyboard
    /// and type-ahead reach the rows inside as any other, scrolling the
    /// one they land on into view. Returns what `add` returned.
    pub fn scroll_area<R>(&mut self, max_height: f32, add: impl FnOnce(&mut MenuUi<'_>) -> R) -> R {
        self.flush_separator();
        let salt = self.next_id("\u{0}scroll");
        let row_gap = tokens(self.ui.ctx()).shape.metrics.menu.row_gap;
        let mut labels = std::mem::take(&mut self.labels);
        let mut slot = self.slot;
        let mut separator = false;
        let inner = ScrollArea::vertical()
            .id_salt(salt)
            .max_height(max_height.max(0.0))
            .auto_shrink([true, true])
            .show(self.ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, row_gap);
                let mut section = MenuUi {
                    ui,
                    build: &mut *self.build,
                    depth: self.depth,
                    level: self.level,
                    max_width: self.max_width,
                    slot,
                    separator: false,
                    labels: std::mem::take(&mut labels),
                };
                let inner = add(&mut section);
                labels = section.labels;
                slot = section.slot;
                separator = section.separator;
                inner
            })
            .inner;
        self.labels = labels;
        self.slot = slot;
        // A separator after the section's last row draws below it.
        self.separator |= separator;
        inner
    }

    /// A line between groups of rows. As in macOS and GTK menus, one at
    /// the start or end of the menu or submenu is not drawn, and two or
    /// more in a row draw as one, so rows added only sometimes need no
    /// care around their separators.
    pub fn separator(&mut self) {
        self.separator = true;
    }

    /// A row that opens a submenu: on hover, on a click, or with the right
    /// arrow, Enter or Space. Returns the row's response, for a tooltip or
    /// its place, and what `add` returned while the submenu is open. Give
    /// it a [`Submenu`] for a width of its own.
    pub fn submenu<'i, R>(
        &mut self,
        submenu: impl Into<Submenu<'i>>,
        add: impl FnOnce(&mut MenuUi<'_>) -> R,
    ) -> InnerResponse<Option<R>> {
        let Submenu {
            mut item,
            min_width,
            max_width,
        } = submenu.into();
        item.trailing = Trailing::Chevron;
        let response = self.row(item);
        let id = response.id;
        let depth = self.depth;
        if response.clicked() {
            let state = &mut self.build.state;
            state.path.truncate(depth);
            state.path.push(id);
            if !pointer_clicked(self.ui.ctx()) {
                state.focus_edge = Some((depth + 1, false));
                state.keyboard = true;
            }
            self.ui.ctx().request_repaint();
        }
        if self.build.state.path.get(depth) != Some(&id) {
            return InnerResponse::new(None, response);
        }
        let ctx = self.ui.ctx().clone();
        let parent = self
            .build
            .state
            .levels
            .get(depth)
            .map(|level| level.rect)
            .filter(|rect| rect.is_positive())
            .unwrap_or_else(|| {
                response
                    .rect
                    .expand(tokens(&ctx).shape.metrics.menu.padding)
            });
        let row = response.rect;
        let screen = ctx.content_rect();
        let config = &self.build.config;
        let widths = clamp_widths(
            min_width.unwrap_or(config.min_width),
            max_width.unwrap_or(config.max_width),
            screen,
        );
        let inner = level(
            self.build,
            &ctx,
            depth + 1,
            id.with("submenu"),
            widths,
            |size| {
                let edge = tokens(&ctx).shape.metrics.menu.padding;
                place_submenu(parent, row, size, screen, edge)
            },
            add,
        );
        InnerResponse::new(inner, response)
    }

    /// A row drawn by `add`, chosen like any other: its text takes the
    /// row's colour, so it follows the highlight.
    ///
    /// The row is the app's from its start, the look's
    /// [menu](crate::Metrics::menu) inset in, even in a menu whose rows
    /// have an icon column, as a macOS menu item's own view spans the
    /// menu: a label with a row of stars or a slider gets the width
    /// (Solco's rating row). To line its content up with the rows' labels
    /// instead, add the look's `menu.icon + menu.icon_gap` first.
    pub fn custom<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> Response {
        self.flush_separator();
        let id = self.next_id("\u{0}custom");
        let theme = tokens(self.ui.ctx());
        let enabled = self.ui.is_enabled();
        let last = self.ui.ctx().read_response(id);
        let focused = self.ui.ctx().memory(|memory| memory.has_focus(id));
        let highlighted = self.lit(id, focused)
            || (!self.build.state.keyboard && last.as_ref().is_some_and(Response::hovered));
        let height = self.build.config.item_height(&theme, &*self.build.style);
        let radius = self.build.config.radius(&theme);
        let menu = theme.shape.metrics.menu;
        let behind = self.ui.painter().add(Shape::Noop);
        let painter = self.ui.painter().clone();
        let mut item = MenuItemConfiguration {
            rect: Rect::NOTHING,
            role: ButtonRole::Normal,
            state: ControlState {
                hovered: last.as_ref().is_some_and(Response::hovered),
                enabled,
                focused,
                ..ControlState::default()
            },
            highlighted,
            open: false,
            size: self.build.config.size.unwrap_or_default(),
            corner_radius: radius,
            custom: true,
            painter: &painter,
            behind,
            content: None,
        };
        let foreground = self.build.style.foreground(&theme, &item);
        let width = self.row_width(0.0);
        let inner = self.ui.allocate_ui_with_layout(
            vec2(width, height),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_size(vec2(width, height));
                ui.visuals_mut().override_text_color = Some(foreground);
                ui.add_space(menu.inset);
                add(ui);
                ui.add_space(menu.inset);
                // What the content took, before the row stretched it.
                ui.cursor().min.x - ui.max_rect().min.x
            },
        );
        self.note_width(inner.inner);
        let rect = inner.response.rect;
        let response = self.ui.interact(rect, id, Sense::click());
        self.note_row(id, None, false, self.usable());
        self.track_pointer(&response, enabled, false);
        self.reveal(&response);
        item.rect = rect;
        self.build.style.paint(self.ui, &item);
        response.widget_info(|| WidgetInfo::new(Role::MenuItem));
        if enabled && response.clicked() {
            self.chosen(false);
        }
        response
    }

    /// Closes the menu.
    pub fn close(&mut self) {
        self.build.close = true;
    }

    /// The `Ui` the rows go into, for anything else. The menu grows to
    /// fit what is drawn here, in the frame it is drawn, but cannot tell
    /// how narrow it could be, so it does not narrow again while open.
    pub fn ui(&mut self) -> &mut Ui {
        if let Some(level) = self.build.levels.get_mut(self.depth) {
            level.free = true;
        }
        self.ui
    }

    fn chosen(&mut self, keep_open: bool) {
        if keep_open {
            return;
        }
        self.build.close = true;
        if !pointer_clicked(self.ui.ctx()) || self.build.state.keyboard {
            self.build.focus_opener = true;
        }
    }

    fn flush_separator(&mut self) {
        if !std::mem::take(&mut self.separator) {
            return;
        }
        let Some(level) = self.build.levels.get(self.depth) else {
            return;
        };
        if level.rows.is_empty() && !level.drawn {
            return;
        }
        let theme = tokens(self.ui.ctx());
        let menu = theme.shape.metrics.menu;
        let width = self.row_width(0.0);
        let (rect, _) = self
            .ui
            .allocate_exact_size(vec2(width, menu.separator), Sense::hover());
        // Full bleed, out to the menu's edges.
        let line = rect.expand2(vec2(menu.padding, 0.0));
        let painter = self
            .ui
            .painter()
            .with_clip_rect(self.ui.clip_rect().expand2(vec2(menu.padding, 0.0)));
        painter.rect_filled(
            Rect::from_center_size(line.center(), vec2(line.width(), SEPARATOR_LINE)),
            0.0,
            theme.border,
        );
    }

    /// How wide a row is: what it needs while the menu is measured, and
    /// the menu's width after.
    fn row_width(&self, desired: f32) -> f32 {
        if self.ui.is_sizing_pass() {
            desired
        } else {
            self.ui.available_width().max(desired)
        }
    }

    /// An id for the row `label`, the same each frame however the rows
    /// around it change.
    fn next_id(&mut self, label: &str) -> Id {
        let count = self.labels.iter().filter(|seen| *seen == label).count();
        self.labels.push(label.to_owned());
        self.level.with((label, count))
    }

    /// Whether the rows here can be used: the `Ui` is enabled, or it is
    /// the sizing pass, which egui draws in a disabled `Ui` but whose rows
    /// the keyboard still needs, to focus the first one on opening.
    fn usable(&self) -> bool {
        self.ui.is_enabled() || self.ui.is_sizing_pass()
    }

    /// Notes that a row here needs `width` inside the menu's padding.
    fn note_width(&mut self, width: f32) {
        if let Some(level) = self.build.levels.get_mut(self.depth) {
            level.widest = level.widest.max(width);
        }
    }

    fn note_row(&mut self, id: Id, letter: Option<char>, submenu: bool, focusable: bool) {
        if let Some(level) = self.build.levels.get_mut(self.depth) {
            level.rows.push(Row {
                id,
                letter,
                submenu,
                focusable,
            });
            level.drawn = true;
        }
    }

    /// Scrolls the row the keyboard just moved to into view, in the menu
    /// and in any [section](MenuUi::scroll_area) holding it. The keys move
    /// the focus before the frame begins, so egui never sees the row gain
    /// it: the menu notes the row instead.
    fn reveal(&mut self, response: &Response) {
        let state = &mut self.build.state;
        if state.reveal == Some(response.id) && !self.ui.is_sizing_pass() {
            state.reveal = None;
            response.scroll_to_me(None);
        }
    }

    /// Follows the pointer: the row under it takes the highlight and the
    /// focus, and opens its submenu. A screen reader follows the focus, as
    /// VoiceOver follows a macOS menu's highlight. When the pointer leaves
    /// for no other row the highlight goes, as in a macOS menu, but the
    /// row keeps the focus, so the screen reader stays in the menu rather
    /// than falling back to the window. A pointer resting on a row counts
    /// as much as a moving one, unless the keyboard drives the menu: then
    /// only moving it takes the menu back.
    fn track_pointer(&mut self, response: &Response, enabled: bool, submenu: bool) {
        // `run` hands the menu back to the pointer when it moves.
        if self.build.state.keyboard {
            self.build.state.pointer_origins.clear();
            return;
        }
        if self.ui.is_sizing_pass() {
            return;
        }
        let state = &mut self.build.state;
        if response.hovered() {
            let (at, now, clicked) = response.ctx.input(|input| {
                (
                    input.pointer.hover_pos(),
                    input.time,
                    input.pointer.any_pressed() || input.pointer.any_click(),
                )
            });
            if state.pointer_origins.len() <= self.depth {
                state.pointer_origins.resize(self.depth + 1, None);
            }
            if state.path.get(self.depth) == Some(&response.id) {
                state.pointer_origins[self.depth] = at.map(|at| PointerOrigin { at, since: None });
            } else if !clicked
                && let Some(PointerOrigin { at: origin, since }) = state.pointer_origins[self.depth]
                && let since = since.unwrap_or(now)
                && let Some(child) = state.levels.get(self.depth + 1)
                && let Some(at) = at
                && protect_submenu(
                    origin,
                    at,
                    child.rect,
                    now - since,
                    response.ctx.input(|input| input.pointer.delta().x),
                )
            {
                state.pointer_origins[self.depth] = Some(PointerOrigin {
                    at: origin,
                    since: Some(since),
                });
                response
                    .ctx
                    .request_repaint_after(std::time::Duration::from_secs_f64(
                        (0.3 - (now - since)).max(0.0),
                    ));
                return;
            } else {
                state.pointer_origins[self.depth] = None;
            }
            if state.path.get(self.depth) != Some(&response.id) {
                state.pointer_origins.truncate(self.depth + 1);
            }
            let before = state.path.len();
            state.path.truncate(self.depth);
            if submenu && enabled {
                state.path.push(response.id);
                state.pointer_origins[self.depth] = at.map(|at| PointerOrigin { at, since: None });
            }
            if state.path.len() != before {
                response.ctx.request_repaint();
            }
            if enabled && (!response.has_focus() || state.unlit == Some(response.id)) {
                response.request_focus();
                state.unlit = None;
            }
        } else if response.has_focus()
            && state.path.get(self.depth) != Some(&response.id)
            && state.unlit != Some(response.id)
        {
            state.unlit = Some(response.id);
            response.ctx.request_repaint();
        }
    }

    /// Whether the row `id`, focused or not, shows the highlight its
    /// focus gives it: not once the pointer left it.
    fn lit(&self, id: Id, focused: bool) -> bool {
        focused && self.build.state.unlit != Some(id)
    }

    fn row(&mut self, item: MenuItem<'_>) -> Response {
        self.flush_separator();
        let theme = tokens(self.ui.ctx());
        let config = self.build.config.clone();
        let enabled = !item.disabled && self.ui.is_enabled();
        let usable = self.usable();
        let focusable = usable && (!item.disabled || item.focusable);
        let left_check = item.checked == Some(true) && !config.checks_right;
        if item.leading.is_some() || left_check {
            self.slot = true;
            if let Some(level) = self.build.levels.get_mut(self.depth) {
                level.slot = true;
            }
        }
        let slot = self.slot;
        let submenu = item.trailing == Trailing::Chevron;
        let id = self.next_id(&item.label);
        let mac = self.ui.ctx().os() == OperatingSystem::Mac;
        let painter = self.ui.painter().clone();
        let keycap = theme.shape.keycap;
        let hint_font = if item.keycap {
            keycap.font_id(&theme, self.ui.ctx())
        } else {
            theme.shape.type_scale.caption.font_id(self.ui.ctx())
        };

        let hint = item.hint.as_ref().map(|hint| match hint {
            Hint::Shortcut(shortcut) => Kbd::format(shortcut, mac),
            Hint::Text(text) => text.to_string(),
        });
        let hint = hint
            .map(|hint| painter.layout_no_wrap(hint, hint_font.clone(), theme.muted_foreground));
        let right_check = item.checked == Some(true) && config.checks_right;
        let mut trailing = 0.0;
        if let Some(hint) = &hint {
            trailing += HINT_GAP + hint_width(hint, hint_font.size, item.keycap.then_some(keycap));
        }
        let menu = theme.shape.metrics.menu;
        if right_check {
            trailing += HINT_GAP + menu.icon;
        }
        match item.trailing {
            Trailing::Chevron => trailing += CHEVRON_GAP + menu.icon,
            Trailing::Link => trailing += 6.0 + menu.icon,
            Trailing::Nothing => {}
        }
        let indent = if slot { menu.icon + menu.icon_gap } else { 0.0 };
        let fixed = 2.0 * menu.inset + indent + trailing;
        let max_label = (self.max_width - 2.0 * menu.padding - fixed).max(0.0);
        let label = elided(
            &painter,
            &item.label,
            label_font(&theme, self.ui.ctx()),
            theme.foreground,
            max_label,
        );
        let desired = fixed + label.size().x;
        self.note_width(desired);
        let width = self.row_width(desired);
        let height = config.item_height(&theme, &*self.build.style);
        let sense = if enabled {
            Sense::click()
        } else if focusable {
            Sense::focusable_noninteractive()
        } else {
            Sense::hover()
        };
        let (rect, _) = self
            .ui
            .allocate_exact_size(vec2(width, height), Sense::hover());
        let response = self.ui.interact(rect, id, sense);
        // A disabled submenu does not open, from the keyboard either.
        let opens = submenu && usable && !item.disabled;
        self.note_row(id, first_letter(&item.label), opens, focusable);
        self.track_pointer(&response, enabled, submenu);

        self.reveal(&response);

        let state = &self.build.state;
        let open = submenu && state.path.get(self.depth) == Some(&response.id);
        let lit = self.lit(response.id, response.has_focus());
        let state = &self.build.state;
        let highlighted = lit || open || (response.hovered() && enabled && !state.keyboard);

        let name = item
            .accessible_name
            .clone()
            .unwrap_or_else(|| item.label.clone());
        let checked = item.checked;
        response.widget_info(|| {
            let role = if checked.is_some() {
                Role::MenuItemCheckBox
            } else {
                Role::MenuItem
            };
            let mut info = WidgetInfo::labeled(role, enabled, &name);
            info.selected = checked;
            info
        });
        if submenu {
            mark_expanded(&response, open, accesskit::HasPopup::Menu);
        }

        if self.ui.is_rect_visible(rect) {
            let behind = painter.add(Shape::Noop);
            let configuration = MenuItemConfiguration {
                rect,
                role: item.role,
                state: ControlState::of(&response, enabled, false),
                highlighted,
                open,
                size: config.size.unwrap_or_default(),
                corner_radius: config.radius(&theme),
                custom: false,
                painter: &painter,
                behind,
                content: Some(RowContent {
                    label,
                    leading: item.leading,
                    left_check,
                    slot,
                    hint,
                    trailing: item.trailing,
                    right_check,
                    keycap: item.keycap,
                }),
            };
            self.build.style.paint(self.ui, &configuration);
        }
        response
    }
}

/// A row's background and text colour: the accent while highlighted,
/// muted when disabled, the danger colour for a destructive row.
pub(crate) fn row_look(
    theme: &Tokens,
    highlighted: bool,
    enabled: bool,
    danger: bool,
) -> (Color32, Color32) {
    let background = match (highlighted, danger && enabled) {
        (false, _) => Color32::TRANSPARENT,
        (true, false) => theme.accent,
        (true, true) => with_opacity(theme.danger.background, 0.1),
    };
    let foreground = if !enabled {
        theme.muted_foreground
    } else if danger {
        theme.danger.background
    } else if highlighted {
        theme.accent_foreground
    } else {
        theme.foreground
    };
    (background, foreground)
}

/// How wide a row's shortcut `hint` in `font_size` text draws: as is, or
/// on a `keycap` in that style.
fn hint_width(hint: &Galley, font_size: f32, keycap: Option<crate::KeycapStyle>) -> f32 {
    match keycap {
        Some(style) => crate::kbd::keycap_size(hint.size(), font_size, style).x,
        None => hint.size().x,
    }
}

/// The font of a menu's rows and headings: the look's body style, in its
/// family and weight.
fn label_font(theme: &Tokens, ctx: &egui::Context) -> FontId {
    theme.shape.type_scale.body.font_id(ctx)
}

/// `text` on one line in `font`, ending in an ellipsis past `max_width`.
fn elided(
    painter: &Painter,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping {
        max_width,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('\u{2026}'),
    };
    crate::bidi::reorder(painter.layout_job(job))
}

/// Lucide's `external-link`: a box with an arrow leaving its corner.
fn external_link(painter: &Painter, rect: Rect, color: Color32) {
    let at = |x: f32, y: f32| {
        pos2(
            rect.left() + x / 24.0 * rect.width(),
            rect.top() + y / 24.0 * rect.height(),
        )
    };
    let stroke = Stroke::new((rect.width() / 12.0).max(1.0), color);
    painter.add(Shape::line(
        vec![at(15.0, 3.0), at(21.0, 3.0), at(21.0, 9.0)],
        stroke,
    ));
    painter.line_segment([at(10.0, 14.0), at(21.0, 3.0)], stroke);
    painter.add(Shape::line(
        vec![
            at(18.0, 13.0),
            at(18.0, 19.0),
            at(16.0, 21.0),
            at(5.0, 21.0),
            at(3.0, 19.0),
            at(3.0, 8.0),
            at(5.0, 6.0),
            at(11.0, 6.0),
        ],
        stroke,
    ));
}

/// Where a menu of `size` opened at `point` goes, as macOS and GTK place a
/// context menu: below and after the point; before it when there is no
/// room after it, and above it when there is no room below, so the
/// pointer stays at a corner of the menu rather than inside it; then slid
/// into the window when neither side has room.
pub(crate) fn place_at_point(point: Pos2, size: Vec2, screen: Rect) -> Pos2 {
    let bounds = screen.shrink(crate::popover::WINDOW_MARGIN);
    let x = flip_along(point.x, point.x, size.x, bounds.min.x, bounds.max.x);
    let y = flip_along(point.y, point.y, size.y, bounds.min.y, bounds.max.y);
    crate::popover::clamp_into(Rect::from_min_size(pos2(x, y), size), bounds)
        .min
        .round_ui()
}

/// Where a run of `length` starts on one axis: at `after`, running
/// forwards, when it fits before `max`; else ending at `before` when that
/// fits after `min`; and when neither fits, on the side with more room.
fn flip_along(after: f32, before: f32, length: f32, min: f32, max: f32) -> f32 {
    let room_after = max - after;
    let room_before = before - min;
    if length <= room_after || (length > room_before && room_after >= room_before) {
        after
    } else {
        before - length
    }
}

/// Where a submenu of `size` opens beside the `row` of the menu at
/// `menu`: past the menu's end, overlapping it by its padding `edge` so
/// its first row lines up with `row`; before the menu's start when there
/// is no room after it (or more room before it when neither side has
/// enough); and lifted to end at the row's bottom when there is no room
/// below. Whatever is left over is slid into the window.
pub(crate) fn place_submenu(menu: Rect, row: Rect, size: Vec2, screen: Rect, edge: f32) -> Pos2 {
    let bounds = screen.shrink(SUBMENU_MARGIN);
    let x = flip_along(
        menu.right() - edge,
        menu.left() + edge,
        size.x,
        bounds.min.x,
        bounds.max.x,
    );
    let y = flip_along(
        row.top() - edge,
        row.bottom() + edge,
        size.y,
        bounds.min.y,
        bounds.max.y,
    );
    crate::popover::clamp_into(Rect::from_min_size(pos2(x, y), size), bounds)
        .min
        .round_ui()
}

/// Whether this frame's click came from the pointer rather than from Enter,
/// Space or a screen reader.
fn pointer_clicked(ctx: &egui::Context) -> bool {
    ctx.input(|input| input.pointer.any_click())
}

/// What a menu was opened at.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Anchor {
    /// Below (or beside) a trigger.
    Rect(Rect),
    /// At a point, for a context menu.
    Point(Pos2),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpenedBy {
    Pointer,
    /// From the keyboard, focusing the first row, or the last.
    Keyboard {
        last: bool,
    },
}

/// A row, as the keyboard knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    id: Id,
    /// The letter its label is found by, folded as [`fold_letter`] folds.
    letter: Option<char>,
    /// Whether it opens a submenu (an enabled submenu row).
    submenu: bool,
    /// Whether the keyboard stops on it: an enabled row, or a disabled one
    /// made [focusable](MenuItem::focusable).
    focusable: bool,
}

/// One open menu or submenu, as drawn in the last frame.
#[derive(Clone, Debug)]
struct Level {
    id: Id,
    rows: Vec<Row>,
    rect: Rect,
    /// Whether its rows leave room for an icon or check mark.
    slot: bool,
    /// Whether anything was drawn in it yet, for leading separators.
    drawn: bool,
    /// The width its widest row needs inside the menu's padding.
    widest: f32,
    /// Whether the app drew in its `Ui` itself, whose width the menu
    /// cannot measure: it then grows to fit but never narrows.
    free: bool,
    /// The size its area was last set to for what it holds, so a size
    /// egui does not settle on is not asked for again every frame.
    fitted: Option<Vec2>,
}

impl Default for Level {
    fn default() -> Self {
        Self {
            id: Id::NULL,
            rows: Vec::new(),
            rect: Rect::NOTHING,
            slot: false,
            drawn: false,
            widest: 0.0,
            free: false,
            fitted: None,
        }
    }
}

fn protect_submenu(origin: Pos2, at: Pos2, child: Rect, elapsed: f64, dx: f32) -> bool {
    elapsed < 0.3
        && (dx == 0.0 || dx.signum() == (child.center().x - origin.x).signum())
        && submenu_corridor(origin, at, child)
}

fn submenu_corridor(origin: Pos2, at: Pos2, child: Rect) -> bool {
    if !child.is_positive() {
        return false;
    }
    let edge = if child.center().x > origin.x {
        child.left()
    } else {
        child.right()
    };
    let distance = edge - origin.x;
    if distance.abs() < 1.0 {
        return false;
    }
    let progress = (at.x - origin.x) / distance;
    if !(0.0 < progress && progress <= 1.0) {
        return false;
    }
    let top = origin.y + (child.top() - 4.0 - origin.y) * progress;
    let bottom = origin.y + (child.bottom() + 4.0 - origin.y) * progress;
    (top..=bottom).contains(&at.y)
}

#[derive(Clone, Copy, Debug)]
struct PointerOrigin {
    at: Pos2,
    since: Option<f64>,
}

/// A menu's state between frames.
#[derive(Clone, Debug, Default)]
struct State {
    open: bool,
    seen: bool,
    anchor: Option<Anchor>,
    opener: Option<Id>,
    /// The submenu rows open now, one for each level that has one open.
    path: Vec<Id>,
    /// A level whose first row (or last, when `true`) takes the focus when
    /// it is next drawn.
    focus_edge: Option<(usize, bool)>,
    /// Whether the keyboard drives it, until the pointer moves.
    keyboard: bool,
    /// The row the pointer left for no other row: it keeps the focus, so
    /// a screen reader stays on it, but not the highlight.
    unlit: Option<Id>,
    /// The row the keyboard moved to, which scrolls into view when next
    /// drawn.
    reveal: Option<Id>,
    /// Last position on each open parent and the first protected crossing time.
    pointer_origins: Vec<Option<PointerOrigin>>,
    levels: Vec<Level>,
    pass: u64,
    /// The pass it opened in, whose press opened it rather than closed it.
    opened_pass: u64,
}

/// What a menu's frame builds as its rows are added.
struct Build {
    state: State,
    levels: Vec<Level>,
    config: Menu,
    style: ResolvedStyle,
    close: bool,
    focus_opener: bool,
}

fn load(ctx: &egui::Context, id: Id) -> State {
    ctx.data(|data| data.get_temp::<State>(id))
        .unwrap_or_default()
}

fn store(ctx: &egui::Context, id: Id, state: State) {
    ctx.data_mut(|data| data.insert_temp(id, state));
}

fn active_id() -> Id {
    Id::NULL.with("fastframe-ui-active-menu")
}

fn open(
    ctx: &egui::Context,
    id: Id,
    state: &mut State,
    opener: Option<Id>,
    anchor: Anchor,
    by: OpenedBy,
) {
    // One menu at a time.
    if let Some(other) = ctx.data(|data| data.get_temp::<Id>(active_id()))
        && other != id
    {
        let mut other_state = load(ctx, other);
        close(ctx, other, &mut other_state);
        store(ctx, other, other_state);
    }
    state.open = true;
    state.anchor = Some(anchor);
    state.opener = opener;
    state.opened_pass = ctx.cumulative_pass_nr();
    state.path.clear();
    state.pointer_origins.clear();
    state.levels.clear();
    state.focus_edge = match by {
        OpenedBy::Pointer => None,
        OpenedBy::Keyboard { last } => Some((0, last)),
    };
    state.keyboard = by != OpenedBy::Pointer;
    state.unlit = None;
    state.reveal = None;
    ctx.data_mut(|data| data.insert_temp(active_id(), id));
    // egui holds one popup at a time, so this closes any other.
    egui::Popup::open_id(ctx, id);
    ctx.request_repaint();
}

fn close(ctx: &egui::Context, id: Id, state: &mut State) {
    for level in &state.levels {
        forget_overlay(ctx, level.id);
    }
    forget_overlay(ctx, id.with("level"));
    state.open = false;
    state.path.clear();
    state.pointer_origins.clear();
    state.levels.clear();
    state.focus_edge = None;
    egui::Popup::close_id(ctx, id);
    ctx.data_mut(|data| {
        if data.get_temp::<Id>(active_id()) == Some(id) {
            data.remove::<Id>(active_id());
        }
    });
    ctx.request_repaint();
}

/// Draws an open menu and handles what closes it.
fn run<R>(
    config: &Menu,
    ctx: &egui::Context,
    id: Id,
    mut state: State,
    trigger: Option<Rect>,
    add: impl FnOnce(&mut MenuUi<'_>) -> R,
) -> Option<R> {
    if !state.open {
        store(ctx, id, state);
        return None;
    }
    if ctx.plugin_opt::<MenuKeys>().is_none() {
        ctx.add_plugin(MenuKeys);
    }
    // egui forgets a popup not opened again in a pass.
    egui::Popup::open_id(ctx, id);
    ctx.data_mut(|data| data.insert_temp(active_id(), id));
    let pointer_moved = ctx.input(|input| input.pointer.delta() != Vec2::ZERO);
    if pointer_moved {
        state.keyboard = false;
    }
    if !ctx.input(|input| {
        input
            .pointer
            .hover_pos()
            .is_some_and(|at| state.levels.iter().any(|level| level.rect.contains(at)))
    }) {
        state.pointer_origins.clear();
    }
    let screen = ctx.content_rect();
    let anchor = state.anchor.unwrap_or(Anchor::Point(screen.center()));
    let placement = config.placement;
    let mut config = config.clone();
    config.size = config.size.or_else(|| environment::control_size(ctx));
    let widths = clamp_widths(config.min_width, config.max_width, screen);
    (config.min_width, config.max_width) = widths;
    let style = environment::style::<MenuStyleKey>(ctx, config.style, &menu_styles::Standard);
    let mut build = Build {
        state,
        levels: Vec::new(),
        config,
        style,
        close: false,
        focus_opener: false,
    };
    let root = id.with("level");
    let inner = level(
        &mut build,
        ctx,
        0,
        root,
        widths,
        |size| match anchor {
            Anchor::Rect(rect) => {
                let gap = tokens(ctx).shape.metrics.popover_offset;
                place(rect, size, screen, placement, gap).0.min
            }
            Anchor::Point(point) => place_at_point(point, size, screen),
        },
        add,
    );
    let Build {
        mut state,
        levels,
        close: closing,
        focus_opener,
        config,
        ..
    } = build;
    state.levels = levels;
    let drawn = state.levels.len().saturating_sub(1);
    state.path.truncate(drawn);
    state.pass = ctx.cumulative_pass_nr();
    // The press that opened it, such as a secondary click the app read,
    // does not close it.
    let outside = config.close_on_click_outside
        && state.opened_pass != ctx.cumulative_pass_nr()
        && pressed_outside(ctx, root, trigger.as_slice());
    if closing || outside {
        let opener = state.opener;
        close(ctx, id, &mut state);
        if focus_opener && let Some(opener) = opener {
            ctx.memory_mut(|memory| memory.request_focus(opener));
        }
    }
    store(ctx, id, state);
    inner
}

/// A menu's least and greatest width, kept no wider than `screen` less
/// its margins, so it never runs past an edge: its labels end in an
/// ellipsis sooner instead.
fn clamp_widths(min: f32, max: f32, screen: Rect) -> (f32, f32) {
    let widest = (screen.width() - 2.0 * crate::popover::WINDOW_MARGIN).max(0.0);
    let max = max.min(widest);
    (min.min(max), max)
}

/// Shows one level of a menu, the root or a submenu, `widths` (least and
/// greatest) wide, at the position `place` gives for its size.
fn level<R>(
    build: &mut Build,
    ctx: &egui::Context,
    depth: usize,
    id: Id,
    (min_width, max_width): (f32, f32),
    place: impl Fn(Vec2) -> Pos2,
    add: impl FnOnce(&mut MenuUi<'_>) -> R,
) -> Option<R> {
    note_overlay(ctx, id, None);
    let theme = tokens(ctx);
    let measuring = crate::popover::measuring(ctx, id);
    let pos = place(area_size(ctx, id));
    let slot = build
        .state
        .levels
        .get(depth)
        .filter(|level| level.id == id)
        .is_some_and(|level| level.slot);
    build.levels.truncate(depth);
    build.levels.push(Level {
        id,
        ..Level::default()
    });
    let max_height = build
        .config
        .max_height
        .unwrap_or(f32::INFINITY)
        .min(ctx.content_rect().height() - 2.0 * crate::popover::WINDOW_MARGIN);
    let menu = theme.shape.metrics.menu;
    let edge = menu.padding;
    let frame = build
        .style
        .frame(&theme)
        .inner_margin(Margin::same(edge.round() as i8));
    let shown = show_area(ctx, id, pos, UiKind::Menu, Role::Menu, |ui| {
        ui.scope_builder(UiBuilder::new().closable(), |ui| {
            frame
                .show(ui, |ui| {
                    ui.set_min_width((min_width - 2.0 * edge).max(0.0));
                    // After the sizing pass the area lays the menu out in
                    // the size it measured, which is as wide as its widest
                    // row. `set_max_width` sets the width rather than
                    // capping it, so keep it to that measure, or every row
                    // stretches to the max width and the area then
                    // remembers that.
                    let widest = max_width - 2.0 * edge;
                    ui.set_max_width(if ui.is_sizing_pass() {
                        widest
                    } else {
                        widest.min(ui.available_width())
                    });
                    ui.spacing_mut().item_spacing = vec2(0.0, menu.row_gap);
                    let shown = ScrollArea::vertical()
                        .id_salt(id)
                        .max_height((max_height - 2.0 * edge).max(0.0))
                        // egui keeps a scroll area at least 64 points tall
                        // and reports that as the rect it laid out in, so
                        // a menu shorter than that, such as two 28-point
                        // rows, read as laid out taller than it was, and
                        // the first frame it was seen in was laid out
                        // twice to shrink it to the size it already had.
                        .min_scrolled_height(0.0)
                        .auto_shrink([true, true])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, menu.row_gap);
                            let mut menu = MenuUi {
                                ui,
                                build: &mut *build,
                                depth,
                                level: id,
                                max_width,
                                slot,
                                separator: false,
                                labels: Vec::new(),
                            };
                            add(&mut menu)
                        });
                    (shown.inner, shown.content_size, shown.inner_rect)
                })
                .inner
        })
    });
    if shown.inner.response.should_close() {
        build.close = true;
    }
    let mut rect = shown.response.rect;
    if measuring {
        // Measured unseen, at a place found for the size it had before:
        // note where it goes now its size is known, which the next frame
        // draws it at, for `Menu::rect` and a submenu opening beside it.
        // Rounded to pixels as egui rounds an area's position.
        let pos = place(rect.size())
            .round_to_pixels(ctx.pixels_per_point())
            .round_ui();
        rect = Rect::from_min_size(pos, rect.size());
    }
    note_overlay(ctx, id, Some(rect));
    let (inner, content, laid) = shown.inner.inner;
    let previous = build
        .state
        .levels
        .get(depth)
        .filter(|level| level.id == id)
        .and_then(|level| level.fitted);
    if let Some(level) = build.levels.get_mut(depth) {
        level.rect = rect;
        if !measuring {
            let inner_widths = (
                (min_width - 2.0 * edge).max(0.0),
                (max_width - 2.0 * edge).max(0.0),
            );
            let fit = Fit {
                margins: frame.total_margin().sum(),
                laid: laid.size(),
                content,
                widths: inner_widths,
                max_height: (max_height - 2.0 * edge).max(0.0),
            };
            level.fitted = fit_area(ctx, id, &fit, level, previous);
        }
        if level.slot != slot {
            // The rows before the first with an icon were laid out
            // without its column: lay the frame out again.
            ctx.request_discard("fastframe-ui menu rows gained an icon column");
        }
    }
    if let Some((edge_depth, last)) = build.state.focus_edge
        && edge_depth == depth
    {
        let rows = build.levels.get(depth).map_or(&[][..], |level| &level.rows);
        if let Some(index) = step(rows, None, !last) {
            ctx.memory_mut(|memory| memory.request_focus(rows[index].id));
            ctx.request_repaint();
        }
        build.state.focus_edge = None;
    }
    Some(inner)
}

/// What a level of a menu was laid out in and what it holds, inside its
/// padding: [`fit_area`] sizes it from them.
struct Fit {
    /// What the area holds round its rows: the padding and the edge.
    margins: Vec2,
    /// The size its rows were laid out in: the size the area had last
    /// frame, less its padding.
    laid: Vec2,
    /// The size of what it holds, scrolled or not.
    content: Vec2,
    /// Its least and greatest width.
    widths: (f32, f32),
    /// Its greatest height, past which its rows scroll.
    max_height: f32,
}

/// Sizes the level `id`'s area for what it holds this frame, which egui
/// would otherwise lay out in the size the area had last frame: a menu
/// whose rows changed would draw a frame too small, cutting off rows or
/// stretching them, or too large. When the size differs, the area takes
/// the size it needs and egui lays the frame out again (a second pass,
/// only in a frame whose rows changed size). Returns the size asked for,
/// if any: `previous`, the size asked for last frame, is not asked for
/// again, so a size egui does not settle on costs no pass every frame.
fn fit_area(
    ctx: &egui::Context,
    id: Id,
    fit: &Fit,
    level: &Level,
    previous: Option<Vec2>,
) -> Option<Vec2> {
    let (least, greatest) = fit.widths;
    let mut width = level.widest.clamp(least, greatest.max(least));
    if level.free {
        // What the app drew itself fills the width it is given, so only
        // what reaches past it says how wide it needs to be.
        width = width
            .max(fit.laid.x)
            .max(fit.content.x.min(greatest.max(least)));
    }
    let height = fit.content.y.min(fit.max_height);
    let change = vec2(width - fit.laid.x, height - fit.laid.y);
    if change.x.abs() <= 0.5 && change.y.abs() <= 0.5 {
        return None;
    }
    let size = vec2(width, height) + fit.margins;
    if previous.is_some_and(|previous| (previous - size).length() <= 0.5) {
        return previous;
    }
    let layer = egui::LayerId::new(egui::Order::Foreground, id);
    let mut state = egui::AreaState::load(ctx, id)?;
    state.size = Some(size);
    ctx.memory_mut(|memory| memory.areas_mut().set_state(layer, state));
    ctx.request_discard("fastframe-ui menu rows changed size");
    Some(size)
}

/// What a key does in a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nav {
    Next,
    Previous,
    First,
    Last,
    /// Into the focused row's submenu.
    Into,
    /// Out of the submenu the focus is in.
    Out,
    /// Closes the deepest menu.
    Escape,
    /// Jumps to the next row starting with this letter.
    Letter(char),
}

/// What a key leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    /// Nothing changes.
    Nothing,
    /// The row `id` at `depth` takes the focus, and submenus open from
    /// that level close.
    Focus { depth: usize, id: Id },
    /// The submenu of the row `id` at `depth` opens, focusing its first
    /// row.
    Open { depth: usize, id: Id },
    /// The submenu at `depth` closes, and its row in the menu before
    /// takes the focus.
    CloseLevel { depth: usize, focus: Id },
    /// The whole menu closes.
    CloseAll,
}

/// The menu key `key` stands for with `modifiers` held, if any.
fn nav_key(key: Key, modifiers: Modifiers) -> Option<Nav> {
    let plain = !modifiers.any();
    match key {
        Key::ArrowDown if plain => Some(Nav::Next),
        Key::ArrowUp if plain => Some(Nav::Previous),
        Key::Tab if plain => Some(Nav::Next),
        Key::Tab if modifiers.shift_only() => Some(Nav::Previous),
        Key::Home if plain => Some(Nav::First),
        Key::End if plain => Some(Nav::Last),
        Key::ArrowRight if plain => Some(Nav::Into),
        Key::ArrowLeft if plain => Some(Nav::Out),
        Key::Escape if plain => Some(Nav::Escape),
        _ => None,
    }
}

/// Where `nav` leads in `levels` (the open menu, root first), with the
/// focus at row `at` (level, row) or on no row.
fn navigate(levels: &[Level], at: Option<(usize, usize)>, nav: Nav) -> Outcome {
    let Some(deepest) = levels.len().checked_sub(1) else {
        return Outcome::Nothing;
    };
    let depth = at.map_or(deepest, |(depth, _)| depth.min(deepest));
    let rows = &levels[depth].rows;
    let index = at.filter(|(d, _)| *d == depth).map(|(_, index)| index);
    let focus = |index: usize| {
        rows.get(index)
            .map_or(Outcome::Nothing, |row| Outcome::Focus { depth, id: row.id })
    };
    // The row before `level` that opened it.
    let opener = |level: usize| {
        levels[level - 1]
            .rows
            .iter()
            .find(|row| row.submenu && levels[level].id == row.id.with("submenu"))
            .map(|row| row.id)
    };
    let close_level = |level: usize| match opener(level) {
        Some(focus) => Outcome::CloseLevel {
            depth: level,
            focus,
        },
        None => Outcome::Nothing,
    };
    if rows.is_empty() && !matches!(nav, Nav::Escape | Nav::Out) {
        return Outcome::Nothing;
    }
    let moved = |to: Option<usize>| to.map_or(Outcome::Nothing, focus);
    match nav {
        Nav::Next => moved(step(rows, index, true)),
        Nav::Previous => moved(step(rows, index, false)),
        Nav::First => moved(step(rows, None, true)),
        Nav::Last => moved(step(rows, None, false)),
        Nav::Into => match index.and_then(|index| rows.get(index)) {
            Some(row) if row.submenu => Outcome::Open { depth, id: row.id },
            _ => Outcome::Nothing,
        },
        Nav::Out if depth > 0 => close_level(depth),
        Nav::Out => Outcome::Nothing,
        Nav::Escape if deepest > 0 => close_level(deepest),
        Nav::Escape => Outcome::CloseAll,
        Nav::Letter(letter) => {
            let letters: Vec<Option<char>> = rows
                .iter()
                .map(|row| row.letter.filter(|_| row.focusable))
                .collect();
            next_with_letter(&letters, index, letter).map_or(Outcome::Nothing, focus)
        }
    }
}

/// The index of the next row of `rows` the keyboard stops on after `from`
/// (forwards) or before it, wrapping; from the start (or the end) when
/// `from` is none. `from` itself when it is the only one. None when no row
/// takes the focus.
fn step(rows: &[Row], from: Option<usize>, forward: bool) -> Option<usize> {
    let count = rows.len();
    (0..count)
        .map(|offset| match (from, forward) {
            (Some(from), true) => (from + 1 + offset) % count,
            (Some(from), false) => (from + 2 * count - 1 - offset) % count,
            (None, true) => offset,
            (None, false) => count - 1 - offset,
        })
        .find(|&index| rows[index].focusable)
}

/// Where the row `id` is in `levels`: its level and index.
fn locate(levels: &[Level], id: Option<Id>) -> Option<(usize, usize)> {
    let id = id?;
    levels.iter().enumerate().find_map(|(depth, level)| {
        level
            .rows
            .iter()
            .position(|row| row.id == id)
            .map(|index| (depth, index))
    })
}

/// The letter a label is found by: its first letter or digit, past any
/// emoji, quote, symbol or direction mark before it (ZapFast).
fn first_letter(label: &str) -> Option<char> {
    label
        .chars()
        .find(|letter| letter.is_alphanumeric())
        .map(fold_letter)
}

/// A letter as type-ahead compares it: in lower case, and an alef with a
/// hamza or madda as the plain alef, the key most layouts type it with.
fn fold_letter(letter: char) -> char {
    match letter {
        '\u{623}' | '\u{625}' | '\u{622}' | '\u{671}' => '\u{627}',
        _ => letter.to_lowercase().next().unwrap_or(letter),
    }
}

/// The index of the next of `letters` after `from` (from the start when
/// none) that is `typed`, wrapping; `from` itself when it is the only one.
/// None when no row starts with it.
fn next_with_letter(letters: &[Option<char>], from: Option<usize>, typed: char) -> Option<usize> {
    if !typed.is_alphanumeric() || letters.is_empty() {
        return None;
    }
    let typed = fold_letter(typed);
    let start = from.map_or(0, |from| from + 1);
    (0..letters.len())
        .map(|step| (start + step) % letters.len())
        .find(|&index| letters[index] == Some(typed))
}

/// Whether `key` types a character: a letter, a digit or a sign, not an
/// arrow, Space, Enter or a function key.
fn types_a_character(key: Key) -> bool {
    !matches!(
        key,
        Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::Space
    ) && key.symbol_or_name().chars().count() == 1
}

/// Reads the open menu's keys before the frame does, so arrows, Escape and
/// typed letters move through the menu and reach nothing behind it.
struct MenuKeys;

impl egui::Plugin for MenuKeys {
    fn debug_name(&self) -> &'static str {
        "fastframe-ui menu keys"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        handle_keys(ctx, &mut input.events);
    }
}

fn handle_keys(ctx: &egui::Context, events: &mut Vec<Event>) {
    let Some(menu) = ctx.data(|data| data.get_temp::<Id>(active_id())) else {
        return;
    };
    let mut state = load(ctx, menu);
    // Only a menu drawn in the last frame is on screen.
    if !state.open
        || !egui::Popup::is_id_open(ctx, menu)
        || state.pass + 1 < ctx.cumulative_pass_nr()
    {
        return;
    }
    let focused = ctx.memory(|memory| memory.focused());
    let mut at = locate(&state.levels, focused);
    if at.is_none() && focused.is_some() && focused != state.opener {
        // The focus is somewhere else, such as a field the menu holds.
        return;
    }
    // A row the pointer left keeps the focus without the highlight. It is
    // still the user's current row, as VoiceOver's item is in a macOS menu
    // whatever the pointer highlights: the arrow keys start from it, and
    // Enter or Space (egui's click on the focused widget) choose it.

    let typed: Vec<char> = events
        .iter()
        .filter_map(|event| match event {
            Event::Text(text) => Some(text.chars().filter(|letter| !letter.is_whitespace())),
            _ => None,
        })
        .flatten()
        .collect();
    let mut navs = Vec::new();
    events.retain(|event| match event {
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => {
            if let Some(nav) = nav_key(*key, *modifiers) {
                navs.push(nav);
                false
            } else {
                // The press that typed a letter goes with the letter.
                typed.is_empty()
                    || !types_a_character(*key)
                    || modifiers.ctrl
                    || modifiers.command
                    || modifiers.mac_cmd
                    || modifiers.alt
            }
        }
        Event::Text(text) => text.trim().is_empty(),
        _ => true,
    });
    navs.extend(typed.into_iter().map(Nav::Letter));
    if navs.is_empty() {
        return;
    }

    let mut focus = None;
    let mut closed = false;
    for nav in navs {
        match navigate(&state.levels, at, nav) {
            Outcome::Nothing => {}
            Outcome::Focus { depth, id } => {
                state.path.truncate(depth);
                // The submenus past it close, so the keyboard forgets them.
                state.levels.truncate(depth + 1);
                at = locate(&state.levels, Some(id));
                focus = Some(id);
            }
            Outcome::Open { depth, id } => {
                state.path.truncate(depth);
                state.path.push(id);
                state.focus_edge = Some((depth + 1, false));
            }
            Outcome::CloseLevel { depth, focus: row } => {
                state.path.truncate(depth - 1);
                state.levels.truncate(depth);
                at = locate(&state.levels, Some(row));
                focus = Some(row);
            }
            Outcome::CloseAll => {
                let opener = state.opener;
                close(ctx, menu, &mut state);
                focus = opener;
                closed = true;
                break;
            }
        }
    }
    if !closed {
        state.keyboard = true;
    }
    if let Some(id) = focus {
        ctx.memory_mut(|memory| memory.request_focus(id));
        state.reveal = Some(id);
        state.unlit = None;
    }
    store(ctx, menu, state);
    ctx.request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Menu rows draw in the look's body style, family and weight included,
    /// not in egui's proportional face at the body size.
    #[test]
    fn menu_labels_use_the_looks_body_font() {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        let regular = fonts.families[&egui::FontFamily::Proportional].clone();
        let medium = egui::FontFamily::Name(crate::Weight::Medium.name().into());
        fonts.families.insert(medium.clone(), regular);
        ctx.set_fonts(fonts);
        for _ in 0..2 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
            output.textures_delta.clear();
        }
        let mut tokens = (*tokens(&ctx)).clone();
        tokens.shape.type_scale.body.weight = crate::Weight::Medium;
        let size = tokens.shape.type_scale.body.size;
        assert_eq!(label_font(&tokens, &ctx), FontId::new(size, medium));
    }

    /// A menu replaces its frame's inner margin with the look's padding,
    /// so no built-in style sets one that would read as if it counted.
    #[test]
    fn menu_styles_leave_the_padding_to_the_look() {
        let theme = Tokens::light();
        let styles: [&dyn MenuStyle; 4] = [
            &menu_styles::Standard,
            &crate::fastframe_styles::Menu,
            &crate::signal_styles::Menu,
            &crate::studio_styles::Menu,
        ];
        for style in styles {
            assert_eq!(style.frame(&theme).inner_margin, Margin::ZERO);
        }
    }

    fn row(name: &str, submenu: bool) -> Row {
        Row {
            id: Id::NULL.with(name),
            letter: first_letter(name),
            submenu,
            focusable: true,
        }
    }

    fn disabled_row(name: &str) -> Row {
        Row {
            focusable: false,
            ..row(name, false)
        }
    }

    fn level(id: Id, rows: Vec<Row>) -> Level {
        Level {
            id,
            rows,
            ..Level::default()
        }
    }

    fn rows() -> Vec<Level> {
        vec![level(
            Id::NULL.with("root"),
            vec![
                row("Copy", false),
                row("Cut", false),
                row("Paste", false),
                row("Share", true),
            ],
        )]
    }

    #[test]
    fn the_arrows_wrap_around_the_rows() {
        let levels = rows();
        let id = |name: &str| Id::NULL.with(name);
        assert_eq!(
            navigate(&levels, None, Nav::Next),
            Outcome::Focus {
                depth: 0,
                id: id("Copy")
            }
        );
        assert_eq!(
            navigate(&levels, None, Nav::Previous),
            Outcome::Focus {
                depth: 0,
                id: id("Share")
            }
        );
        assert_eq!(
            navigate(&levels, Some((0, 3)), Nav::Next),
            Outcome::Focus {
                depth: 0,
                id: id("Copy")
            }
        );
        assert_eq!(
            navigate(&levels, Some((0, 0)), Nav::Previous),
            Outcome::Focus {
                depth: 0,
                id: id("Share")
            }
        );
        assert_eq!(
            navigate(&levels, Some((0, 1)), Nav::Last),
            Outcome::Focus {
                depth: 0,
                id: id("Share")
            }
        );
    }

    #[test]
    fn the_keyboard_passes_over_disabled_rows() {
        let levels = vec![level(
            Id::NULL.with("root"),
            vec![
                disabled_row("Undo"),
                row("Copy", false),
                disabled_row("Cut"),
                row("Paste", false),
                disabled_row("Delete"),
            ],
        )];
        let focus = |name: &str| Outcome::Focus {
            depth: 0,
            id: Id::NULL.with(name),
        };
        assert_eq!(navigate(&levels, None, Nav::Next), focus("Copy"));
        assert_eq!(navigate(&levels, None, Nav::Previous), focus("Paste"));
        assert_eq!(navigate(&levels, Some((0, 1)), Nav::Next), focus("Paste"));
        assert_eq!(navigate(&levels, Some((0, 3)), Nav::Next), focus("Copy"));
        assert_eq!(
            navigate(&levels, Some((0, 1)), Nav::Previous),
            focus("Paste")
        );
        assert_eq!(navigate(&levels, Some((0, 3)), Nav::First), focus("Copy"));
        assert_eq!(navigate(&levels, Some((0, 1)), Nav::Last), focus("Paste"));
        // Type-ahead skips Cut for the next enabled row with a "c".
        assert_eq!(
            navigate(&levels, Some((0, 1)), Nav::Letter('c')),
            focus("Copy")
        );
        assert_eq!(
            navigate(&levels, Some((0, 1)), Nav::Letter('d')),
            Outcome::Nothing
        );

        // A menu of disabled rows only has nowhere to go.
        let none = vec![level(Id::NULL.with("root"), vec![disabled_row("Undo")])];
        for nav in [Nav::Next, Nav::Previous, Nav::First, Nav::Last] {
            assert_eq!(navigate(&none, None, nav), Outcome::Nothing, "{nav:?}");
        }
    }

    #[test]
    fn letters_jump_to_the_next_row_with_them() {
        let levels = rows();
        // "c" goes from Copy to Cut, then back to Copy.
        assert_eq!(
            navigate(&levels, Some((0, 0)), Nav::Letter('c')),
            Outcome::Focus {
                depth: 0,
                id: Id::NULL.with("Cut")
            }
        );
        assert_eq!(
            navigate(&levels, Some((0, 1)), Nav::Letter('C')),
            Outcome::Focus {
                depth: 0,
                id: Id::NULL.with("Copy")
            }
        );
        assert_eq!(
            navigate(&levels, Some((0, 0)), Nav::Letter('z')),
            Outcome::Nothing
        );
    }

    #[test]
    fn type_ahead_skips_symbols_and_folds_alef() {
        assert_eq!(first_letter("\u{1F600} \"Quote\""), Some('q'));
        assert_eq!(first_letter("\u{623}\u{644}\u{641}"), Some('\u{627}'));
        let letters = [Some('\u{627}'), Some('b')];
        assert_eq!(next_with_letter(&letters, None, '\u{625}'), Some(0));
        assert_eq!(next_with_letter(&letters, Some(0), '\u{627}'), Some(0));
        assert_eq!(next_with_letter(&letters, None, '-'), None);
    }

    #[test]
    fn right_opens_a_submenu_and_left_or_escape_closes_it() {
        let share = Id::NULL.with("Share");
        let mut levels = rows();
        assert_eq!(
            navigate(&levels, Some((0, 3)), Nav::Into),
            Outcome::Open {
                depth: 0,
                id: share
            }
        );
        assert_eq!(navigate(&levels, Some((0, 0)), Nav::Into), Outcome::Nothing);
        levels.push(level(share.with("submenu"), vec![row("Email", false)]));
        let back = Outcome::CloseLevel {
            depth: 1,
            focus: share,
        };
        assert_eq!(navigate(&levels, Some((1, 0)), Nav::Out), back);
        assert_eq!(navigate(&levels, Some((1, 0)), Nav::Escape), back);
        // Escape closes the deepest menu even with the focus in the root.
        assert_eq!(navigate(&levels, Some((0, 0)), Nav::Escape), back);
        levels.pop();
        assert_eq!(
            navigate(&levels, Some((0, 0)), Nav::Escape),
            Outcome::CloseAll
        );
        assert_eq!(navigate(&levels, Some((0, 0)), Nav::Out), Outcome::Nothing);
    }

    #[test]
    fn menu_keys_are_plain_presses() {
        assert_eq!(nav_key(Key::ArrowDown, Modifiers::NONE), Some(Nav::Next));
        assert_eq!(nav_key(Key::Tab, Modifiers::SHIFT), Some(Nav::Previous));
        assert_eq!(nav_key(Key::ArrowDown, Modifiers::COMMAND), None);
        assert_eq!(nav_key(Key::Enter, Modifiers::NONE), None);
        assert!(types_a_character(Key::A));
        assert!(!types_a_character(Key::ArrowLeft));
        assert!(!types_a_character(Key::Space));
    }

    #[test]
    fn a_submenu_opens_past_the_menu_and_flips_without_room() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let menu = Rect::from_min_size(pos2(100.0, 100.0), vec2(200.0, 300.0));
        let row = Rect::from_min_size(pos2(104.0, 160.0), vec2(192.0, 26.0));
        let size = vec2(150.0, 100.0);
        assert_eq!(
            place_submenu(menu, row, size, screen, 4.0),
            pos2(296.0, 156.0)
        );
        let right = menu.translate(vec2(500.0, 0.0));
        assert_eq!(place_submenu(right, row, size, screen, 4.0).x, 454.0);
        let low = Rect::from_min_size(pos2(104.0, 560.0), vec2(192.0, 26.0));
        assert_eq!(place_submenu(menu, low, size, screen, 4.0).y, 490.0);
    }

    #[test]
    fn a_submenu_without_room_on_either_side_takes_the_roomier_one() {
        // 140 points free after the menu and 100 before it: neither fits
        // 150, so it opens after, slid back into the window, rather than
        // flipping to the narrower side.
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 600.0));
        let menu = Rect::from_min_size(pos2(100.0, 100.0), vec2(160.0, 300.0));
        let row = Rect::from_min_size(pos2(104.0, 160.0), vec2(152.0, 26.0));
        let size = vec2(150.0, 100.0);
        assert_eq!(place_submenu(menu, row, size, screen, 4.0).x, 246.0);
        // A tall submenu low down with more room above lifts; one with
        // more room below stays, slid up only as far as it must.
        let tall = vec2(150.0, 400.0);
        let low = Rect::from_min_size(pos2(104.0, 400.0), vec2(152.0, 26.0));
        assert_eq!(place_submenu(menu, low, tall, screen, 4.0).y, 30.0);
        let high = Rect::from_min_size(pos2(104.0, 150.0), vec2(152.0, 26.0));
        assert_eq!(place_submenu(menu, high, tall, screen, 4.0).y, 146.0);
    }

    #[test]
    fn a_context_menu_flips_away_from_the_edges_it_has_no_room_at() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let size = vec2(150.0, 200.0);
        // Room after and below: the point is its top left corner.
        assert_eq!(
            place_at_point(pos2(100.0, 100.0), size, screen),
            pos2(100.0, 100.0)
        );
        // Near the right edge it opens before the point, near the bottom
        // above it, so the pointer stays at a corner, outside the rows.
        assert_eq!(
            place_at_point(pos2(780.0, 100.0), size, screen),
            pos2(630.0, 100.0)
        );
        assert_eq!(
            place_at_point(pos2(100.0, 580.0), size, screen),
            pos2(100.0, 380.0)
        );
        assert_eq!(
            place_at_point(pos2(780.0, 580.0), size, screen),
            pos2(630.0, 380.0)
        );
        // Too tall for either side, it slides into the window.
        let tall = vec2(150.0, 500.0);
        let at = place_at_point(pos2(100.0, 300.0), tall, screen);
        assert!(
            screen
                .shrink(crate::popover::WINDOW_MARGIN)
                .contains_rect(Rect::from_min_size(at, tall)),
            "{at:?}"
        );
    }

    /// ZapFast draws its menu icons dimmer than their labels: the icon
    /// takes its own colour, the label and check mark theirs.
    #[test]
    fn a_rows_icon_takes_its_own_colour() {
        let ctx = egui::Context::default();
        let colors = MenuItemColors {
            icon: Color32::from_rgb(1, 2, 3),
            ..MenuItemColors::new(Color32::from_rgb(200, 100, 50), Color32::from_rgb(9, 9, 9))
        };
        let texture = egui::load::SizedTexture::new(egui::TextureId::Managed(0), vec2(16.0, 16.0));
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = ui.painter().clone();
            let label = ui.fonts_mut(|fonts| {
                fonts.layout_no_wrap("Open".to_owned(), FontId::default(), Color32::WHITE)
            });
            let item = MenuItemConfiguration {
                rect: Rect::from_min_size(pos2(10.0, 10.0), vec2(200.0, 28.0)),
                role: ButtonRole::Normal,
                state: ControlState::default(),
                highlighted: false,
                open: false,
                size: Size::Medium,
                corner_radius: 4.0,
                custom: false,
                painter: &painter,
                behind: painter.add(Shape::Noop),
                content: Some(RowContent {
                    label,
                    leading: Some(Leading::Icon(Image::from_texture(texture))),
                    left_check: false,
                    slot: true,
                    hint: None,
                    trailing: Trailing::Nothing,
                    right_check: true,
                    keycap: false,
                }),
            };
            item.paint_content(ui, colors);
        });
        output.textures_delta.clear();
        let mut stack: Vec<Shape> = output
            .shapes
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect();
        let (mut icon, mut label, mut check) = (Vec::new(), Vec::new(), Vec::new());
        while let Some(shape) = stack.pop() {
            match shape {
                Shape::Vec(shapes) => stack.extend(shapes),
                Shape::Rect(rect) if rect.brush.is_some() => icon.push(rect.fill),
                Shape::Text(text) => label.push(text.override_text_color),
                Shape::Path(path) => check.push(path.stroke.color),
                _ => {}
            }
        }
        assert_eq!(icon, [colors.icon]);
        assert_eq!(label, [Some(colors.label)]);
        assert_eq!(check, [egui::epaint::ColorMode::Solid(colors.label)]);
    }

    #[test]
    fn a_highlighted_row_takes_the_accent() {
        let theme = Tokens::light();
        assert_eq!(
            row_look(&theme, false, true, false),
            (Color32::TRANSPARENT, theme.foreground)
        );
        assert_eq!(
            row_look(&theme, true, true, false),
            (theme.accent, theme.accent_foreground)
        );
        assert_eq!(
            row_look(&theme, true, false, false).1,
            theme.muted_foreground
        );
        assert_eq!(
            row_look(&theme, false, true, true).1,
            theme.danger.background
        );
    }

    // Whole-menu behaviour, frame by frame.

    struct Harness {
        ctx: egui::Context,
        trigger: Rect,
        trigger_id: Id,
        rows: Vec<(String, Rect, Id)>,
        chosen: Vec<String>,
        open: bool,
        escape_seen: bool,
        close_on_click_outside: bool,
        /// What the trigger tells screen readers, with them on: whether
        /// its menu is open, and that it has one.
        spoken: Option<(Option<bool>, Option<egui::accesskit::HasPopup>)>,
    }

    impl Harness {
        fn new() -> Self {
            Self {
                ctx: egui::Context::default(),
                trigger: Rect::NOTHING,
                trigger_id: Id::NULL,
                rows: Vec::new(),
                chosen: Vec::new(),
                open: false,
                escape_seen: false,
                close_on_click_outside: true,
                spoken: None,
            }
        }

        fn frame(&mut self, events: Vec<Event>) {
            let input = egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                ..Default::default()
            };
            let ctx = self.ctx.clone();
            let mut trigger = Rect::NOTHING;
            let mut trigger_id = Id::NULL;
            let mut rows = Vec::new();
            let mut chosen = Vec::new();
            let mut open = false;
            let mut escape_seen = false;
            let close_on_click_outside = self.close_on_click_outside;
            let mut output = ctx.run_ui(input, |ui| {
                escape_seen = ui.input(|input| input.key_pressed(Key::Escape));
                let response = ui.add(crate::Button::new("Edit"));
                trigger = response.rect;
                trigger_id = response.id;
                open = Menu::new()
                    .close_on_click_outside(close_on_click_outside)
                    .show(&response, |menu| {
                        for label in ["Copy", "Cut", "Paste"] {
                            let row = menu.item(label);
                            rows.push((label.to_owned(), row.rect, row.id));
                            if row.clicked() {
                                chosen.push(label.to_owned());
                            }
                        }
                        let row = menu.add(MenuItem::new("Delete").disabled(true));
                        rows.push(("Delete".to_owned(), row.rect, row.id));
                        if row.clicked() {
                            chosen.push("Delete".to_owned());
                        }
                    })
                    .is_some();
            });
            output.textures_delta.clear();
            self.spoken = output.platform_output.accesskit_update.map(|update| {
                update
                    .nodes
                    .iter()
                    .find(|(node, _)| *node == trigger_id.accesskit_id())
                    .map_or((None, None), |(_, node)| {
                        (node.is_expanded(), node.has_popup())
                    })
            });
            self.trigger = trigger;
            self.trigger_id = trigger_id;
            self.rows = rows;
            self.chosen.extend(chosen);
            self.open = open;
            self.escape_seen = escape_seen;
        }

        fn key(&mut self, key: Key) {
            self.frame(vec![key_event(key, true), key_event(key, false)]);
        }

        fn click(&mut self, pos: Pos2) {
            self.frame(vec![Event::PointerMoved(pos), pointer(pos, true)]);
            self.frame(vec![pointer(pos, false)]);
        }

        fn focused(&self) -> Option<String> {
            let focused = self.ctx.memory(|memory| memory.focused())?;
            if focused == self.trigger_id {
                return Some("trigger".to_owned());
            }
            self.rows
                .iter()
                .find(|(_, _, id)| *id == focused)
                .map(|(label, _, _)| label.clone())
        }
    }

    fn key_event(key: Key, pressed: bool) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    fn pointer(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn a_click_on_the_trigger_opens_and_closes_the_menu() {
        let mut harness = Harness::new();
        harness.frame(Vec::new());
        assert!(!harness.open);
        harness.click(harness.trigger.center());
        assert!(harness.open);
        harness.frame(Vec::new());
        harness.click(harness.trigger.center());
        assert!(!harness.open);
    }

    /// With a screen reader on, the trigger says it has a menu and
    /// whether it is open; with none, it says nothing.
    #[test]
    fn the_trigger_tells_screen_readers_whether_its_menu_is_open() {
        let mut harness = Harness::new();
        harness.frame(Vec::new());
        assert_eq!(harness.spoken, None);
        harness.ctx.enable_accesskit();
        harness.frame(Vec::new());
        let menu = Some(egui::accesskit::HasPopup::Menu);
        assert_eq!(harness.spoken, Some((Some(false), menu)));
        harness.click(harness.trigger.center());
        assert!(harness.open);
        harness.frame(Vec::new());
        assert_eq!(harness.spoken, Some((Some(true), menu)));
    }

    #[test]
    fn clicking_a_row_chooses_it_and_closes_the_menu() {
        let mut harness = Harness::new();
        harness.frame(Vec::new());
        harness.click(harness.trigger.center());
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        let cut = harness.rows[1].1.center();
        harness.click(cut);
        assert_eq!(harness.chosen, vec!["Cut".to_owned()]);
        harness.frame(Vec::new());
        assert!(!harness.open);
    }

    #[test]
    fn a_disabled_row_swallows_its_click() {
        let mut harness = Harness::new();
        harness.frame(Vec::new());
        harness.click(harness.trigger.center());
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        let delete = harness.rows[3].1.center();
        harness.click(delete);
        assert!(harness.chosen.is_empty());
        assert!(harness.open);
    }

    #[test]
    fn a_click_outside_closes_the_menu() {
        let mut harness = Harness::new();
        harness.frame(Vec::new());
        harness.click(harness.trigger.center());
        harness.frame(Vec::new());
        harness.click(pos2(700.0, 500.0));
        assert!(!harness.open);
    }

    #[test]
    fn a_menu_told_to_stay_open_ignores_clicks_outside_until_told_otherwise() {
        let mut harness = Harness::new();
        harness.close_on_click_outside = false;
        harness.frame(Vec::new());
        harness.click(harness.trigger.center());
        harness.frame(Vec::new());
        assert!(harness.open);
        harness.click(pos2(700.0, 500.0));
        assert!(harness.open);
        let menu = harness.trigger_id.with("fastframe-menu");
        assert!(egui::Popup::is_id_open(&harness.ctx, menu));
        // A row still closes it.
        let copy = harness.rows[0].1.center();
        harness.click(copy);
        assert_eq!(harness.chosen, vec!["Copy".to_owned()]);
        harness.frame(Vec::new());
        assert!(!harness.open);

        // Once the app no longer holds it open, a click outside closes it.
        harness.click(harness.trigger.center());
        harness.frame(Vec::new());
        harness.click(pos2(700.0, 500.0));
        assert!(harness.open);
        harness.close_on_click_outside = true;
        harness.click(pos2(700.0, 500.0));
        assert!(!harness.open);
        assert!(!egui::Popup::is_id_open(&harness.ctx, menu));
    }

    #[test]
    fn escape_closes_a_menu_told_to_stay_open() {
        let mut harness = Harness::new();
        harness.close_on_click_outside = false;
        harness.frame(Vec::new());
        harness.click(harness.trigger.center());
        harness.frame(Vec::new());
        assert!(harness.open);
        harness.key(Key::Escape);
        assert!(!harness.escape_seen);
        harness.frame(Vec::new());
        assert!(!harness.open);
    }

    #[test]
    fn the_keyboard_walks_the_menu_and_returns_focus_to_the_trigger() {
        let mut harness = Harness::new();
        harness.frame(Vec::new());
        harness
            .ctx
            .memory_mut(|memory| memory.request_focus(harness.trigger_id));
        harness.frame(Vec::new());
        harness.key(Key::Enter);
        assert!(harness.open);
        harness.frame(Vec::new());
        assert_eq!(harness.focused().as_deref(), Some("Copy"));
        harness.key(Key::ArrowDown);
        assert_eq!(harness.focused().as_deref(), Some("Cut"));
        // The keyboard passes over the disabled Delete row.
        harness.key(Key::End);
        assert_eq!(harness.focused().as_deref(), Some("Paste"));
        harness.key(Key::ArrowDown);
        assert_eq!(harness.focused().as_deref(), Some("Copy"));
        harness.key(Key::ArrowUp);
        assert_eq!(harness.focused().as_deref(), Some("Paste"));
        harness.frame(vec![Event::Text("d".to_owned())]);
        assert_eq!(harness.focused().as_deref(), Some("Paste"));
        harness.key(Key::Home);
        assert_eq!(harness.focused().as_deref(), Some("Copy"));
        harness.frame(vec![Event::Text("p".to_owned())]);
        assert_eq!(harness.focused().as_deref(), Some("Paste"));
        harness.key(Key::Enter);
        assert_eq!(harness.chosen, vec!["Paste".to_owned()]);
        harness.frame(Vec::new());
        assert!(!harness.open);
        assert_eq!(harness.focused().as_deref(), Some("trigger"));
    }

    #[test]
    fn escape_closes_the_menu_and_reaches_nothing_behind_it() {
        let mut harness = Harness::new();
        harness.frame(Vec::new());
        harness
            .ctx
            .memory_mut(|memory| memory.request_focus(harness.trigger_id));
        harness.frame(Vec::new());
        harness.key(Key::ArrowDown);
        assert!(harness.open);
        harness.frame(Vec::new());
        assert_eq!(harness.focused().as_deref(), Some("Copy"));
        harness.key(Key::Escape);
        assert!(!harness.escape_seen);
        harness.frame(Vec::new());
        assert!(!harness.open);
        assert_eq!(harness.focused().as_deref(), Some("trigger"));
    }

    /// A fresh context in `look`, for the tests that run a menu in every
    /// look: a menu sizes itself from its look's rows, so what holds for
    /// one look's rows can fail for another's, as egui's 64-point floor
    /// on a scroll area did only for menus under 64 points tall.
    fn context_in(look: fn() -> crate::Look) -> egui::Context {
        let ctx = egui::Context::default();
        crate::set_look(&ctx, look());
        ctx
    }

    /// The menu metrics of `look`.
    fn menu_metrics(look: fn() -> crate::Look) -> crate::metrics::MenuMetrics {
        look().tokens(false).shape.metrics.menu
    }

    /// The width of the open menu holding `labels` in `look` in each of
    /// `frames` frames after the one that measures it, from its last row.
    fn menu_widths(look: fn() -> crate::Look, labels: &[&str], frames: usize) -> Vec<f32> {
        let ctx = context_in(look);
        let padding = 2.0 * menu_metrics(look).padding;
        (0..=frames)
            .map(|_| {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                    ..Default::default()
                };
                let mut width = 0.0;
                let mut output = ctx.run_ui(input, |ui| {
                    let trigger = ui.add(crate::Button::new("Save"));
                    Menu::new().default_open(true).show(&trigger, |menu| {
                        for label in labels {
                            let row = menu.item(*label);
                            width = row.rect.width() + padding;
                        }
                    });
                });
                output.textures_delta.clear();
                width
            })
            .skip(1)
            .collect()
    }

    #[test]
    fn a_menu_is_as_wide_as_its_widest_row() {
        for (name, look) in crate::geometry_tests::LOOKS {
            // Short rows: the narrowest menu.
            let short = menu_widths(look, &["Copy", "Cut"], 5);
            assert!(
                short.iter().all(|width| (width - MIN_WIDTH).abs() < 0.5),
                "{name}: {short:?}"
            );

            // Wider than the minimum: the rows' own width, frame after
            // frame, never the max width.
            let long = ["Save as new file\u{2026}", "Save as template\u{2026}"];
            let widths = menu_widths(look, &long, 5);
            let measured = widths[0];
            assert!(
                measured > MIN_WIDTH && measured < MAX_WIDTH / 2.0,
                "{name}: {widths:?}"
            );
            assert!(
                widths.iter().all(|width| (width - measured).abs() < 0.5),
                "{name}: {widths:?}"
            );
        }
    }

    /// ZapFast's chat menu, taller than the 400 points egui measures a
    /// floating area in: it shows every row, the last one included, with
    /// nothing to scroll.
    #[test]
    fn a_menu_taller_than_four_hundred_points_shows_every_row() {
        for (name, look) in crate::geometry_tests::LOOKS {
            let ctx = context_in(look);
            let id = Id::NULL.with("tall menu");
            let frame = |open: bool| {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 900.0))),
                    ..Default::default()
                };
                let mut rows = Vec::new();
                let mut rect = None;
                let mut output = ctx.run_ui(input, |ui| {
                    let button = ui.add(crate::Button::new("Chat"));
                    if open {
                        Menu::open_at(ui.ctx(), id, pos2(100.0, 40.0));
                    }
                    Menu::new().id(id).show_context(&button, |menu| {
                        for row in 0..16 {
                            rows.push(menu.item(format!("Row {row}")).rect);
                        }
                    });
                    rect = Menu::rect(ui.ctx(), id);
                });
                output.textures_delta.clear();
                (rect, rows)
            };
            frame(false);
            frame(true);
            for _ in 0..3 {
                let (menu, rows) = frame(false);
                let menu = menu.expect("open");
                let last = *rows.last().expect("rows");
                assert!(menu.height() > 400.0, "{name}: {menu:?}");
                assert!(
                    menu.contains_rect(last),
                    "{name}: {last:?} is cut off by {menu:?}"
                );
                let rows_height = last.bottom() - rows[0].top();
                // The padding and the frame's hairline on either side, and
                // no room held back for scrolling.
                let padding = 2.0 * menu_metrics(look).padding;
                let extra = menu.height() - rows_height - padding;
                assert!(
                    (0.0..=2.5).contains(&extra),
                    "{name}: {menu:?} holds rows {rows_height} tall"
                );
            }
        }
    }

    #[test]
    fn a_context_menu_opens_on_a_secondary_click_and_from_the_keyboard() {
        use std::cell::Cell;
        let ctx = egui::Context::default();
        let open = Cell::new(false);
        let area = Cell::new(Rect::NOTHING);
        let area_id = Cell::new(Id::NULL);
        let run = |events: Vec<Event>| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let response = ui.add(crate::Button::new("Row"));
                area.set(response.rect);
                area_id.set(response.id);
                open.set(
                    Menu::new()
                        .show_context(&response, |menu| {
                            menu.item("Rename");
                        })
                        .is_some(),
                );
            });
            output.textures_delta.clear();
        };
        run(Vec::new());
        let at = area.get().center();
        let secondary = |pressed| Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        run(vec![Event::PointerMoved(at), secondary(true)]);
        run(vec![secondary(false)]);
        assert!(open.get());
        run(vec![key_event(Key::Escape, true)]);
        assert!(!open.get());

        ctx.memory_mut(|memory| memory.request_focus(area_id.get()));
        run(Vec::new());
        run(vec![Event::Key {
            key: Key::F10,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::SHIFT,
        }]);
        assert!(open.get());
    }

    // Menus are egui popups, opened from code too.

    #[test]
    fn an_open_menu_is_an_egui_popup_that_others_close() {
        let mut harness = Harness::new();
        harness.frame(Vec::new());
        let id = harness.trigger_id.with("fastframe-menu");
        assert!(!egui::Popup::is_any_open(&harness.ctx));
        harness.click(harness.trigger.center());
        assert!(harness.open);
        harness.frame(Vec::new());
        assert!(egui::Popup::is_id_open(&harness.ctx, id));

        egui::Popup::close_id(&harness.ctx, id);
        harness.frame(Vec::new());
        assert!(!harness.open);

        harness.click(harness.trigger.center());
        assert!(harness.open);
        // Another popup opening takes egui's one place.
        egui::Popup::open_id(&harness.ctx, Id::NULL.with("another popup"));
        harness.frame(Vec::new());
        assert!(!harness.open);

        // And the menu stays closed once that one is gone.
        egui::Popup::close_all(&harness.ctx);
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        assert!(!harness.open);
        assert!(!egui::Popup::is_any_open(&harness.ctx));
    }

    #[test]
    fn egui_opens_a_menu_by_its_popup_id() {
        let mut harness = Harness::new();
        harness.frame(Vec::new());
        egui::Popup::open_id(&harness.ctx, harness.trigger_id.with("fastframe-menu"));
        harness.frame(Vec::new());
        assert!(harness.open);
        // Below its trigger, with no row focused.
        harness.frame(Vec::new());
        assert!(harness.rows[0].1.top() > harness.trigger.bottom());
        assert_eq!(harness.focused(), None);
    }

    /// A frame of a row's context menu that the app opens itself: on a
    /// secondary press anywhere over the row, or on Shift+Z while the
    /// row's button has the focus, not only from the button's own clicks.
    struct RowFrame {
        button: Rect,
        button_id: Id,
        items: Vec<(Rect, Id)>,
        open: bool,
    }

    const ROW: Rect = Rect {
        min: pos2(0.0, 100.0),
        max: pos2(400.0, 130.0),
    };

    fn row_menu() -> Id {
        Id::NULL.with("row menu")
    }

    fn row_frame(ctx: &egui::Context, events: Vec<Event>) -> RowFrame {
        let input = egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            ..Default::default()
        };
        let mut frame = RowFrame {
            button: Rect::NOTHING,
            button_id: Id::NULL,
            items: Vec::new(),
            open: false,
        };
        let mut output = ctx.run_ui(input, |ui| {
            let place = Rect::from_min_size(ROW.min, vec2(80.0, ROW.height()));
            let button = ui.put(place, crate::Button::new("Row"));
            let pressed = ui.input(|input| {
                input
                    .pointer
                    .button_pressed(egui::PointerButton::Secondary)
                    .then(|| input.pointer.interact_pos())
                    .flatten()
            });
            if let Some(at) = pressed.filter(|at| ROW.contains(*at)) {
                Menu::open_at(ui.ctx(), row_menu(), at);
            }
            if button.has_focus()
                && ui.input_mut(|input| input.consume_key(Modifiers::SHIFT, Key::Z))
            {
                Menu::open_from_keyboard_at(ui.ctx(), row_menu(), button.rect.left_bottom());
            }
            frame.button = button.rect;
            frame.button_id = button.id;
            frame.open = Menu::new()
                .id(row_menu())
                .show_context(&button, |menu| {
                    for label in ["Rename", "Delete"] {
                        let item = menu.item(label);
                        frame.items.push((item.rect, item.id));
                    }
                })
                .is_some();
        });
        output.textures_delta.clear();
        frame
    }

    fn secondary(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn the_app_opens_a_context_menu_at_a_point_over_the_row() {
        let ctx = egui::Context::default();
        row_frame(&ctx, Vec::new());
        // Past the button the menu is shown on, still on the row.
        let at = pos2(300.0, 115.0);
        let frame = row_frame(&ctx, vec![Event::PointerMoved(at), secondary(at, true)]);
        assert!(frame.open, "the press that opened it closed it");
        assert!(egui::Popup::is_id_open(&ctx, row_menu()));
        let frame = row_frame(&ctx, vec![secondary(at, false)]);
        assert!(frame.open);
        let frame = row_frame(&ctx, Vec::new());
        let first = frame.items[0].0;
        assert!(
            first.left() > at.x && first.left() < at.x + 20.0,
            "{first:?} opened away from {at:?}"
        );
        assert!(first.top() > at.y && first.top() < at.y + 20.0, "{first:?}");
        assert_eq!(ctx.memory(|memory| memory.focused()), None);

        // A press outside closes it as before.
        let away = pos2(700.0, 500.0);
        row_frame(&ctx, vec![Event::PointerMoved(away), pointer(away, true)]);
        let frame = row_frame(&ctx, vec![pointer(away, false)]);
        assert!(!frame.open);
        assert!(!egui::Popup::is_any_open(&ctx));
    }

    #[test]
    fn a_menu_the_app_opens_from_the_keyboard_focuses_its_first_row() {
        let ctx = egui::Context::default();
        let frame = row_frame(&ctx, Vec::new());
        ctx.memory_mut(|memory| memory.request_focus(frame.button_id));
        row_frame(&ctx, Vec::new());
        let shift_z = Event::Key {
            key: Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::SHIFT,
        };
        let frame = row_frame(&ctx, vec![shift_z]);
        assert!(frame.open);
        let frame = row_frame(&ctx, Vec::new());
        assert!(frame.items[0].0.top() >= frame.button.bottom());
        assert_eq!(
            ctx.memory(|memory| memory.focused()),
            Some(frame.items[0].1)
        );
        row_frame(&ctx, vec![key_event(Key::ArrowDown, true)]);
        assert_eq!(
            ctx.memory(|memory| memory.focused()),
            Some(frame.items[1].1)
        );
        // Escape gives the focus back to the button it was shown on.
        row_frame(&ctx, vec![key_event(Key::Escape, true)]);
        let frame = row_frame(&ctx, Vec::new());
        assert!(!frame.open);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(frame.button_id));
    }

    #[test]
    fn a_trigger_opens_only_on_plain_arrows() {
        let mut harness = Harness::new();
        harness.frame(Vec::new());
        harness
            .ctx
            .memory_mut(|memory| memory.request_focus(harness.trigger_id));
        harness.frame(Vec::new());
        for modifiers in [Modifiers::SHIFT, Modifiers::ALT] {
            harness.frame(vec![Event::Key {
                key: Key::ArrowDown,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }]);
            assert!(!harness.open, "{modifiers:?}");
        }
        harness.key(Key::ArrowDown);
        assert!(harness.open);
    }

    #[test]
    fn a_context_menu_opens_on_shift_f10_alone() {
        let ctx = egui::Context::default();
        let frame = row_frame(&ctx, Vec::new());
        ctx.memory_mut(|memory| memory.request_focus(frame.button_id));
        row_frame(&ctx, Vec::new());
        let f10 = |modifiers| Event::Key {
            key: Key::F10,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let frame = row_frame(&ctx, vec![f10(Modifiers::SHIFT | Modifiers::ALT)]);
        assert!(!frame.open);
        let frame = row_frame(&ctx, vec![f10(Modifiers::SHIFT)]);
        assert!(frame.open);
    }

    /// One frame of a menu the app opens from the keyboard (on Shift+Z,
    /// read by the app), whose rows are `(label, disabled, focusable)`;
    /// returns each row's id and the accesskit nodes drawn.
    fn keyboard_menu_frame(
        ctx: &egui::Context,
        events: Vec<Event>,
        rows: &[(&str, bool, bool)],
    ) -> (Vec<Id>, Vec<(accesskit::NodeId, accesskit::Node)>) {
        let input = egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            ..Default::default()
        };
        let menu_id = Id::NULL.with("keyboard menu");
        let mut ids = Vec::new();
        let mut output = ctx.run_ui(input, |ui| {
            let button = ui.add(crate::Button::new("Message"));
            if ui.input_mut(|input| input.consume_key(Modifiers::SHIFT, Key::Z)) {
                Menu::open_from_keyboard_at(ui.ctx(), menu_id, button.rect.left_bottom());
            }
            Menu::new().id(menu_id).show_context(&button, |menu| {
                for (label, disabled, focusable) in rows {
                    let item = MenuItem::new(*label)
                        .disabled(*disabled)
                        .focusable(*focusable);
                    ids.push(menu.add(item).id);
                }
            });
        });
        output.textures_delta.clear();
        let nodes = output
            .platform_output
            .accesskit_update
            .map(|update| update.nodes)
            .unwrap_or_default();
        (ids, nodes)
    }

    fn shift_z() -> Event {
        Event::Key {
            key: Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::SHIFT,
        }
    }

    #[test]
    fn opening_from_the_keyboard_focuses_the_first_enabled_row() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let rows = [("Undo", true, false), ("Copy", false, false)];
        keyboard_menu_frame(&ctx, Vec::new(), &rows);
        keyboard_menu_frame(&ctx, vec![shift_z()], &rows);
        let (ids, nodes) = keyboard_menu_frame(&ctx, Vec::new(), &rows);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(ids[1]));

        // The disabled row still shows, and a screen reader finds it as
        // disabled.
        let undo = nodes
            .iter()
            .find(|(node, _)| *node == ids[0].accesskit_id())
            .map(|(_, node)| node)
            .expect("the disabled row has a node");
        assert_eq!(undo.role(), accesskit::Role::MenuItem);
        assert_eq!(undo.label(), Some("Undo"));
        assert!(undo.is_disabled());

        // The arrows and Tab pass over it both ways.
        keyboard_menu_frame(&ctx, vec![key_event(Key::ArrowUp, true)], &rows);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(ids[1]));
        keyboard_menu_frame(&ctx, vec![key_event(Key::Tab, true)], &rows);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(ids[1]));
    }

    /// ZapFast's menu with one unavailable row: opened from the keyboard,
    /// the row takes the focus so a screen reader says why.
    #[test]
    fn a_focusable_disabled_row_takes_the_focus_but_not_the_click() {
        let ctx = egui::Context::default();
        let rows = [("Call unavailable", true, true), ("Copy", false, false)];
        keyboard_menu_frame(&ctx, Vec::new(), &rows);
        keyboard_menu_frame(&ctx, vec![shift_z()], &rows);
        let (ids, _) = keyboard_menu_frame(&ctx, Vec::new(), &rows);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(ids[0]));
        keyboard_menu_frame(&ctx, vec![key_event(Key::ArrowDown, true)], &rows);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(ids[1]));
        keyboard_menu_frame(&ctx, vec![key_event(Key::ArrowDown, true)], &rows);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(ids[0]));
        // Enter on it chooses nothing and leaves the menu open.
        keyboard_menu_frame(&ctx, vec![key_event(Key::Enter, true)], &rows);
        keyboard_menu_frame(&ctx, Vec::new(), &rows);
        assert!(egui::Popup::is_id_open(
            &ctx,
            Id::NULL.with("keyboard menu")
        ));
    }

    /// A frame of a message menu (Copy, and a Share submenu holding
    /// Email) that the app opens from the keyboard on Shift+Z and moves to
    /// `move_to` when given; returns the rows drawn, by label.
    fn moving_menu_frame(
        ctx: &egui::Context,
        events: Vec<Event>,
        move_to: Option<Pos2>,
    ) -> Vec<(&'static str, Rect, Id)> {
        let input = egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            ..Default::default()
        };
        let menu_id = Id::NULL.with("message menu");
        let mut rows = Vec::new();
        let mut output = ctx.run_ui(input, |ui| {
            let button = ui.add(crate::Button::new("Message"));
            if ui.input_mut(|input| input.consume_key(Modifiers::SHIFT, Key::Z)) {
                Menu::open_from_keyboard_at(ui.ctx(), menu_id, button.rect.left_bottom());
            }
            if let Some(pos) = move_to {
                Menu::move_to(ui.ctx(), menu_id, pos);
            }
            Menu::new().id(menu_id).show_context(&button, |menu| {
                let copy = menu.item("Copy");
                rows.push(("Copy", copy.rect, copy.id));
                menu.submenu("Share", |menu| {
                    let email = menu.item("Email");
                    rows.push(("Email", email.rect, email.id));
                });
            });
        });
        output.textures_delta.clear();
        rows
    }

    fn row_named(rows: &[(&'static str, Rect, Id)], name: &str) -> Option<(Rect, Id)> {
        rows.iter()
            .find(|(label, _, _)| *label == name)
            .map(|(_, rect, id)| (*rect, *id))
    }

    #[test]
    fn moving_an_open_menu_keeps_its_focus_and_submenus() {
        let ctx = egui::Context::default();
        let menu_id = Id::NULL.with("message menu");
        // Closed, moving it does not open it.
        moving_menu_frame(&ctx, Vec::new(), Some(pos2(300.0, 300.0)));
        moving_menu_frame(&ctx, Vec::new(), Some(pos2(300.0, 300.0)));
        assert!(!egui::Popup::is_id_open(&ctx, menu_id));

        moving_menu_frame(&ctx, vec![shift_z()], None);
        moving_menu_frame(&ctx, Vec::new(), None);
        moving_menu_frame(&ctx, vec![key_event(Key::ArrowDown, true)], None);
        moving_menu_frame(&ctx, vec![key_event(Key::ArrowRight, true)], None);
        let rows = moving_menu_frame(&ctx, Vec::new(), None);
        let (email_before, email) = row_named(&rows, "Email").expect("the submenu is open");
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(email));
        let (copy_before, _) = row_named(&rows, "Copy").expect("the menu is open");
        assert!(copy_before.top() < 100.0, "{copy_before:?}");

        // Moved every frame, as ZapFast does, to the same place.
        let to = pos2(300.0, 300.0);
        for _ in 0..3 {
            moving_menu_frame(&ctx, Vec::new(), Some(to));
        }
        let rows = moving_menu_frame(&ctx, Vec::new(), Some(to));
        let (copy, _) = row_named(&rows, "Copy").expect("still open");
        assert!(
            copy.left() > to.x && copy.left() < to.x + 20.0,
            "{copy:?} is not at {to:?}"
        );
        assert!(copy.top() > to.y && copy.top() < to.y + 20.0, "{copy:?}");
        let (email_after, _) = row_named(&rows, "Email").expect("the submenu stays open");
        assert_eq!(
            email_after.min - email_before.min,
            copy.min - copy_before.min,
            "the submenu moves with its menu"
        );
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(email));
        assert!(egui::Popup::is_id_open(&ctx, menu_id));
    }

    #[test]
    fn a_submenu_returns_its_own_rows_response() {
        let ctx = egui::Context::default();
        let id = Id::NULL.with("share menu");
        let frame = |events: Vec<Event>, open: bool| {
            let input = egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                ..Default::default()
            };
            let mut shown = None;
            let mut menu_rect = None;
            let mut output = ctx.run_ui(input, |ui| {
                let button = ui.add(crate::Button::new("Message"));
                if open {
                    Menu::open_from_keyboard_at(ui.ctx(), id, pos2(100.0, 100.0));
                }
                Menu::new().id(id).show_context(&button, |menu| {
                    let share = menu.submenu("Share", |menu| menu.item("Email").rect);
                    shown = Some((share.response.rect, share.response.id, share.inner));
                });
                menu_rect = Menu::rect(ui.ctx(), id);
            });
            output.textures_delta.clear();
            (shown, menu_rect)
        };
        frame(Vec::new(), false);
        frame(Vec::new(), true);
        let (shown, menu) = frame(Vec::new(), false);
        let (row, row_id, submenu) = shown.expect("the menu is open");
        assert!(menu.expect("open").contains_rect(row), "{row:?}");
        assert_eq!(submenu, None, "closed until asked");
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(row_id));

        frame(vec![key_event(Key::ArrowRight, true)], false);
        let (shown, _) = frame(Vec::new(), false);
        let (_, open_id, submenu) = shown.expect("the menu is open");
        assert_eq!(open_id, row_id);
        let email = submenu.expect("the submenu is open");
        assert!(
            email.left() >= row.right() - 8.0,
            "{email:?} beside {row:?}"
        );
    }

    /// The width of a menu `.width(260)` holding a short row, a row too
    /// long for it, a Share submenu of its own 320 points and a Copy
    /// submenu that takes the menu's, each frame once both submenus have
    /// been open, in `look`: (menu, Share, Copy), measured from their rows.
    fn sized_menu_widths(look: fn() -> crate::Look) -> Vec<(f32, f32, f32)> {
        const TOO_LONG: &str = "A row far too long to fit in a menu this narrow, so it ends early";
        let ctx = context_in(look);
        let id = Id::NULL.with("sized menu");
        let padding = 2.0 * menu_metrics(look).padding;
        let frame = |events: Vec<Event>, open: bool| {
            let input = egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 600.0))),
                ..Default::default()
            };
            let mut widths = (0.0, 0.0, 0.0);
            let mut output = ctx.run_ui(input, |ui| {
                let button = ui.add(crate::Button::new("Message"));
                if open {
                    Menu::open_from_keyboard_at(ui.ctx(), id, pos2(100.0, 100.0));
                }
                Menu::new()
                    .id(id)
                    .width(260.0)
                    .show_context(&button, |menu| {
                        menu.item("Cut");
                        widths.0 = menu.item(TOO_LONG).rect.width() + padding;
                        menu.submenu(Submenu::new("Share").width(320.0), |menu| {
                            widths.1 = menu.item("Email").rect.width() + padding;
                        });
                        menu.submenu("Copy", |menu| {
                            widths.2 = menu.item("Link").rect.width() + padding;
                        });
                    });
            });
            output.textures_delta.clear();
            widths
        };
        frame(Vec::new(), false);
        frame(Vec::new(), true);
        frame(Vec::new(), false);
        // Down to Share, open it, back out, down to Copy and open it: the
        // submenus' widths stay in their closures' last frames.
        for key in [Key::ArrowDown, Key::ArrowDown, Key::ArrowRight] {
            frame(vec![key_event(key, true)], false);
        }
        frame(Vec::new(), false);
        frame(Vec::new(), false);
        let share_open = frame(Vec::new(), false);
        for key in [Key::ArrowLeft, Key::ArrowDown, Key::ArrowRight] {
            frame(vec![key_event(key, true)], false);
        }
        frame(Vec::new(), false);
        frame(Vec::new(), false);
        let copy_open = frame(Vec::new(), false);
        vec![share_open, copy_open]
    }

    #[test]
    fn a_menu_and_each_submenu_take_the_width_their_builders_give() {
        for (name, look) in crate::geometry_tests::LOOKS {
            let frames = sized_menu_widths(look);
            let (menu, share, _) = frames[0];
            let (_, _, copy) = frames[1];
            assert!((menu - 260.0).abs() < 0.5, "{name}: {frames:?}");
            assert!((share - 320.0).abs() < 0.5, "{name}: {frames:?}");
            assert!((copy - 260.0).abs() < 0.5, "{name}: {frames:?}");
        }
    }

    /// One frame of TonePush's preset menu: a header, 30 presets in a
    /// section 120 points tall, and Save after it, opened from the
    /// keyboard when `open`. Returns the rows by label, the section's
    /// visible rectangle and the menu's.
    fn scrolled_menu_frame(
        ctx: &egui::Context,
        events: Vec<Event>,
        open: bool,
    ) -> (Vec<(String, Rect, Id)>, Rect, Option<Rect>) {
        let id = Id::NULL.with("preset menu");
        // A quarter of a second a frame, so egui's scroll animation ends.
        let input = egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            time: Some(ctx.input(|input| input.time) + 0.25),
            ..Default::default()
        };
        let mut rows = Vec::new();
        let mut section = Rect::NOTHING;
        let mut menu_rect = None;
        let mut output = ctx.run_ui(input, |ui| {
            let button = ui.add(crate::Button::new("Presets"));
            if open {
                Menu::open_from_keyboard_at(ui.ctx(), id, pos2(100.0, 50.0));
            }
            Menu::new().id(id).show_context(&button, |menu| {
                menu.header("HX Stomp", None);
                menu.scroll_area(120.0, |menu| {
                    for index in 0..30 {
                        let label = if index == 20 {
                            "Zebra lead".to_owned()
                        } else {
                            format!("Preset {index}")
                        };
                        let row = menu.item(label.clone());
                        rows.push((label, row.rect, row.id));
                    }
                    section = menu.ui().clip_rect();
                });
                let save = menu.item("Save");
                rows.push(("Save".to_owned(), save.rect, save.id));
            });
            menu_rect = Menu::rect(ui.ctx(), id);
        });
        output.textures_delta.clear();
        (rows, section, menu_rect)
    }

    #[test]
    fn a_scrolled_section_keeps_the_menu_short_and_the_keyboard_reaches_into_it() {
        let ctx = egui::Context::default();
        let row = |rows: &[(String, Rect, Id)], name: &str| {
            rows.iter()
                .find(|(label, _, _)| label == name)
                .map(|(_, rect, id)| (*rect, *id))
                .unwrap_or_else(|| panic!("no {name}"))
        };
        let focused = || ctx.memory(|memory| memory.focused());
        scrolled_menu_frame(&ctx, Vec::new(), false);
        scrolled_menu_frame(&ctx, Vec::new(), true);
        let (rows, section, menu) = scrolled_menu_frame(&ctx, Vec::new(), false);
        let menu = menu.expect("open");
        assert!((section.height() - 120.0).abs() < 1.0, "{section:?}");
        assert!(menu.height() < 250.0, "{menu:?}");
        let (save, _) = row(&rows, "Save");
        assert!(menu.contains_rect(save), "{save:?} below the section");
        assert_eq!(focused(), Some(row(&rows, "Preset 0").1));

        // Type-ahead lands on a row scrolled out of sight and shows it.
        let (zebra, zebra_id) = row(&rows, "Zebra lead");
        assert!(!section.contains_rect(zebra), "{zebra:?} starts hidden");
        scrolled_menu_frame(&ctx, vec![Event::Text("z".to_owned())], false);
        assert_eq!(focused(), Some(zebra_id));
        let mut shown = false;
        for _ in 0..4 {
            let (rows, section, _) = scrolled_menu_frame(&ctx, Vec::new(), false);
            shown |= section.contains_rect(row(&rows, "Zebra lead").0);
        }
        assert!(shown, "the focused row scrolled into view");

        // Up from Save reaches the section's last row, and shows it too.
        scrolled_menu_frame(&ctx, vec![key_event(Key::End, true)], false);
        assert_eq!(focused(), Some(save_id(&ctx)));
        scrolled_menu_frame(&ctx, vec![key_event(Key::ArrowUp, true)], false);
        let mut last = Rect::NOTHING;
        let mut section_now = Rect::NOTHING;
        for _ in 0..4 {
            let (rows, section, _) = scrolled_menu_frame(&ctx, Vec::new(), false);
            let (rect, id) = row(&rows, "Preset 29");
            assert_eq!(focused(), Some(id));
            last = rect;
            section_now = section;
        }
        assert!(
            section_now.contains_rect(last),
            "{last:?} in {section_now:?}"
        );
    }

    fn save_id(ctx: &egui::Context) -> Id {
        let (rows, _, _) = scrolled_menu_frame(ctx, Vec::new(), false);
        rows.iter()
            .find(|(label, _, _)| label == "Save")
            .map(|(_, _, id)| *id)
            .expect("Save")
    }

    /// The row holding "Paste here" with Ctrl+V after it, plain or on a
    /// keycap, and every rectangle the menu painted, a few frames after
    /// it opens.
    fn keyed_row(keycap: bool) -> (Rect, Vec<Rect>) {
        let (row, shapes) = keyed_row_in(keycap, crate::KeycapStyle::default());
        (row, shapes.iter().map(|shape| shape.rect).collect())
    }

    /// [`keyed_row`] in a look whose keycaps draw in `style`, with every
    /// box the menu painted.
    fn keyed_row_in(
        keycap: bool,
        style: crate::KeycapStyle,
    ) -> (Rect, Vec<egui::epaint::RectShape>) {
        let ctx = egui::Context::default();
        let look = crate::Look::shadcn().with_shape(|shape| shape.keycap = style);
        crate::set_look(&ctx, look);
        let id = Id::NULL.with("keyed menu");
        let mut result = (Rect::NOTHING, Vec::new());
        for open in [false, true, false, false] {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                ..Default::default()
            };
            let mut row = Rect::NOTHING;
            let mut output = ctx.run_ui(input, |ui| {
                let button = ui.add(crate::Button::new("Edit"));
                if open {
                    Menu::open_at(ui.ctx(), id, pos2(100.0, 100.0));
                }
                Menu::new()
                    .id(id)
                    .min_width(20.0)
                    .show_context(&button, |menu| {
                        let item = MenuItem::new("Paste here").shortcut_text("Ctrl+V");
                        let item = if keycap { item.keycap() } else { item };
                        row = menu.add(item).rect;
                    });
            });
            output.textures_delta.clear();
            let mut rects = Vec::new();
            let mut stack: Vec<Shape> = output
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect();
            while let Some(shape) = stack.pop() {
                match shape {
                    Shape::Vec(shapes) => stack.extend(shapes),
                    Shape::Rect(rect) => rects.push(rect),
                    _ => {}
                }
            }
            result = (row, rects);
        }
        result
    }

    /// A least width under the menu's padding, zero included, leaves the
    /// menu as wide as its rows, rather than giving egui a negative width.
    #[test]
    fn a_menu_with_no_least_width_is_as_wide_as_its_rows() {
        let ctx = egui::Context::default();
        let id = Id::NULL.with("narrow menu");
        let mut widths = Vec::new();
        for open in [false, true, false, false] {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let button = ui.add(crate::Button::new("Edit"));
                if open {
                    Menu::open_at(ui.ctx(), id, pos2(100.0, 100.0));
                }
                Menu::new()
                    .id(id)
                    .min_width(0.0)
                    .show_context(&button, |menu| {
                        widths.push(menu.item("Cut").rect.width());
                    });
            });
            output.textures_delta.clear();
        }
        let last = *widths.last().expect("drawn");
        assert!(last > 0.0 && last < MIN_WIDTH / 2.0, "{widths:?}");
    }

    /// TonePush's menus show their shortcuts as keycaps.
    #[test]
    fn a_row_can_show_its_shortcut_on_a_keycap() {
        let (plain, _) = keyed_row(false);
        let (keyed, rects) = keyed_row(true);
        // The keycap's padding widens the row; nothing else changes.
        let grown = keyed.width() - plain.width();
        assert!((7.0..=9.0).contains(&grown), "{plain:?} {keyed:?}");
        assert_eq!(keyed.height(), plain.height());
        let inset = crate::Metrics::default().menu.inset;
        let cap = rects
            .iter()
            .find(|rect| (rect.height() - 16.0).abs() < 0.5 && keyed.contains_rect(**rect))
            .unwrap_or_else(|| panic!("no keycap in {keyed:?}: {rects:?}"));
        assert!(
            (cap.right() - (keyed.right() - inset)).abs() < 1.0,
            "{cap:?}"
        );
        assert!((cap.center().y - keyed.center().y).abs() < 1.0, "{cap:?}");
    }

    /// TonePush's light menus need a keycap that reads as one: a look that
    /// outlines its keycaps outlines a menu row's too, the size `Kbd`
    /// gives an outlined cap.
    #[test]
    fn a_rows_keycap_follows_the_looks_style() {
        let (filled, _) = keyed_row(true);
        let style = crate::KeycapStyle {
            outline: true,
            ..crate::KeycapStyle::default()
        };
        let (outlined, shapes) = keyed_row_in(true, style);
        // The border adds a point on either side.
        assert_eq!(outlined.width() - filled.width(), 2.0);
        let cap = shapes
            .iter()
            .find(|shape| shape.rect.height() == 18.0 && outlined.contains_rect(shape.rect))
            .unwrap_or_else(|| panic!("no outlined keycap in {outlined:?}: {shapes:?}"));
        // The menu is still fading in, so its colours are not yet whole.
        assert_eq!(cap.stroke.width, 1.0);
        assert!(cap.stroke.color.a() > 0, "{cap:?}");
        let inset = crate::Metrics::default().menu.inset;
        assert!(
            (cap.rect.right() - (outlined.right() - inset)).abs() < 1.0,
            "{cap:?}"
        );
    }

    /// Every text the frame painted, with where it went.
    fn painted_texts(output: &egui::FullOutput) -> Vec<(String, Rect)> {
        let mut stack: Vec<Shape> = output
            .shapes
            .iter()
            .map(|clipped| clipped.shape.clone())
            .collect();
        let mut texts = Vec::new();
        while let Some(shape) = stack.pop() {
            match shape {
                Shape::Vec(shapes) => stack.extend(shapes),
                Shape::Text(text) => {
                    texts.push((text.galley.text().to_owned(), text.visual_bounding_rect()))
                }
                _ => {}
            }
        }
        texts
    }

    /// TonePush's device card menu and Solco's track menu: a header with
    /// the title at the start and the aside at the end, over the rows.
    #[test]
    fn a_header_puts_its_title_first_and_its_aside_at_the_end() {
        for (name, look) in crate::geometry_tests::LOOKS {
            header_in(name, look);
        }
    }

    fn header_in(name: &str, look: fn() -> crate::Look) {
        let ctx = context_in(look);
        ctx.enable_accesskit();
        let id = Id::NULL.with("header menu");
        let frame = |open: bool| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                ..Default::default()
            };
            let mut row = Rect::NOTHING;
            let mut output = ctx.run_ui(input, |ui| {
                let button = ui.add(crate::Button::new("Pedal"));
                if open {
                    Menu::open_at(ui.ctx(), id, pos2(100.0, 100.0));
                }
                Menu::new()
                    .id(id)
                    .width(240.0)
                    .show_context(&button, |menu| {
                        menu.header("Pod Go", Some("connected"));
                        menu.separator();
                        row = menu.item("Presets").rect;
                    });
            });
            output.textures_delta.clear();
            (row, output)
        };
        frame(false);
        frame(true);
        let (row, output) = frame(false);
        let texts = painted_texts(&output);
        let find = |text: &str| {
            texts
                .iter()
                .find(|(painted, _)| painted == text)
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| panic!("{name}: {text} was not painted: {texts:?}"))
        };
        let inset = menu_metrics(look).inset;
        let title = find("Pod Go");
        let aside = find("connected");
        let presets = find("Presets");
        assert!(
            (title.left() - presets.left()).abs() < 1.5,
            "{name}: {title:?} {presets:?}"
        );
        assert!(
            title.bottom() < row.top(),
            "{name}: {title:?} above {row:?}"
        );
        assert!(
            (aside.right() - (row.right() - inset)).abs() < 1.5,
            "{name}: {aside:?} {row:?}"
        );
        // On one baseline: neither text reaches below it.
        assert!(
            (aside.bottom() - title.bottom()).abs() < 1.5,
            "{name}: {aside:?} {title:?}"
        );

        // A screen reader reads both, as one label's text.
        let nodes = output
            .platform_output
            .accesskit_update
            .map(|update| update.nodes)
            .unwrap_or_default();
        assert!(
            nodes
                .iter()
                .any(|(_, node)| node.role() == accesskit::Role::Label
                    && node.value() == Some("Pod Go, connected")),
            "{name}: no header label"
        );
    }

    /// Solco's track menu: a header over rows with icons, a group's label
    /// and a rating row of the app's own. The header heads the whole menu
    /// and the rating row is the app's, so both start at the row's start;
    /// the label heads a group, so it lines up with the rows' labels.
    #[test]
    fn a_header_and_a_custom_row_start_flush_and_a_label_at_the_labels() {
        for (name, look) in crate::geometry_tests::LOOKS {
            flush_rows_in(name, look);
        }
    }

    fn flush_rows_in(name: &str, look: fn() -> crate::Look) {
        let ctx = context_in(look);
        let id = Id::NULL.with("flush menu");
        let texture = egui::load::SizedTexture::new(egui::TextureId::Managed(0), vec2(16.0, 16.0));
        let mut last = None;
        for open in [false, true, false, false] {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                ..Default::default()
            };
            let (mut row, mut rating) = (Rect::NOTHING, Rect::NOTHING);
            let mut output = ctx.run_ui(input, |ui| {
                let button = ui.add(crate::Button::new("Track"));
                if open {
                    Menu::open_at(ui.ctx(), id, pos2(100.0, 100.0));
                }
                Menu::new()
                    .id(id)
                    .width(240.0)
                    .show_context(&button, |menu| {
                        menu.header("Night Drive", None);
                        menu.separator();
                        let similar =
                            MenuItem::new("Find similar").icon(Image::from_texture(texture));
                        row = menu.add(similar).rect;
                        menu.label("Rate it");
                        menu.custom(|ui| rating = ui.label("Rating").rect);
                    });
            });
            output.textures_delta.clear();
            last = Some((row, rating, output));
        }
        let (row, rating, output) = last.expect("four frames ran");
        let texts = painted_texts(&output);
        let find = |text: &str| {
            texts
                .iter()
                .find(|(painted, _)| painted == text)
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| panic!("{name}: {text} was not painted: {texts:?}"))
        };
        let menu = menu_metrics(look);
        let start = row.left() + menu.inset;
        let title = find("Night Drive");
        assert!(
            (title.left() - start).abs() < 1.5,
            "{name}: {title:?} {row:?}"
        );
        assert!(
            (rating.left() - start).abs() < 0.5,
            "{name}: {rating:?} {row:?}"
        );
        let label = find("Rate it");
        let similar = find("Find similar");
        assert!(
            (label.left() - similar.left()).abs() < 1.5,
            "{name}: {label:?} {similar:?}"
        );
        assert!(
            label.left() - start > menu.icon,
            "{name}: the label sits past the icon column: {label:?} {row:?}"
        );
    }

    /// Solco's Colour row opens a submenu of colours, and shows the
    /// track's colour in its icon column, as a plain row can.
    #[test]
    fn a_submenu_row_shows_a_swatch_where_an_icon_goes() {
        for (name, look) in crate::geometry_tests::LOOKS {
            swatch_row_in(name, look);
        }
    }

    fn swatch_row_in(name: &str, look: fn() -> crate::Look) {
        let ctx = context_in(look);
        let id = Id::NULL.with("swatch menu");
        let orange = Color32::from_rgb(0xf5, 0x9e, 0x0b);
        let mut last = None;
        // A second apart, so the menu has faded in and paints the swatch
        // in its own colour.
        for (second, open) in [false, true, false, false].into_iter().enumerate() {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                time: Some(second as f64),
                ..Default::default()
            };
            let (mut colour, mut find) = (Rect::NOTHING, Rect::NOTHING);
            let mut output = ctx.run_ui(input, |ui| {
                let button = ui.add(crate::Button::new("Track"));
                if open {
                    Menu::open_at(ui.ctx(), id, pos2(100.0, 100.0));
                }
                Menu::new().id(id).show_context(&button, |menu| {
                    find = menu.item("Find similar").rect;
                    let row = MenuItem::new("Colour").swatch(orange);
                    colour = menu
                        .submenu(row, |menu| {
                            menu.add(MenuItem::new("Orange").swatch(orange));
                        })
                        .response
                        .rect;
                });
            });
            output.textures_delta.clear();
            last = Some((colour, find, output));
        }
        let (colour, find, output) = last.expect("four frames ran");
        let texts = painted_texts(&output);
        let mut stack: Vec<Shape> = output
            .shapes
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect();
        let mut swatches = Vec::new();
        while let Some(shape) = stack.pop() {
            match shape {
                Shape::Vec(shapes) => stack.extend(shapes),
                Shape::Rect(rect) if rect.fill == orange => swatches.push(rect.rect),
                _ => {}
            }
        }
        let menu = menu_metrics(look);
        let column = egui::Rangef::new(
            colour.left() + menu.inset,
            colour.left() + menu.inset + menu.icon,
        );
        assert!(
            swatches
                .iter()
                .any(|swatch| colour.contains(swatch.center())
                    && column.contains(swatch.left())
                    && column.contains(swatch.right())),
            "{name}: no swatch in the Colour row's icon column: {swatches:?} {colour:?}"
        );
        // The swatch opens the icon column for every row, as an icon does.
        let left = |text: &str| {
            texts
                .iter()
                .find(|(painted, _)| painted == text)
                .map(|(_, rect)| rect.left())
                .unwrap_or_else(|| panic!("{name}: {text} was not painted: {texts:?}"))
        };
        assert!(
            left("Find similar") - find.left() > menu.inset + menu.icon,
            "{name}"
        );
        assert!(
            (left("Find similar") - left("Colour")).abs() < 1.5,
            "{name}"
        );
    }

    /// TonePush's device card: a chevron at the card's right end opens a
    /// menu that hangs below the whole card, lined up with its start.
    #[test]
    fn a_menu_hangs_below_the_rect_it_is_shown_beside() {
        for (name, look) in crate::geometry_tests::LOOKS {
            hanging_menu_in(name, look);
        }
    }

    fn hanging_menu_in(name: &str, look: fn() -> crate::Look) {
        let ctx = context_in(look);
        let card = Rect::from_min_size(pos2(40.0, 60.0), vec2(240.0, 56.0));
        let chevron = Rect::from_min_max(pos2(card.right() - 32.0, card.top()), card.max);
        let frame = |events: Vec<Event>| {
            let input = egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                ..Default::default()
            };
            let mut first = None;
            let mut output = ctx.run_ui(input, |ui| {
                let trigger = ui.put(chevron, crate::Button::new("v"));
                Menu::new().show_beside(&trigger, card, |menu| {
                    first = Some(menu.item("Presets").rect);
                });
            });
            output.textures_delta.clear();
            first
        };
        frame(Vec::new());
        let at = chevron.center();
        frame(vec![Event::PointerMoved(at), pointer(at, true)]);
        frame(vec![pointer(at, false)]);
        frame(Vec::new());
        let row = frame(Vec::new()).expect("the menu is open");
        let edge = menu_metrics(look).padding;
        assert!(
            (row.left() - edge - card.left()).abs() <= 1.5,
            "{name}: {row:?} is not under the card's start"
        );
        assert!(row.top() > card.bottom(), "{name}: {row:?}");
        assert!(row.top() < card.bottom() + 20.0, "{name}: {row:?}");
    }

    /// Whether the Share submenu shows, each frame from a menu opened at
    /// (100, 100) with the pointer resting over its Share row, opened by
    /// the pointer or by the keyboard.
    fn resting_pointer_frames(keyboard: bool) -> Vec<bool> {
        let ctx = egui::Context::default();
        let id = Id::NULL.with("resting menu");
        let frame = |events: Vec<Event>, open: bool| {
            let input = egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                ..Default::default()
            };
            let mut open_submenu = false;
            let mut output = ctx.run_ui(input, |ui| {
                let button = ui.add(crate::Button::new("Message"));
                if open && keyboard {
                    Menu::open_from_keyboard_at(ui.ctx(), id, pos2(100.0, 100.0));
                } else if open {
                    Menu::open_at(ui.ctx(), id, pos2(100.0, 100.0));
                }
                Menu::new().id(id).show_context(&button, |menu| {
                    open_submenu = menu
                        .submenu("Share", |menu| {
                            menu.item("Email");
                        })
                        .inner
                        .is_some();
                    menu.item("Copy");
                });
            });
            output.textures_delta.clear();
            open_submenu
        };
        // The pointer comes to rest where the Share row will be, then the
        // menu opens under it.
        frame(vec![Event::PointerMoved(pos2(150.0, 118.0))], false);
        frame(Vec::new(), true);
        (0..4).map(|_| frame(Vec::new(), false)).collect()
    }

    #[test]
    fn a_resting_pointer_opens_the_submenu_under_it() {
        let frames = resting_pointer_frames(false);
        assert!(frames.last() == Some(&true), "{frames:?}");
        // A menu the keyboard drives waits for the pointer to move.
        let frames = resting_pointer_frames(true);
        assert!(frames.iter().all(|open| !open), "{frames:?}");
    }

    #[test]
    fn the_app_reads_where_the_open_menu_drew_this_frame() {
        let ctx = egui::Context::default();
        let id = Id::NULL.with("picker menu");
        // The rows' rectangles and the menu's, read after it is shown.
        let frame = |open_at: Option<Pos2>, move_to: Option<Pos2>| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                ..Default::default()
            };
            let mut rows = Vec::new();
            let mut rect = None;
            let mut output = ctx.run_ui(input, |ui| {
                let button = ui.add(crate::Button::new("Message"));
                if let Some(pos) = open_at {
                    Menu::open_at(ui.ctx(), id, pos);
                }
                if let Some(pos) = move_to {
                    Menu::move_to(ui.ctx(), id, pos);
                }
                Menu::new().id(id).show_context(&button, |menu| {
                    rows.push(menu.item("Reply").rect);
                    rows.push(menu.item("Copy").rect);
                });
                rect = Menu::rect(ui.ctx(), id);
            });
            output.textures_delta.clear();
            (rows, rect)
        };
        assert_eq!(frame(None, None).1, None);
        frame(Some(pos2(100.0, 100.0)), None);
        let (rows, rect) = frame(None, None);
        let rect = rect.expect("the open menu has drawn");
        assert!(rect.contains_rect(rows[0].union(rows[1])), "{rect:?}");
        assert!((rect.left() - 100.0).abs() < 1.0, "{rect:?}");

        // Moved, it reports where it drew this frame, not the last.
        let (rows, moved) = frame(None, Some(pos2(400.0, 200.0)));
        let moved = moved.expect("still open");
        assert!((moved.left() - 400.0).abs() < 1.0, "{moved:?}");
        assert!(moved.contains_rect(rows[0]));
        assert_eq!(moved.size(), rect.size());

        egui::Popup::close_id(&ctx, id);
        assert_eq!(frame(None, None).1, None);
    }

    /// A frame of a context menu of `rows` rows and a Share submenu of
    /// long rows, opened from the keyboard at `open_at` when given, in a
    /// window of `screen`; returns the menu's rectangle and the
    /// submenu's rows.
    fn edge_menu_frame(
        ctx: &egui::Context,
        screen: Vec2,
        open_at: Option<Pos2>,
        events: Vec<Event>,
    ) -> (Option<Rect>, Vec<Rect>) {
        let id = Id::NULL.with("edge menu");
        let input = egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
            ..Default::default()
        };
        let mut submenu = Vec::new();
        let mut rect = None;
        let mut output = ctx.run_ui(input, |ui| {
            let button = ui.add(crate::Button::new("Message"));
            if let Some(pos) = open_at {
                Menu::open_from_keyboard_at(ui.ctx(), id, pos);
            }
            Menu::new().id(id).show_context(&button, |menu| {
                menu.submenu("Share", |menu| {
                    for name in ["Email to everyone in the thread", "Messages", "AirDrop"] {
                        submenu.push(menu.item(name).rect);
                    }
                });
                for row in 0..8 {
                    menu.item(format!("A rather long row {row} to make it wide"));
                }
            });
            rect = Menu::rect(ui.ctx(), id);
        });
        output.textures_delta.clear();
        (rect, submenu)
    }

    #[test]
    fn a_menu_and_its_submenu_stay_inside_the_window_at_its_corner() {
        let ctx = egui::Context::default();
        let size = vec2(800.0, 600.0);
        let window = Rect::from_min_size(Pos2::ZERO, size);
        let corner = pos2(790.0, 590.0);
        edge_menu_frame(&ctx, size, None, Vec::new());
        // Every frame from the one it opens in, measured unseen or drawn,
        // it reports a place inside the window.
        let (opened, _) = edge_menu_frame(&ctx, size, Some(corner), Vec::new());
        let opened = opened.expect("open");
        assert!(window.contains_rect(opened), "{opened:?}");
        let (menu, _) = edge_menu_frame(&ctx, size, None, Vec::new());
        let menu = menu.expect("open");
        // Where it said it would draw, but for the sub-pixel rounding of
        // its measured width.
        let apart = (menu.min - opened.min).length() + (menu.max - opened.max).length();
        assert!(apart < 0.5, "{menu:?} is not at {opened:?}");
        // Above and before the point, which stays at its corner.
        assert!((menu.right() - corner.x).abs() <= 1.0, "{menu:?}");
        assert!((menu.bottom() - corner.y).abs() <= 1.0, "{menu:?}");

        // Share, its first row, opens from the keyboard: before the menu,
        // with no room past it, and inside the window.
        edge_menu_frame(&ctx, size, None, vec![key_event(Key::ArrowRight, true)]);
        for _ in 0..3 {
            let (menu, rows) = edge_menu_frame(&ctx, size, None, Vec::new());
            let menu = menu.expect("open");
            let submenu = rows.iter().fold(Rect::NOTHING, |all, row| all.union(*row));
            assert!(submenu.is_positive(), "the submenu is open");
            assert!(window.contains_rect(menu), "{menu:?}");
            assert!(window.contains_rect(submenu), "{submenu:?}");
            assert!(submenu.right() <= menu.left() + 8.0, "{submenu:?} {menu:?}");
        }
    }

    #[test]
    fn a_menu_is_never_wider_than_the_window() {
        let ctx = egui::Context::default();
        let size = vec2(240.0, 400.0);
        let window = Rect::from_min_size(Pos2::ZERO, size);
        edge_menu_frame(&ctx, size, None, Vec::new());
        edge_menu_frame(&ctx, size, Some(pos2(120.0, 20.0)), Vec::new());
        for _ in 0..3 {
            let (menu, _) = edge_menu_frame(&ctx, size, None, Vec::new());
            let menu = menu.expect("open");
            assert!(window.contains_rect(menu), "{menu:?}");
        }
    }

    /// The rows of a menu holding a Share submenu, Copy and Delete, with
    /// separators where `separators` says (`[before Share, after Share,
    /// after Copy, after Delete]` in the menu and `[before Email, after
    /// Email, after Messages]` in the submenu, as counts), each frame
    /// from opening it at the same place and opening the submenu.
    fn separated_rows(menu: [usize; 4], submenu: [usize; 3]) -> Vec<Rect> {
        let ctx = egui::Context::default();
        let id = Id::NULL.with("separated menu");
        let frame = |open: bool, events: Vec<Event>| {
            let input = egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                ..Default::default()
            };
            let mut rows = Vec::new();
            let mut rect = None;
            let mut output = ctx.run_ui(input, |ui| {
                let button = ui.add(crate::Button::new("Message"));
                if open {
                    Menu::open_from_keyboard_at(ui.ctx(), id, pos2(100.0, 100.0));
                }
                Menu::new().id(id).show_context(&button, |ui| {
                    let separators = |ui: &mut MenuUi<'_>, count: usize| {
                        for _ in 0..count {
                            ui.separator();
                        }
                    };
                    separators(ui, menu[0]);
                    let share = ui.submenu("Share", |ui| {
                        let mut rows = Vec::new();
                        separators(ui, submenu[0]);
                        rows.push(ui.item("Email").rect);
                        separators(ui, submenu[1]);
                        rows.push(ui.item("Messages").rect);
                        separators(ui, submenu[2]);
                        rows
                    });
                    separators(ui, menu[1]);
                    rows.push(ui.item("Copy").rect);
                    separators(ui, menu[2]);
                    rows.push(ui.item("Delete").rect);
                    separators(ui, menu[3]);
                    rows.extend(share.inner.into_iter().flatten());
                });
                rect = Menu::rect(ui.ctx(), id);
            });
            output.textures_delta.clear();
            (rect.unwrap_or(Rect::NOTHING), rows)
        };
        frame(false, Vec::new());
        frame(true, Vec::new());
        frame(false, Vec::new());
        frame(false, vec![key_event(Key::ArrowRight, true)]);
        (0..3)
            .flat_map(|_| {
                let (menu, rows) = frame(false, Vec::new());
                std::iter::once(menu).chain(rows)
            })
            .collect()
    }

    #[test]
    fn separators_at_the_edges_or_in_a_row_draw_as_macos_and_gtk_draw_them() {
        // Share, a line, Copy, a line, Delete; Email, a line, Messages.
        let clean = separated_rows([0, 1, 1, 0], [0, 1, 0]);
        assert_eq!(
            clean.len(),
            3 * 5,
            "the menu, its two rows and the submenu's two"
        );
        let one_line = clean[2].top() - clean[1].bottom();
        assert!(one_line > 0.0, "a separator takes room: {clean:?}");
        // Leading and trailing ones dropped, runs drawn as one, in the
        // menu and in its submenu.
        assert_eq!(separated_rows([2, 3, 1, 2], [1, 3, 2]), clean);
        // Without separators at all the rows close up.
        let bare = separated_rows([0, 0, 0, 0], [0, 0, 0]);
        assert!(bare[2].top() - bare[1].bottom() < one_line, "{bare:?}");
    }

    /// A press and its release in one frame, as a quick click or a
    /// synthetic one (a test, an accessibility tool) sends them.
    fn quick_click(pos: Pos2) -> Vec<Event> {
        vec![
            Event::PointerMoved(pos),
            pointer(pos, true),
            pointer(pos, false),
        ]
    }

    #[test]
    fn a_quick_click_outside_closes_the_menu() {
        let mut harness = Harness::new();
        harness.frame(Vec::new());
        harness.click(harness.trigger.center());
        harness.frame(Vec::new());
        assert!(harness.open);
        harness.frame(quick_click(pos2(700.0, 500.0)));
        harness.frame(Vec::new());
        assert!(!harness.open);

        // A quick click inside it does not.
        harness.click(harness.trigger.center());
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        let delete = harness.rows[3].1.center();
        harness.frame(quick_click(delete));
        harness.frame(Vec::new());
        assert!(harness.open);
    }

    /// A style that notes which rows it painted highlighted.
    struct NotingStyle;

    static HIGHLIGHTED: std::sync::Mutex<Vec<Rect>> = std::sync::Mutex::new(Vec::new());

    impl MenuStyle for NotingStyle {
        fn paint(&self, ui: &Ui, item: &MenuItemConfiguration<'_>) {
            if item.highlighted {
                HIGHLIGHTED.lock().expect("not poisoned").push(item.rect);
            }
            menu_styles::Standard.paint(ui, item);
        }
    }

    /// A frame of a menu with Copy, Cut and Paste, opened at (100, 100)
    /// when `open`: its rows, the screen reader's focus, and the rows
    /// painted highlighted.
    fn pointer_menu_frame(
        ctx: &egui::Context,
        events: Vec<Event>,
        open: bool,
    ) -> (Vec<(Rect, Id)>, Option<accesskit::NodeId>, Vec<Rect>) {
        let input = egui::RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            ..Default::default()
        };
        let id = Id::NULL.with("pointer menu");
        let mut rows = Vec::new();
        let mut highlighted = Vec::new();
        let mut output = ctx.run_ui(input, |ui| {
            rows.clear();
            HIGHLIGHTED.lock().expect("not poisoned").clear();
            let button = ui.add(crate::Button::new("Message"));
            if open {
                Menu::open_at(ui.ctx(), id, pos2(100.0, 100.0));
            }
            Menu::new()
                .id(id)
                .style(&NotingStyle)
                .show_context(&button, |menu| {
                    for label in ["Copy", "Cut", "Paste"] {
                        let row = menu.item(label);
                        rows.push((row.rect, row.id));
                    }
                });
            highlighted = HIGHLIGHTED.lock().expect("not poisoned").clone();
        });
        output.textures_delta.clear();
        let focus = output
            .platform_output
            .accesskit_update
            .map(|update| update.focus);
        (rows, focus, highlighted)
    }

    /// The highlight follows the pointer as in a macOS menu, and the
    /// screen reader follows the highlight, as VoiceOver does: the row
    /// under the pointer is its focus. When the pointer leaves the rows
    /// the highlight goes, but the screen reader stays on the row it was
    /// reading rather than falling back to the window.
    #[test]
    fn the_screen_reader_follows_the_pointer_and_stays_in_the_menu() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        pointer_menu_frame(&ctx, Vec::new(), false);
        pointer_menu_frame(&ctx, Vec::new(), true);
        let (rows, _, _) = pointer_menu_frame(&ctx, Vec::new(), false);
        let (cut, cut_id) = rows[1];
        pointer_menu_frame(&ctx, vec![Event::PointerMoved(cut.center())], false);
        let (_, focus, highlighted) = pointer_menu_frame(&ctx, Vec::new(), false);
        assert_eq!(focus, Some(cut_id.accesskit_id()));
        assert_eq!(highlighted, vec![cut]);

        // Off the menu: nothing is highlighted, and the screen reader
        // stays on Cut.
        let away = vec![Event::PointerMoved(pos2(700.0, 500.0))];
        pointer_menu_frame(&ctx, away.clone(), false);
        let (_, focus, highlighted) = pointer_menu_frame(&ctx, Vec::new(), false);
        assert!(highlighted.is_empty(), "{highlighted:?}");
        assert_eq!(focus, Some(cut_id.accesskit_id()));

        // Back over Paste: both follow it.
        let (paste, paste_id) = rows[2];
        pointer_menu_frame(&ctx, vec![Event::PointerMoved(paste.center())], false);
        let (_, focus, highlighted) = pointer_menu_frame(&ctx, Vec::new(), false);
        assert_eq!(focus, Some(paste_id.accesskit_id()));
        assert_eq!(highlighted, vec![paste]);

        // Over Copy and off again, then the down arrow goes on from Copy,
        // the row the screen reader is on.
        let (copy, _) = rows[0];
        pointer_menu_frame(&ctx, vec![Event::PointerMoved(copy.center())], false);
        pointer_menu_frame(&ctx, away, false);
        pointer_menu_frame(&ctx, vec![key_event(Key::ArrowDown, true)], false);
        let (rows, focus, highlighted) = pointer_menu_frame(&ctx, Vec::new(), false);
        assert_eq!(focus, Some(rows[1].1.accesskit_id()));
        assert_eq!(highlighted, vec![rows[1].0]);
    }

    /// The Edit menu, with Copy, Cut and Paste, in a kittest harness:
    /// the rows chosen are its state.
    fn edit_menu_harness() -> egui_kittest::Harness<'static, Vec<String>> {
        egui_kittest::Harness::builder()
            .with_size(vec2(800.0, 600.0))
            // The tests' egui bundles no fonts: the labels draw as boxes.
            .allow_missing_glyphs()
            .build_ui_state(
                |ui, chosen: &mut Vec<String>| {
                    let button = ui.add(crate::Button::new("Edit"));
                    Menu::new().show(&button, |menu| {
                        for label in ["Copy", "Cut", "Paste"] {
                            if menu.item(label).clicked() {
                                chosen.push(label.to_owned());
                            }
                        }
                    });
                },
                Vec::new(),
            )
    }

    /// The row of the Edit menu that has the focus, if one has.
    fn focused_row(harness: &egui_kittest::Harness<'_, Vec<String>>) -> Option<&'static str> {
        use egui_kittest::kittest::Queryable as _;
        ["Copy", "Cut", "Paste"].into_iter().find(|label| {
            harness
                .query_by_label(label)
                .is_some_and(|row| row.is_focused())
        })
    }

    /// A screen reader's Click on a row chooses it, as VoiceOver's
    /// activation does in a macOS menu whatever the pointer highlights:
    /// on the row the pointer is over, and on a row with no highlight.
    #[test]
    fn a_screen_readers_click_chooses_the_row() {
        use egui_kittest::kittest::Queryable as _;
        for hovered in [true, false] {
            let mut harness = edit_menu_harness();
            harness.run();
            harness.get_by_label("Edit").click();
            harness.run();
            if hovered {
                harness.get_by_label("Cut").hover();
            } else {
                harness.hover_at(pos2(700.0, 500.0));
            }
            harness.run();
            harness.get_by_label("Cut").click_accesskit();
            harness.run();
            assert_eq!(
                *harness.state(),
                vec!["Cut".to_owned()],
                "hovered {hovered}"
            );
            assert!(harness.query_by_label("Cut").is_none(), "the menu closed");
        }
    }

    /// A menu opened with the pointer, which stays on its button, and a
    /// screen reader moved onto Cut: Cut has the focus but no highlight.
    /// Enter and Space choose it, the user's current row, as VoiceOver's
    /// item is.
    #[test]
    fn enter_and_space_choose_the_focused_row_without_a_highlight() {
        use egui_kittest::kittest::Queryable as _;
        for key in [Key::Enter, Key::Space] {
            let mut harness = edit_menu_harness();
            harness.run();
            harness.get_by_label("Edit").click();
            harness.run();
            assert_eq!(focused_row(&harness), None, "a pointer focuses no row");
            harness.get_by_label("Cut").focus();
            harness.run();
            assert_eq!(focused_row(&harness), Some("Cut"));
            harness.key_press(key);
            harness.run();
            assert_eq!(*harness.state(), vec!["Cut".to_owned()], "{key:?}");
        }
    }

    /// The arrow keys start from the focused row, highlighted or not: the
    /// pointer over Cut, then off the menu, then the down arrow goes to
    /// Paste, and Enter chooses it.
    #[test]
    fn the_arrow_keys_start_from_the_focused_row() {
        use egui_kittest::kittest::Queryable as _;
        let mut harness = edit_menu_harness();
        harness.run();
        harness.get_by_label("Edit").click();
        harness.run();
        harness.get_by_label("Cut").hover();
        harness.run();
        harness.hover_at(pos2(700.0, 500.0));
        harness.run();
        assert_eq!(focused_row(&harness), Some("Cut"));
        harness.key_press(Key::ArrowDown);
        harness.run();
        assert_eq!(focused_row(&harness), Some("Paste"));
        harness.key_press(Key::Enter);
        harness.run();
        assert_eq!(*harness.state(), vec!["Paste".to_owned()]);
    }

    #[test]
    fn diagonal_crossing_keeps_the_submenu_until_timeout_or_click() {
        for (click, left, leave) in [
            (false, false, false),
            (true, false, false),
            (false, true, false),
            (true, true, false),
            (false, false, true),
            (false, true, true),
        ] {
            let ctx = egui::Context::default();
            let id = Id::NULL.with("diagonal crossing");
            let frame = |time, events, open| {
                let mut rows = [Rect::NOTHING; 2];
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        time: Some(time),
                        events,
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                        ..Default::default()
                    },
                    |ui| {
                        let button = ui.add(crate::Button::new("Menu"));
                        if open {
                            Menu::open_at(
                                ui.ctx(),
                                id,
                                pos2(if left { 790.0 } else { 100.0 }, 100.0),
                            );
                        }
                        Menu::new().id(id).show_context(&button, |menu| {
                            rows[0] = menu
                                .submenu("Share", |menu| {
                                    for index in 0..10 {
                                        menu.item(format!("Playlist {index}"));
                                    }
                                })
                                .response
                                .rect;
                            rows[1] = menu.item("Copy").rect;
                        });
                    },
                );
                output.textures_delta.clear();
                rows
            };
            frame(0.0, Vec::new(), true);
            let rows = frame(0.1, Vec::new(), false);
            let origin = rows[0].center();
            frame(0.2, vec![Event::PointerMoved(origin)], false);
            assert!(
                load(&ctx, id).pointer_origins[0].is_some(),
                "opening hover must seed the origin"
            );
            frame(0.3, Vec::new(), false);
            // Resting for seconds must not consume the crossing's grace period.
            frame(5.0, Vec::new(), false);
            let at = pos2(
                if left {
                    rows[0].left() + 2.0
                } else {
                    rows[0].right() - 2.0
                },
                rows[1].center().y,
            );
            let mut events = vec![Event::PointerMoved(at)];
            if click {
                events.push(pointer(at, true));
            }
            if leave {
                let outside_x = if left {
                    rows[0].right() + 40.0
                } else {
                    rows[0].left() - 40.0
                };
                frame(
                    5.05,
                    vec![Event::PointerMoved(pos2(outside_x, rows[0].top() - 40.0))],
                    false,
                );
                frame(
                    5.06,
                    vec![Event::PointerMoved(pos2(
                        outside_x,
                        rows[1].bottom() + 40.0,
                    ))],
                    false,
                );
                frame(
                    5.07,
                    vec![Event::PointerMoved(pos2(origin.x, rows[1].bottom() + 40.0))],
                    false,
                );
            }
            frame(5.1, events, false);
            assert_eq!(load(&ctx, id).path.len(), usize::from(!click && !leave));
            if !click {
                frame(5.5, Vec::new(), false);
                assert!(load(&ctx, id).path.is_empty());
            }
        }
    }

    #[test]
    fn submenu_protection_expires_and_cancels_on_reversal() {
        let child = Rect::from_min_max(pos2(100.0, 0.0), pos2(200.0, 200.0));
        let at = pos2(50.0, 60.0);
        assert!(protect_submenu(Pos2::ZERO, at, child, 0.1, 5.0));
        assert!(protect_submenu(Pos2::ZERO, at, child, 0.2, 0.0));
        assert!(!protect_submenu(Pos2::ZERO, at, child, 0.3, 0.0));
        assert!(!protect_submenu(Pos2::ZERO, at, child, 0.1, -5.0));
    }

    #[test]
    fn diagonal_submenu_corridors_follow_both_opening_directions() {
        for direction in [-1.0, 1.0] {
            let child = Rect::from_x_y_ranges(
                if direction > 0.0 {
                    100.0..=200.0
                } else {
                    -200.0..=-100.0
                },
                -20.0..=200.0,
            );
            let origin = Pos2::ZERO;
            assert!(submenu_corridor(
                origin,
                pos2(direction * 50.0, 60.0),
                child
            ));
            assert!(!submenu_corridor(origin, pos2(0.0, 30.0), child));
            assert!(!submenu_corridor(
                origin,
                pos2(-direction * 10.0, 0.0),
                child
            ));
            assert!(!submenu_corridor(
                origin,
                pos2(direction * 10.0, 100.0),
                child
            ));
        }
    }

    /// What a menu holds in one frame: its rows' labels, and the height of
    /// a block the app adds to the menu's `Ui` itself, when it has one.
    #[derive(Clone, Copy, Debug)]
    struct Content<'a> {
        rows: &'a [&'a str],
        free: Option<f32>,
    }

    /// What the open menu holding `contents[i]` in frame `i` draws in each
    /// frame in `look`: the menu's rectangle, its rows' and how many
    /// passes egui ran.
    fn content_frames(
        look: fn() -> crate::Look,
        contents: &[Content<'_>],
    ) -> Vec<(Rect, Vec<Rect>, usize)> {
        let ctx = context_in(look);
        let id = Id::NULL.with("changing menu");
        contents
            .iter()
            .map(|content| {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 800.0))),
                    ..Default::default()
                };
                let mut rows = Vec::new();
                let mut rect = Rect::NOTHING;
                let mut passes = 0;
                let mut output = ctx.run_ui(input, |ui| {
                    passes = ui.ctx().current_pass_index() + 1;
                    rows.clear();
                    let trigger = ui.add(crate::Button::new("Playlists"));
                    Menu::new()
                        .id(id)
                        .default_open(true)
                        .show(&trigger, |menu| {
                            for label in content.rows {
                                rows.push(menu.item(*label).rect);
                            }
                            if let Some(height) = content.free {
                                let ui = menu.ui();
                                let width = ui.available_width().min(150.0);
                                ui.allocate_exact_size(vec2(width, height), Sense::hover());
                            }
                        });
                    rect = Menu::rect(ui.ctx(), id).unwrap_or(Rect::NOTHING);
                });
                output.textures_delta.clear();
                (rect, rows, passes)
            })
            .collect()
    }

    /// The size of the menu once `content` has shown a while in `look`.
    fn settled_size(look: fn() -> crate::Look, content: Content<'_>) -> Vec2 {
        content_frames(look, &[content; 4])[3].0.size()
    }

    /// Spotifast's playlist menus, whose rows a filter adds and takes
    /// away and whose labels change: the menu takes the size of what it
    /// holds in the frame that changes, not a frame later, and a frame in
    /// which nothing changed costs no second pass.
    #[test]
    fn a_menu_takes_the_size_of_its_rows_in_the_frame_they_change() {
        let short: &[&str] = &["Copy", "Cut"];
        let wide: &[&str] = &[
            "Copy",
            "Cut",
            "Save as new file\u{2026}",
            "Save as template\u{2026}",
        ];
        let tall: &[&str] = &[
            "Mix 1", "Mix 2", "Mix 3", "Mix 4", "Mix 5", "Mix 6", "Mix 7", "Mix 8", "Mix 9",
            "Mix 10", "Mix 11", "Mix 12", "Mix 13", "Mix 14",
        ];
        let one: &[&str] = &["Copy"];
        let sequence: Vec<Content<'_>> = [
            short, short, short, wide, wide, tall, tall, one, one, wide, short,
        ]
        .into_iter()
        .map(|rows| Content { rows, free: None })
        .collect();
        for (name, look) in crate::geometry_tests::LOOKS {
            let frames = content_frames(look, &sequence);
            let padding = 2.0 * menu_metrics(look).padding;
            // The first frame measures the menu unseen.
            for (index, (content, (rect, rows, passes))) in
                sequence.iter().zip(&frames).enumerate().skip(1)
            {
                let settled = settled_size(look, *content);
                assert!(
                    (rect.size() - settled).length() < 0.5,
                    "{name}: frame {index}: {rect:?} rather than {settled:?}"
                );
                for row in rows {
                    assert!(
                        rect.contains_rect(*row),
                        "{name}: frame {index}: {row:?} outside {rect:?}"
                    );
                    assert!(
                        (row.width() + padding - rect.width()).abs() < 2.5,
                        "{name}: frame {index}: {row:?} is not as wide as {rect:?}"
                    );
                }
                if sequence[index - 1].rows == content.rows {
                    assert_eq!(*passes, 1, "{name}: frame {index} changed nothing");
                }
            }
        }
    }

    /// Spotifast's Add to playlist menu: a list the app draws in the
    /// menu's `Ui` itself, shortened by a filter and then grown back. It
    /// is full height again in the frame the filter is cleared.
    #[test]
    fn a_menu_grows_back_to_what_the_app_draws_in_it() {
        let rows: &[&str] = &["New playlist"];
        let long = Content {
            rows,
            free: Some(400.0),
        };
        let short = Content {
            rows,
            free: Some(40.0),
        };
        for (name, look) in crate::geometry_tests::LOOKS {
            let frames = content_frames(look, &[long, long, short, short, long, long]);
            let settled = settled_size(look, long);
            for index in [1, 4, 5] {
                let rect = frames[index].0;
                assert!(
                    (rect.height() - settled.y).abs() < 0.5,
                    "{name}: frame {index}: {rect:?} rather than {settled:?}"
                );
            }
            assert!(
                frames[3].0.height() < settled.y - 300.0,
                "{name}: {frames:?}"
            );
        }
    }

    /// How a menu in [`settling_frames`] opens.
    #[derive(Clone, Copy, Debug)]
    enum Opening {
        /// With a click on its row's button.
        Click,
        /// From the keyboard, asked again every frame, as TonePush's
        /// screenshots ask for its preset menu.
        KeyEveryFrame,
    }

    /// Each of `frames` frames, a sixtieth of a second apart, of a context
    /// menu holding what `add` draws, opened as `opening` says from the
    /// second frame on, with the pointer moved in the fourth and sixth frames to
    /// where `hover` says, if anywhere: how many passes egui ran, and the
    /// frame the menu asked for (`motion::requested_frame`).
    fn settling_frames(
        look: fn() -> crate::Look,
        frames: usize,
        opening: Opening,
        width: Option<f32>,
        add: &dyn Fn(&mut MenuUi<'_>),
        hover: &dyn Fn() -> Option<Pos2>,
    ) -> Vec<(usize, Option<std::time::Duration>)> {
        let ctx = context_in(look);
        let id = Id::NULL.with("settling menu");
        let mut button = Rect::NOTHING;
        (0..frames)
            .map(|frame| {
                let events = match (opening, frame) {
                    (Opening::Click, 1) => vec![
                        Event::PointerMoved(button.center()),
                        pointer(button.center(), true),
                    ],
                    (Opening::Click, 2) => vec![pointer(button.center(), false)],
                    // Moved within it, so a menu the keyboard drives
                    // follows the pointer.
                    (_, 3) => hover()
                        .map(|at| Event::PointerMoved(at - vec2(4.0, 0.0)))
                        .into_iter()
                        .collect(),
                    (_, 5) => hover().map(Event::PointerMoved).into_iter().collect(),
                    _ => Vec::new(),
                };
                let input = egui::RawInput {
                    events,
                    time: Some(frame as f64 / 60.0),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 760.0))),
                    ..Default::default()
                };
                let mut passes = 0;
                let mut output = ctx.run_ui(input, |ui| {
                    passes = ui.ctx().current_pass_index() + 1;
                    let row = ui.add(crate::Button::new("01B Plexi Crunch"));
                    button = row.rect;
                    if matches!(opening, Opening::KeyEveryFrame) && frame >= 1 {
                        Menu::open_from_keyboard_at(ui.ctx(), id, row.rect.left_bottom());
                    }
                    let mut menu = Menu::new().id(id);
                    if let Some(width) = width {
                        menu = menu.width(width);
                    }
                    if matches!(opening, Opening::Click) {
                        menu.show(&row, add);
                    } else {
                        menu.show_context(&row, add);
                    }
                });
                let asked = crate::motion::requested_frame(&ctx, &output).delay;
                output.textures_delta.clear();
                (passes, asked)
            })
            .collect()
    }

    /// TonePush's preset menu, as it draws it: a header with an aside and
    /// no icon over a separator, rows with icons and keys, a disabled row
    /// with a hint, more rows, and a destructive one.
    fn preset_menu(menu: &mut MenuUi<'_>) {
        let icon = || {
            Image::from_texture(egui::load::SizedTexture::new(
                egui::TextureId::Managed(0),
                vec2(16.0, 16.0),
            ))
        };
        menu.header("01B Plexi Crunch", Some("on the pedal"));
        menu.separator();
        for (label, keys) in [
            ("Rename", "F2"),
            ("Copy", "Ctrl+C"),
            ("Paste Chime Clean here", "Ctrl+V"),
        ] {
            menu.add(
                MenuItem::new(label)
                    .icon(icon())
                    .shortcut_text(keys)
                    .keycap(),
            );
        }
        menu.separator();
        menu.add(
            MenuItem::new("In your library")
                .icon(icon())
                .shortcut_text("as it is")
                .disabled(true),
        );
        for label in [
            "Publish on TonePush…",
            "Save to file…",
            "Load from file…",
            "Remove from favourites",
        ] {
            menu.add(MenuItem::new(label).icon(icon()));
        }
        menu.separator();
        menu.add(MenuItem::new("Empty this slot…").icon(icon()).destructive());
    }

    /// Asserts a menu in `frames` settled: from the fifth frame, two after
    /// it opened, every frame took one pass, and from the fortieth, once
    /// its opening had played, none asked for another frame.
    fn assert_settles(name: &str, frames: &[(usize, Option<std::time::Duration>)]) {
        for (index, (passes, _)) in frames.iter().enumerate().skip(4) {
            assert_eq!(
                *passes, 1,
                "{name}: frame {index} laid out again: {frames:?}"
            );
        }
        for (index, (_, asked)) in frames.iter().enumerate().skip(40) {
            assert_eq!(
                *asked, None,
                "{name}: frame {index} asked for a frame: {frames:?}"
            );
        }
    }

    /// A menu settles: once open it lays a frame out again only while it
    /// learns its rows (their icon column, its size), and once idle it
    /// asks for no frame. TonePush's preset menu, which its screenshots
    /// open from the keyboard every frame, discarded every frame for its
    /// icon column: opening it again forgot what it had learned.
    #[test]
    fn a_menu_settles_and_then_asks_for_no_frames() {
        for (look_name, look) in crate::geometry_tests::LOOKS {
            for opening in [Opening::Click, Opening::KeyEveryFrame] {
                let frames =
                    settling_frames(look, 60, opening, Some(276.0), &preset_menu, &|| None);
                assert_settles(&format!("{look_name}: preset menu, {opening:?}"), &frames);
            }
        }

        // The other ways a menu sizes itself: rows the app draws in its
        // `Ui`, more rows than the window holds, and an open submenu.
        let free = |menu: &mut MenuUi<'_>| {
            menu.item("New playlist");
            let ui = menu.ui();
            let width = ui.available_width().min(150.0);
            ui.allocate_exact_size(vec2(width, 200.0), Sense::hover());
        };
        let tall = |menu: &mut MenuUi<'_>| {
            for index in 0..80 {
                menu.item(format!("Playlist {index}"));
            }
        };
        // The pointer rests on Versions, so its submenu opens and stays.
        let versions = std::cell::Cell::new(Rect::NOTHING);
        let opened = std::cell::Cell::new(false);
        let nested = |menu: &mut MenuUi<'_>| {
            preset_menu(menu);
            let row = menu.submenu(MenuItem::new("Versions"), |menu| {
                menu.item("v2");
                menu.item("v1");
                opened.set(true);
            });
            versions.set(row.response.rect);
        };
        let rests = || {
            Some(versions.get())
                .filter(|rect| rect.is_positive())
                .map(|rect| rect.center())
        };
        let still = || None;
        for (look_name, look) in crate::geometry_tests::LOOKS {
            for (name, add, hover) in [
                (
                    "free",
                    &free as &dyn Fn(&mut MenuUi<'_>),
                    &still as &dyn Fn() -> Option<Pos2>,
                ),
                ("tall", &tall, &still),
                ("nested", &nested, &rests),
            ] {
                for opening in [Opening::Click, Opening::KeyEveryFrame] {
                    opened.set(false);
                    versions.set(Rect::NOTHING);
                    let frames = settling_frames(look, 60, opening, None, add, hover);
                    let what = format!("{look_name}: {name} menu, {opening:?}");
                    assert_settles(&what, &frames);
                    if name == "nested" {
                        assert!(opened.get(), "{what}: the submenu opened");
                    }
                }
            }
        }
    }
}
