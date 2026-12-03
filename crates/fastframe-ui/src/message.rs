//! Chat messages, as gpui-kit's `Message` lays them out: an avatar, a
//! header with the author and time, the content, and a footer with the
//! delivery status and actions that appear on hover.

use egui::{
    Align, Color32, FontId, Id, Layout, Painter, Rect, Response, Role, Sense, Shape, Ui, UiBuilder,
    Vec2, WidgetInfo, pos2, vec2,
};

use crate::alert::weighted_font;
use crate::{Avatar, tokens};

/// Which side of the row a message sits on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MessageAlignment {
    /// The leading edge: messages received. The default.
    #[default]
    Start,
    /// The trailing edge: messages sent.
    End,
}

impl MessageAlignment {
    /// Whether the alignment puts a message on the right: `End` left to
    /// right, `Start` right to left.
    #[must_use]
    pub fn is_right(self, rtl: bool) -> bool {
        (self == Self::End) != rtl
    }
}

/// How far a sent message has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MessageStatus {
    /// Still being sent: a clock.
    Sending,
    /// Sent: one tick.
    Sent,
    /// Delivered: two ticks.
    Delivered,
    /// Read: two ticks in the info colour.
    Read,
    /// A voice or video message played: two ticks, as read.
    Played,
    /// Not sent: a warning in the danger colour.
    Failed,
}

impl MessageStatus {
    /// What a screen reader says, and what the footer shows.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Sending => "Sending",
            Self::Sent => "Sent",
            Self::Delivered => "Delivered",
            Self::Read => "Read",
            Self::Played => "Played",
            Self::Failed => "Failed to send",
        }
    }
}

/// The strokes of a status mark on a 24-unit grid, two units wide with
/// round caps and joins: ZapFast's own ticks, both as tall as each other,
/// and Lucide's `clock` and `circle-alert` lines (their circles are drawn
/// apart).
fn status_strokes(status: MessageStatus) -> &'static [&'static [(f32, f32)]] {
    match status {
        MessageStatus::Sending => &[&[(12.0, 6.0), (12.0, 12.0), (16.0, 14.0)]],
        MessageStatus::Sent => &[&[(4.75, 13.0), (9.25, 17.5), (19.25, 6.5)]],
        MessageStatus::Delivered | MessageStatus::Read | MessageStatus::Played => &[
            &[(1.5, 13.0), (6.0, 17.5), (16.0, 6.5)],
            &[(11.2, 16.2), (12.5, 17.5), (22.5, 6.5)],
        ],
        MessageStatus::Failed => &[&[(12.0, 8.0), (12.0, 12.0)], &[(12.0, 16.0)]],
    }
}

/// Paints the mark for `status` in `rect`, in `color`, on a 24-unit grid
/// with two-unit strokes and round caps: a clock while sending, one tick
/// when sent, two ticks as tall as each other when delivered, read or
/// played, and a circled exclamation mark when sending failed. The caller
/// chooses the colour, so read and played ticks can take their own (the
/// message components use the info colour) and ticks over a picture a
/// plain one.
///
/// ```
/// use fastframe_ui::MessageStatus;
///
/// fn ticks(ui: &egui::Ui, rect: egui::Rect, read: egui::Color32, plain: egui::Color32) {
///     let status = MessageStatus::Played;
///     let color = match status {
///         MessageStatus::Read | MessageStatus::Played => read,
///         _ => plain,
///     };
///     fastframe_ui::paint::message_status(ui.painter(), rect, status, color);
/// }
/// ```
pub fn paint_status(painter: &Painter, rect: Rect, status: MessageStatus, color: Color32) {
    let at = |(x, y): (f32, f32)| {
        pos2(
            rect.left() + x / 24.0 * rect.width(),
            rect.top() + y / 24.0 * rect.height(),
        )
    };
    let width = (rect.width() / 12.0).max(1.0);
    let feather = 1.0 / painter.pixels_per_point();
    if matches!(status, MessageStatus::Sending | MessageStatus::Failed) {
        painter.add(Shape::mesh(ring(
            at((12.0, 12.0)),
            rect.width() * 10.0 / 24.0,
            width / 2.0,
            color,
            feather,
        )));
    }
    for stroke in status_strokes(status) {
        let points: Vec<_> = stroke.iter().copied().map(at).collect();
        if let [dot] = points[..] {
            painter.circle_filled(dot, width / 2.0, color);
            continue;
        }
        let outline = round_stroke(&points, width / 2.0);
        painter.add(Shape::mesh(crate::paint::fill_outline(
            &outline,
            |_| color,
            feather,
        )));
    }
}

/// A circle of `radius` stroked `half_width` either side, as one mesh
/// whose `feather`-wide fade is centred on each edge, as the ticks' outline
/// is. egui's own circle stroke fades outward from the edge instead, which
/// draws a thin ring half a pixel heavier and larger than the ticks beside
/// it.
fn ring(
    center: egui::Pos2,
    radius: f32,
    half_width: f32,
    color: Color32,
    feather: f32,
) -> egui::Mesh {
    const SEGMENTS: u32 = 64;
    let half_feather = feather / 2.0;
    // Inner and outer opaque edges never cross, however thin the ring.
    let opaque = (half_width - half_feather).max(0.0);
    let radii = [
        (radius + half_width + half_feather, Color32::TRANSPARENT),
        (radius + opaque, color),
        (radius - opaque, color),
        (
            (radius - half_width - half_feather).max(0.0),
            Color32::TRANSPARENT,
        ),
    ];
    let mut mesh = egui::Mesh::default();
    for i in 0..SEGMENTS {
        let angle = i as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        let along = vec2(angle.cos(), angle.sin());
        for (r, c) in radii {
            mesh.colored_vertex(center + along * r, c);
        }
    }
    for i in 0..SEGMENTS {
        let (a, b) = (4 * i, 4 * ((i + 1) % SEGMENTS));
        for band in 0..3 {
            mesh.add_triangle(a + band, b + band, b + band + 1);
            mesh.add_triangle(a + band, b + band + 1, a + band + 1);
        }
    }
    mesh
}

/// The outline of `points` stroked `half_width` either side, with round
/// caps at both ends and round joins on the outside of each bend, as an
/// SVG stroke with `stroke-linecap` and `stroke-linejoin` round: one
/// simple polygon, so it fills in one pass and a translucent colour does
/// not darken where segments meet.
fn round_stroke(points: &[egui::Pos2], half_width: f32) -> Vec<egui::Pos2> {
    let mut points = points.to_vec();
    points.dedup_by(|b, a| a.distance(*b) < 1e-4);
    if points.len() < 2 {
        return Vec::new();
    }
    let directions: Vec<Vec2> = points
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).normalized())
        .collect();
    let normal = |direction: Vec2| vec2(-direction.y, direction.x);
    // Points on the arc round `centre` from `from` turning by `sweep`
    // radians, the first left out.
    let arc = |outline: &mut Vec<egui::Pos2>, centre: egui::Pos2, from: Vec2, sweep: f32| {
        let steps = ((sweep.abs() / (std::f32::consts::PI / 8.0)).ceil() as usize).max(1);
        let start = from.y.atan2(from.x);
        outline.extend((1..=steps).map(|step| {
            let angle = start + sweep * step as f32 / steps as f32;
            centre + vec2(angle.cos(), angle.sin()) * half_width
        }));
    };
    // One side of the stroke, from the first point to the last.
    let side = |outline: &mut Vec<egui::Pos2>, points: &[egui::Pos2], directions: &[Vec2]| {
        outline.push(points[0] + normal(directions[0]) * half_width);
        for i in 1..directions.len() {
            let (before, after) = (directions[i - 1], directions[i]);
            let turn = before.x * after.y - before.y * after.x;
            let along = before.dot(after);
            if turn.abs() < 1e-4 && along > 0.0 {
                continue;
            }
            if turn > 0.0 {
                // The inside of the bend: where the two edges cross.
                let miter = (normal(before) + normal(after)) * (half_width / (1.0 + along));
                outline.push(points[i] + miter);
            } else {
                outline.push(points[i] + normal(before) * half_width);
                arc(outline, points[i], normal(before), turn.atan2(along));
            }
        }
        let last = points.len() - 1;
        outline.push(points[last] + normal(directions[last - 1]) * half_width);
        // The round cap, back to the other side.
        arc(
            outline,
            points[last],
            normal(directions[last - 1]),
            -std::f32::consts::PI,
        );
    };
    let mut outline = Vec::new();
    side(&mut outline, &points, &directions);
    let reversed: Vec<_> = points.iter().rev().copied().collect();
    let back: Vec<Vec2> = directions
        .iter()
        .rev()
        .map(|direction| -*direction)
        .collect();
    side(&mut outline, &reversed, &back);
    outline.dedup_by(|b, a| a.distance(*b) < 1e-4);
    if outline
        .last()
        .is_some_and(|last| last.distance(outline[0]) < 1e-4)
    {
        outline.pop();
    }
    outline
}

/// A message row: avatar, author and time above, content in the middle
/// (usually [`Bubble`](crate::Bubble)s), and a footer with the delivery
/// status, a note, and actions that appear while the message is hovered or
/// one of them has keyboard focus.
///
/// The content is laid out right-aligned in a message at the end, so
/// bubbles without an alignment of their own follow it.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Avatar, Bubble, BubbleVariant, Button, Message, MessageAlignment, MessageStatus};
///
/// Message::new()
///     .avatar(Avatar::new().name("Alice"))
///     .author("Alice")
///     .time("10:24 AM")
///     .show(ui, |ui| {
///         ui.add(Bubble::new().text("Can you review this?").variant(BubbleVariant::Secondary));
///     });
/// Message::new()
///     .alignment(MessageAlignment::End)
///     .status(MessageStatus::Delivered)
///     .show_with_actions(
///         ui,
///         |ui| ui.add(Bubble::new().text("Sure, sending notes shortly.")),
///         |ui| ui.add(Button::ghost("Copy").xsmall()).clicked(),
///     );
/// # }
/// ```
#[must_use = "call `show` to add it"]
#[derive(Debug)]
pub struct Message<'a> {
    alignment: MessageAlignment,
    rtl: bool,
    avatar: Option<Avatar<'a>>,
    avatar_slot: bool,
    author: Option<String>,
    time: Option<String>,
    status: Option<MessageStatus>,
    footer: Option<String>,
    content_inset: bool,
    always_show_actions: bool,
    id_salt: Option<egui::IdSalt>,
}

impl Default for Message<'_> {
    fn default() -> Self {
        Self::new()
    }
}

/// What showing a [`Message`] produced.
#[derive(Debug)]
pub struct MessageResponse<R, A = ()> {
    /// The whole message, hover-sensing so it never takes clicks from its
    /// content.
    pub response: Response,
    /// What the content closure returned.
    pub inner: R,
    /// What the actions closure returned, when it ran.
    pub actions: Option<A>,
}

/// The avatar column's width (gpui-kit's `size_8`).
const AVATAR: f32 = 32.0;
/// Between the avatar and the content.
const AVATAR_GAP: f32 = 8.0;
/// Between the header, the content and the footer (gpui-kit's `0.625rem`).
const GAP: f32 = 10.0;
/// The header's and footer's inset from the content's edge.
const INSET: f32 = 12.0;
/// The header's and footer's text size (`text_xs`).
const META_SIZE: f32 = 12.0;
/// Between items in the header and footer.
const META_GAP: f32 = 4.0;

impl<'a> Message<'a> {
    /// A message at the start, with nothing in it yet.
    pub fn new() -> Self {
        Self {
            alignment: MessageAlignment::Start,
            rtl: false,
            avatar: None,
            avatar_slot: false,
            author: None,
            time: None,
            status: None,
            footer: None,
            content_inset: true,
            always_show_actions: false,
            id_salt: None,
        }
    }

    /// Which side of the row it sits on.
    pub fn alignment(mut self, alignment: MessageAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Lays the message out right to left: the start is the right side.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// The sender's avatar, 32 points across, level with the content's
    /// bottom edge.
    pub fn avatar(mut self, avatar: Avatar<'a>) -> Self {
        self.avatar = Some(avatar.diameter(AVATAR));
        self
    }

    /// Keeps the avatar's column empty, so a message later in a run lines
    /// up with the first.
    pub fn empty_avatar(mut self) -> Self {
        self.avatar_slot = true;
        self
    }

    /// The sender's name, in the header.
    pub fn author(mut self, author: impl Into<String>) -> Self {
        self.author = Some(author.into());
        self
    }

    /// When it was sent, in the header after the author.
    pub fn time(mut self, time: impl Into<String>) -> Self {
        self.time = Some(time.into());
        self
    }

    /// The delivery status, first in the footer.
    pub fn status(mut self, status: MessageStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// A note in the footer, such as "Read by 3 people".
    pub fn footer(mut self, footer: impl Into<String>) -> Self {
        self.footer = Some(footer.into());
        self
    }

    /// Whether the header and footer sit 12 points in from the content's
    /// edge, level with a bubble's text. On by default; turn it off for
    /// content without a surface, such as a ghost bubble.
    pub fn content_inset(mut self, inset: bool) -> Self {
        self.content_inset = inset;
        self
    }

    /// Shows the actions all the time, not only on hover.
    pub fn always_show_actions(mut self, always: bool) -> Self {
        self.always_show_actions = always;
        self
    }

    /// A stable id, for a message whose position among its siblings
    /// changes.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }

    /// Shows the message with `add` as its content.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> MessageResponse<R> {
        let shown = self.show_impl(ui, add, None::<fn(&mut Ui)>);
        MessageResponse {
            response: shown.response,
            inner: shown.inner,
            actions: None,
        }
    }

    /// Shows the message with `add` as its content and `actions` (copy,
    /// retry, react...) in its footer, faded in while it is hovered.
    pub fn show_with_actions<R, A>(
        self,
        ui: &mut Ui,
        add: impl FnOnce(&mut Ui) -> R,
        actions: impl FnOnce(&mut Ui) -> A,
    ) -> MessageResponse<R, A> {
        self.show_impl(ui, add, Some(actions))
    }

    fn show_impl<R, A>(
        self,
        ui: &mut Ui,
        add: impl FnOnce(&mut Ui) -> R,
        actions: Option<impl FnOnce(&mut Ui) -> A>,
    ) -> MessageResponse<R, A> {
        let theme = tokens(ui.ctx());
        let id = self
            .id_salt
            .map_or_else(|| ui.next_auto_id(), |salt| ui.make_persistent_id(salt));
        let right = self.alignment.is_right(self.rtl);
        let available = ui.available_rect_before_wrap();
        let has_avatar = self.avatar.is_some() || self.avatar_slot;
        let column = if has_avatar { AVATAR + AVATAR_GAP } else { 0.0 };
        let stack_rect = if right {
            Rect::from_min_max(
                available.min,
                pos2(available.right() - column, available.bottom()),
            )
        } else {
            Rect::from_min_max(
                pos2(available.left() + column, available.top()),
                available.max,
            )
        };
        let inset = if self.content_inset { INSET } else { 0.0 };
        let align = if right { Align::Max } else { Align::Min };

        let mut stack = ui.new_child(
            UiBuilder::new()
                .id_salt(id.with("stack"))
                .max_rect(stack_rect)
                .layout(Layout::top_down(align)),
        );
        crate::derived_style::set_derived_style(
            &mut stack,
            "fastframe_ui::message_stack",
            |style| {
                style.spacing.item_spacing.y = GAP;
            },
        );
        let muted = theme.muted_foreground;
        let medium = weighted_font(ui.ctx(), META_SIZE, "inter-medium");
        let mut header_parts = Vec::new();
        if let Some(author) = &self.author {
            header_parts.push(author.clone());
        }
        if let Some(time) = &self.time {
            header_parts.push(time.clone());
        }
        if !header_parts.is_empty() {
            meta_row(&mut stack, right, inset, &header_parts, &medium, muted);
        }
        let content_top = stack.cursor().top();
        // The scope shares the stack's style, its gap already set.
        let inner = stack.scope(add);
        let content_bottom = inner.response.rect.bottom().max(content_top);
        let inner = inner.inner;
        let mut bottom = stack.min_rect().bottom().max(content_bottom);

        // The avatar sits level with the content's bottom edge, whatever the
        // footer holds.
        if let Some(avatar) = self.avatar {
            let x = if right {
                available.right() - AVATAR
            } else {
                available.left()
            };
            let rect = Rect::from_min_size(
                pos2(x, (content_bottom - AVATAR).max(available.top())),
                Vec2::splat(AVATAR),
            );
            ui.place(rect, avatar);
            bottom = bottom.max(rect.bottom());
        }

        // The footer: below the row, level with the content column.
        let footer_parts: Vec<String> = self.footer.iter().cloned().collect();
        let has_footer = self.status.is_some() || !footer_parts.is_empty() || actions.is_some();
        let mut actions_out = None;
        if has_footer {
            let top = bottom + GAP;
            let footer_rect = Rect::from_min_max(pos2(stack_rect.left(), top), stack_rect.max);
            let mut footer = ui.new_child(
                UiBuilder::new()
                    .id_salt(id.with("footer"))
                    .max_rect(footer_rect)
                    .layout(Layout::top_down(align)),
            );
            let row_id = id.with("footer-row");
            let previous_actions: Option<Rect> =
                ui.ctx().data(|data| data.get_temp(id.with("actions-rect")));
            let previous_rect: Option<Rect> = ui.ctx().data(|data| data.get_temp(id.with("rect")));
            let hovered = previous_rect.is_some_and(|rect| ui.rect_contains_pointer(rect));
            let focus_within = previous_actions.is_some_and(|rect| {
                ui.memory(|memory| memory.focused())
                    .and_then(|focused| ui.ctx().read_response(focused))
                    .is_some_and(|focused| rect.contains(focused.rect.center()))
            });
            let reveal = self.always_show_actions || hovered || focus_within;
            let opacity = ui.ctx().animate_bool_with_time(
                id.with("actions"),
                reveal,
                crate::Speed::Quick.seconds(ui),
            );
            let status = self.status;
            let row = aligned_row(&mut footer, row_id, right, inset, 20.0, |ui| {
                crate::derived_style::set_derived_style(
                    ui,
                    "fastframe_ui::message_footer",
                    |style| {
                        style.spacing.item_spacing.x = META_GAP;
                    },
                );
                if let Some(status) = status {
                    let color = if status == MessageStatus::Failed {
                        theme.danger.background
                    } else {
                        muted
                    };
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    paint_status(ui.painter(), rect, status, color);
                    response.widget_info(|| {
                        WidgetInfo::labeled(Role::Image, ui.is_enabled(), status.label())
                    });
                    ui.label(
                        egui::RichText::new(status.label())
                            .font(medium.clone())
                            .color(color),
                    );
                }
                for part in &footer_parts {
                    ui.label(egui::RichText::new(part).font(medium.clone()).color(muted));
                }
                actions.map(|actions| {
                    let shown = ui.scope(|ui| {
                        let gap = crate::theme::spacing(ui.ctx()).xsmall;
                        crate::derived_style::set_derived_style(
                            ui,
                            ("fastframe_ui::message_actions", gap.to_bits()),
                            |style| style.spacing.item_spacing.x = gap,
                        );
                        ui.multiply_opacity(opacity);
                        ui.horizontal(|ui| actions(ui)).inner
                    });
                    ui.ctx().data_mut(|data| {
                        data.insert_temp(id.with("actions-rect"), shown.response.rect)
                    });
                    shown.inner
                })
            });
            actions_out = row.inner;
            bottom = bottom.max(row.rect.bottom());
        }

        let rect = Rect::from_min_max(
            pos2(available.left(), available.top()),
            pos2(available.right(), bottom),
        );
        ui.ctx()
            .data_mut(|data| data.insert_temp(id.with("rect"), rect));
        ui.advance_cursor_after_rect(rect);
        let response = ui.interact(rect, id, Sense::hover());
        MessageResponse {
            response,
            inner,
            actions: actions_out,
        }
    }
}

/// The header or footer text: `parts` with gaps between them, on the
/// message's side.
fn meta_row(ui: &mut Ui, right: bool, inset: f32, parts: &[String], font: &FontId, color: Color32) {
    let galleys: Vec<_> = parts
        .iter()
        .map(|part| {
            crate::bidi::reorder(
                ui.painter()
                    .layout_no_wrap(part.clone(), font.clone(), color),
            )
        })
        .collect();
    let width = galleys.iter().map(|galley| galley.size().x).sum::<f32>()
        + META_GAP * galleys.len().saturating_sub(1) as f32
        + inset;
    let height = galleys
        .iter()
        .map(|galley| galley.size().y)
        .fold(0.0, f32::max);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let text = parts.join(" ");
    response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), &text));
    let mut x = if right {
        rect.left()
    } else {
        rect.left() + inset
    };
    for galley in galleys {
        let width = galley.size().x;
        ui.painter()
            .galley_with_override_text_color(pos2(x, rect.top()), galley, color);
        x += width + META_GAP;
    }
}

/// What [`aligned_row`] produced.
pub(crate) struct AlignedRow<R> {
    pub(crate) inner: R,
    pub(crate) rect: Rect,
}

/// A left-to-right row of widgets, on the right of `ui` when `right`, `inset`
/// in from that edge. Its width comes from the last frame, and a change
/// redoes the frame, so the row's own order never reverses.
pub(crate) fn aligned_row<R>(
    ui: &mut Ui,
    id: Id,
    right: bool,
    inset: f32,
    height: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> AlignedRow<R> {
    let align = if right { Align::Max } else { Align::Min };
    placed_row(ui, id, align, inset, height, add)
}

/// [`aligned_row`] at the start, centre or end of `ui`. Its items are
/// centred on a line `height` points high.
pub(crate) fn placed_row<R>(
    ui: &mut Ui,
    id: Id,
    align: Align,
    inset: f32,
    height: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> AlignedRow<R> {
    let available = ui.available_rect_before_wrap();
    let width: f32 = ui.ctx().data(|data| data.get_temp(id)).unwrap_or(0.0);
    let left = match align {
        Align::Min => available.left() + inset,
        Align::Center => available.center().x - width / 2.0,
        Align::Max => available.right() - inset - width,
    };
    let mut row = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(Rect::from_min_max(
                pos2(left, available.top()),
                pos2(
                    available.right().max(left + width),
                    available.top() + height,
                ),
            ))
            .layout(Layout::left_to_right(Align::Center)),
    );
    let inner = add(&mut row);
    let rect = row.min_rect();
    if (rect.width() - width).abs() > 0.5 {
        ui.ctx().data_mut(|data| data.insert_temp(id, rect.width()));
        // A row at the start is placed without its width.
        if align != Align::Min {
            ui.ctx().request_discard("a row changed width");
        }
    }
    ui.advance_cursor_after_rect(rect);
    AlignedRow { inner, rect }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Bubble;

    #[test]
    fn alignment_mirrors_right_to_left() {
        assert!(!MessageAlignment::Start.is_right(false));
        assert!(MessageAlignment::End.is_right(false));
        assert!(MessageAlignment::Start.is_right(true));
        assert!(!MessageAlignment::End.is_right(true));
    }

    #[test]
    fn statuses_have_labels() {
        assert_eq!(MessageStatus::Read.label(), "Read");
        assert_eq!(MessageStatus::Played.label(), "Played");
        assert_eq!(MessageStatus::Failed.label(), "Failed to send");
    }

    /// Sent shows one tick; delivered, read and played two, where the
    /// second reaches as high as the first and sits to its right
    /// (ZapFast's `delivery_ticks_are_our_own_equal_height_glyphs`).
    #[test]
    fn the_ticks_are_as_tall_as_each_other() {
        assert_eq!(status_strokes(MessageStatus::Sent).len(), 1);
        for status in [
            MessageStatus::Delivered,
            MessageStatus::Read,
            MessageStatus::Played,
        ] {
            let ticks = status_strokes(status);
            assert_eq!(ticks.len(), 2, "{status:?}");
            let tops: Vec<(f32, f32)> = ticks
                .iter()
                .map(|tick| *tick.last().expect("a tick has points"))
                .collect();
            assert_eq!(tops[0].1, tops[1].1, "both ticks are as tall: {tops:?}");
            assert!(tops[1].0 > tops[0].0, "the second tick sits to the right");
            let bottoms: Vec<f32> = ticks.iter().map(|tick| tick[1].1).collect();
            assert_eq!(bottoms[0], bottoms[1], "and as deep: {bottoms:?}");
        }
        assert_eq!(
            status_strokes(MessageStatus::Played),
            status_strokes(MessageStatus::Read)
        );
    }

    /// A stroke's outline runs half its width from the line all round,
    /// round at both ends and on the outside of each bend, and never
    /// crosses itself, so it fills in one pass.
    #[test]
    fn a_round_stroke_is_one_simple_outline_half_its_width_from_the_line() {
        let distance_to = |line: &[egui::Pos2], point: egui::Pos2| {
            line.windows(2)
                .map(|pair| {
                    let (a, b) = (pair[0], pair[1]);
                    let t = ((point - a).dot(b - a) / (b - a).length_sq()).clamp(0.0, 1.0);
                    point.distance(a + (b - a) * t)
                })
                .fold(f32::MAX, f32::min)
        };
        let crosses = |a: egui::Pos2, b: egui::Pos2, c: egui::Pos2, d: egui::Pos2| {
            let turn = |p: egui::Pos2, q: egui::Pos2, r: egui::Pos2| {
                (q - p).x * (r - p).y - (q - p).y * (r - p).x
            };
            turn(a, b, c) * turn(a, b, d) < 0.0 && turn(c, d, a) * turn(c, d, b) < 0.0
        };
        for status in [
            MessageStatus::Sending,
            MessageStatus::Sent,
            MessageStatus::Delivered,
            MessageStatus::Failed,
        ] {
            for size in [12.0, 14.0, 24.0] {
                for stroke in status_strokes(status).iter().filter(|s| s.len() > 1) {
                    let line: Vec<_> = stroke
                        .iter()
                        .map(|&(x, y)| pos2(3.0 + x / 24.0 * size, 5.0 + y / 24.0 * size))
                        .collect();
                    let half = size / 24.0;
                    let outline = round_stroke(&line, half);
                    let n = outline.len();
                    assert!(n >= 8, "{status:?}: {n} points");
                    for point in &outline {
                        let away = distance_to(&line, *point);
                        assert!((away - half).abs() < 1e-3, "{status:?} {point:?}: {away}");
                    }
                    for i in 0..n {
                        for j in i + 2..n {
                            if (j + 1) % n == i {
                                continue;
                            }
                            assert!(
                                !crosses(
                                    outline[i],
                                    outline[(i + 1) % n],
                                    outline[j],
                                    outline[(j + 1) % n]
                                ),
                                "{status:?} at {size}: edges {i} and {j} cross"
                            );
                        }
                    }
                    // Round caps reach past both ends.
                    let ends = [line[0], line[line.len() - 1]];
                    for (end, next) in [(ends[0], line[1]), (ends[1], line[line.len() - 2])] {
                        let beyond = end + (end - next).normalized() * half;
                        assert!(
                            outline
                                .iter()
                                .any(|point| point.distance(beyond) < 0.05 * half),
                            "{status:?}: no cap at {end:?}"
                        );
                    }
                }
            }
        }
    }

    /// The clock's and the failure mark's circle fades across its edges
    /// as the ticks' outline does, centred on them, so it is no heavier or
    /// larger than the ticks beside it.
    #[test]
    fn a_status_ring_fades_across_its_edges_like_the_ticks() {
        let center = pos2(20.0, 20.0);
        let (radius, half_width, feather) = (6.0, 0.75, 0.5);
        let mesh = ring(center, radius, half_width, Color32::WHITE, feather);
        assert!(!mesh.indices.is_empty());
        for vertex in &mesh.vertices {
            let distance = (vertex.pos.distance(center) - radius).abs();
            let expected = if vertex.color == Color32::TRANSPARENT {
                half_width + feather / 2.0
            } else {
                half_width - feather / 2.0
            };
            assert!(
                (distance - expected).abs() < 1e-4,
                "{distance} vs {expected}"
            );
        }
        // A ring thinner than its feather keeps its opaque edges together.
        let thin = ring(center, radius, 0.1, Color32::WHITE, feather);
        for vertex in thin
            .vertices
            .iter()
            .filter(|v| v.color != Color32::TRANSPARENT)
        {
            assert!((vertex.pos.distance(center) - radius).abs() < 1e-4);
        }
    }

    /// Every mark is painted in the colour it is given, so an app chooses
    /// its own for read and played ticks or ticks over a picture.
    #[test]
    fn a_status_is_painted_in_the_colour_given() {
        let color = Color32::from_rgb(52, 183, 241);
        for status in [
            MessageStatus::Sending,
            MessageStatus::Sent,
            MessageStatus::Delivered,
            MessageStatus::Read,
            MessageStatus::Played,
            MessageStatus::Failed,
        ] {
            let ctx = egui::Context::default();
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let rect = Rect::from_min_size(pos2(10.0, 10.0), Vec2::splat(16.0));
                crate::paint::message_status(ui.painter(), rect, status, color);
            });
            output.textures_delta.clear();
            let mut colours = Vec::new();
            for clipped in &output.shapes {
                match &clipped.shape {
                    Shape::Mesh(mesh) => colours.extend(
                        mesh.vertices
                            .iter()
                            .map(|vertex| vertex.color)
                            .filter(|colour| *colour != Color32::TRANSPARENT),
                    ),
                    Shape::Circle(circle) => {
                        colours.push(if circle.fill == Color32::TRANSPARENT {
                            circle.stroke.color
                        } else {
                            circle.fill
                        });
                    }
                    // Nothing else is painted but the frame's background.
                    _ => {}
                }
            }
            assert!(!colours.is_empty(), "{status:?} paints");
            assert!(
                colours.iter().all(|c| *c == color),
                "{status:?}: {colours:?}"
            );
        }
    }

    #[test]
    fn an_outgoing_message_puts_its_avatar_and_bubble_on_the_right() {
        let mut out = Vec::new();
        crate::test_ui(|ui| {
            let right = ui.available_rect_before_wrap().right();
            let shown = Message::new()
                .alignment(MessageAlignment::End)
                .avatar(Avatar::new().name("You"))
                .author("You")
                .show(ui, |ui| ui.add(Bubble::new().text("Hi")));
            out.push((right, shown.inner.rect, shown.response.rect));
        });
        let (right, bubble, message) = out[0];
        // The bubble sits left of the avatar's column.
        assert_eq!(bubble.right(), right - AVATAR - AVATAR_GAP);
        assert!(message.height() >= bubble.height());
    }

    #[test]
    fn an_incoming_message_puts_its_bubble_after_the_avatar() {
        let mut out = Vec::new();
        crate::test_ui(|ui| {
            let left = ui.available_rect_before_wrap().left();
            let shown = Message::new()
                .avatar(Avatar::new().name("Alice"))
                .footer("Read")
                .show(ui, |ui| ui.add(Bubble::new().text("Hi")));
            out.push((left, shown.inner.rect));
        });
        let (left, bubble) = out[0];
        assert_eq!(bubble.left(), left + AVATAR + AVATAR_GAP);
    }

    #[test]
    fn actions_run_and_return() {
        let mut returned = None;
        crate::test_ui(|ui| {
            let shown = Message::new().show_with_actions(ui, |_| (), |_| 7);
            returned = shown.actions;
        });
        assert_eq!(returned, Some(7));
    }
}
