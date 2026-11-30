//! Chat bubbles, as gpui-kit's `Bubble` draws them, with ZapFast's tails
//! and grouped runs.

pub(crate) mod shape;

use std::sync::Arc;

use egui::{
    Align, Color32, CornerRadius, FontId, Galley, Id, Layout, Rect, Response, Role, Sense, Shape,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, WidgetText, pos2, vec2,
};

use egui::emath::GuiRounding as _;

use self::shape::Side;
use crate::color::{blend, with_opacity};
use crate::message::{MessageAlignment, MessageStatus};
use crate::{Tokens, theme};

/// A bubble's colour scheme, as gpui-kit's `BubbleVariant`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BubbleVariant {
    /// The primary colour, for your own messages. The default.
    #[default]
    Filled,
    /// A neutral surface, for other people's messages.
    Secondary,
    /// A lower-emphasis surface.
    Muted,
    /// A faint wash of the primary colour.
    Tinted,
    /// The background with a border, for rich content.
    Outline,
    /// No surface, padding or border: the content alone, at full width.
    Ghost,
    /// Tinted red, for a message that failed or is invalid.
    Destructive,
}

/// The tail a bubble points at its sender with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BubbleTail {
    /// No tail: gpui-kit's rounded surface. A run's bubbles tighten their
    /// corners on the sender's side instead. The default.
    #[default]
    None,
    /// A corner tail at the top, on the first bubble of a run, as WhatsApp
    /// draws it (ZapFast's default style).
    Top,
    /// Apple's Messages balloon, its tail curled out of the bottom corner of
    /// the last bubble of a run (ZapFast's Messages style).
    Bottom,
}

/// Where a bubble sits in a run of consecutive bubbles from one sender.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BubblePosition {
    /// Alone. The default.
    #[default]
    Single,
    /// The first of a run.
    First,
    /// Between the first and the last.
    Middle,
    /// The last of a run.
    Last,
}

impl BubblePosition {
    /// The position of item `index` in a run of `len` bubbles.
    #[must_use]
    pub fn in_run(index: usize, len: usize) -> Self {
        match (index, len) {
            (_, 0 | 1) => Self::Single,
            (0, _) => Self::First,
            (index, len) if index + 1 >= len => Self::Last,
            _ => Self::Middle,
        }
    }

    fn starts_run(self) -> bool {
        matches!(self, Self::Single | Self::First)
    }

    fn ends_run(self) -> bool {
        matches!(self, Self::Single | Self::Last)
    }
}

/// Which edge of a bubble its reactions hang from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BubbleReactionSide {
    /// Above the bubble.
    Top,
    /// Below the bubble. The default.
    #[default]
    Bottom,
}

/// A chat bubble: text, any content, or both, on a rounded surface aligned
/// to its sender's side, at most 80% of the row wide.
///
/// Without an [`alignment`](Self::alignment), a bubble follows its `Ui`'s
/// layout: on the right in a right-aligned one, as inside an outgoing
/// [`Message`](crate::Message).
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Bubble, BubblePosition, BubbleTail, BubbleVariant, MessageAlignment};
///
/// ui.add(Bubble::new().text("Hello!").variant(BubbleVariant::Secondary));
/// ui.add(
///     Bubble::new()
///         .text("On my way")
///         .alignment(MessageAlignment::End)
///         .tail(BubbleTail::Bottom)
///         .position(BubblePosition::Last)
///         .timestamp("10:24"),
/// );
/// Bubble::new()
///     .variant(BubbleVariant::Outline)
///     .show(ui, |ui| {
///         ui.label("Anything can go inside.");
///     });
/// # }
/// ```
#[must_use = "add it with `ui.add(bubble)` or call `show`"]
pub struct Bubble {
    text: Option<WidgetText>,
    variant: BubbleVariant,
    alignment: Option<MessageAlignment>,
    rtl: bool,
    tail: BubbleTail,
    position: BubblePosition,
    timestamp: Option<String>,
    status: Option<MessageStatus>,
    reactions: Vec<String>,
    reaction_side: BubbleReactionSide,
    reaction_alignment: MessageAlignment,
    max_width: Option<f32>,
    id_salt: Option<egui::IdSalt>,
}

impl Default for Bubble {
    fn default() -> Self {
        Self::new()
    }
}

/// What showing a [`Bubble`] produced.
pub struct BubbleResponse<R> {
    /// The bubble's surface, hover-sensing so it never takes clicks or
    /// text selection from its content.
    pub response: Response,
    /// What the content closure returned.
    pub inner: R,
    /// The reaction clicked this frame, by its index.
    pub reaction_clicked: Option<usize>,
}

impl Bubble {
    /// An empty filled bubble. Give it [`text`](Self::text), or content
    /// with [`show`](Self::show).
    pub fn new() -> Self {
        Self {
            text: None,
            variant: BubbleVariant::Filled,
            alignment: None,
            rtl: false,
            tail: BubbleTail::None,
            position: BubblePosition::Single,
            timestamp: None,
            status: None,
            reactions: Vec::new(),
            reaction_side: BubbleReactionSide::Bottom,
            reaction_alignment: MessageAlignment::End,
            max_width: None,
            id_salt: None,
        }
    }

    /// The message text, selectable. Right-to-left text (Hebrew, Arabic and
    /// the like, by its first strong character) is aligned to the right.
    pub fn text(mut self, text: impl Into<WidgetText>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// The colour scheme.
    pub fn variant(mut self, variant: BubbleVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Which side of the row the bubble sits on: the start for messages
    /// received, the end for messages sent.
    pub fn alignment(mut self, alignment: MessageAlignment) -> Self {
        self.alignment = Some(alignment);
        self
    }

    /// Lays the bubble out right to left: the start is the right side.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// The tail style.
    pub fn tail(mut self, tail: BubbleTail) -> Self {
        self.tail = tail;
        self
    }

    /// Where the bubble sits in a run from one sender: the tail and the
    /// tightened corners follow it.
    pub fn position(mut self, position: BubblePosition) -> Self {
        self.position = position;
        self
    }

    /// A small time in the bottom corner, beside the last line when it
    /// fits there and on a line of its own otherwise.
    pub fn timestamp(mut self, time: impl Into<String>) -> Self {
        self.timestamp = Some(time.into());
        self
    }

    /// A delivery mark after the timestamp: a tick, two, or a warning.
    pub fn status(mut self, status: MessageStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// Adds a reaction, such as "👍 2", to the pill on the bubble's edge.
    /// Each one is clickable; see [`BubbleResponse::reaction_clicked`].
    pub fn reaction(mut self, reaction: impl Into<String>) -> Self {
        self.reactions.push(reaction.into());
        self
    }

    /// Which edge the reactions hang from.
    pub fn reaction_side(mut self, side: BubbleReactionSide) -> Self {
        self.reaction_side = side;
        self
    }

    /// Which end of that edge the reactions sit at. The end by default.
    pub fn reaction_alignment(mut self, alignment: MessageAlignment) -> Self {
        self.reaction_alignment = alignment;
        self
    }

    /// At most this many points wide, instead of 80% of the row.
    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = Some(width);
        self
    }

    /// A stable id, for a bubble whose position among its siblings changes.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }

    /// Shows the bubble with `add` laid out inside it, after any text.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> BubbleResponse<R> {
        self.show_impl(ui, true, add)
    }

    fn show_impl<R>(
        self,
        ui: &mut Ui,
        has_content: bool,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> BubbleResponse<R> {
        let theme = theme(ui.ctx());
        let look = look(&theme, self.variant);
        let id = self
            .id_salt
            .map_or_else(|| ui.next_auto_id(), |salt| ui.make_persistent_id(salt));
        let right = match self.alignment {
            Some(alignment) => alignment.is_right(self.rtl),
            None => ui.layout().horizontal_align() == Align::Max,
        };
        let side = if right { Side::Right } else { Side::Left };
        let ghost = self.variant == BubbleVariant::Ghost;
        let metrics = Metrics::new(&theme, self.variant, self.tail);

        let available = ui.available_rect_before_wrap();
        let row_width = ui.available_width();
        let max_outer = self
            .max_width
            .unwrap_or(if ghost { row_width } else { row_width * 0.8 })
            .min(row_width);
        let inner_max = (max_outer - metrics.tail_room - 2.0 * metrics.padding.x).max(1.0);

        // The text, laid out first so its size is known exactly.
        let text = self.text.as_ref().map(|text| {
            let rtl_text = text_is_rtl(text.text());
            let galley = text_galley(ui, text, inner_max, look.foreground, rtl_text);
            (galley, rtl_text)
        });
        let footer = self
            .timestamp
            .as_ref()
            .map(|time| footer_galley(ui, time, look.meta));
        let footer_width = footer
            .as_ref()
            .map(|galley| galley.size().x + self.status.map_or(0.0, |_| STATUS_GAP + STATUS_SIZE))
            .unwrap_or(0.0);
        let footer_height = footer.as_ref().map_or(0.0, |galley| galley.size().y);
        let (text_size, inline_footer) = match &text {
            Some((galley, _)) => {
                let last_row = galley.rows.last().map_or(0.0, |row| row.rect().width());
                let inline = footer.is_some()
                    && !has_content
                    && fits_inline(galley.size().x, last_row, footer_width, inner_max);
                let width = if inline {
                    galley.size().x.max(last_row + FOOTER_GAP + footer_width)
                } else {
                    galley.size().x
                };
                (vec2(width, galley.size().y), inline)
            }
            None => (Vec2::ZERO, false),
        };

        // Content laid out by the closure is measured after the fact: its
        // width from the last frame places it, and a change redoes the frame.
        let ppp = ui.pixels_per_point();
        let remembered: Measured = ui
            .ctx()
            .data(|data| data.get_temp(id.with("content")))
            .unwrap_or_default();
        let expected = remembered.expected_width(inner_max, ppp);
        let own_footer_row = footer.is_some() && !inline_footer;
        let mut inner_width = text_size.x.max(expected);
        if own_footer_row {
            inner_width = inner_width.max(footer_width);
        }
        let inner_width = inner_width.min(inner_max);
        let body_width = inner_width + 2.0 * metrics.padding.x;
        let outer_width = body_width + metrics.tail_room;

        let has_reactions = !self.reactions.is_empty();
        let reserve_top = if has_reactions && self.reaction_side == BubbleReactionSide::Top {
            REACTION_OVERHANG
        } else {
            0.0
        };
        let reserve_bottom = if has_reactions && self.reaction_side == BubbleReactionSide::Bottom {
            REACTION_OVERHANG
        } else {
            0.0
        };
        let outer_left = if right {
            available.right() - outer_width
        } else {
            available.left()
        };
        let body_left = if right {
            outer_left
        } else {
            outer_left + metrics.tail_room
        };
        let top = available.top() + reserve_top;
        let content_origin = pos2(body_left + metrics.padding.x, top + metrics.padding.y);

        // The surface goes under the content, filled in once its size is known.
        let backdrop = ui.painter().add(Shape::Noop);

        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(id.with("content"))
                .max_rect(Rect::from_min_size(
                    content_origin,
                    vec2(inner_max, f32::INFINITY),
                ))
                .layout(Layout::top_down(Align::Min)),
        );
        child.set_max_width(inner_max);
        {
            let visuals = child.visuals_mut();
            visuals.override_text_color = Some(look.foreground);
            if matches!(
                self.variant,
                BubbleVariant::Filled | BubbleVariant::Destructive
            ) {
                visuals.selection.bg_fill = with_opacity(look.foreground, 0.3);
                visuals.selection.stroke = Stroke::new(1.0, look.foreground);
            }
        }
        if let Some((galley, rtl_text)) = &text {
            let layout = if *rtl_text {
                Layout::top_down(Align::Max)
            } else {
                Layout::top_down(Align::Min)
            };
            let width = if *rtl_text {
                inner_width
            } else {
                galley.size().x
            };
            child.scope_builder(
                UiBuilder::new()
                    .max_rect(Rect::from_min_size(
                        content_origin,
                        vec2(width, galley.size().y),
                    ))
                    .layout(layout),
                |ui| {
                    ui.add(
                        egui::Label::new(WidgetText::Galley(galley.clone()))
                            .selectable(true)
                            .wrap(),
                    );
                },
            );
        }
        let mut content_size = Vec2::ZERO;
        let start = child.cursor().top();
        let inner = add(&mut child);
        if has_content {
            let after = child.min_rect();
            content_size = whole_pixels(
                vec2(after.width().max(0.0), (after.bottom() - start).max(0.0)),
                ppp,
            );
        }
        let measured = Measured {
            width: content_size.x,
            max: inner_max,
        };
        if has_content && measured != remembered {
            ui.ctx()
                .data_mut(|data| data.insert_temp(id.with("content"), measured));
        }
        // Measured in whole pixels, the content's width no longer depends on
        // where the last width placed it, and content that fills the row
        // follows it as the window resizes: only content that really changed
        // size redoes the frame, once. Only a bubble on the right was placed
        // by its width.
        if right && content_size.x != expected {
            ui.ctx().request_discard("a bubble's content changed size");
        }
        // On the left the surface fits what was laid out this frame.
        let (inner_width, body_width, outer_width) = if right {
            (inner_width, body_width, outer_width)
        } else {
            let mut width = text_size.x.max(content_size.x);
            if own_footer_row {
                width = width.max(footer_width);
            }
            let width = width.min(inner_max);
            let body = width + 2.0 * metrics.padding.x;
            (width, body, body + metrics.tail_room)
        };
        let mut inner_height = child.min_rect().height().max(text_size.y);
        if child.min_rect().width() <= 0.0 && text.is_none() {
            inner_height = 0.0;
        }
        let mut footer_rect = None;
        if let Some(galley) = &footer {
            let rtl_text = text.as_ref().is_some_and(|(_, rtl)| *rtl);
            let size = vec2(footer_width, galley.size().y);
            let bottom = if inline_footer {
                content_origin.y + text_size.y
            } else {
                content_origin.y + inner_height + FOOTER_ROW_GAP + footer_height
            };
            if !inline_footer {
                inner_height += FOOTER_ROW_GAP + footer_height;
            }
            let x = if rtl_text {
                content_origin.x
            } else {
                content_origin.x + inner_width - size.x
            };
            footer_rect = Some(Rect::from_min_size(pos2(x, bottom - size.y), size));
        }
        let body = Rect::from_min_size(
            pos2(body_left, top),
            vec2(body_width, inner_height + 2.0 * metrics.padding.y),
        )
        .round_to_pixels(ui.pixels_per_point());

        if ui.is_rect_visible(body) {
            ui.painter().set(
                backdrop,
                surface(
                    &look,
                    &metrics,
                    body,
                    side,
                    self.tail,
                    self.position,
                    ui.pixels_per_point(),
                ),
            );
            if let (Some(galley), Some(rect)) = (footer, footer_rect) {
                let text_pos = pos2(
                    rect.left(),
                    crate::paint::text_top(ui.ctx(), rect.center().y, &galley),
                );
                ui.painter()
                    .galley_with_override_text_color(text_pos, galley.clone(), look.meta);
                if let Some(status) = self.status {
                    let glyph = Rect::from_min_size(
                        pos2(
                            rect.left() + galley.size().x + STATUS_GAP,
                            rect.center().y - STATUS_SIZE / 2.0,
                        ),
                        Vec2::splat(STATUS_SIZE),
                    );
                    let color = status_color(&theme, self.variant, status, look.meta);
                    crate::message::paint_status(ui.painter(), glyph, status, color);
                }
            }
        }

        // The reactions hang off the edge, three quarters of the pill outside.
        let mut reaction_clicked = None;
        let mut bottom = body.bottom() + reserve_bottom;
        if has_reactions {
            let pill = paint_reactions(
                ui,
                id,
                &theme,
                body,
                &self.reactions,
                self.reaction_side,
                self.reaction_alignment.is_right(self.rtl),
            );
            reaction_clicked = pill.clicked;
            bottom = bottom.max(pill.rect.bottom());
        }

        let outer = Rect::from_min_max(
            pos2(outer_left, available.top()),
            pos2(outer_left + outer_width, bottom),
        );
        ui.advance_cursor_after_rect(outer);
        let response = ui.interact(body, id, Sense::hover());
        let spoken = spoken_text(self.text.as_ref(), self.timestamp.as_deref(), self.status);
        if !spoken.is_empty() && self.text.is_some() {
            response.widget_info(|| WidgetInfo::labeled(Role::Group, ui.is_enabled(), &spoken));
        }
        BubbleResponse {
            response,
            inner,
            reaction_clicked,
        }
    }
}

impl egui::Widget for Bubble {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show_impl(ui, false, |_| ()).response
    }
}

/// What a bubble measured of the content its closure laid out, last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Measured {
    /// The content's width, in whole pixels.
    width: f32,
    /// The widest the content could be.
    max: f32,
}

impl Measured {
    /// How wide the content should come out with room for `max`: as wide
    /// as last frame, or the whole width again when it filled the room it
    /// had (content that follows the row), never wider than `max`.
    fn expected_width(self, max: f32, pixels_per_point: f32) -> f32 {
        let room = whole_pixels(vec2(max, 0.0), pixels_per_point).x;
        let filled =
            self.max > 0.0 && self.width >= whole_pixels(vec2(self.max, 0.0), pixels_per_point).x;
        if filled { room } else { self.width.min(room) }
    }
}

/// `size` rounded up to whole physical pixels, ignoring float noise.
fn whole_pixels(size: Vec2, pixels_per_point: f32) -> Vec2 {
    let up = |points: f32| ((points * pixels_per_point - 1e-3).ceil() / pixels_per_point).max(0.0);
    vec2(up(size.x), up(size.y))
}

/// How far a reaction pill reaches past the bubble's edge (gpui-kit's
/// `1.25rem`).
const REACTION_OVERHANG: f32 = 20.0;
/// Between the last line and an inline timestamp.
const FOOTER_GAP: f32 = 8.0;
/// Between the content and a timestamp on its own line.
const FOOTER_ROW_GAP: f32 = 2.0;
/// The delivery mark's side.
const STATUS_SIZE: f32 = 14.0;
/// Between the timestamp and the delivery mark.
const STATUS_GAP: f32 = 3.0;
/// The tightened corner on the sender's side inside a run.
const GROUPED_RADIUS: f32 = 4.0;
/// gpui-kit's `text_sm`, which the balloon's shape is scaled for; a
/// bubble's text is in the body size, with a 1.625 line height.
const TEXT_SIZE: f32 = 14.0;
/// The timestamp's text size.
const FOOTER_SIZE: f32 = 11.0;

/// Whether an inline timestamp `footer` wide fits beside a last line
/// `last_row` wide, in a bubble whose text is `text_width` wide and may grow
/// to `max_width`.
pub(crate) fn fits_inline(text_width: f32, last_row: f32, footer: f32, max_width: f32) -> bool {
    let needed = last_row + FOOTER_GAP + footer;
    needed <= max_width.max(text_width)
}

/// Whether text reads right to left: its first strong character is Hebrew,
/// Arabic, Syriac, Thaana, N'Ko or another right-to-left script (bidi
/// classes R and AL).
pub(crate) fn text_is_rtl(text: &str) -> bool {
    for c in text.chars() {
        if is_strong_rtl(c) {
            return true;
        }
        if c.is_alphabetic() {
            return false;
        }
    }
    false
}

fn is_strong_rtl(c: char) -> bool {
    matches!(u32::from(c),
        0x0590..=0x08FF
        | 0xFB1D..=0xFDFF
        | 0xFE70..=0xFEFF
        | 0x10800..=0x10FFF
        | 0x1E800..=0x1EFFF)
}

/// A bubble's padding and tail room.
struct Metrics {
    padding: Vec2,
    radius: f32,
    tail_room: f32,
}

impl Metrics {
    fn new(theme: &Tokens, variant: BubbleVariant, tail: BubbleTail) -> Self {
        if variant == BubbleVariant::Ghost {
            return Self {
                padding: Vec2::ZERO,
                radius: 0.0,
                tail_room: 0.0,
            };
        }
        // gpui-kit's `px_3 py_2` inside a one-point (transparent) border.
        Self {
            padding: vec2(13.0, 9.0),
            radius: theme.shape.radius * 2.5,
            tail_room: match tail {
                BubbleTail::None => 0.0,
                BubbleTail::Top => shape::TOP_TAIL_WIDTH,
                BubbleTail::Bottom => shape::MESSAGES_TAIL_ROOM * balloon_scale(),
            },
        }
    }
}

fn balloon_scale() -> f32 {
    TEXT_SIZE / shape::MESSAGES_TEXT_SIZE
}

/// The colours a bubble draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Look {
    pub(crate) background: Color32,
    pub(crate) border: Color32,
    pub(crate) foreground: Color32,
    /// The timestamp's colour.
    pub(crate) meta: Color32,
}

/// The colours of `variant`, following gpui-kit's `BubbleContent`.
pub(crate) fn look(theme: &Tokens, variant: BubbleVariant) -> Look {
    use BubbleVariant as V;
    let (background, border, foreground) = match variant {
        V::Filled => (
            theme.primary.background,
            Color32::TRANSPARENT,
            theme.primary.foreground,
        ),
        // gpui-kit uses the near-background muted tier, as shadcn does.
        V::Secondary => (
            theme.muted,
            Color32::TRANSPARENT,
            theme.secondary.foreground,
        ),
        V::Muted => (theme.muted, Color32::TRANSPARENT, theme.foreground),
        V::Tinted => (
            blend(
                theme.background,
                with_opacity(
                    theme.primary.background,
                    if theme.dark { 0.24 } else { 0.12 },
                ),
            ),
            Color32::TRANSPARENT,
            theme.foreground,
        ),
        V::Outline => (theme.background, theme.border, theme.foreground),
        V::Ghost => (Color32::TRANSPARENT, Color32::TRANSPARENT, theme.foreground),
        V::Destructive => (
            with_opacity(theme.danger.background, if theme.dark { 0.2 } else { 0.1 }),
            Color32::TRANSPARENT,
            theme.danger.background,
        ),
    };
    Look {
        background,
        border,
        foreground,
        meta: with_opacity(foreground, 0.7),
    }
}

/// The corner radii (top left, top right, bottom right, bottom left) of a
/// tailless bubble at `position` in a run on `side`: the corners between
/// its neighbours tighten on the sender's side.
fn run_radii(radius: f32, side: Side, position: BubblePosition) -> [f32; 4] {
    let tight = GROUPED_RADIUS.min(radius);
    let (top, bottom) = match position {
        BubblePosition::Single => (radius, radius),
        BubblePosition::First => (radius, tight),
        BubblePosition::Middle => (tight, tight),
        BubblePosition::Last => (tight, radius),
    };
    match side {
        Side::Left => [top, radius, radius, bottom],
        Side::Right => [radius, top, bottom, radius],
    }
}

fn surface(
    look: &Look,
    metrics: &Metrics,
    body: Rect,
    side: Side,
    tail: BubbleTail,
    position: BubblePosition,
    pixels_per_point: f32,
) -> Shape {
    if look.background == Color32::TRANSPARENT && look.border == Color32::TRANSPARENT {
        return Shape::Noop;
    }
    let outline = match tail {
        BubbleTail::None => {
            let [nw, ne, se, sw] = run_radii(metrics.radius, side, position);
            let round = |r: f32| r.round().clamp(0.0, 255.0) as u8;
            return Shape::Rect(egui::epaint::RectShape::new(
                body,
                CornerRadius {
                    nw: round(nw),
                    ne: round(ne),
                    se: round(se),
                    sw: round(sw),
                },
                look.background,
                Stroke::new(1.0, look.border),
                StrokeKind::Inside,
            ));
        }
        BubbleTail::Top => shape::top_tail_outline(
            body,
            [metrics.radius; 4],
            position.starts_run().then_some(side),
        ),
        BubbleTail::Bottom => {
            shape::messages_balloon(body, position.ends_run().then_some(side), balloon_scale())
        }
    };
    let mut shapes = vec![Shape::mesh(shape::fill_outline(
        &outline,
        |_| look.background,
        1.0 / pixels_per_point,
    ))];
    if look.border != Color32::TRANSPARENT {
        shapes.push(Shape::closed_line(outline, Stroke::new(1.0, look.border)));
    }
    Shape::Vec(shapes)
}

fn text_galley(ui: &Ui, text: &WidgetText, width: f32, color: Color32, rtl: bool) -> Arc<Galley> {
    let size = crate::theme(ui.ctx()).shape.text_styles.body.size;
    let mut job = text.clone().into_layout_job(
        ui.style(),
        egui::FontSelection::FontId(FontId::proportional(size)),
        Align::Min,
    );
    let job_mut = Arc::make_mut(&mut job);
    job_mut.wrap.max_width = width;
    if rtl {
        job_mut.halign = Align::RIGHT;
    }
    for section in &mut job_mut.sections {
        section.format.line_height = Some(size * 1.625);
        if section.format.color == Color32::PLACEHOLDER {
            section.format.color = color;
        }
    }
    ui.painter().layout_job(Arc::unwrap_or_clone(job))
}

fn footer_galley(ui: &Ui, time: &str, color: Color32) -> Arc<Galley> {
    ui.painter()
        .layout_no_wrap(time.to_owned(), FontId::proportional(FOOTER_SIZE), color)
}

fn status_color(
    theme: &Tokens,
    variant: BubbleVariant,
    status: MessageStatus,
    meta: Color32,
) -> Color32 {
    match status {
        MessageStatus::Failed if variant != BubbleVariant::Filled => theme.danger.background,
        // Blue ticks disappear on a primary fill; they keep its foreground.
        MessageStatus::Read | MessageStatus::Played if variant != BubbleVariant::Filled => {
            theme.info.background
        }
        _ => meta,
    }
}

fn spoken_text(
    text: Option<&WidgetText>,
    time: Option<&str>,
    status: Option<MessageStatus>,
) -> String {
    let mut parts = Vec::new();
    if let Some(text) = text {
        parts.push(text.text().to_owned());
    }
    if let Some(time) = time {
        parts.push(time.to_owned());
    }
    if let Some(status) = status {
        parts.push(status.label().to_owned());
    }
    parts.join(", ")
}

struct Pill {
    rect: Rect,
    clicked: Option<usize>,
}

/// gpui-kit's `BubbleReactions`: a muted pill with a three-point ring of the
/// background colour, hanging off `side` of `body`, 12 points in from the
/// chosen end.
fn paint_reactions(
    ui: &mut Ui,
    id: Id,
    theme: &Tokens,
    body: Rect,
    reactions: &[String],
    side: BubbleReactionSide,
    right: bool,
) -> Pill {
    const RING: f32 = 3.0;
    const PADDING: Vec2 = vec2(6.0, 2.0);
    const GAP: f32 = 4.0;
    let galleys: Vec<_> = reactions
        .iter()
        .map(|text| {
            ui.painter().layout_no_wrap(
                text.clone(),
                theme.shape.text_styles.body.font_id(ui.ctx()),
                theme.foreground,
            )
        })
        .collect();
    let height = 20.0 + 2.0 * (PADDING.y + RING);
    let width = galleys
        .iter()
        .map(|galley| galley.size().x + 2.0 * PADDING.x)
        .sum::<f32>()
        + GAP * galleys.len().saturating_sub(1) as f32
        + 2.0 * RING;
    let y = match side {
        BubbleReactionSide::Bottom => body.bottom() + REACTION_OVERHANG - height,
        BubbleReactionSide::Top => body.top() - REACTION_OVERHANG,
    };
    let x = if right {
        body.right() - 12.0 - width
    } else {
        body.left() + 12.0
    };
    let rect =
        Rect::from_min_size(pos2(x, y), vec2(width, height)).round_to_pixels(ui.pixels_per_point());
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::from(height / 2.0),
        theme.muted,
        Stroke::new(RING, theme.background),
        StrokeKind::Inside,
    );
    let mut clicked = None;
    let mut left = rect.left() + RING;
    let inner = rect.shrink(RING);
    for (index, galley) in galleys.into_iter().enumerate() {
        let item = Rect::from_min_size(
            pos2(left, inner.top()),
            vec2(galley.size().x + 2.0 * PADDING.x, inner.height()),
        );
        let response = ui.interact(item, id.with(("reaction", index)), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), galley.text()));
        if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(
                item,
                CornerRadius::from(item.height() / 2.0),
                with_opacity(theme.foreground, 0.08),
            );
        }
        if response.has_focus() {
            crate::paint::focus_ring(ui.painter(), item, item.height() / 2.0, theme);
        }
        if response.clicked() {
            clicked = Some(index);
        }
        let text_pos = pos2(
            item.left() + PADDING.x,
            crate::paint::text_top(ui.ctx(), item.center().y, &galley),
        );
        ui.painter()
            .galley_with_override_text_color(text_pos, galley, theme.foreground);
        left = item.right() + GAP;
    }
    Pill { rect, clicked }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_follow_the_run() {
        assert_eq!(BubblePosition::in_run(0, 1), BubblePosition::Single);
        assert_eq!(BubblePosition::in_run(0, 0), BubblePosition::Single);
        assert_eq!(BubblePosition::in_run(0, 3), BubblePosition::First);
        assert_eq!(BubblePosition::in_run(1, 3), BubblePosition::Middle);
        assert_eq!(BubblePosition::in_run(2, 3), BubblePosition::Last);
        assert_eq!(BubblePosition::in_run(1, 2), BubblePosition::Last);
    }

    #[test]
    fn variants_use_gpui_kits_colours() {
        let light = Tokens::light();
        let filled = look(&light, BubbleVariant::Filled);
        assert_eq!(filled.background, light.primary.background);
        assert_eq!(filled.foreground, light.primary.foreground);
        assert_eq!(
            look(&light, BubbleVariant::Secondary).background,
            light.muted
        );
        assert_eq!(
            look(&light, BubbleVariant::Secondary).foreground,
            light.secondary.foreground
        );
        assert_eq!(look(&light, BubbleVariant::Outline).border, light.border);
        assert_eq!(
            look(&light, BubbleVariant::Ghost).background,
            Color32::TRANSPARENT
        );
        let dark = Tokens::dark();
        assert_eq!(
            look(&dark, BubbleVariant::Destructive).background,
            with_opacity(dark.danger.background, 0.2)
        );
        assert_eq!(
            look(&light, BubbleVariant::Destructive).background,
            with_opacity(light.danger.background, 0.1)
        );
        assert_ne!(
            look(&light, BubbleVariant::Tinted).background,
            light.background
        );
    }

    #[test]
    fn runs_tighten_the_corners_on_the_senders_side() {
        let r = 15.0;
        assert_eq!(run_radii(r, Side::Left, BubblePosition::Single), [r; 4]);
        assert_eq!(
            run_radii(r, Side::Left, BubblePosition::First),
            [r, r, r, GROUPED_RADIUS]
        );
        assert_eq!(
            run_radii(r, Side::Left, BubblePosition::Middle),
            [GROUPED_RADIUS, r, r, GROUPED_RADIUS]
        );
        assert_eq!(
            run_radii(r, Side::Right, BubblePosition::Last),
            [r, GROUPED_RADIUS, r, r]
        );
    }

    #[test]
    fn right_to_left_text_is_found_by_its_first_strong_character() {
        assert!(text_is_rtl("שלום"));
        assert!(text_is_rtl("مرحبا world"));
        assert!(text_is_rtl("123 שלום"));
        assert!(!text_is_rtl("hello שלום"));
        assert!(!text_is_rtl("123"));
        assert!(!text_is_rtl(""));
    }

    #[test]
    fn a_timestamp_goes_inline_only_when_it_fits() {
        assert!(fits_inline(100.0, 40.0, 30.0, 200.0));
        assert!(!fits_inline(200.0, 190.0, 30.0, 200.0));
        // A short single line grows to make room.
        assert!(fits_inline(20.0, 20.0, 30.0, 200.0));
    }

    #[test]
    fn a_bubble_sits_on_its_senders_side_at_most_four_fifths_wide() {
        let mut rects = Vec::new();
        crate::test_ui(|ui| {
            ui.set_width(500.0);
            let left = ui.available_rect_before_wrap().left();
            let right = ui.available_rect_before_wrap().right();
            let start = ui.add(Bubble::new().text("Hi"));
            let end = ui.add(Bubble::new().text("Hi").alignment(MessageAlignment::End));
            let long = ui.add(Bubble::new().text("word ".repeat(200)));
            let rtl = ui.add(
                Bubble::new()
                    .text("Hi")
                    .alignment(MessageAlignment::End)
                    .rtl(true),
            );
            rects.push((left, right, start.rect, end.rect, long.rect, rtl.rect));
        });
        let (left, right, start, end, long, rtl) = rects[0];
        assert_eq!(start.left(), left);
        assert_eq!(end.right(), right);
        assert_eq!(rtl.left(), left);
        assert!(long.width() <= (right - left) * 0.8 + 0.5);
        assert!(long.width() > (right - left) * 0.7);
        // One line of text: 9 + 22.75 + 9 rounded to pixels.
        assert!((start.height() - 41.0).abs() <= 1.0, "{}", start.height());
    }

    #[test]
    fn a_bubble_follows_a_right_aligned_layout() {
        let mut rects = Vec::new();
        crate::test_ui(|ui| {
            let right = ui.available_rect_before_wrap().right();
            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                let bubble = ui.add(Bubble::new().text("Sent"));
                rects.push((right, bubble.rect));
            });
        });
        let (right, rect) = rects[0];
        assert_eq!(rect.right(), right);
    }

    /// Shows a right-hand bubble `row` points wide, starting at a
    /// fractional offset, with `add` laid out by its closure, and returns
    /// how many discards the frame asked for.
    fn discards(ctx: &egui::Context, row: f32, add: impl Fn(&mut Ui)) -> usize {
        let mut asked = 0;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let before = ui
                .ctx()
                .output(|output| output.request_discard_reasons.len());
            ui.add_space(0.3);
            ui.horizontal(|ui| {
                ui.add_space(0.37);
                ui.vertical(|ui| {
                    ui.set_width(row);
                    Bubble::new()
                        .alignment(MessageAlignment::End)
                        .id_salt("sent")
                        .show(ui, &add);
                });
            });
            asked += ui
                .ctx()
                .output(|output| output.request_discard_reasons.len())
                - before;
        });
        output.textures_delta.clear();
        asked
    }

    fn words(text: &'static str) -> impl Fn(&mut Ui) {
        move |ui| {
            ui.label(text);
        }
    }

    #[test]
    fn steady_frames_do_not_redo_a_right_hand_bubble() {
        for pixels_per_point in [1.0, 1.25, 1.5, 2.0] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(pixels_per_point);
            // The first frame measures the content, then the frame is redone.
            assert!(discards(&ctx, 333.3, words("On my way")) > 0);
            for _ in 0..5 {
                assert_eq!(
                    discards(&ctx, 333.3, words("On my way")),
                    0,
                    "{pixels_per_point}"
                );
            }
            // A real change is measured again once, then holds still.
            let longer = words("On my way, see you at eight");
            assert!(discards(&ctx, 333.3, &longer) > 0);
            for _ in 0..5 {
                assert_eq!(discards(&ctx, 333.3, &longer), 0, "{pixels_per_point}");
            }
        }
    }

    /// Resizing the window changes every row's width: content that fills
    /// the bubble follows it, and short content keeps its size, without
    /// redoing a frame for either.
    #[test]
    fn resizing_does_not_redo_a_right_hand_bubble() {
        let fill = |ui: &mut Ui| {
            ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        };
        let short = words("Hi");
        for pixels_per_point in [1.0, 1.5, 2.0] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(pixels_per_point);
            discards(&ctx, 400.0, fill);
            let ctx_short = egui::Context::default();
            ctx_short.set_pixels_per_point(pixels_per_point);
            discards(&ctx_short, 400.0, &short);
            for step in 1..20 {
                let row = 400.0 - step as f32 * 7.3;
                assert_eq!(discards(&ctx, row, fill), 0, "{pixels_per_point} {row}");
                assert_eq!(
                    discards(&ctx_short, row, &short),
                    0,
                    "{pixels_per_point} {row}"
                );
            }
        }
    }

    #[test]
    fn filling_content_is_expected_to_follow_the_row() {
        let filled = Measured {
            width: 300.0,
            max: 299.6,
        };
        assert_eq!(filled.expected_width(250.2, 1.0), 251.0);
        let short = Measured {
            width: 40.0,
            max: 299.6,
        };
        assert_eq!(short.expected_width(250.2, 1.0), 40.0);
        assert_eq!(short.expected_width(30.0, 1.0), 30.0);
        assert_eq!(Measured::default().expected_width(250.0, 1.0), 0.0);
    }

    #[test]
    fn content_is_measured_in_whole_pixels() {
        assert_eq!(whole_pixels(vec2(10.2, 3.0), 1.0), vec2(11.0, 3.0));
        assert_eq!(whole_pixels(vec2(10.2, 3.0001), 2.0), vec2(10.5, 3.0));
        assert_eq!(whole_pixels(vec2(-1.0, 0.0), 2.0), vec2(0.0, 0.0));
    }

    #[test]
    fn reactions_reserve_room_below() {
        let mut heights = Vec::new();
        crate::test_ui(|ui| {
            let top = ui.cursor().top();
            ui.add(Bubble::new().text("Hi").reaction("👍 2"));
            heights.push(ui.cursor().top() - top);
        });
        assert!(
            heights[0] >= 41.0 + REACTION_OVERHANG - 1.0,
            "{}",
            heights[0]
        );
    }
}
