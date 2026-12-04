//! Popovers: a floating panel anchored to a trigger, as gpui-kit's
//! `Popover`, and the placement and dismissal that menus and hover cards
//! share with it.

use egui::emath::GuiRounding as _;
use egui::{
    Area, Color32, CornerRadius, Frame, Id, InnerResponse, Key, LayerId, Order, Pos2, Rect,
    Response, Shape, Stroke, Ui, UiBuilder, UiKind, Vec2, accesskit, pos2, vec2,
};

use crate::color::with_opacity;
use crate::keys::consume_plain_key;
use crate::{Tokens, tokens};

/// How far a floating surface keeps from the window's edges, in points
/// (gpui-kit's positioner margin).
pub(crate) const WINDOW_MARGIN: f32 = 8.0;

/// How far the arrow reaches out of the surface, in points (0.375 rem).
const ARROW_DEPTH: f32 = 6.0;

/// Where a popover sits around its trigger. It moves to the opposite side
/// when it does not fit, and slides along its side to stay in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PopoverPlacement {
    /// Below, lined up with the trigger's start. The default.
    #[default]
    BottomStart,
    /// Below, centred.
    Bottom,
    /// Below, lined up with the trigger's end.
    BottomEnd,
    /// Above, lined up with the trigger's start.
    TopStart,
    /// Above, centred.
    Top,
    /// Above, lined up with the trigger's end.
    TopEnd,
    /// To the left, centred.
    Left,
    /// To the right, centred.
    Right,
}

/// A side of a trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

/// Where along its side a surface lines up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Along {
    Start,
    Center,
    End,
}

impl PopoverPlacement {
    pub(crate) fn side(self) -> Side {
        match self {
            Self::BottomStart | Self::Bottom | Self::BottomEnd => Side::Bottom,
            Self::TopStart | Self::Top | Self::TopEnd => Side::Top,
            Self::Left => Side::Left,
            Self::Right => Side::Right,
        }
    }

    fn along(self) -> Along {
        match self {
            Self::BottomStart | Self::TopStart => Along::Start,
            Self::Bottom | Self::Top | Self::Left | Self::Right => Along::Center,
            Self::BottomEnd | Self::TopEnd => Along::End,
        }
    }

    /// The same alignment on the opposite side.
    fn flipped(self) -> Self {
        match self {
            Self::BottomStart => Self::TopStart,
            Self::Bottom => Self::Top,
            Self::BottomEnd => Self::TopEnd,
            Self::TopStart => Self::BottomStart,
            Self::Top => Self::Bottom,
            Self::TopEnd => Self::BottomEnd,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    /// Where a surface of `size` goes on this side of `anchor`, before it
    /// is kept in the window.
    fn raw(self, anchor: Rect, size: Vec2, gap: f32) -> Rect {
        let x = |along: Along| match along {
            Along::Start => anchor.left(),
            Along::Center => anchor.center().x - size.x / 2.0,
            Along::End => anchor.right() - size.x,
        };
        let min = match self.side() {
            Side::Bottom => pos2(x(self.along()), anchor.bottom() + gap),
            Side::Top => pos2(x(self.along()), anchor.top() - gap - size.y),
            Side::Left => pos2(
                anchor.left() - gap - size.x,
                anchor.center().y - size.y / 2.0,
            ),
            Side::Right => pos2(anchor.right() + gap, anchor.center().y - size.y / 2.0),
        };
        Rect::from_min_size(min, size)
    }
}

/// How far `rect` runs past `bounds` on the axis its side faces.
fn overflow(rect: Rect, bounds: Rect, side: Side) -> f32 {
    match side {
        Side::Top | Side::Bottom => {
            (bounds.top() - rect.top()).max(0.0) + (rect.bottom() - bounds.bottom()).max(0.0)
        }
        Side::Left | Side::Right => {
            (bounds.left() - rect.left()).max(0.0) + (rect.right() - bounds.right()).max(0.0)
        }
    }
}

/// Moves `rect` into `bounds` where it can, keeping its top left in
/// `bounds` when it is larger.
pub(crate) fn clamp_into(rect: Rect, bounds: Rect) -> Rect {
    let x = rect
        .left()
        .min(bounds.right() - rect.width())
        .max(bounds.left());
    let y = rect
        .top()
        .min(bounds.bottom() - rect.height())
        .max(bounds.top());
    Rect::from_min_size(pos2(x, y), rect.size())
}

/// Where a surface of `size` goes beside `anchor`: on the `placement`
/// side, on the opposite side when only that one fits, then slid into
/// `bounds` shrunk by the window margin. Returns the rectangle and the
/// placement it took.
pub(crate) fn place(
    anchor: Rect,
    size: Vec2,
    bounds: Rect,
    placement: PopoverPlacement,
    gap: f32,
) -> (Rect, PopoverPlacement) {
    let bounds = bounds.shrink(WINDOW_MARGIN);
    let preferred = placement.raw(anchor, size, gap);
    let side = placement.side();
    let wanted = overflow(preferred, bounds, side);
    let chosen = if wanted > 0.0 {
        let flipped = placement.flipped().raw(anchor, size, gap);
        if overflow(flipped, bounds, side) < wanted {
            (flipped, placement.flipped())
        } else {
            (preferred, placement)
        }
    } else {
        (preferred, placement)
    };
    (clamp_into(chosen.0, bounds).round_ui(), chosen.1)
}

/// The colour of a popup surface's hairline edge: the foreground at 10%,
/// as shadcn draws it (black in light themes, white in dark).
pub(crate) fn ring_color(theme: &Tokens) -> Color32 {
    with_opacity(theme.foreground, 0.1)
}

/// gpui-kit's popup surface: the popover fill, a hairline ring, the
/// look's [`popover`](crate::Metrics::popover) corners (its radius in
/// gpui-kit's) and a medium shadow, with no padding.
pub(crate) fn surface_frame(theme: &Tokens) -> Frame {
    Frame::new()
        .fill(theme.popover)
        .stroke(Stroke::new(1.0, ring_color(theme)))
        .corner_radius(CornerRadius::from(surface_radius(theme)))
        .shadow(theme.shadows().popover)
}

/// The corner radius of a popover's surface in `theme`.
pub(crate) fn surface_radius(theme: &Tokens) -> f32 {
    theme.shape.metrics.popover.radius.resolve(theme, 0.0)
}

/// The last known size of the area `id`, zero before it was first shown.
pub(crate) fn area_size(ctx: &egui::Context, id: Id) -> Vec2 {
    egui::AreaState::load(ctx, id)
        .and_then(|state| state.size)
        .unwrap_or(Vec2::ZERO)
}

/// Whether [`show_area`] measures the area `id` unseen this frame, as it
/// does in the first frame it appears.
pub(crate) fn measuring(ctx: &egui::Context, id: Id) -> bool {
    let layer = LayerId::new(Order::Foreground, id);
    !ctx.memory(|memory| memory.areas().visible_last_frame(&layer))
}

/// Shows a floating area at `pos` above the app: measured unseen in the
/// first frame it appears, so it can be placed by its real size from the
/// next.
pub(crate) fn show_area<R>(
    ctx: &egui::Context,
    id: Id,
    pos: Pos2,
    kind: UiKind,
    role: egui::Role,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let measuring = measuring(ctx, id);
    Area::new(id)
        .kind(kind)
        .role(role)
        .order(Order::Foreground)
        .fixed_pos(pos)
        .constrain(false)
        .default_size(measuring_size(ctx))
        .sizing_pass(measuring)
        .show(ctx, add)
}

/// The room a floating area is measured in: egui's default width, and the
/// window's height. egui measures an area in its `default_area_size`,
/// 400 points tall, so a scroll area inside (every menu has one) stopped
/// there and a longer menu lost its last rows. The window's height is as
/// tall as any surface is placed, and raising it here leaves egui's own
/// windows and dialogs as they were.
fn measuring_size(ctx: &egui::Context) -> Vec2 {
    let default = ctx.global_style().spacing.default_area_size;
    vec2(default.x, default.y.max(ctx.content_rect().height()))
}

/// The floating surfaces open now, in the order they opened, so a press
/// inside one opened from another does not close the first.
#[derive(Clone, Debug, Default)]
struct Overlays {
    next: u64,
    open: Vec<Overlay>,
}

#[derive(Clone, Copy, Debug)]
struct Overlay {
    id: Id,
    order: u64,
    rect: Rect,
    pass: u64,
}

fn overlays_id() -> Id {
    Id::NULL.with("fastframe-ui-overlays")
}

/// Notes that the surface `id` is open this pass, at `rect` when known.
/// Call it before showing the surface's content, so any surface opened
/// from that content counts as opened after it.
pub(crate) fn note_overlay(ctx: &egui::Context, id: Id, rect: Option<Rect>) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| {
        let overlays = data.get_temp_mut_or_default::<Overlays>(overlays_id());
        overlays.open.retain(|overlay| overlay.pass + 1 >= pass);
        if let Some(overlay) = overlays.open.iter_mut().find(|overlay| overlay.id == id) {
            overlay.pass = pass;
            if let Some(rect) = rect {
                overlay.rect = rect;
            }
        } else {
            overlays.next += 1;
            let order = overlays.next;
            overlays.open.push(Overlay {
                id,
                order,
                rect: rect.unwrap_or(Rect::NOTHING),
                pass,
            });
        }
    });
}

/// Forgets the surface `id`, once it closed.
pub(crate) fn forget_overlay(ctx: &egui::Context, id: Id) {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Overlays>(overlays_id())
            .open
            .retain(|overlay| overlay.id != id);
    });
}

/// Whether a press this frame began outside the surface `id`, outside
/// every surface opened after it and outside `also`.
///
/// Read from the frame's pointer events rather than the pointer's state:
/// a press released in the same frame, as a quick click or a synthetic
/// one arrives, leaves egui no press origin by the time the frame runs.
pub(crate) fn pressed_outside(ctx: &egui::Context, id: Id, also: &[Rect]) -> bool {
    let Some(pos) = ctx.input(|input| {
        input.events.iter().find_map(|event| match event {
            egui::Event::PointerButton {
                pos, pressed: true, ..
            } => Some(*pos),
            _ => None,
        })
    }) else {
        return false;
    };
    if also.iter().any(|rect| rect.contains(pos)) {
        return false;
    }
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|data| {
        let Some(overlays) = data.get_temp::<Overlays>(overlays_id()) else {
            return false;
        };
        let Some(order) = overlays
            .open
            .iter()
            .find(|overlay| overlay.id == id)
            .map(|overlay| overlay.order)
        else {
            return false;
        };
        !overlays.open.iter().any(|overlay| {
            overlay.order >= order && overlay.pass + 1 >= pass && overlay.rect.contains(pos)
        })
    })
}

/// Whether the surface `id` is the last one opened that is still open.
pub(crate) fn is_topmost(ctx: &egui::Context, id: Id) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|data| {
        data.get_temp::<Overlays>(overlays_id())
            .and_then(|overlays| {
                overlays
                    .open
                    .iter()
                    .filter(|overlay| overlay.pass + 1 >= pass)
                    .max_by_key(|overlay| overlay.order)
                    .map(|overlay| overlay.id == id)
            })
            .unwrap_or(false)
    })
}

/// Whether the focused widget was drawn on `layer` last frame.
pub(crate) fn focus_in_layer(ctx: &egui::Context, layer: LayerId) -> bool {
    ctx.memory(|memory| memory.focused())
        .and_then(|id| ctx.read_response(id))
        .is_some_and(|response| response.layer_id == layer)
}

/// Says on `trigger`'s accessibility node whether its popup is open.
pub(crate) fn mark_expanded(response: &Response, open: bool, popup: accesskit::HasPopup) {
    response.ctx.accesskit_node_builder(response.id, |node| {
        node.set_expanded(open);
        node.set_has_popup(popup);
    });
}

/// A popover's open state between frames.
#[derive(Clone, Copy, Debug, Default)]
struct PopoverState {
    open: bool,
    seen: bool,
}

/// A floating panel anchored to a trigger, as gpui-kit's `Popover`. A
/// click on the trigger opens and closes it; Escape, a click outside or
/// [`Ui::close`] inside it closes it, and the keyboard focus goes back to
/// the trigger when it was inside.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Button, Popover, PopoverPlacement};
///
/// let trigger = ui.add(Button::new("Details"));
/// Popover::new()
///     .placement(PopoverPlacement::Bottom)
///     .arrow(true)
///     .show(&trigger, |ui| {
///         ui.label("Anything goes in here.");
///         if ui.button("Done").clicked() {
///             ui.close();
///         }
///     });
/// # }
/// ```
#[must_use = "show it with `popover.show(&trigger, |ui| ...)`"]
#[derive(Debug)]
pub struct Popover<'o> {
    placement: PopoverPlacement,
    gap: Option<f32>,
    arrow: bool,
    default_open: bool,
    open: Option<&'o mut bool>,
    close_on_click_outside: bool,
    secondary: bool,
    plain: bool,
    id: Option<Id>,
}

impl Default for Popover<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'o> Popover<'o> {
    /// A popover below its trigger, lined up with its start.
    pub fn new() -> Self {
        Self {
            placement: PopoverPlacement::BottomStart,
            gap: None,
            arrow: false,
            default_open: false,
            open: None,
            close_on_click_outside: true,
            secondary: false,
            plain: false,
            id: None,
        }
    }

    /// Which side of the trigger it prefers.
    pub fn placement(mut self, placement: PopoverPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// The gap to the trigger, in points, instead of the look's
    /// [`popover_offset`](crate::Metrics::popover_offset).
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Draws an arrow pointing at the trigger.
    pub fn arrow(mut self, arrow: bool) -> Self {
        self.arrow = arrow;
        self
    }

    /// Opens it the first time it is shown.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Keeps the open state in `open` instead of in egui's memory: the
    /// popover shows while it is `true` and sets it to `false` when it
    /// closes itself.
    pub fn open(mut self, open: &'o mut bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether a click outside closes it. On by default.
    pub fn close_on_click_outside(mut self, close: bool) -> Self {
        self.close_on_click_outside = close;
        self
    }

    /// Opens on a secondary (right) click on the trigger instead of a
    /// primary one.
    pub fn secondary_click(mut self) -> Self {
        self.secondary = true;
        self
    }

    /// No fill, ring, shadow or padding: the content draws its own
    /// surface.
    pub fn plain(mut self) -> Self {
        self.plain = true;
        self
    }

    /// Keeps its state under `id` instead of one made from the trigger's.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Shows the popover beside `trigger` while it is open, and returns
    /// what `add` returned.
    pub fn show<R>(
        self,
        trigger: &Response,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> Option<InnerResponse<R>> {
        let ctx = trigger.ctx.clone();
        let id = self
            .id
            .unwrap_or_else(|| trigger.id.with("fastframe-popover"));
        let mut state = ctx
            .data(|data| data.get_temp::<PopoverState>(id))
            .unwrap_or_default();
        if !state.seen {
            state.seen = true;
            state.open = self.default_open;
        }
        let mut open = self.open.as_deref().copied().unwrap_or(state.open);

        let pressed = if self.secondary {
            trigger.secondary_clicked()
        } else {
            trigger.clicked()
        };
        if pressed {
            open = !open;
        }

        let layer = LayerId::new(Order::Foreground, id);
        let mut shown = None;
        let mut return_focus = false;
        if open {
            note_overlay(&ctx, id, None);
            let theme = tokens(&ctx);
            let arrow = if self.arrow { ARROW_DEPTH } else { 0.0 };
            let size = area_size(&ctx, id);
            let (rect, placed) = place(
                trigger.rect,
                size,
                ctx.content_rect(),
                self.placement,
                self.gap.unwrap_or(theme.shape.metrics.popover_offset) + arrow,
            );
            let plain = self.plain;
            let inner = show_area(
                &ctx,
                id,
                rect.min,
                UiKind::Popup,
                egui::Role::Dialog,
                |ui| {
                    ui.scope_builder(UiBuilder::new().closable(), |ui| {
                        if plain {
                            add(ui)
                        } else {
                            surface_frame(&theme)
                                .inner_margin(theme.shape.metrics.popover.margin())
                                .show(ui, |ui| {
                                    ui.visuals_mut().override_text_color =
                                        Some(theme.popover_foreground);
                                    crate::environment::with::<crate::environment::BackdropKey, _>(
                                        ui,
                                        theme.popover,
                                        add,
                                    )
                                })
                                .inner
                        }
                    })
                },
            );
            let closed_inside = inner.inner.response.should_close();
            let response = inner.response;
            note_overlay(&ctx, id, Some(response.rect));
            if self.arrow && !plain {
                paint_arrow(&ctx, layer, response.rect, trigger.rect, placed, &theme);
            }

            let escape = is_topmost(&ctx, id)
                && ctx.input_mut(|input| consume_plain_key(input, Key::Escape));
            let outside = self.close_on_click_outside && pressed_outside(&ctx, id, &[trigger.rect]);
            if escape || closed_inside || outside {
                return_focus = escape || focus_in_layer(&ctx, layer);
                open = false;
            }
            shown = Some(InnerResponse::new(inner.inner.inner, response));
        }
        if !open {
            forget_overlay(&ctx, id);
            if return_focus {
                trigger.request_focus();
            }
        }

        state.open = open;
        if let Some(external) = self.open {
            *external = open;
        }
        ctx.data_mut(|data| data.insert_temp(id, state));
        mark_expanded(trigger, open, accesskit::HasPopup::Dialog);
        shown.filter(|_| open)
    }
}

/// The three points of an arrow on the edge of `surface` facing the
/// trigger, aimed at the point of `trigger` its placement lines up with
/// and kept clear of the surface's rounded corners.
pub(crate) fn arrow_points(
    surface: Rect,
    trigger: Rect,
    placement: PopoverPlacement,
    depth: f32,
    radius: f32,
) -> [Pos2; 3] {
    let side = placement.side();
    let target = match (side, placement.along()) {
        (Side::Left | Side::Right, _) => trigger.center().y,
        (_, Along::Start) => trigger.left(),
        (_, Along::Center) => trigger.center().x,
        (_, Along::End) => trigger.right(),
    };
    let (start, end) = match side {
        Side::Left | Side::Right => (surface.top(), surface.bottom()),
        Side::Top | Side::Bottom => (surface.left(), surface.right()),
    };
    let half = depth.min((end - start) * 0.5);
    let inset = (radius + half).min((end - start) * 0.5);
    let center = target.clamp(start + inset, end - inset);
    match side {
        Side::Bottom => [
            pos2(center - half, surface.top()),
            pos2(center, surface.top() - depth),
            pos2(center + half, surface.top()),
        ],
        Side::Top => [
            pos2(center - half, surface.bottom()),
            pos2(center, surface.bottom() + depth),
            pos2(center + half, surface.bottom()),
        ],
        Side::Right => [
            pos2(surface.left(), center - half),
            pos2(surface.left() - depth, center),
            pos2(surface.left(), center + half),
        ],
        Side::Left => [
            pos2(surface.right(), center - half),
            pos2(surface.right() + depth, center),
            pos2(surface.right(), center + half),
        ],
    }
}

fn paint_arrow(
    ctx: &egui::Context,
    layer: LayerId,
    surface: Rect,
    trigger: Rect,
    placement: PopoverPlacement,
    theme: &Tokens,
) {
    let points = arrow_points(
        surface,
        trigger,
        placement,
        ARROW_DEPTH,
        surface_radius(theme),
    );
    let painter = ctx.layer_painter(layer);
    painter.add(Shape::convex_polygon(
        points.to_vec(),
        theme.popover,
        Stroke::NONE,
    ));
    // Cover the ring where the arrow joins the surface, then draw its two
    // slopes in the ring's colour.
    let join = match placement.side() {
        Side::Top | Side::Bottom => Rect::from_center_size(
            pos2(points[1].x, points[0].y),
            vec2(points[2].x - points[0].x - 2.0, 2.0),
        ),
        Side::Left | Side::Right => Rect::from_center_size(
            pos2(points[0].x, points[1].y),
            vec2(2.0, points[2].y - points[0].y - 2.0),
        ),
    };
    painter.rect_filled(join, 0.0, theme.popover);
    painter.add(Shape::line(
        points.to_vec(),
        Stroke::new(1.0, ring_color(theme)),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))
    }

    #[test]
    fn a_popover_opens_below_lined_up_with_the_start() {
        let trigger = Rect::from_min_size(pos2(100.0, 100.0), vec2(80.0, 32.0));
        let (rect, placed) = place(
            trigger,
            vec2(200.0, 100.0),
            screen(),
            PopoverPlacement::BottomStart,
            4.0,
        );
        assert_eq!(placed, PopoverPlacement::BottomStart);
        assert_eq!(rect.min, pos2(100.0, 136.0));
    }

    #[test]
    fn centred_and_end_placements_line_up() {
        let trigger = Rect::from_min_size(pos2(300.0, 100.0), vec2(100.0, 32.0));
        let size = vec2(200.0, 50.0);
        let (bottom, _) = place(trigger, size, screen(), PopoverPlacement::Bottom, 4.0);
        assert_eq!(bottom.center().x, trigger.center().x);
        let (end, _) = place(trigger, size, screen(), PopoverPlacement::BottomEnd, 4.0);
        assert_eq!(end.right(), trigger.right());
        let (right, _) = place(trigger, size, screen(), PopoverPlacement::Right, 4.0);
        assert_eq!(right.left(), trigger.right() + 4.0);
        assert_eq!(right.center().y, trigger.center().y);
    }

    #[test]
    fn a_popover_flips_when_its_side_has_no_room() {
        let trigger = Rect::from_min_size(pos2(100.0, 540.0), vec2(80.0, 32.0));
        let (rect, placed) = place(
            trigger,
            vec2(200.0, 100.0),
            screen(),
            PopoverPlacement::BottomStart,
            4.0,
        );
        assert_eq!(placed, PopoverPlacement::TopStart);
        assert_eq!(rect.bottom(), 536.0);

        let left = Rect::from_min_size(pos2(10.0, 300.0), vec2(40.0, 20.0));
        let (_, placed) = place(
            left,
            vec2(100.0, 40.0),
            screen(),
            PopoverPlacement::Left,
            4.0,
        );
        assert_eq!(placed, PopoverPlacement::Right);
    }

    #[test]
    fn a_popover_stays_on_its_side_when_neither_fits() {
        let trigger = Rect::from_min_size(pos2(100.0, 280.0), vec2(80.0, 32.0));
        let (rect, placed) = place(
            trigger,
            vec2(200.0, 500.0),
            screen(),
            PopoverPlacement::BottomStart,
            4.0,
        );
        // Neither side fits; the one with less overflow wins and the rect is
        // slid back into the window.
        assert_eq!(placed, PopoverPlacement::BottomStart);
        assert!(rect.bottom() <= 592.0);
        assert!(rect.top() >= 8.0);
    }

    #[test]
    fn a_popover_slides_along_its_side_to_stay_in_the_window() {
        let trigger = Rect::from_min_size(pos2(740.0, 100.0), vec2(50.0, 32.0));
        let (rect, _) = place(
            trigger,
            vec2(200.0, 100.0),
            screen(),
            PopoverPlacement::BottomStart,
            4.0,
        );
        assert_eq!(rect.right(), 792.0);
    }

    #[test]
    fn the_arrow_aims_at_the_trigger_and_clears_the_corners() {
        let surface = Rect::from_min_size(pos2(100.0, 140.0), vec2(200.0, 100.0));
        let trigger = Rect::from_min_size(pos2(150.0, 100.0), vec2(100.0, 32.0));
        let points = arrow_points(surface, trigger, PopoverPlacement::Bottom, 6.0, 6.0);
        assert_eq!(points[1], pos2(200.0, 134.0));
        let start = arrow_points(surface, trigger, PopoverPlacement::BottomStart, 6.0, 6.0);
        // The trigger's start is past the corner, so the arrow stops 12 in.
        assert_eq!(start[1].x, 150.0);
        let tight = arrow_points(surface, trigger, PopoverPlacement::TopStart, 6.0, 60.0);
        assert_eq!(tight[1].x, 166.0);
        assert_eq!(tight[1].y, 246.0);
    }

    #[test]
    fn the_surface_ring_follows_the_foreground() {
        let light = Tokens::light();
        assert_eq!(ring_color(&light), with_opacity(light.foreground, 0.1));
        assert_eq!(surface_frame(&light).fill, light.popover);
    }

    fn click_at(ctx: &egui::Context, pos: Pos2, run: &mut impl FnMut(&mut Ui)) {
        for pressed in [true, false] {
            let input = egui::RawInput {
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| run(ui));
            output.textures_delta.clear();
        }
    }

    fn frame(ctx: &egui::Context, input: egui::RawInput, run: &mut impl FnMut(&mut Ui)) {
        let mut output = ctx.run_ui(input, |ui| run(ui));
        output.textures_delta.clear();
    }

    #[test]
    fn a_popover_opens_on_click_and_closes_on_escape_or_a_click_outside() {
        use std::cell::Cell;
        let ctx = egui::Context::default();
        let open = Cell::new(false);
        let trigger_rect = Cell::new(Rect::NOTHING);
        let mut run = |ui: &mut Ui| {
            let trigger = ui.add(crate::Button::new("Open"));
            trigger_rect.set(trigger.rect);
            open.set(
                Popover::new()
                    .show(&trigger, |ui| ui.label("Hello"))
                    .is_some(),
            );
        };
        frame(&ctx, egui::RawInput::default(), &mut run);
        assert!(!open.get());
        click_at(&ctx, trigger_rect.get().center(), &mut run);
        assert!(open.get());
        frame(&ctx, egui::RawInput::default(), &mut run);
        assert!(open.get());
        let escape = egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        frame(&ctx, escape, &mut run);
        assert!(!open.get());
        click_at(&ctx, trigger_rect.get().center(), &mut run);
        assert!(open.get());
        frame(&ctx, egui::RawInput::default(), &mut run);
        click_at(&ctx, pos2(700.0, 500.0), &mut run);
        assert!(!open.get());
    }

    #[test]
    fn a_controlled_popover_follows_its_bool() {
        let ctx = egui::Context::default();
        let mut open = true;
        let mut shown = false;
        let mut run = |ui: &mut Ui| {
            let trigger = ui.add(crate::Button::new("Open"));
            shown = Popover::new()
                .open(&mut open)
                .show(&trigger, |ui| ui.label("Hello"))
                .is_some();
        };
        frame(&ctx, egui::RawInput::default(), &mut run);
        assert!(shown);
    }

    #[test]
    fn shift_escape_leaves_a_popover_open() {
        use std::cell::Cell;
        let ctx = egui::Context::default();
        let open = Cell::new(false);
        let trigger_rect = Cell::new(Rect::NOTHING);
        let mut run = |ui: &mut Ui| {
            let trigger = ui.add(crate::Button::new("Open"));
            trigger_rect.set(trigger.rect);
            open.set(
                Popover::new()
                    .show(&trigger, |ui| ui.label("Hello"))
                    .is_some(),
            );
        };
        frame(&ctx, egui::RawInput::default(), &mut run);
        click_at(&ctx, trigger_rect.get().center(), &mut run);
        frame(&ctx, egui::RawInput::default(), &mut run);
        assert!(open.get());
        let escape = |modifiers| egui::RawInput {
            events: vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        };
        frame(&ctx, escape(egui::Modifiers::SHIFT), &mut run);
        assert!(open.get());
        frame(&ctx, escape(egui::Modifiers::NONE), &mut run);
        assert!(!open.get());
    }
}
