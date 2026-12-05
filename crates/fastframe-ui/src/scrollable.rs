//! Scroll areas with gpui-kit's thin overlay scrollbars.

use egui::scroll_area::{ScrollAreaOutput, ScrollBarVisibility};
use egui::{
    Color32, CornerRadius, Id, IdSalt, Rect, Response, Role, ScrollArea, Sense, Ui, Vec2, Vec2b,
    WidgetInfo, pos2, vec2,
};

use crate::{Tokens, tokens};

/// How wide a scrollbar's track is: the thumb at its widest plus its inset
/// on both sides.
pub(crate) const TRACK_WIDTH: f32 = 16.0;
/// The thumb's width at rest.
const THUMB_WIDTH: f32 = 6.0;
/// The thumb's width under the pointer or while dragged.
const THUMB_ACTIVE_WIDTH: f32 = 8.0;
/// How far the thumb sits from the track's edges.
const THUMB_INSET: f32 = 4.0;
/// The shortest a thumb gets, however long the content.
const MIN_THUMB_LENGTH: f32 = 48.0;
/// How long a scrollbar stays after the last scroll, in seconds.
const IDLE: f64 = 2.0;
/// How long a scrollbar takes to fade away, in seconds.
const EXIT: f32 = 0.5;
/// How far an edge fade reaches, in points.
const FADE_SIZE: f32 = 24.0;

/// When a [`Scrollable`]'s scrollbars show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScrollbarMode {
    /// While scrolling and for two seconds after, or while the pointer is on
    /// the bar. The default, as in gpui-kit.
    #[default]
    Scrolling,
    /// While the pointer is over the scroll area, once it has moved or
    /// turned the wheel there: content that appears under a resting
    /// pointer does not show it. It fades in and out in egui's animation
    /// time (`Style::animation_time`, 0.2 s), as egui's floating bars do.
    Hover,
    /// Always, whenever the content overflows.
    Always,
    /// Never. The content still scrolls with the wheel, keys and touch.
    Hidden,
}

/// An [`egui::ScrollArea`] drawn with gpui-kit's scrollbars: thin thumbs in
/// the theme's scrollbar colours, floating over the content, that fade in
/// while scrolling and widen under the pointer.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Scrollable, ScrollbarMode};
///
/// Scrollable::vertical()
///     .max_height(200.0)
///     .show(ui, |ui| {
///         for index in 0..50 {
///             ui.label(format!("Row {index}"));
///         }
///     });
///
/// // A chip row that scrolls with the plain wheel and fades its clipped edge.
/// Scrollable::horizontal()
///     .mode(ScrollbarMode::Hidden)
///     .edge_fade()
///     .show(ui, |ui| ui.horizontal(|ui| ui.label("Chips")));
/// # }
/// ```
#[must_use = "show it with `.show(ui, |ui| ...)`"]
#[derive(Debug)]
pub struct Scrollable {
    area: ScrollArea,
    axes: Vec2b,
    mode: ScrollbarMode,
    edge_fade: Option<f32>,
    autoscroll: bool,
    wheel_step: Option<f32>,
    only_direction: bool,
    offset: Option<Vec2>,
    salt: IdSalt,
}

/// Room kept clear at the ends of the scrollbars, for a sticky header or
/// footer over the content.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Insets {
    pub(crate) top: f32,
    pub(crate) bottom: f32,
    pub(crate) left: f32,
    /// The bars the area leaves room of their own, which nothing scrolls
    /// under: the one along the bottom (`x`) and down the right (`y`).
    pub(crate) clear: Vec2b,
}

impl Scrollable {
    /// Scrolls up and down.
    pub fn vertical() -> Self {
        Self::with_axes(ScrollArea::vertical(), Vec2b::new(false, true))
    }

    /// Scrolls sideways.
    pub fn horizontal() -> Self {
        Self::with_axes(ScrollArea::horizontal(), Vec2b::new(true, false))
    }

    /// Scrolls both ways.
    pub fn both() -> Self {
        Self::with_axes(ScrollArea::both(), Vec2b::TRUE)
    }

    fn with_axes(area: ScrollArea, axes: Vec2b) -> Self {
        Self {
            area,
            axes,
            mode: ScrollbarMode::default(),
            edge_fade: None,
            autoscroll: false,
            wheel_step: None,
            only_direction: false,
            offset: None,
            salt: IdSalt::new("scroll_area"),
        }
    }

    /// When the scrollbars show.
    pub fn mode(mut self, mode: ScrollbarMode) -> Self {
        self.mode = mode;
        self
    }

    /// Fades the content into the background at an edge while more of it
    /// lies beyond that edge, as ZapFast's, TonePush's and Spotifast's
    /// lists and chip rows do: 24 points deep, deepening as the first
    /// points scroll past. The background is the nearest [`egui::Frame`]'s
    /// fill. Not calling this keeps egui's style.
    pub fn edge_fade(self) -> Self {
        self.edge_fade_size(FADE_SIZE)
    }

    /// [`edge_fade`](Self::edge_fade) this many points deep; zero turns
    /// the fade off.
    pub fn edge_fade_size(mut self, points: f32) -> Self {
        self.edge_fade = Some(points.max(0.0));
        self
    }

    /// Scrolls while a drag held inside the area nears its top or bottom
    /// edge, faster the nearer and past it, up to 1350 points a second
    /// whatever the frame rate, so a row can be dragged to a place out of
    /// view (Spotifast's queue, ZapFast's drag selection). Only for
    /// vertical scrolling; dragging the scrollbar does not count.
    pub fn autoscroll_while_dragging(mut self) -> Self {
        self.autoscroll = true;
        self
    }

    /// Moves exactly `points` per mouse wheel notch, as Spotifast's lists
    /// do, so a mouse wheel steps whole rows. A trackpad still scrolls
    /// smoothly, and glides on after the fingers lift where
    /// fastframe-scroll adds the glide: egui's `smooth_scroll_delta` from
    /// it is left alone. Only for vertical scrolling.
    pub fn wheel_step(mut self, points: f32) -> Self {
        self.wheel_step = Some(points.max(1.0));
        self
    }

    /// Scrolls a one-way area with the plain wheel too, for a horizontal
    /// chip row on a mouse with no sideways wheel.
    pub fn wheel_scrolls_only_direction(mut self) -> Self {
        self.only_direction = true;
        self
    }

    /// A salt for the area's id, when several share a parent.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.salt = IdSalt::new(salt);
        self
    }

    /// At most this tall, in points. Content taller than this scrolls at
    /// this height, even where the surrounding layout offers less room (a
    /// row of other widgets); shorter content takes only its own height.
    pub fn max_height(mut self, height: f32) -> Self {
        self.area = self.area.max_height(height).min_scrolled_height(height);
        self
    }

    /// At most this wide, in points.
    pub fn max_width(mut self, width: f32) -> Self {
        self.area = self.area.max_width(width);
        self
    }

    /// Whether the area shrinks to its content on each axis (`true` by
    /// default, as egui's).
    pub fn auto_shrink(mut self, shrink: impl Into<Vec2b>) -> Self {
        self.area = self.area.auto_shrink(shrink);
        self
    }

    /// Keeps the view at the bottom as content grows, while it is there.
    pub fn stick_to_bottom(mut self, stick: bool) -> Self {
        self.area = self.area.stick_to_bottom(stick);
        self
    }

    /// Scrolls to this offset this frame.
    pub fn scroll_offset(mut self, offset: Vec2) -> Self {
        self.offset = Some(offset);
        self
    }

    /// Scrolls vertically to this offset this frame.
    pub fn vertical_scroll_offset(mut self, offset: f32) -> Self {
        let x = self.offset.map_or(0.0, |offset| offset.x);
        self.offset = Some(vec2(x, offset));
        self
    }

    /// Any other [`egui::ScrollArea`] option.
    pub fn area(mut self, configure: impl FnOnce(ScrollArea) -> ScrollArea) -> Self {
        self.area = configure(self.area);
        self
    }

    /// Shows the content.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> ScrollAreaOutput<R> {
        self.show_viewport(ui, |ui, _| add(ui))
    }

    /// Shows the content, telling it which part of it is visible so it can
    /// lay out only that part.
    pub fn show_viewport<R>(
        self,
        ui: &mut Ui,
        add: impl FnOnce(&mut Ui, Rect) -> R,
    ) -> ScrollAreaOutput<R> {
        let Self {
            area,
            axes,
            mode,
            edge_fade,
            autoscroll,
            wheel_step,
            only_direction,
            offset,
            salt,
        } = self;
        // Last frame's thumb drag, so this frame shows where the thumb was
        // dragged to.
        let id = area_id(ui, salt);
        let pending_id = id.with("fastframe_pending_offset");
        let pending: Option<Vec2> = ui.data_mut(|data| data.remove_temp(pending_id));
        let mut area = area
            .id_salt(salt)
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden);
        if let Some(offset) = offset.or(pending) {
            area = area.scroll_offset(offset);
        }
        // Change the style for this area only, without a child `Ui` whose
        // id would move with whatever is laid out before it.
        let outer_scroll = ui.spacing().scroll;
        let outer_only_direction = ui.style().always_scroll_the_only_direction;
        // egui fades floating bars in and out as the pointer comes onto
        // the area and leaves it, hidden or not: a dozen frames each way
        // with nothing to see. Hidden bars that are not floating take no
        // room either.
        ui.spacing_mut().scroll.floating = false;
        if let Some(size) = edge_fade {
            ui.spacing_mut().scroll.fade = egui::style::ScrollFadeStyle {
                strength: if size > 0.0 { 1.0 } else { 0.0 },
                size,
            };
        }
        if only_direction {
            ui.style_mut().always_scroll_the_only_direction = true;
        }
        let output = area.show_viewport(ui, |ui, viewport| {
            // Nested areas get the app's own style back.
            ui.spacing_mut().scroll = outer_scroll;
            ui.style_mut().always_scroll_the_only_direction = outer_only_direction;
            if let Some(step) = wheel_step {
                step_wheel(ui, step);
            }
            if autoscroll {
                scroll_while_dragging(ui, id);
            }
            add(ui, viewport)
        });
        ui.spacing_mut().scroll = outer_scroll;
        ui.style_mut().always_scroll_the_only_direction = outer_only_direction;

        let dragged = paint_bars(ui, &output, axes, mode);
        if let Some(offset) = dragged {
            ui.data_mut(|data| data.insert_temp(pending_id, offset));
            ui.ctx().request_repaint();
        }
        output
    }
}

/// How near the top or bottom edge a drag starts scrolling, in points.
const AUTOSCROLL_EDGE: f32 = 48.0;
/// How fast a drag at the very edge scrolls, in points a second.
const AUTOSCROLL_SPEED: f32 = 900.0;

/// Scrolls the area being built while a drag that started inside it is
/// held near or past its top or bottom edge.
fn scroll_while_dragging(ui: &Ui, area: Id) {
    let Some(dragged) = ui.ctx().dragged_id() else {
        return;
    };
    // The scrollbars' own thumbs scroll the area themselves.
    if dragged == area.with(("fastframe_scrollbar", 0usize))
        || dragged == area.with(("fastframe_scrollbar", 1usize))
    {
        return;
    }
    let viewport = ui.clip_rect();
    let (pointer, origin, dt) = ui.input(|input| {
        (
            input.pointer.latest_pos(),
            input.pointer.press_origin(),
            input.stable_dt.min(0.05),
        )
    });
    let (Some(pointer), Some(origin)) = (pointer, origin) else {
        return;
    };
    if !ui.is_enabled() || !viewport.contains(origin) || !viewport.x_range().contains(pointer.x) {
        return;
    }
    let speed = autoscroll_speed(pointer.y, viewport.top(), viewport.bottom());
    if speed != 0.0 {
        ui.scroll_with_delta_animation(vec2(0.0, speed * dt), egui::style::ScrollAnimation::none());
        ui.ctx().request_repaint();
    }
}

/// How fast to scroll, in points a second, with the pointer at `y` over a
/// view from `top` to `bottom`: positive scrolls up. Zero away from the
/// edges; the full speed at an edge; half as much again past it.
pub(crate) fn autoscroll_speed(y: f32, top: f32, bottom: f32) -> f32 {
    let edge = AUTOSCROLL_EDGE.min((bottom - top) / 2.0);
    if edge <= 0.0 {
        return 0.0;
    }
    let strength = if y < top + edge {
        (top + edge - y) / edge
    } else if y > bottom - edge {
        -(y - bottom + edge) / edge
    } else {
        return 0.0;
    };
    strength.clamp(-1.5, 1.5) * AUTOSCROLL_SPEED
}

/// How near the end of its content a [`Scrollable`] asks for more, by
/// default, in points.
const LOAD_MORE_DISTANCE: f32 = 900.0;

/// Modifiers on what a [`Scrollable`] (or any [`egui::ScrollArea`])
/// showed.
pub trait ScrollOutputExt: Sized {
    /// Calls `load` while the end of the content is within 900 points of
    /// the bottom of the view, or the content does not fill it, as
    /// Spotifast's paged lists do: ask for the next page there. It is
    /// called every frame until the content grows, so ignore it while a
    /// page is on its way.
    ///
    /// ```
    /// # fn ui(ui: &mut egui::Ui, rows: &mut usize, loading: &mut bool) {
    /// use fastframe_ui::{ScrollOutputExt, Scrollable};
    ///
    /// Scrollable::vertical()
    ///     .max_height(300.0)
    ///     .show(ui, |ui| {
    ///         for row in 0..*rows {
    ///             ui.label(format!("Song {row}"));
    ///         }
    ///     })
    ///     .load_more(|| *loading = true);
    /// # }
    /// ```
    fn load_more(self, load: impl FnOnce()) -> Self {
        self.load_more_within(LOAD_MORE_DISTANCE, load)
    }

    /// [`load_more`](Self::load_more), when the end is within `distance`
    /// points of the view.
    fn load_more_within(self, distance: f32, load: impl FnOnce()) -> Self;
}

impl<R> ScrollOutputExt for ScrollAreaOutput<R> {
    fn load_more_within(self, distance: f32, load: impl FnOnce()) -> Self {
        let below = self.content_size.y - self.state.clamped_offset().y - self.inner_rect.height();
        if below < distance {
            load();
        }
        self
    }
}

/// Scrolls the area being built by whole steps of `step` points for the
/// notches a mouse wheel turns over it, and keeps those notches from
/// scrolling it or an outer area again. A trackpad's points, and the glide
/// fastframe-scroll adds after the fingers lift, are left in egui's
/// `smooth_scroll_delta`, which scrolls the area by them as they come.
fn step_wheel(ui: &mut Ui, step: f32) {
    let clip = ui.clip_rect();
    let hovered = ui.rect_contains_pointer(clip);
    if !hovered {
        return;
    }
    let (lines, points) = wheel_input(ui);
    let id = ui.scope_id().with("fastframe_wheel_carry");
    let (carry, stepping) = ui
        .data(|data| data.get_temp::<(f32, bool)>(id))
        .unwrap_or_default();
    let stepping = wheel_steps(stepping, lines, points);
    if !stepping {
        ui.data_mut(|data| data.insert_temp(id, (0.0_f32, false)));
        return;
    }
    let (turned, carry) = notches(carry, lines, 0.0);
    ui.data_mut(|data| data.insert_temp(id, (carry, true)));
    // egui spreads a notch's points over the next few frames: they are the
    // step's, already taken.
    ui.input_mut(|input| input.smooth_scroll_delta.y = 0.0);
    if turned != 0 {
        ui.scroll_with_delta_animation(
            vec2(0.0, turned as f32 * step),
            egui::style::ScrollAnimation::none(),
        );
    }
}

/// Whether a stepped area's wheel input moves it in steps: a mouse wheel's
/// lines do and a trackpad's points do not. A frame with neither (egui
/// still spreading a notch, or a glide after the fingers lift) keeps what
/// the latest input was.
pub(crate) fn wheel_steps(was: bool, lines: f32, points: f32) -> bool {
    if lines != 0.0 {
        true
    } else if points != 0.0 {
        false
    } else {
        was
    }
}

/// This frame's wheel turns: whole lines (a notch each, however many lines
/// the system multiplies it into) and smooth points.
fn wheel_input(ui: &Ui) -> (f32, f32) {
    ui.input(|input| {
        let mut lines = 0.0f32;
        let mut points = 0.0f32;
        for event in &input.events {
            if let egui::Event::MouseWheel { unit, delta, .. } = event {
                match unit {
                    egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => {
                        lines += if delta.y.abs() >= 1.0 {
                            delta.y.signum()
                        } else {
                            delta.y
                        };
                    }
                    egui::MouseWheelUnit::Point => points += delta.y,
                }
            }
        }
        (lines, points)
    })
}

/// Points of smooth scrolling that make one notch.
const NOTCH: f32 = 50.0;

/// Whole notches turned, up being positive, given what was carried over
/// from earlier frames, and what to carry on. A mouse's detent is one
/// notch however many lines the system says it is (Windows says three);
/// a free-spinning wheel's fractional lines and a trackpad's points add up
/// to the same steps, fifty points to a notch.
pub(crate) fn notches(carry: f32, lines: f32, points: f32) -> (i32, f32) {
    let total = carry + points + lines * NOTCH;
    let notches = (total / NOTCH).trunc();
    (notches as i32, total - notches * NOTCH)
}

/// Whole wheel notches turned over `response` since last asked, up being
/// positive, for a control that steps by notches (a slider, a stepper, a
/// list that moves one row per notch), as Spotifast's do.
pub fn wheel_notches(ui: &Ui, response: &Response) -> i32 {
    if !response.hovered() {
        return 0;
    }
    let (lines, points) = wheel_input(ui);
    let id = response.id.with("fastframe_wheel_notches");
    let carry = ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(0.0);
    let (turned, carry) = notches(carry, lines, points);
    ui.data_mut(|data| data.insert_temp(id, carry));
    turned
}

/// Where a scrollbar's thumb sits along its track, following gpui-kit's
/// `ThumbGeometry`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Thumb {
    /// Where the track starts.
    origin: f32,
    /// The gap kept at each end of the thumb.
    inset: f32,
    /// The drawn thumb's length.
    pub(crate) length: f32,
    /// How far the thumb travels.
    travel: f32,
    /// How far the content scrolls.
    extent: f32,
}

impl Thumb {
    /// The thumb of a track `track` long starting at `origin`, over a
    /// viewport `viewport` long showing content `content` long.
    pub(crate) fn new(origin: f32, track: f32, viewport: f32, content: f32) -> Self {
        let track = track.max(0.0);
        let logical = (viewport / content.max(1.0) * track)
            .max(MIN_THUMB_LENGTH)
            .min(track);
        let inset = THUMB_INSET.clamp(0.0, logical / 2.0);
        Self {
            origin,
            inset,
            length: logical - inset * 2.0,
            travel: track - logical,
            extent: (content - viewport).max(0.0),
        }
    }

    /// Where the drawn thumb starts at scroll `offset`.
    pub(crate) fn start(self, offset: f32) -> f32 {
        let fraction = if self.extent > 0.0 {
            (offset / self.extent).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.origin + self.inset + fraction * self.travel
    }

    /// The scroll offset that puts the thumb's start at `position`, less
    /// where on the thumb it was grabbed.
    pub(crate) fn offset(self, position: f32, grab: f32) -> f32 {
        if self.travel <= 0.0 {
            return 0.0;
        }
        self.extent * ((position - self.origin - self.inset - grab) / self.travel).clamp(0.0, 1.0)
    }
}

/// What a scrollbar remembers between frames.
#[derive(Clone, Copy, Debug, Default)]
struct BarMemory {
    last_offset: Vec2,
    last_scroll: f64,
    /// Where on the thumb it was grabbed, while dragged.
    grab: Option<f32>,
    /// The pointer has moved, or turned the wheel, over the area since it
    /// last came over it: a Hover-mode bar shows only then.
    pointer_moved: bool,
}

/// Whether a scrollbar should show now, in `mode`.
pub(crate) fn wants_bar(
    mode: ScrollbarMode,
    since_scroll: f64,
    over_area: bool,
    over_bar: bool,
    dragging: bool,
) -> bool {
    match mode {
        ScrollbarMode::Always => true,
        ScrollbarMode::Hidden => false,
        ScrollbarMode::Hover => over_area || dragging,
        ScrollbarMode::Scrolling => since_scroll < IDLE || over_bar || dragging,
    }
}

/// The thumb's colour: the theme's thumb, brighter under the pointer or
/// while dragged.
pub(crate) fn thumb_color(theme: &Tokens, active: bool) -> Color32 {
    if active {
        theme.scrollbar.thumb_hover
    } else {
        theme.scrollbar.thumb
    }
}

/// Paints the overlay scrollbars of `output` and handles dragging them.
/// Returns the offset a drag or a track click asks for.
fn paint_bars<R>(
    ui: &mut Ui,
    output: &ScrollAreaOutput<R>,
    axes: Vec2b,
    mode: ScrollbarMode,
) -> Option<Vec2> {
    let bars = Bars {
        id: output.id,
        inner: output.inner_rect,
        content: output.content_size,
        offset: output.state.clamped_offset(),
    };
    paint_bars_at(ui, bars, axes, mode, Insets::default(), &paint_bar)
}

/// Where one scrollbar is drawn this frame and what the pointer is doing
/// to it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BarLook {
    /// The room along the edge the bar takes.
    pub(crate) track: Rect,
    /// The thumb, as wide as it is now (wider under the pointer).
    pub(crate) thumb: Rect,
    /// How wide the thumb is across the bar.
    pub(crate) thickness: f32,
    pub(crate) vertical: bool,
    /// The pointer is on the bar.
    pub(crate) hovered: bool,
    /// The thumb is being dragged.
    pub(crate) pressed: bool,
    /// How far it has faded in, from 0 to 1.
    pub(crate) opacity: f32,
    /// The area leaves the bar room of its own: nothing scrolls under it.
    pub(crate) clear: bool,
}

/// Paints a scrollbar as gpui-kit does: a round thumb in the theme's thumb
/// colour, brighter under the pointer, floating over the content, and the
/// theme's track behind it only where the area leaves the bar room of its
/// own, so the track never covers what scrolls.
pub(crate) fn paint_bar(painter: &egui::Painter, theme: &Tokens, bar: &BarLook) {
    let track_color = crate::color::with_opacity(theme.scrollbar.track, bar.opacity);
    if bar.clear && track_color.a() > 0 {
        painter.rect_filled(bar.track, CornerRadius::ZERO, track_color);
    }
    let radius = theme.shape.radius.min(bar.thickness / 2.0);
    painter.rect_filled(
        bar.thumb,
        CornerRadius::from(radius),
        crate::color::with_opacity(thumb_color(theme, bar.hovered || bar.pressed), bar.opacity),
    );
}

/// Where a scroll area's bars go: the area's id, its rect, the size of
/// its content and how far it is scrolled.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bars {
    pub(crate) id: Id,
    pub(crate) inner: Rect,
    pub(crate) content: Vec2,
    pub(crate) offset: Vec2,
}

/// [`paint_bars`] for a scroll area drawn by something else, such as the
/// table's egui_table, each bar painted by `paint`. Returns the offset a
/// drag or a track click asks for.
pub(crate) fn paint_bars_at(
    ui: &mut Ui,
    bars: Bars,
    axes: Vec2b,
    mode: ScrollbarMode,
    insets: Insets,
    paint: &dyn Fn(&egui::Painter, &Tokens, &BarLook),
) -> Option<Vec2> {
    let theme = tokens(ui.ctx());
    let Bars {
        id: area,
        inner,
        content,
        offset,
    } = bars;
    let memory_id = area.with("fastframe_scrollbar");
    let mut memory: BarMemory = ui.data(|data| data.get_temp(memory_id)).unwrap_or_default();
    let now = ui.input(|input| input.time);
    if (offset - memory.last_offset).length() > 0.5 {
        memory.last_scroll = now;
        memory.last_offset = offset;
    } else if memory.last_scroll == 0.0 {
        // Nothing scrolled yet: stay hidden until something does.
        memory.last_scroll = -IDLE;
    }
    let overflows = [
        axes.x && content.x > inner.width() + 0.5,
        axes.y && content.y > inner.height() + 0.5,
    ];
    let reduced = crate::spinner::reduced_motion(ui);
    // Over the area only once the pointer moves or turns the wheel there:
    // content that appears under a resting pointer (a list as a dialog over
    // it closes, a page as it loads) is not the pointer coming over it.
    let over_area = ui.rect_contains_pointer(inner);
    if !over_area {
        memory.pointer_moved = false;
    } else if ui.input(|input| {
        input.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::PointerMoved(_) | egui::Event::MouseWheel { .. }
            )
        })
    }) {
        memory.pointer_moved = true;
    }
    let over_area = over_area && memory.pointer_moved;
    let mut wanted = None;

    for axis in [1usize, 0] {
        if !overflows[axis] {
            continue;
        }
        let vertical = axis == 1;
        let bar = if vertical {
            Rect::from_min_max(
                pos2(inner.right() - TRACK_WIDTH, inner.top() + insets.top),
                pos2(inner.right(), inner.bottom() - insets.bottom),
            )
        } else {
            // Into the corner, over the vertical bar's end, as egui's
            // floating bars run.
            Rect::from_min_max(
                pos2(inner.left() + insets.left, inner.bottom() - TRACK_WIDTH),
                pos2(inner.right(), inner.bottom() - insets.bottom),
            )
        };
        if bar.width() <= 0.0 || bar.height() <= 0.0 {
            continue;
        }
        let id = area.with(("fastframe_scrollbar", axis));
        let sense = if mode == ScrollbarMode::Hidden {
            Sense::hover()
        } else {
            Sense::click_and_drag()
        };
        let response = ui.interact(bar, id, sense);
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ScrollBar, ui.is_enabled(), "");
            let extent = (content[axis] - inner.size()[axis]).max(1.0);
            info.value = Some(f64::from(offset[axis] / extent * 100.0));
            info
        });
        // The part that scrolls, of the view and of the content alike:
        // a sticky header, footer or fixed columns are in both.
        let kept = if vertical {
            insets.top + insets.bottom
        } else {
            insets.left
        };
        let (origin, track) = if vertical {
            (bar.top(), bar.height())
        } else {
            (bar.left(), bar.width())
        };
        let viewport = inner.size()[axis] - kept;
        let thumb = Thumb::new(origin, track, viewport, content[axis] - kept);
        let start = thumb.start(offset[axis]);
        let thumb_span = start..=start + thumb.length;
        let pointer = response.interact_pointer_pos().or(response.hover_pos());
        let along = |pos: egui::Pos2| if vertical { pos.y } else { pos.x };
        let on_thumb = pointer.is_some_and(|pos| thumb_span.contains(&along(pos)));

        if response.drag_started() {
            // Where the press was, not where egui decided it was a drag:
            // the points the pointer moved before then scroll as well.
            let pressed = ui.input(|input| input.pointer.press_origin());
            memory.grab = Some(pressed.or(pointer).map_or(thumb.length / 2.0, |pos| {
                if thumb_span.contains(&along(pos)) {
                    along(pos) - start
                } else {
                    thumb.length / 2.0
                }
            }));
        }
        let dragging = response.dragged() && memory.grab.is_some();
        if dragging && let (Some(pos), Some(grab)) = (pointer, memory.grab) {
            let mut target = offset;
            target[axis] = thumb.offset(along(pos), grab);
            wanted = Some(target);
        } else if response.clicked()
            && !on_thumb
            && let Some(pos) = pointer
        {
            // A click on the track pages toward it.
            let mut target = offset;
            let page = viewport * 0.9;
            target[axis] = if along(pos) < start {
                offset[axis] - page
            } else {
                offset[axis] + page
            }
            .clamp(0.0, (content[axis] - inner.size()[axis]).max(0.0));
            wanted = Some(target);
        }
        if response.drag_stopped() {
            memory.grab = None;
        }
        if dragging {
            memory.last_scroll = now;
        }

        let show = wants_bar(
            mode,
            now - memory.last_scroll,
            over_area,
            response.hovered(),
            dragging,
        );
        let opacity = ui.ctx().animate_value_with_time(
            id.with("opacity"),
            if show { 1.0 } else { 0.0 },
            if reduced {
                0.0
            } else if mode == ScrollbarMode::Hover {
                // As egui's floating bars fade with the pointer: its
                // animation time (0.2 s, about 13 frames) each way.
                ui.style().animation_time
            } else if show {
                theme.shape.motion.seconds(crate::Speed::Slow)
            } else {
                EXIT
            },
        );
        // The pointer anywhere on the bar, not only on the thumb, lights
        // and widens the thumb, as egui's floating bars do: the row under
        // the pointer lights too, and the thumb has to stand off it.
        let active = dragging || response.hovered();
        let width = ui.ctx().animate_value_with_time(
            id.with("width"),
            if active {
                THUMB_ACTIVE_WIDTH
            } else {
                THUMB_WIDTH
            },
            crate::Speed::Slow.seconds(ui),
        );
        if mode == ScrollbarMode::Scrolling && show && !dragging && !response.hovered() {
            let left = IDLE - (now - memory.last_scroll);
            if left > 0.0 {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(left));
            }
        }
        if opacity <= 0.0 {
            continue;
        }
        // A dragged thumb shows where the drag puts it, under the pointer,
        // as egui's does, though the content gets there a frame later.
        let start = match wanted {
            Some(target) if dragging => thumb.start(target[axis]),
            _ => start,
        };
        let fill = if vertical {
            Rect::from_min_max(
                pos2(bar.right() - THUMB_INSET - width, start),
                pos2(bar.right() - THUMB_INSET, start + thumb.length),
            )
        } else {
            Rect::from_min_max(
                pos2(start, bar.bottom() - THUMB_INSET - width),
                pos2(start + thumb.length, bar.bottom() - THUMB_INSET),
            )
        };
        let look = BarLook {
            track: bar,
            thumb: fill,
            thickness: width,
            vertical,
            hovered: active,
            pressed: dragging,
            opacity,
            clear: insets.clear[axis],
        };
        paint(&ui.painter_at(inner), &theme, &look);
    }
    ui.data_mut(|data| data.insert_temp(memory_id, memory));
    wanted
}

/// The id of the scroll area a [`Scrollable`] with `salt` makes in `ui`,
/// to read its [`egui::scroll_area::State`].
pub(crate) fn area_id(ui: &Ui, salt: IdSalt) -> Id {
    // As `ScrollArea` makes it from the salt it was given.
    ui.make_persistent_id(egui::IdSalt::new(salt))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_scrolls_faster_nearer_and_past_the_edge() {
        assert_eq!(autoscroll_speed(200.0, 0.0, 400.0), 0.0);
        assert_eq!(autoscroll_speed(0.0, 0.0, 400.0), AUTOSCROLL_SPEED);
        assert_eq!(autoscroll_speed(24.0, 0.0, 400.0), AUTOSCROLL_SPEED / 2.0);
        assert_eq!(autoscroll_speed(400.0, 0.0, 400.0), -AUTOSCROLL_SPEED);
        assert_eq!(autoscroll_speed(-200.0, 0.0, 400.0), AUTOSCROLL_SPEED * 1.5);
        assert_eq!(autoscroll_speed(10.0, 0.0, 0.0), 0.0);
    }

    #[test]
    fn a_thumb_is_as_long_as_the_view_is_of_the_content() {
        let thumb = Thumb::new(0.0, 400.0, 200.0, 800.0);
        // A quarter of the track, less the inset at both ends.
        assert_eq!(thumb.length, 100.0 - 8.0);
        assert_eq!(thumb.start(0.0), 4.0);
        assert_eq!(thumb.start(600.0), 4.0 + 300.0);
    }

    #[test]
    fn a_thumb_never_gets_shorter_than_its_minimum() {
        let thumb = Thumb::new(0.0, 400.0, 100.0, 1_000_000.0);
        assert_eq!(thumb.length, MIN_THUMB_LENGTH - 2.0 * THUMB_INSET);
    }

    #[test]
    fn dragging_a_thumb_maps_back_to_an_offset() {
        let thumb = Thumb::new(10.0, 400.0, 200.0, 800.0);
        let grab = 20.0;
        for offset in [0.0, 150.0, 600.0] {
            let start = thumb.start(offset);
            assert!((thumb.offset(start + grab, grab) - offset).abs() < 0.01);
        }
        // Beyond the ends it stops at them.
        assert_eq!(thumb.offset(-500.0, 0.0), 0.0);
        assert_eq!(thumb.offset(5000.0, 0.0), 600.0);
    }

    #[test]
    fn scrolling_mode_shows_the_bar_for_two_seconds() {
        let mode = ScrollbarMode::Scrolling;
        assert!(wants_bar(mode, 0.5, false, false, false));
        assert!(!wants_bar(mode, 2.5, true, false, false));
        assert!(wants_bar(mode, 2.5, true, true, false));
        assert!(wants_bar(ScrollbarMode::Hover, 9.0, true, false, false));
        assert!(!wants_bar(ScrollbarMode::Hover, 0.0, false, false, false));
        assert!(wants_bar(ScrollbarMode::Always, 9.0, false, false, false));
        assert!(!wants_bar(ScrollbarMode::Hidden, 0.0, true, true, true));
    }

    #[test]
    fn a_notch_is_one_however_many_lines_it_is() {
        assert_eq!(notches(0.0, 1.0, 0.0), (1, 0.0));
        assert_eq!(notches(0.0, -1.0, 0.0), (-1, 0.0));
        // A trackpad adds up to notches and carries the rest.
        assert_eq!(notches(0.0, 0.0, 30.0), (0, 30.0));
        assert_eq!(notches(30.0, 0.0, 30.0), (1, 10.0));
    }

    #[test]
    fn a_wheel_steps_and_a_trackpad_glides() {
        assert!(wheel_steps(false, -1.0, 0.0));
        assert!(!wheel_steps(true, 0.0, -3.0));
        // Frames with no wheel events keep what the last input was.
        assert!(wheel_steps(true, 0.0, 0.0));
        assert!(!wheel_steps(false, 0.0, 0.0));
    }

    /// The vertical offset of a 100-point stepped list of fifty rows after
    /// each frame of `frames`, with the pointer over it: each frame's
    /// events, and a glide added to `smooth_scroll_delta` before the list
    /// is shown, as fastframe-scroll adds one.
    fn stepped_offsets(frames: Vec<(Vec<egui::Event>, f32)>) -> Vec<f32> {
        let ctx = egui::Context::default();
        let mut offsets = Vec::new();
        let mut time = 0.0;
        let over = egui::Event::PointerMoved(pos2(40.0, 40.0));
        for (events, glide) in std::iter::once((vec![over], 0.0)).chain(frames) {
            time += 1.0 / 60.0;
            let input = egui::RawInput {
                events,
                time: Some(time),
                predicted_dt: 1.0 / 60.0,
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                ui.input_mut(|input| input.smooth_scroll_delta.y += glide);
                let shown = Scrollable::vertical()
                    .max_height(100.0)
                    .wheel_step(30.0)
                    .show(ui, |ui| {
                        for row in 0..50 {
                            ui.label(format!("Row {row}"));
                        }
                    });
                offsets.push(shown.state.clamped_offset().y);
            });
            output.textures_delta.clear();
        }
        offsets.remove(0);
        offsets
    }

    fn wheel(unit: egui::MouseWheelUnit, y: f32) -> egui::Event {
        egui::Event::MouseWheel {
            unit,
            delta: vec2(0.0, y),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// A stepped list used to swallow every smooth delta and move a
    /// trackpad by whole fifty-point notches, and a glide not at all: a
    /// trackpad now scrolls it point by point, and a mouse notch still
    /// moves exactly one step however egui spreads it.
    #[test]
    fn a_stepped_list_scrolls_smoothly_under_a_trackpad() {
        let offsets = stepped_offsets(vec![
            (vec![wheel(egui::MouseWheelUnit::Point, -5.0)], 0.0),
            (Vec::new(), -4.0),
            (Vec::new(), -2.0),
        ]);
        assert_eq!(offsets, vec![5.0, 9.0, 11.0]);

        let mut frames = vec![(vec![wheel(egui::MouseWheelUnit::Line, -1.0)], 0.0)];
        frames.extend((0..30).map(|_| (Vec::new(), 0.0)));
        let offsets = stepped_offsets(frames);
        // The step lands on the next frame and stays: none of the notch is
        // left for egui to add on.
        assert!(
            offsets[1..].iter().all(|offset| *offset == 30.0),
            "{offsets:?}"
        );
    }

    #[test]
    fn the_thumb_brightens_when_active() {
        let theme = Tokens::light();
        assert_eq!(thumb_color(&theme, false), theme.scrollbar.thumb);
        assert_eq!(thumb_color(&theme, true), theme.scrollbar.thumb_hover);
    }

    /// The thumb's fill and width after a second of the pointer at `at`
    /// (from the area's top right) over a Hover-mode list.
    fn settled_thumb(at: Vec2) -> (Color32, f32) {
        let ctx = egui::Context::default();
        ctx.set_theme(egui::Theme::Light);
        let mut inner = Rect::NOTHING;
        let mut thumb = None;
        for frame in 1..=60 {
            let pointer = inner.right_top() + at;
            let input = egui::RawInput {
                events: if inner.is_positive() {
                    vec![egui::Event::PointerMoved(pointer)]
                } else {
                    Vec::new()
                },
                time: Some(f64::from(frame) / 60.0),
                predicted_dt: 1.0 / 60.0,
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let shown = Scrollable::vertical()
                    .max_height(100.0)
                    .mode(ScrollbarMode::Hover)
                    .show(ui, |ui| {
                        for row in 0..50 {
                            ui.label(format!("Row {row}"));
                        }
                    });
                inner = shown.inner_rect;
            });
            output.textures_delta.clear();
            let strip = inner.right() - TRACK_WIDTH..=inner.right();
            thumb = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect)
                        if strip.contains(&rect.rect.left()) && rect.rect.width() <= 8.5 =>
                    {
                        Some((rect.fill, rect.rect.width()))
                    }
                    _ => None,
                });
        }
        thumb.expect("a thumb is painted")
    }

    /// Over the rows, the thumb is the theme's at rest; anywhere on the
    /// bar, on the thumb or below it, it lights and widens, as egui's
    /// floating bars do, so it stands off the row the pointer lights too.
    #[test]
    fn the_pointer_on_the_bar_lights_and_widens_the_thumb() {
        let theme = Tokens::light();
        let over_rows = settled_thumb(vec2(-100.0, 50.0));
        assert_eq!(over_rows, (theme.scrollbar.thumb, THUMB_WIDTH));
        for on_bar in [vec2(-8.0, 10.0), vec2(-8.0, 90.0)] {
            let (fill, width) = settled_thumb(on_bar);
            assert_eq!(fill, theme.scrollbar.thumb_hover, "{on_bar:?}");
            assert!((width - THUMB_ACTIVE_WIDTH).abs() < 0.01, "{on_bar:?}");
        }
    }

    /// A list that appears under a pointer that has not moved, as one does
    /// when a dialog over it closes, keeps its Hover-mode bar hidden; the
    /// pointer moving, or the wheel turning, over it shows the bar.
    #[test]
    fn a_hover_bar_waits_for_the_pointer_to_move() {
        let ctx = egui::Context::default();
        let mut inner = Rect::NOTHING;
        let mut shown = Vec::new();
        for frame in 1..=90 {
            let events = match frame {
                // The pointer comes to rest where the list will be.
                1 => vec![egui::Event::PointerMoved(pos2(60.0, 50.0))],
                61 => vec![egui::Event::PointerMoved(pos2(61.0, 50.0))],
                _ => Vec::new(),
            };
            let input = egui::RawInput {
                events,
                time: Some(f64::from(frame) / 60.0),
                predicted_dt: 1.0 / 60.0,
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                if frame > 10 {
                    let list = Scrollable::vertical()
                        .max_height(100.0)
                        .mode(ScrollbarMode::Hover)
                        .show(ui, |ui| {
                            for row in 0..50 {
                                ui.label(format!("Row {row}"));
                            }
                        });
                    inner = list.inner_rect;
                }
            });
            output.textures_delta.clear();
            let strip = inner.right() - TRACK_WIDTH..=inner.right();
            shown.push(output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Rect(rect)
                    if strip.contains(&rect.rect.left())
                        && rect.rect.width() <= 8.5
                        && rect.fill.a() > 0)
            }));
        }
        assert!(inner.contains(pos2(60.0, 50.0)), "{inner:?}");
        assert!(!shown[..60].iter().any(|shown| *shown), "{shown:?}");
        assert!(shown[89], "{shown:?}");
    }

    /// How many frames at 60 a second a Hover-mode bar asks for as it
    /// fades in when the pointer moves onto the list, then out when it
    /// moves off: egui's animation time each way, as its floating bars.
    fn hover_fade_frames() -> (usize, usize) {
        let ctx = egui::Context::default();
        let mut asked = Vec::new();
        for frame in 1..=120 {
            let events = match frame {
                10 => vec![egui::Event::PointerMoved(pos2(60.0, 50.0))],
                60 => vec![egui::Event::PointerMoved(pos2(300.0, 300.0))],
                _ => Vec::new(),
            };
            let input = egui::RawInput {
                events,
                time: Some(f64::from(frame) / 60.0),
                predicted_dt: 1.0 / 60.0,
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 400.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                Scrollable::vertical()
                    .max_height(100.0)
                    .mode(ScrollbarMode::Hover)
                    .show(ui, |ui| {
                        for row in 0..50 {
                            ui.label(format!("Row {row}"));
                        }
                    });
            });
            output.textures_delta.clear();
            asked.push(
                output.viewport_output[&egui::ViewportId::ROOT]
                    .repaint_delay
                    .is_zero(),
            );
        }
        let run = |from: usize| asked[from..].iter().take_while(|asked| **asked).count();
        // Frames 10 and 60 are at indices 9 and 59.
        (run(9), run(59))
    }

    #[test]
    fn a_hover_bar_fades_in_egui_s_animation_time() {
        let (fade_in, fade_out) = hover_fade_frames();
        assert!((12..=14).contains(&fade_in), "in {fade_in}");
        assert!((12..=14).contains(&fade_out), "out {fade_out}");
    }

    /// What a `Scrollable` sets for its own egui area stays with it: its
    /// content, and an egui scroll area nested in it, get the app's
    /// scroll style back, floating bars and all, and so does what follows.
    #[test]
    fn a_scrollables_own_scroll_style_stays_with_it() {
        crate::test_ui(|ui| {
            ui.spacing_mut().scroll.floating = true;
            let outer = ui.spacing().scroll;
            Scrollable::vertical().max_height(100.0).show(ui, |ui| {
                assert_eq!(ui.spacing().scroll, outer);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    assert_eq!(ui.spacing().scroll, outer);
                });
            });
            assert_eq!(ui.spacing().scroll, outer);
        });
    }

    #[test]
    fn a_scrollable_shows_its_content() {
        let mut shown = 0;
        crate::test_ui(|ui| {
            let output = Scrollable::vertical().max_height(100.0).show(ui, |ui| {
                for index in 0..20 {
                    ui.label(format!("Row {index}"));
                }
                20
            });
            shown = output.inner;
            assert_eq!(output.id, area_id(ui, IdSalt::new("scroll_area")));
            assert!(output.inner_rect.height() <= 100.0);
            assert!(output.content_size.y > 100.0);
        });
        assert_eq!(shown, 20);
    }

    /// How many frames, of 60, ask for another at once after the pointer
    /// comes onto a list at rest, and after it leaves: `list` draws the
    /// list across the window, 300 points tall, so the pointer at
    /// (100, 100) is over it and at (700, 590) is not.
    fn crossing_frames(mut list: impl FnMut(&mut Ui)) -> (usize, usize) {
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let mut frames = |pos: egui::Pos2| {
            let mut asked = 0;
            for frame in 0..60 {
                time += 1.0 / 60.0;
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(800.0, 600.0),
                    )),
                    time: Some(time),
                    events: if frame == 0 {
                        vec![egui::Event::PointerMoved(pos)]
                    } else {
                        Vec::new()
                    },
                    ..egui::RawInput::default()
                };
                let mut output = ctx.run_ui(input, &mut list);
                output.textures_delta.clear();
                if output.viewport_output[&egui::ViewportId::ROOT]
                    .repaint_delay
                    .is_zero()
                {
                    asked += 1;
                }
            }
            asked
        };
        // Settled first, away from the list.
        frames(egui::pos2(700.0, 590.0));
        let onto = frames(egui::pos2(100.0, 100.0));
        let off = frames(egui::pos2(700.0, 590.0));
        (onto, off)
    }

    /// Rows of a list, as plain egui draws a clickable row.
    fn rows(ui: &mut Ui, rows: std::ops::Range<usize>) {
        for row in rows {
            ui.add(egui::Label::new(format!("Chat {row}")).sense(Sense::click()));
        }
    }

    /// A pointer crossing a `Scrollable` at rest asks for no more frames
    /// than its rows' hover does: egui's own bars, which a `Scrollable`
    /// hides under its own, fade nothing in or out.
    #[test]
    fn a_pointer_crossing_a_scrollable_at_rest_asks_for_few_frames() {
        let (onto, off) = crossing_frames(|ui| {
            Scrollable::vertical()
                .max_height(300.0)
                .auto_shrink(false)
                .mode(ScrollbarMode::Scrolling)
                .show(ui, |ui| rows(ui, 0..200));
        });
        assert!(onto <= 2 && off <= 2, "onto {onto}, off {off}");
    }

    /// What one crossing costs, printed: a `Scrollable` at rest, the
    /// same in its hover mode (whose bars fade in and out, which shows),
    /// and a ZapFast-like list (egui's own `ScrollArea`, whose floating
    /// bars fade in and out, which shows too). Run with `--ignored
    /// --nocapture`.
    #[test]
    #[ignore = "a measurement, printed"]
    fn measure_a_pointer_crossing_a_list() {
        let scrollable = crossing_frames(|ui| {
            Scrollable::vertical()
                .max_height(300.0)
                .auto_shrink(false)
                .mode(ScrollbarMode::Scrolling)
                .show(ui, |ui| rows(ui, 0..200));
        });
        let hover = crossing_frames(|ui| {
            Scrollable::vertical()
                .max_height(300.0)
                .auto_shrink(false)
                .mode(ScrollbarMode::Hover)
                .show(ui, |ui| rows(ui, 0..200));
        });
        let zapfast = crossing_frames(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical()
                .id_salt("chat-list")
                .max_height(300.0)
                .auto_shrink([false, false])
                .show_rows(ui, 18.0, 200, rows);
        });
        let few = crossing_frames(|ui| {
            Scrollable::vertical()
                .max_height(300.0)
                .auto_shrink(false)
                .mode(ScrollbarMode::Scrolling)
                .show(ui, |ui| rows(ui, 0..3));
        });
        println!("MEASURE Scrollable at rest (onto, off): {scrollable:?}");
        println!("MEASURE Scrollable, hover mode: {hover:?}");
        println!("MEASURE egui ScrollArea, ZapFast-like: {zapfast:?}");
        println!("MEASURE Scrollable, rows that fit: {few:?}");
    }

    /// How far a drag of the thumb scrolls a 300-point list of 50 rows
    /// 30 points tall: pressed `grab` points down the thumb, moved 120
    /// points in steps of 10 a frame, as a hand drags, then released.
    /// Returns the offset it scrolled and the thumb it dragged.
    fn thumb_drag(grab: f32) -> (f32, Thumb) {
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let mut frame = |events: Vec<egui::Event>| {
            time += 1.0 / 60.0;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 400.0))),
                time: Some(time),
                events,
                ..egui::RawInput::default()
            };
            let mut shown = None;
            let mut output = ctx.run_ui(input, |ui| {
                let output = Scrollable::vertical()
                    .max_height(300.0)
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        for _ in 0..50 {
                            ui.allocate_exact_size(vec2(100.0, 30.0), Sense::hover());
                        }
                    });
                shown = Some((
                    output.inner_rect,
                    output.content_size,
                    output.state.clamped_offset(),
                ));
            });
            output.textures_delta.clear();
            shown.expect("the list shows")
        };
        let (inner, content, _) = frame(Vec::new());
        let bar = inner.right() - TRACK_WIDTH / 2.0;
        let thumb = Thumb::new(inner.top(), inner.height(), inner.height(), content.y);
        let press = pos2(bar, thumb.start(0.0) + grab);
        frame(vec![egui::Event::PointerMoved(press)]);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![button(press, true)]);
        for step in 1..=12u8 {
            frame(vec![egui::Event::PointerMoved(
                press + vec2(0.0, 10.0 * f32::from(step)),
            )]);
        }
        frame(vec![button(press + vec2(0.0, 120.0), false)]);
        let mut offset = 0.0;
        for _ in 0..4 {
            offset = frame(Vec::new()).2.y;
        }
        (offset, thumb)
    }

    /// A thumb dragged scrolls the content as far as the thumb moved, in
    /// the content's scale: the drag's first points, before egui knows it
    /// is a drag, count as well.
    #[test]
    fn a_thumb_drag_scrolls_as_far_as_the_thumb_moved() {
        for grab in [10.0, 40.0] {
            let (scrolled, thumb) = thumb_drag(grab);
            let expected = thumb.offset(thumb.start(0.0) + 120.0, 0.0);
            assert!(
                (scrolled - expected).abs() < 0.5,
                "grabbed {grab} down the thumb: scrolled {scrolled}, expected {expected}"
            );
        }
    }
}
