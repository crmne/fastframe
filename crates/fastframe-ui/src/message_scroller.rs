//! A transcript's scroll view: it follows new messages while at the
//! bottom, keeps its place when older ones load above, and offers a "jump
//! to latest" button with the unread count.

use std::borrow::Cow;

use egui::{
    Align, Color32, Margin, Mesh, Painter, Rect, Response, Role, Sense, Shape, Stroke, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};

use crate::{Badge, Button, Rounded, tokens};

/// What a [`MessageScroller`] keeps between frames. The app owns it, beside
/// its messages, and tells it when messages arrive or load.
///
/// ```
/// use fastframe_ui::MessageScrollerState;
///
/// let mut state = MessageScrollerState::new();
/// state.append(1); // a new message arrived at the bottom
/// state.prepend(20); // twenty older ones loaded at the top
/// state.scroll_to_end();
/// assert_eq!(state.unread(), 0);
/// ```
#[derive(Clone, Debug, Default)]
pub struct MessageScrollerState {
    scrolled_up: bool,
    unread: usize,
    jump: bool,
    /// The next jump lands at once rather than gliding: it follows rows
    /// that grew under a view already at the end.
    snap: bool,
    prepended: bool,
    content_height: f32,
    /// How far the view could scroll last frame.
    max_offset: f32,
    offset: Option<f32>,
    shown: bool,
}

impl MessageScrollerState {
    /// A transcript at its bottom, with nothing unread.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Tells the scroller `count` messages arrived at the bottom. They count
    /// as unread while the view is scrolled up; at the bottom it follows
    /// them.
    pub fn append(&mut self, count: usize) {
        if self.scrolled_up {
            self.unread += count;
        }
    }

    /// Tells the scroller `count` older messages were inserted at the top,
    /// so the next frame keeps the messages in view where they are.
    pub fn prepend(&mut self, count: usize) {
        if count > 0 {
            self.prepended = true;
        }
    }

    /// Scrolls to the newest message and follows from there.
    pub fn scroll_to_end(&mut self) {
        self.jump = true;
        self.unread = 0;
    }

    /// Scrolls to the oldest message.
    pub fn scroll_to_top(&mut self) {
        self.offset = Some(0.0);
        self.jump = false;
    }

    /// Whether the view is scrolled up from the newest message.
    #[must_use]
    pub fn is_scrolled_up(&self) -> bool {
        self.scrolled_up
    }

    /// Whether the view follows new messages: it is at the bottom.
    #[must_use]
    pub fn is_following(&self) -> bool {
        !self.scrolled_up
    }

    /// How many messages arrived while the view was scrolled up.
    #[must_use]
    pub fn unread(&self) -> usize {
        self.unread
    }

    /// Clears the unread count without scrolling.
    pub fn mark_read(&mut self) {
        self.unread = 0;
    }

    /// Takes in where the view ended up this frame: scrolled `offset` down
    /// `content` points of messages in a viewport `viewport` points high.
    /// Returns the offset that keeps the view in place after a prepend.
    fn settle(&mut self, offset: f32, content: f32, viewport: f32) -> Option<f32> {
        let max = (content - viewport).max(0.0);
        let keep = if self.prepended {
            self.prepended = false;
            let grown = content - self.content_height;
            // At the bottom the view follows anyway; only a view scrolled up
            // shifts down by what was added above it.
            (self.scrolled_up && grown > 0.0 && self.content_height > 0.0)
                .then(|| (offset + grown).min(max))
        } else {
            None
        };
        // Rows that grew below a view following the end (rows measuring
        // themselves on the frames after the first, a message appended),
        // or a view that grew shorter (a composer growing under it), leave
        // it short of the new end: it follows on to it, rather than count
        // as scrolled up and offer to jump where it already was.
        let farther = max - self.max_offset;
        let seen = self.content_height > 0.0;
        self.content_height = content;
        self.max_offset = max;
        if keep.is_none() && seen && !self.scrolled_up && farther > 0.5 {
            self.jump = true;
            self.snap = true;
            return None;
        }
        let at = keep.unwrap_or(offset);
        self.scrolled_up = max > 0.0 && at < max - 1.0;
        if !self.scrolled_up {
            self.unread = 0;
        }
        keep
    }
}

/// A scroll view of message rows that sticks to the bottom as messages
/// arrive, keeps its place when older messages load at the top, and shows a
/// round "jump to latest" button with the unread count while scrolled up.
///
/// Rows are padded by default: 12 points at the sides, 32 between
/// rows, and 8 above the first and below the last. Every row is laid out each
/// frame, which suits transcripts of a few hundred messages.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, messages: &[String], state: &mut fastframe_ui::MessageScrollerState) {
/// use fastframe_ui::{Bubble, MessageScroller};
///
/// let shown = MessageScroller::new(state).show_rows(ui, messages.len(), |ui, index| {
///     ui.add(Bubble::new().text(messages[index].as_str()));
/// });
/// if shown.near_top {
///     // load older messages, then call `state.prepend(count)`
/// }
/// # }
/// ```
#[must_use = "call `show_rows` to add it"]
#[derive(Debug)]
pub struct MessageScroller<'s> {
    state: &'s mut MessageScrollerState,
    id_salt: Option<egui::IdSalt>,
    scrollbar: bool,
    jump_button: bool,
    jump_label: Cow<'s, str>,
    bottom_fade: bool,
    max_height: Option<f32>,
    row_gap: f32,
}

/// What showing a [`MessageScroller`] produced.
#[derive(Debug)]
pub struct MessageScrollerResponse {
    /// The viewport, announced as a log.
    pub response: Response,
    /// Whether the view is within a screen of the top, where an app loads
    /// older messages.
    pub near_top: bool,
    /// Whether the jump button was clicked this frame.
    pub jumped: bool,
}

/// The bottom fade's height (`3rem`).
const FADE: f32 = 48.0;

/// The top edge's fade, in points: once the transcript scrolls under its
/// top edge, the messages fade out over this much rather than ending in
/// a hard cut through a line of text.
const TOP_FADE: f32 = 16.0;

impl<'s> MessageScroller<'s> {
    /// A scroller keeping its place in `state`.
    pub fn new(state: &'s mut MessageScrollerState) -> Self {
        Self {
            state,
            id_salt: None,
            scrollbar: true,
            jump_button: true,
            jump_label: Cow::Borrowed("Jump to latest"),
            bottom_fade: false,
            max_height: None,
            row_gap: 32.0,
        }
    }

    /// A stable id, for several scrollers in one `Ui`.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }

    /// Whether the scroll bar shows. On by default.
    pub fn scrollbar(mut self, scrollbar: bool) -> Self {
        self.scrollbar = scrollbar;
        self
    }

    /// Whether the jump button shows while scrolled up. On by default.
    pub fn jump_button(mut self, jump_button: bool) -> Self {
        self.jump_button = jump_button;
        self
    }

    /// The jump button's tooltip and spoken name, instead of
    /// "Jump to latest".
    pub fn jump_label(mut self, label: impl Into<Cow<'s, str>>) -> Self {
        self.jump_label = label.into();
        self
    }

    /// Fades the bottom edge into the background while scrolled up.
    pub fn bottom_fade(mut self, fade: bool) -> Self {
        self.bottom_fade = fade;
        self
    }

    /// At most this tall, instead of the space available.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self
    }

    /// The space between rows, instead of 32 points.
    pub fn row_gap(mut self, gap: f32) -> Self {
        self.row_gap = gap;
        self
    }

    /// Shows `count` rows, each drawn by `row` with its index.
    pub fn show_rows(
        self,
        ui: &mut Ui,
        count: usize,
        mut row: impl FnMut(&mut Ui, usize),
    ) -> MessageScrollerResponse {
        let theme = tokens(ui.ctx());
        let id = ui.make_persistent_id(
            self.id_salt
                .unwrap_or_else(|| egui::IdSalt::new("message_scroller")),
        );
        let reduced = crate::spinner::reduced_motion(ui);
        // A transcript opens at its newest message.
        let first = !std::mem::replace(&mut self.state.shown, true);
        let jump = std::mem::take(&mut self.state.jump) || (first && self.state.offset.is_none());
        let instant = reduced || first || std::mem::take(&mut self.state.snap);
        let mut area = egui::ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .scroll_bar_visibility(if self.scrollbar {
                egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded
            } else {
                egui::scroll_area::ScrollBarVisibility::AlwaysHidden
            });
        if let Some(height) = self.max_height {
            // Its own height even where the layout offers less (a row).
            area = area.max_height(height).min_scrolled_height(height);
        }
        if let Some(offset) = self.state.offset.take() {
            area = area.vertical_scroll_offset(offset);
        }
        let row_gap = self.row_gap;
        // The rows sit the look's content inset in from the sides, as the
        // header and composer round a transcript do.
        let inset = theme.shape.metrics.content_inset.round().clamp(0.0, 127.0) as i8;
        let output = area.show(ui, |ui| {
            let space = crate::theme::spacing(ui.ctx());
            ui.add_space(space.small);
            for index in 0..count {
                egui::Frame::NONE
                    .inner_margin(Margin::symmetric(inset, 0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        row(ui, index);
                    });
                if index + 1 < count {
                    ui.add_space(row_gap);
                }
            }
            let space = crate::theme::spacing(ui.ctx());
            ui.add_space(space.small);
            if jump {
                let animation = if instant {
                    egui::style::ScrollAnimation::none()
                } else {
                    egui::style::ScrollAnimation::duration(0.3)
                };
                ui.scroll_to_cursor_animation(Some(Align::BOTTOM), animation);
            }
        });
        let viewport = output.inner_rect;
        let offset = output.state.clamped_offset().y;
        if let Some(keep) = self
            .state
            .settle(offset, output.content_size.y, viewport.height())
        {
            self.state.offset = Some(keep);
            ui.ctx()
                .request_discard("older messages loaded above the view");
        }
        if self.state.jump {
            // Rows grew under a view following the end: it moves on to the
            // new end next frame.
            ui.ctx().request_repaint();
        }
        if jump {
            // The animated scroll lands at the bottom; count it as there now
            // so the button fades out at once.
            self.state.scrolled_up = false;
            self.state.unread = 0;
        }
        let response = ui.interact(viewport, id.with("log"), Sense::hover());
        response.widget_info(|| WidgetInfo::new(Role::Log));

        // Messages scrolled under the top edge fade out into it, as far as
        // they have scrolled, so no line is cut through mid-glyph.
        let under_top = (offset / TOP_FADE).clamp(0.0, 1.0);
        if under_top > 0.0 {
            let rect = Rect::from_min_size(viewport.min, vec2(viewport.width(), TOP_FADE));
            paint_fade(
                ui.painter(),
                rect,
                crate::color::with_opacity(theme.background, under_top),
                Color32::TRANSPARENT,
            );
        }

        let scrolled_up = self.state.scrolled_up;
        // Standard, 200 ms.
        let time = crate::Speed::Standard.seconds(ui);
        if self.bottom_fade {
            let shown = ui
                .ctx()
                .animate_bool_with_time(id.with("fade"), scrolled_up, time);
            if shown > 0.0 {
                let rect = Rect::from_min_max(
                    pos2(viewport.left(), viewport.bottom() - FADE),
                    viewport.max,
                );
                paint_fade(
                    ui.painter(),
                    rect,
                    Color32::TRANSPARENT,
                    crate::color::with_opacity(theme.background, shown),
                );
            }
        }
        let mut jumped = false;
        if self.jump_button {
            let shown = ui
                .ctx()
                .animate_bool_with_time(id.with("jump"), scrolled_up, time);
            if shown > 0.0 {
                let side = 32.0;
                let bottom = viewport.bottom() - (8.0 + 8.0 * shown);
                let rect = Rect::from_min_size(
                    pos2(viewport.center().x - side / 2.0, bottom - side),
                    Vec2::splat(side),
                );
                let unread = self.state.unread;
                let label = self.jump_label.clone();
                let clicked = ui
                    .scope(|ui| {
                        ui.multiply_opacity(shown);
                        Badge::new()
                            .count(unread)
                            .label(format!("{unread} unread"))
                            .show(ui, |ui| {
                                ui.place(
                                    rect,
                                    Button::glyph_only(arrow_down)
                                        .rounded(Rounded::Full)
                                        .disabled(!scrolled_up),
                                )
                                .on_hover_text(label.clone())
                            })
                    })
                    .inner
                    .clicked();
                if clicked {
                    self.state.scroll_to_end();
                    jumped = true;
                }
            }
        }

        MessageScrollerResponse {
            response,
            near_top: offset < viewport.height(),
            jumped,
        }
    }
}

/// Lucide's `arrow-down`.
fn arrow_down(painter: &Painter, rect: Rect, color: Color32) {
    let at = |x: f32, y: f32| {
        pos2(
            rect.left() + x / 24.0 * rect.width(),
            rect.top() + y / 24.0 * rect.height(),
        )
    };
    let stroke = Stroke::new((rect.width() / 12.0).max(1.0), color);
    painter.line_segment([at(12.0, 5.0), at(12.0, 19.0)], stroke);
    painter.add(Shape::line(
        vec![at(19.0, 12.0), at(12.0, 19.0), at(5.0, 12.0)],
        stroke,
    ));
}

/// A vertical gradient over `rect`, from `top` to `bottom`.
fn paint_fade(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_messages_count_as_unread_only_while_scrolled_up() {
        let mut state = MessageScrollerState::new();
        state.append(3);
        assert_eq!(state.unread(), 0);
        state.settle(0.0, 1000.0, 400.0);
        assert!(state.is_scrolled_up());
        state.append(2);
        assert_eq!(state.unread(), 2);
        // Back at the bottom, they are read.
        state.settle(600.0, 1000.0, 400.0);
        assert!(state.is_following());
        assert_eq!(state.unread(), 0);
    }

    #[test]
    fn jumping_clears_the_count() {
        let mut state = MessageScrollerState::new();
        state.settle(0.0, 1000.0, 400.0);
        state.append(5);
        state.scroll_to_end();
        assert_eq!(state.unread(), 0);
        assert!(state.jump);
    }

    #[test]
    fn a_prepend_keeps_a_scrolled_up_view_in_place() {
        let mut state = MessageScrollerState::new();
        state.settle(100.0, 1000.0, 400.0);
        state.prepend(10);
        // 500 points of older messages arrived above.
        assert_eq!(state.settle(100.0, 1500.0, 400.0), Some(600.0));
        // Only once.
        assert_eq!(state.settle(600.0, 1500.0, 400.0), None);
    }

    #[test]
    fn a_prepend_at_the_bottom_leaves_the_view_following() {
        let mut state = MessageScrollerState::new();
        state.settle(600.0, 1000.0, 400.0);
        state.prepend(10);
        assert_eq!(state.settle(1100.0, 1500.0, 400.0), None);
        assert!(state.is_following());
    }

    #[test]
    fn rows_growing_under_a_following_view_are_followed() {
        let mut state = MessageScrollerState::new();
        state.settle(600.0, 1000.0, 400.0);
        assert_eq!(state.settle(600.0, 1200.0, 400.0), None);
        assert!(state.is_following());
        assert!(state.jump && state.snap);
        // A view that grows shorter at the end follows on too.
        let mut state = MessageScrollerState::new();
        state.settle(600.0, 1000.0, 400.0);
        state.settle(600.0, 1000.0, 300.0);
        assert!(state.is_following());
        assert!(state.jump);
        // Scrolled up, the view stays where it is.
        let mut state = MessageScrollerState::new();
        state.settle(100.0, 1000.0, 400.0);
        state.settle(100.0, 1200.0, 400.0);
        assert!(state.is_scrolled_up());
        assert!(!state.jump);
    }

    #[test]
    fn short_content_is_never_scrolled_up() {
        let mut state = MessageScrollerState::new();
        state.settle(0.0, 200.0, 400.0);
        assert!(!state.is_scrolled_up());
    }

    #[test]
    fn rows_are_drawn_in_order() {
        let mut seen = Vec::new();
        let mut state = MessageScrollerState::new();
        crate::test_ui(|ui| {
            let shown = MessageScroller::new(&mut state)
                .max_height(200.0)
                .show_rows(ui, 3, |ui, index| {
                    seen.push(index);
                    ui.label("row");
                });
            assert!(shown.response.rect.height() <= 200.0);
        });
        assert_eq!(seen, vec![0, 1, 2]);
    }

    /// A transcript that opens at its newest message is at the bottom, so
    /// it offers no jump to it, even when its rows grow on the frames after
    /// the first, as rows that measure themselves do.
    #[test]
    fn a_transcript_opened_at_its_end_is_not_scrolled_up() {
        for grows in [false, true] {
            let ctx = egui::Context::default();
            ctx.global_style_mut(|style| style.animation_time = 0.0);
            let mut state = MessageScrollerState::new();
            for frame in 0..6 {
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    MessageScroller::new(&mut state)
                        .max_height(200.0)
                        .show_rows(ui, 30, |ui, _| {
                            let height = if grows && frame > 0 { 40.0 } else { 20.0 };
                            ui.allocate_exact_size(egui::vec2(100.0, height), Sense::hover());
                        });
                });
                output.textures_delta.clear();
            }
            assert!(state.is_following(), "rows grow: {grows}");
        }
    }

    /// A transcript that opens at its newest message has older ones under
    /// its top edge, which fade into the background there rather than end
    /// in a cut through a line.
    #[test]
    fn messages_under_the_top_edge_fade_out() {
        let ctx = egui::Context::default();
        let background = tokens(&ctx).background;
        let mut state = MessageScrollerState::new();
        let mut faded = false;
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                MessageScroller::new(&mut state)
                    .max_height(200.0)
                    .show_rows(ui, 40, |ui, _| {
                        ui.label("row");
                    });
            });
            output.textures_delta.clear();
            faded = output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, Shape::Mesh(mesh)
                    if mesh.vertices.first().is_some_and(|v| v.color == background)
                        && mesh.vertices.get(2).is_some_and(|v| v.color == Color32::TRANSPARENT))
            });
        }
        assert!(faded, "the top edge fades");
    }
}
