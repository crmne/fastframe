//! A row of commands, as gpui-kit's `Toolbar`: quiet compact buttons in
//! the toolbar's size, groups with an accessible name, separators, and the
//! arrow keys moving focus along it.

use std::borrow::Cow;

use egui::emath::GuiRounding as _;
use egui::{
    CornerRadius, FontId, Id, InnerResponse, Key, Rect, Response, Role, Sense, Stroke, StrokeKind,
    Ui, Vec2, Widget, WidgetInfo,
};

use crate::keys::consume_plain_key;
use crate::status_bar::{Slot, SlotBar};
use crate::{Button, Separator, Size, tokens};

/// A toolbar: commands left, centre and right, each slot a row.
///
/// Across a pane its first item starts, and its last ends, the look's
/// [`bar_inset`](crate::Metrics::bar_inset) from the pane's sides; a
/// [`bordered`](Toolbar::bordered) one pads by its size's
/// [`padding`](crate::metrics::BarMetrics::padding), and an
/// [`attached`](Toolbar::attached) one by the gap between its items.
///
/// Buttons added with [`ToolbarUi::button`] take the toolbar's size and
/// gpui-kit's toolbar treatment (ghost, compact). With focus on one of
/// them, Left and Right move it along the toolbar.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Button, Toolbar};
///
/// Toolbar::new().bordered(true).show(ui, |bar| {
///     bar.group("History", |bar| {
///         bar.button(Button::new("Undo"));
///         bar.button(Button::new("Redo"));
///     });
///     bar.separator();
///     bar.right(|bar| {
///         if bar.button(Button::new("Share")).clicked() {}
///     });
/// });
/// # }
/// ```
#[must_use = "show it with `toolbar.show(ui, |bar| ...)`"]
#[derive(Debug)]
pub struct Toolbar<'a> {
    id_salt: Option<egui::IdSalt>,
    size: Size,
    disabled: bool,
    frame: Frame,
    label: Option<Cow<'a, str>>,
}

/// How a toolbar meets what is round it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Frame {
    /// Across a pane, in the theme's toolbar tone.
    Pane,
    /// On its own, a rounded border all round.
    Bordered,
    /// The top of the table below it.
    Attached,
}

impl Default for Toolbar<'_> {
    fn default() -> Self {
        Self::new()
    }
}

/// What a toolbar of one size measures: its least height, padding, the
/// gap between items, the height of each item and its text size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Metrics {
    pub(crate) min_height: f32,
    pub(crate) padding: f32,
    pub(crate) gap: f32,
    pub(crate) item_height: f32,
    pub(crate) text_size: f32,
}

/// A toolbar's measurements at `size` in the look `shape`: its items are
/// the look's controls of that size, in their text size, and the bar is
/// the look's [`toolbars`](crate::Metrics::toolbars) entry for the size,
/// its items centred in it.
pub(crate) fn metrics(shape: &crate::Shape, size: Size) -> Metrics {
    let controls = &shape.controls;
    let bar = shape.metrics.toolbars[size];
    let item_height = controls.heights[size];
    Metrics {
        min_height: bar.height.max(item_height + 2.0 * bar.padding),
        padding: bar.padding,
        gap: bar.gap,
        item_height,
        text_size: controls.text_sizes[size],
    }
}

/// The item focus should move to when an arrow key is pressed with focus
/// on `current` of `count` focusable items: the next one, or the previous
/// when not `forward`, stopping at the ends as gpui-kit's toolbar does.
pub(crate) fn step_focus(count: usize, current: usize, forward: bool) -> Option<usize> {
    if forward {
        (current + 1 < count).then_some(current + 1)
    } else {
        current.checked_sub(1)
    }
}

impl<'a> Toolbar<'a> {
    /// A small toolbar with no border.
    pub fn new() -> Self {
        Self {
            id_salt: None,
            size: Size::Small,
            disabled: false,
            frame: Frame::Pane,
            label: None,
        }
    }

    /// Tells this toolbar apart from others in the same `Ui`.
    pub fn id_salt(mut self, id_salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(id_salt));
        self
    }

    /// The size of the toolbar and of the buttons added to it. `Large`
    /// draws as `Medium`, as in gpui-kit.
    pub fn size(mut self, size: Size) -> Self {
        self.size = if size == Size::Large {
            Size::Medium
        } else {
            size
        };
        self
    }

    /// Disables everything in the toolbar.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A one-point border in the theme's border colour with the look's
    /// radius, as gpui-kit's stories draw a toolbar, when `bordered`.
    pub fn bordered(mut self, bordered: bool) -> Self {
        if bordered {
            self.frame = Frame::Bordered;
        } else if matches!(self.frame, Frame::Bordered) {
            self.frame = Frame::Pane;
        }
        self
    }

    /// Draws the toolbar as the top of the table shown right under it,
    /// as a data table's filters and actions sit on it: filled in the
    /// table's colour, a border round its top and sides with the table's
    /// corners at the top, and none along its bottom, where the table's
    /// own border divides them. Its items sit the gap between them in
    /// from its edges. Give the table
    /// [`attached_top`](crate::Table::attached_top) so its top corners
    /// are square.
    ///
    /// ```
    /// # fn ui(ui: &mut egui::Ui, state: &mut fastframe_ui::TableState, search: &mut String) {
    /// use fastframe_ui::{Column, Input, Table, Toolbar};
    ///
    /// let columns = [Column::new("name", "Name")];
    /// ui.spacing_mut().item_spacing.y = 0.0;
    /// Toolbar::new().attached().show(ui, |bar| {
    ///     bar.add(Input::search(search).placeholder("Filter").small());
    /// });
    /// Table::new(state, &columns)
    ///     .attached_top(true)
    ///     .show_cells(ui, 0, |_, _| {});
    /// # }
    /// ```
    pub fn attached(mut self) -> Self {
        self.frame = Frame::Attached;
        self
    }

    /// The toolbar's name for screen readers, such as "Formatting".
    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Shows the toolbar across the available width.
    pub fn show<R>(
        self,
        ui: &mut Ui,
        add: impl FnOnce(&mut ToolbarUi<'_>) -> R,
    ) -> InnerResponse<R> {
        let theme = tokens(ui.ctx());
        let metrics = metrics(&theme.shape, self.size);
        let id = self
            .id_salt
            .map_or_else(|| ui.next_auto_id(), |salt| ui.make_persistent_id(salt))
            .with("fastframe-toolbar");
        let content_height = SlotBar::remembered_height(ui, id, metrics.item_height);
        let height = if self.frame == Frame::Attached {
            content_height + 2.0 * metrics.gap
        } else {
            (content_height + 2.0 * metrics.padding).max(metrics.min_height)
        };
        // Taller than its items and their padding: they sit centred.
        let padding_y = (height - content_height) / 2.0;
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
        let rect = rect.round_to_pixels(ui.pixels_per_point());
        let enabled = ui.is_enabled() && !self.disabled;
        let label = self.label.unwrap_or_default();
        response.widget_info(|| WidgetInfo::labeled(Role::Toolbar, enabled, &label));
        match self.frame {
            Frame::Pane if theme.bars.toolbar.a() > 0 => {
                // A pane header in its own tone, where the theme gives one.
                ui.painter().rect_filled(rect, 0.0, theme.bars.toolbar);
            }
            Frame::Pane => {}
            Frame::Bordered => {
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::from(theme.shape.radius),
                    Stroke::new(1.0, theme.border),
                    StrokeKind::Inside,
                );
            }
            Frame::Attached => paint_attached(ui, &theme, rect),
        }
        // Across a pane, its first and last items sit the look's bar
        // inset in; framed, it pads as a control group does; on a table,
        // as far from its edges as from each other.
        let across = match self.frame {
            Frame::Pane => theme.shape.metrics.bar_inset,
            Frame::Bordered => metrics.padding,
            Frame::Attached => metrics.gap,
        };
        let content = rect.shrink2(Vec2::new(across, padding_y));
        // Clipped to the bar, not its content: a raised button's shadow and
        // a focus ring show in the bar's padding, not cut off at its items.
        let slots = SlotBar::new(ui, id, content, metrics.gap)
            .clip_to(rect)
            .text_style(FontId::proportional(metrics.text_size), theme.foreground);
        // What is in the bar cuts itself out of the colour behind it.
        let backdrop = match self.frame {
            Frame::Pane if theme.bars.toolbar.a() > 0 => theme.bars.toolbar,
            Frame::Attached => theme.table.background,
            Frame::Pane | Frame::Bordered => crate::environment::backdrop(ui.ctx()),
        };
        let size = self.size;
        let inner =
            crate::environment::with::<crate::environment::BackdropKey, _>(ui, backdrop, |ui| {
                let mut bar = ToolbarUi {
                    ui,
                    slots,
                    slot: Slot::Left,
                    size,
                    enabled,
                    focusable: Vec::new(),
                };
                let inner = add(&mut bar);
                let ToolbarUi {
                    ui,
                    slots,
                    focusable,
                    ..
                } = bar;
                slots.finish(ui);
                if enabled {
                    arrow_keys(ui, &focusable);
                }
                inner
            });
        InnerResponse::new(inner, response)
    }
}

/// The corners of a toolbar attached to the top of a table: the
/// table's, at the top only.
fn attached_corners(theme: &crate::Tokens, height: f32) -> CornerRadius {
    let radius = theme.shape.metrics.table.radius.resolve(theme, height);
    let radius = radius.round().clamp(0.0, 255.0) as u8;
    CornerRadius {
        nw: radius,
        ne: radius,
        sw: 0,
        se: 0,
    }
}

/// Fills `rect` in the table's colour and borders its top and sides: the
/// table under it draws the line between them, so it is not drawn twice.
fn paint_attached(ui: &Ui, theme: &crate::Tokens, rect: Rect) {
    let corners = attached_corners(theme, rect.height());
    ui.painter()
        .rect_filled(rect, corners, theme.table.background);
    // The border of a box reaching past the bottom, cut off there.
    let open = rect.with_max_y(rect.bottom() + 1.0 + f32::from(corners.nw));
    ui.painter().with_clip_rect(rect).rect_stroke(
        open,
        corners,
        Stroke::new(1.0, theme.border),
        StrokeKind::Inside,
    );
}

/// Moves focus along `focusable` with Left and Right, while one of them
/// has it and no text field wants the keys.
fn arrow_keys(ui: &Ui, focusable: &[Id]) {
    let Some(focused) = ui.memory(|memory| memory.focused()) else {
        return;
    };
    let Some(current) = focusable.iter().position(|&id| id == focused) else {
        return;
    };
    if ui.ctx().text_edit_focused() {
        return;
    }
    // egui moves focus with the arrows too, to the nearest widget that way;
    // the toolbar keeps Left and Right for its own items.
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            focused,
            egui::EventFilter {
                horizontal_arrows: true,
                ..Default::default()
            },
        );
    });
    let pressed = ui.input_mut(|input| {
        if consume_plain_key(input, Key::ArrowRight) {
            Some(true)
        } else if consume_plain_key(input, Key::ArrowLeft) {
            Some(false)
        } else {
            None
        }
    });
    if let Some(forward) = pressed
        && let Some(next) = step_focus(focusable.len(), current, forward)
    {
        ui.memory_mut(|memory| memory.request_focus(focusable[next]));
    }
}

/// The slots of a [`Toolbar`] being shown.
pub struct ToolbarUi<'u> {
    ui: &'u mut Ui,
    slots: SlotBar,
    slot: Slot,
    size: Size,
    enabled: bool,
    focusable: Vec<Id>,
}

impl<'u> std::fmt::Debug for ToolbarUi<'u> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolbarUi").finish_non_exhaustive()
    }
}

impl ToolbarUi<'_> {
    /// The toolbar's size, for controls that take one.
    pub fn size(&self) -> Size {
        self.size
    }

    /// The row items are being added to: the left slot, or the one a
    /// [`ToolbarUi::center`] or [`ToolbarUi::right`] call chose.
    pub fn ui(&mut self) -> &mut Ui {
        let enabled = self.enabled;
        let row = self.slots.slot(self.ui, self.slot);
        if !enabled {
            row.disable();
        }
        row
    }

    /// Adds a widget, centred in the height of the toolbar's items. Left
    /// and Right reach it when it takes focus.
    pub fn add(&mut self, widget: impl Widget) -> Response {
        let response = self.ui().add(widget);
        if response.sense.is_focusable() {
            self.focusable.push(response.id);
        }
        response
    }

    /// Adds a button in the toolbar's size, ghost and compact unless it is
    /// selected or has another variant than the default.
    pub fn button(&mut self, button: Button<'_>) -> Response {
        let button = button.size(self.size).compact();
        let button = if button.has_default_look() {
            button.style(&crate::button_styles::Ghost)
        } else {
            button
        };
        self.add(button)
    }

    /// A vertical separator 20 points tall.
    pub fn separator(&mut self) {
        self.add(Separator::vertical().length(20.0));
    }

    /// Adds related items as a named group, which screen readers announce.
    pub fn group<R>(&mut self, label: &str, add: impl FnOnce(&mut Self) -> R) -> R {
        let start = self.ui().cursor().left();
        let inner = add(self);
        let enabled = self.enabled;
        let row = self.ui();
        let end = row.min_rect().right();
        let height = row.max_rect().height();
        let top = row.max_rect().top();
        let rect = Rect::from_min_max(
            egui::pos2(start, top),
            egui::pos2(end.max(start), top + height),
        );
        let id = row.scope_id().with(("group", label));
        let response = row.interact(rect, id, Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Group, enabled, label));
        inner
    }

    /// Adds to the centre slot.
    pub fn center<R>(&mut self, add: impl FnOnce(&mut Self) -> R) -> R {
        self.in_slot(Slot::Center, add)
    }

    /// Adds to the right slot, so the last item ends at the toolbar's
    /// right edge.
    pub fn right<R>(&mut self, add: impl FnOnce(&mut Self) -> R) -> R {
        self.in_slot(Slot::Right, add)
    }

    fn in_slot<R>(&mut self, slot: Slot, add: impl FnOnce(&mut Self) -> R) -> R {
        let previous = std::mem::replace(&mut self.slot, slot);
        let inner = add(self);
        self.slot = previous;
        inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bordered_false_keeps_or_restores_the_pane() {
        assert!(matches!(
            Toolbar::new().bordered(true).frame,
            Frame::Bordered
        ));
        assert!(matches!(
            Toolbar::new().bordered(true).bordered(false).frame,
            Frame::Pane
        ));
        // Turning the border off leaves an attached toolbar attached.
        assert!(matches!(
            Toolbar::new().attached().bordered(false).frame,
            Frame::Attached
        ));
    }

    #[test]
    fn sizes_follow_shadcns_controls() {
        let shape = crate::Shape::default();
        assert_eq!(metrics(&shape, Size::XSmall).min_height, 32.0);
        assert_eq!(metrics(&shape, Size::Small).min_height, 40.0);
        // Mail's column headers: `p-2` round `size-9` buttons.
        assert_eq!(metrics(&shape, Size::Medium).min_height, 52.0);
        assert_eq!(metrics(&shape, Size::Medium).padding, 8.0);
        assert_eq!(metrics(&shape, Size::Small).text_size, 14.0);
        assert_eq!(Toolbar::new().size(Size::Large).size, Size::Medium);
    }

    #[test]
    fn its_items_sit_the_looks_bar_inset_in() {
        let ctx = egui::Context::default();
        let look = crate::Look::shadcn().with_shape(|shape| {
            shape.metrics.bar_inset = 20.0;
            shape.metrics.content_inset = 12.0;
        });
        crate::set_look(&ctx, look);
        let mut edges = (0.0, 0.0);
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let shown = Toolbar::new().show(ui, |bar| {
                    let first = bar.button(Button::new("Undo")).rect;
                    let last = bar.right(|bar| bar.button(Button::new("Share"))).rect;
                    (first, last)
                });
                let rect = shown.response.rect;
                let (first, last) = shown.inner;
                edges = (first.left() - rect.left(), rect.right() - last.right());
            });
            output.textures_delta.clear();
        }
        assert_eq!(edges, (20.0, 20.0));
    }

    /// An attached toolbar is the top of the table under it: filled in
    /// the table's colour with the table's corners on top and square
    /// ones below, bordered on its top and sides but not its bottom (the
    /// table's top border divides them), its items the gap between them
    /// in from its edges.
    #[test]
    fn an_attached_toolbar_is_the_top_of_a_table() {
        for look in [
            crate::Look::shadcn(),
            crate::Look::fastframe(),
            crate::Look::signal(),
            crate::Look::studio(),
        ] {
            let name = look.name().to_owned();
            let ctx = egui::Context::default();
            crate::set_look(&ctx, look);
            let theme = crate::tokens(&ctx);
            let mut seen = None;
            for _ in 0..3 {
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    let shown = Toolbar::new().attached().show(ui, |bar| {
                        let first = bar.button(Button::new("Filter")).rect;
                        let last = bar.right(|bar| bar.button(Button::new("New"))).rect;
                        (first, last)
                    });
                    seen = Some((shown.response.rect, shown.inner));
                });
                output.textures_delta.clear();
                let (bar, _) = seen.expect("drawn");
                let rects: Vec<(egui::epaint::RectShape, Rect)> = output
                    .shapes
                    .into_iter()
                    .filter_map(|clipped| match clipped.shape {
                        egui::Shape::Rect(rect) if rect.rect.intersects(bar) => {
                            Some((rect, clipped.clip_rect))
                        }
                        _ => None,
                    })
                    .collect();
                let top = attached_corners(&theme, bar.height());
                assert!(top.nw > 0, "{name}: tables here are round");
                assert_eq!((top.sw, top.se), (0, 0), "{name}: square below");
                assert!(
                    rects
                        .iter()
                        .any(|(rect, _)| rect.fill == theme.table.background
                            && rect.rect == bar
                            && rect.corner_radius == top),
                    "{name}: no fill in the table's colour, round on top"
                );
                let (border, clip) = rects
                    .iter()
                    .find(|(rect, _)| rect.stroke.color == theme.border)
                    .expect("a border");
                assert_eq!(border.corner_radius, top, "{name}: border corners");
                // Its bottom edge lies past the bar, where it is cut off.
                assert!(border.rect.bottom() > bar.bottom(), "{name}: {border:?}");
                assert!(clip.bottom() <= bar.bottom(), "{name}: clipped to {clip:?}");
            }
            let (bar, (first, last)) = seen.expect("drawn");
            let gap = metrics(&theme.shape, Size::Small).gap;
            assert_eq!(first.left() - bar.left(), gap, "{name}: left");
            assert_eq!(bar.right() - last.right(), gap, "{name}: right");
            assert_eq!(first.top() - bar.top(), gap, "{name}: top");
            assert_eq!(bar.bottom() - first.bottom(), gap, "{name}: bottom");
        }
    }

    #[test]
    fn arrows_stop_at_the_ends() {
        assert_eq!(step_focus(3, 0, true), Some(1));
        assert_eq!(step_focus(3, 2, true), None);
        assert_eq!(step_focus(3, 0, false), None);
        assert_eq!(step_focus(3, 2, false), Some(1));
    }

    #[test]
    fn a_small_toolbar_is_40_points_tall_with_small_buttons() {
        let ctx = egui::Context::default();
        let mut sizes = (0.0, 0.0);
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let shown = Toolbar::new().show(ui, |bar| {
                    let button = bar.button(Button::new("Undo"));
                    bar.separator();
                    bar.right(|bar| bar.button(Button::new("Share")));
                    button.rect.height()
                });
                sizes = (shown.response.rect.height(), shown.inner);
            });
            output.textures_delta.clear();
        }
        assert_eq!(sizes, (40.0, 32.0));
    }

    #[test]
    fn a_toolbar_follows_the_looks_controls_and_spacing() {
        let ctx = egui::Context::default();
        crate::set_look(&ctx, crate::Look::studio());
        let shape = crate::tokens(&ctx).shape.clone();
        let mut sizes = (0.0, 0.0);
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let shown =
                    Toolbar::new().show(ui, |bar| bar.button(Button::new("Undo")).rect.height());
                sizes = (shown.response.rect.height(), shown.inner);
            });
            output.textures_delta.clear();
        }
        let item = shape.controls.heights[Size::Small];
        // Studio's 36-point bar round its 28-point small controls.
        assert_eq!(sizes, (shape.metrics.toolbars[Size::Small].height, item));
        assert_eq!(sizes, (36.0, 28.0));
        assert_eq!(
            metrics(&shape, Size::Small).text_size,
            shape.controls.text_sizes[Size::Small]
        );
    }

    /// In every look and at every size a toolbar centres its controls,
    /// plain and filled, between its top and bottom, and leaves its
    /// padding to what they draw round themselves: the rows they sit in
    /// clip to the bar, so a raised button's shadow and lit edge are not
    /// cut off along its top (fastframe's Delete looked jammed against
    /// the bar's top edge when they were).
    #[test]
    fn every_bar_centres_its_controls_and_clips_to_itself() {
        for look in [
            crate::Look::shadcn(),
            crate::Look::fastframe(),
            crate::Look::signal(),
            crate::Look::studio(),
        ] {
            let name = look.name().to_owned();
            let ctx = egui::Context::default();
            crate::set_look(&ctx, look);
            for size in [Size::XSmall, Size::Small, Size::Medium] {
                let mut seen = None;
                for _ in 0..3 {
                    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                        let shown = Toolbar::new().size(size).show(ui, |bar| {
                            let ghost = bar.button(Button::new("Reply")).rect;
                            bar.right(|bar| {
                                let filled = bar.button(Button::destructive("Delete")).rect;
                                (ghost, filled, bar.ui().clip_rect())
                            })
                        });
                        seen = Some((shown.response.rect, shown.inner));
                    });
                    output.textures_delta.clear();
                }
                let (bar, (ghost, filled, clip)) = seen.expect("drawn");
                for item in [ghost, filled] {
                    let above = item.top() - bar.top();
                    let below = bar.bottom() - item.bottom();
                    assert!(
                        (above - below).abs() <= 0.5,
                        "{name} {size:?}: {above} above, {below} below"
                    );
                }
                assert!(
                    clip.top() <= bar.top() && clip.bottom() >= bar.bottom(),
                    "{name} {size:?}: items clipped to {clip:?} in a bar at {bar:?}"
                );
            }
        }
    }

    #[test]
    fn only_a_plain_arrow_moves_along_the_toolbar() {
        let ctx = egui::Context::default();
        let run = |events: Vec<egui::Event>, focus_first: bool| {
            let mut ids = Vec::new();
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            crate::input::test_frame(&ctx, input, |ui| {
                Toolbar::new().show(ui, |bar| {
                    ids.push(bar.button(Button::new("Undo")).id);
                    ids.push(bar.button(Button::new("Redo")).id);
                });
                if focus_first {
                    ui.memory_mut(|memory| memory.request_focus(ids[0]));
                }
            });
            ids
        };
        let press = crate::keys::press;
        run(vec![], false);
        let ids = run(vec![], true);
        let focused = || ctx.memory(|memory| memory.focused());
        for modifiers in [egui::Modifiers::SHIFT, egui::Modifiers::ALT] {
            run(vec![press(Key::ArrowRight, modifiers)], false);
            assert_eq!(focused(), Some(ids[0]), "{modifiers:?}");
        }
        run(vec![press(Key::ArrowRight, egui::Modifiers::NONE)], false);
        run(vec![], false);
        assert_eq!(focused(), Some(ids[1]));
    }
}
