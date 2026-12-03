//! Notifications: toasts stacked in a corner of the window, as gpui-kit's
//! `Notification` and its sonner-style toast stack.

use std::sync::Arc;

use egui::{
    Align2, Area, Color32, Context, CornerRadius, Galley, Id, Order, Rect, Role, Sense, Stroke, Ui,
    UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::alert::icons;
use crate::button::GlyphFn;
use crate::progress::cubic_bezier;
use crate::{Button, Tokens, tokens};

/// How long a toast takes to come in, in seconds (gpui-kit's 400 ms).
const ENTER_TIME: f32 = 0.4;

/// How far a toast travels as it comes in or leaves, in points.
const TRAVEL: f32 = 96.0;

/// How much of each older toast shows behind the newest while the stack
/// is collapsed, in points.
const PEEK: f32 = 14.0;

/// The gap between toasts while the stack is spread out, in points.
const GAP: f32 = 14.0;

/// How much narrower each older toast is while collapsed, as a share of
/// the stack's width.
const SCALE_STEP: f32 = 0.05;

/// How many toasts show while the stack is collapsed.
const COLLAPSED_VISIBLE: usize = 3;

/// A notification's kind, which picks its icon and colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NotificationType {
    /// An "i" in a circle, in the info colour. The default.
    #[default]
    Info,
    /// A tick in a circle, in the success colour.
    Success,
    /// A warning triangle, in the warning colour.
    Warning,
    /// A cross in a circle, in the danger colour. Errors stay until
    /// closed unless [`Notification::autohide`] says otherwise.
    Error,
}

/// The corner (or edge middle) a notification stacks in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NotificationPlacement {
    /// Top left.
    TopLeft,
    /// Top, centred.
    TopCenter,
    /// Top right. The default.
    #[default]
    TopRight,
    /// Bottom left.
    BottomLeft,
    /// Bottom, centred.
    BottomCenter,
    /// Bottom right.
    BottomRight,
}

impl NotificationPlacement {
    fn is_bottom(self) -> bool {
        matches!(
            self,
            Self::BottomLeft | Self::BottomCenter | Self::BottomRight
        )
    }

    fn align(self) -> Align2 {
        match self {
            Self::TopLeft => Align2::LEFT_TOP,
            Self::TopCenter => Align2::CENTER_TOP,
            Self::TopRight => Align2::RIGHT_TOP,
            Self::BottomLeft => Align2::LEFT_BOTTOM,
            Self::BottomCenter => Align2::CENTER_BOTTOM,
            Self::BottomRight => Align2::RIGHT_BOTTOM,
        }
    }
}

/// Names a notification, so a second one with the same id replaces the
/// first and events say which one they are about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NotificationId(Id);

impl NotificationId {
    /// The id for `salt`.
    pub fn new(salt: impl egui::AsIdSalt) -> Self {
        Self(Id::unique(("fastframe-notification", salt)))
    }
}

/// One toast: an icon for its kind, a title, a message and an optional
/// action, as gpui-kit's `Notification`. Push it with
/// [`Notifications::push`].
///
/// It hides itself after five seconds, while the pointer is not over the
/// stack and focus is not in it. Errors and notifications with an action
/// stay until closed.
#[derive(Clone, Debug, Default)]
#[must_use = "push it with `Notifications::push(ctx, notification)`"]
pub struct Notification {
    id: Option<NotificationId>,
    kind: Option<NotificationType>,
    title: Option<String>,
    message: Option<String>,
    autohide: Option<bool>,
    action: Option<String>,
    clickable: bool,
    placement: Option<NotificationPlacement>,
}

impl Notification {
    /// A notification with no icon, title or message yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// An info notification saying `message`.
    pub fn info(message: impl Into<String>) -> Self {
        Self::new()
            .message(message)
            .with_type(NotificationType::Info)
    }

    /// A success notification saying `message`.
    pub fn success(message: impl Into<String>) -> Self {
        Self::new()
            .message(message)
            .with_type(NotificationType::Success)
    }

    /// A warning notification saying `message`.
    pub fn warning(message: impl Into<String>) -> Self {
        Self::new()
            .message(message)
            .with_type(NotificationType::Warning)
    }

    /// An error notification saying `message`. It stays until closed.
    pub fn error(message: impl Into<String>) -> Self {
        Self::new()
            .message(message)
            .with_type(NotificationType::Error)
    }

    /// The message, in 14-point text.
    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// The title above the message, in 14-point semibold text.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The kind, which picks the icon.
    pub fn with_type(mut self, kind: NotificationType) -> Self {
        self.kind = Some(kind);
        self
    }

    /// Its id: pushing another with the same id replaces it, and
    /// [`NotificationsResponse`] names it in its events. Make the id once
    /// and ask about the notification with the same value:
    ///
    /// ```
    /// # fn ui(ctx: &egui::Context) {
    /// use fastframe_ui::{Notification, NotificationId, Notifications};
    ///
    /// let retry = NotificationId::new("retry");
    /// Notifications::push(ctx, Notification::error("Offline").action("Retry").id(retry));
    /// if Notifications::show(ctx).action_clicked(retry) {
    ///     // try again
    /// }
    /// # }
    /// ```
    pub fn id(mut self, id: NotificationId) -> Self {
        self.id = Some(id);
        self
    }

    /// The corner it stacks in, instead of the one in the
    /// [`NotificationSettings`].
    pub fn placement(mut self, placement: NotificationPlacement) -> Self {
        self.placement = Some(placement);
        self
    }

    /// Whether it hides itself after the timeout.
    pub fn autohide(mut self, autohide: bool) -> Self {
        self.autohide = Some(autohide);
        self
    }

    /// A small primary button on the right. Clicking it reports
    /// [`NotificationEventKind::Action`] and closes the notification,
    /// which no longer hides itself.
    pub fn action(mut self, label: impl Into<String>) -> Self {
        self.action = Some(label.into());
        self
    }

    /// Makes the whole toast a button: a click reports
    /// [`NotificationEventKind::Clicked`] and closes it.
    pub fn clickable(mut self, clickable: bool) -> Self {
        self.clickable = clickable;
        self
    }

    /// Whether it hides itself: as asked, or unless it is an error or has
    /// an action.
    pub(crate) fn hides_itself(&self) -> bool {
        self.autohide
            .unwrap_or_else(|| self.action.is_none() && self.kind != Some(NotificationType::Error))
    }

    fn label(&self) -> String {
        match (&self.title, &self.message) {
            (Some(title), Some(message)) => format!("{title}: {message}"),
            (Some(text), None) | (None, Some(text)) => text.clone(),
            (None, None) => String::new(),
        }
    }
}

impl From<&str> for Notification {
    fn from(message: &str) -> Self {
        Self::new().message(message)
    }
}

impl From<String> for Notification {
    fn from(message: String) -> Self {
        Self::new().message(message)
    }
}

/// Where and how wide the stacks are, for [`Notifications::configure`].
#[derive(Clone, Debug, PartialEq)]
pub struct NotificationSettings {
    /// The corner notifications stack in, top right by default.
    pub placement: NotificationPlacement,
    /// How far the stack keeps from the window's sides and from its top or
    /// bottom, in points, 16 by default. Raise it to keep toasts clear of
    /// a toolbar or a message field.
    pub margin: Vec2,
    /// The toasts' width, in points, 382 by default (gpui-kit's), so
    /// messages wrap the same way however long they are.
    pub width: f32,
    /// The most notifications shown at once; older ones wait their turn.
    pub max_items: usize,
    /// Seconds before a notification hides itself, 5 by default.
    pub timeout: f32,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            placement: NotificationPlacement::TopRight,
            margin: Vec2::splat(16.0),
            width: 382.0,
            max_items: 10,
            timeout: 5.0,
        }
    }
}

/// What happened to a notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NotificationEventKind {
    /// Its action button was clicked.
    Action,
    /// The toast itself was clicked (see [`Notification::clickable`]).
    Clicked,
    /// It has gone: closed, timed out, or replaced.
    Closed,
}

/// Something that happened to a notification this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NotificationEvent {
    /// Which notification.
    pub id: NotificationId,
    /// What happened.
    pub kind: NotificationEventKind,
}

/// What [`Notifications::show`] returns.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NotificationsResponse {
    /// What happened this frame, in order.
    pub events: Vec<NotificationEvent>,
}

impl NotificationsResponse {
    /// Whether `id`'s action button was clicked this frame.
    pub fn action_clicked(&self, id: NotificationId) -> bool {
        self.has(id, NotificationEventKind::Action)
    }

    /// Whether `id`'s toast was clicked this frame.
    pub fn clicked(&self, id: NotificationId) -> bool {
        self.has(id, NotificationEventKind::Clicked)
    }

    /// Whether `id` went away this frame.
    pub fn closed(&self, id: NotificationId) -> bool {
        self.has(id, NotificationEventKind::Closed)
    }

    fn has(&self, id: NotificationId, kind: NotificationEventKind) -> bool {
        self.events
            .iter()
            .any(|event| event.id == id && event.kind == kind)
    }
}

/// The window's notifications, kept in the egui context.
///
/// Push from anywhere with [`Notifications::push`], and call
/// [`Notifications::show`] once per frame, after the rest of the UI, to
/// draw the stacks. A stack collapses into a pile with the newest in front
/// and spreads out while the pointer is over it or focus is in it, which
/// also pauses the timers. Each toast has a close button that shows on
/// hover; a middle click closes it too. Screen readers announce each toast
/// as it arrives.
///
/// ```
/// # fn ui(ctx: &egui::Context) {
/// use fastframe_ui::{Notification, NotificationEventKind, Notifications};
///
/// Notifications::push(ctx, Notification::success("Saved"));
/// let upload = Notifications::push(
///     ctx,
///     Notification::error("The upload failed.").title("Upload").action("Retry"),
/// );
///
/// // Once per frame, after everything else:
/// let response = Notifications::show(ctx);
/// if response.action_clicked(upload) {
///     // retry
/// }
/// # }
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Notifications;

impl Notifications {
    /// Shows `notification`, replacing one with the same id, and returns
    /// its id.
    pub fn push(ctx: &Context, notification: impl Into<Notification>) -> NotificationId {
        let mut notification = notification.into();
        let id = Self::update(ctx, |store| {
            let id = notification.id.unwrap_or_else(|| {
                store.counter += 1;
                NotificationId::new(("auto", store.counter))
            });
            notification.id = Some(id);
            let timeout = notification
                .hides_itself()
                .then_some(store.settings.timeout);
            if store.queue.push(id, notification, timeout) {
                store.pending.push(NotificationEvent {
                    id,
                    kind: NotificationEventKind::Closed,
                });
            }
            id
        });
        ctx.request_repaint();
        id
    }

    /// Closes `id`, animating it out. Nothing happens, and no frame is
    /// asked for, when it is not shown or already leaving, so calling it
    /// every frame costs nothing.
    pub fn dismiss(ctx: &Context, id: NotificationId) {
        if Self::update(ctx, |store| store.queue.dismiss(id)) {
            ctx.request_repaint();
        }
    }

    /// Closes every notification. Like [`dismiss`](Self::dismiss), it
    /// asks for a frame only when one was shown.
    pub fn clear(ctx: &Context) {
        if Self::update(ctx, |store| store.queue.dismiss_all()) {
            ctx.request_repaint();
        }
    }

    /// Sets where and how wide the stacks are. Call it once at start-up,
    /// or every frame to follow a moving toolbar.
    pub fn configure(ctx: &Context, settings: NotificationSettings) {
        Self::update(ctx, |store| store.settings = settings);
    }

    /// The ids of the notifications shown or waiting, oldest first.
    pub fn ids(ctx: &Context) -> Vec<NotificationId> {
        Self::update(ctx, |store| {
            store
                .queue
                .entries
                .iter()
                .filter(|entry| entry.status != Status::Ending)
                .map(|entry| entry.id)
                .collect()
        })
    }

    /// Draws the stacks and moves time on. Call it once per frame, after
    /// the rest of the UI, so the toasts sit above it.
    pub fn show(ctx: &Context) -> NotificationsResponse {
        let mut store = Self::update(ctx, std::mem::take);
        let now = ctx.input(|input| input.time);
        let motion = ctx.global_style().animation_time > 0.0;
        let times = if motion {
            // Leaving is standard, gpui-kit's 200 ms.
            (
                ENTER_TIME,
                tokens(ctx).shape.motion.seconds(crate::Speed::Standard),
            )
        } else {
            (0.0, 0.0)
        };
        let dt = store
            .last_time
            .map_or(0.0, |last| (now - last).max(0.0) as f32);
        store.last_time = Some(now);
        let paused = store.stacks.iter().any(|stack| stack.expanded);
        let mut events = std::mem::take(&mut store.pending);
        for id in store.queue.advance(dt, paused, times.0, times.1) {
            events.push(NotificationEvent {
                id,
                kind: NotificationEventKind::Closed,
            });
        }

        let theme = tokens(ctx);
        let settings = store.settings.clone();
        let visible = store.queue.visible(settings.max_items);
        let mut placements: Vec<NotificationPlacement> = Vec::new();
        for &index in &visible {
            let placement = store.queue.entries[index]
                .notification
                .placement
                .unwrap_or(settings.placement);
            if !placements.contains(&placement) {
                placements.push(placement);
            }
        }
        let mut stacks = Vec::new();
        let mut dismiss = Vec::new();
        for placement in placements {
            let entries: Vec<&Entry> = visible
                .iter()
                .map(|&index| &store.queue.entries[index])
                .filter(|entry| {
                    entry.notification.placement.unwrap_or(settings.placement) == placement
                })
                .collect();
            let memory = store
                .stacks
                .iter()
                .find(|stack| stack.placement == placement);
            let shown = show_stack(
                ctx,
                &theme,
                &settings,
                placement,
                &entries,
                memory,
                Times {
                    enter: times.0,
                    exit: times.1,
                    geometry: if motion { ENTER_TIME } else { 0.0 },
                },
            );
            stacks.push(shown.memory);
            events.extend(shown.events);
            dismiss.extend(shown.dismiss);
        }
        store.stacks = stacks;
        for id in dismiss {
            store.queue.dismiss(id);
        }

        if store
            .queue
            .entries
            .iter()
            .any(|entry| matches!(entry.status, Status::Starting | Status::Ending))
        {
            ctx.request_repaint();
        } else if !store.stacks.iter().any(|stack| stack.expanded)
            && let Some(next) = store
                .queue
                .entries
                .iter()
                .filter_map(|entry| entry.remaining)
                .reduce(f32::min)
        {
            ctx.request_repaint_after_secs(next);
        }
        ctx.data_mut(|data| data.insert_temp(store_id(), store));
        NotificationsResponse { events }
    }

    fn update<R>(ctx: &Context, change: impl FnOnce(&mut Store) -> R) -> R {
        ctx.data_mut(|data| change(data.get_temp_mut_or_default::<Store>(store_id())))
    }
}

fn store_id() -> Id {
    Id::unique("fastframe-ui-notifications")
}

/// The notifications and the stacks' memory between frames.
#[derive(Clone, Debug, Default)]
struct Store {
    queue: Queue,
    settings: NotificationSettings,
    counter: u64,
    last_time: Option<f64>,
    stacks: Vec<StackMemory>,
    pending: Vec<NotificationEvent>,
}

/// A stack's memory between frames.
#[derive(Clone, Debug)]
struct StackMemory {
    placement: NotificationPlacement,
    expanded: bool,
}

/// Where a notification is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    /// Coming in.
    Starting,
    /// Shown, its timer running unless paused.
    Present,
    /// Leaving.
    Ending,
}

#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub(crate) id: NotificationId,
    notification: Notification,
    pub(crate) status: Status,
    /// Seconds left before it hides itself.
    pub(crate) remaining: Option<f32>,
    /// Seconds into its entrance or exit.
    pub(crate) elapsed: f32,
}

/// The notifications in the order they arrived, with their timers, as
/// gpui-kit's `ToastManager`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Queue {
    pub(crate) entries: Vec<Entry>,
}

impl Queue {
    /// Adds a notification at the front, replacing one with the same id.
    /// Returns whether it replaced one.
    pub(crate) fn push(
        &mut self,
        id: NotificationId,
        notification: Notification,
        timeout: Option<f32>,
    ) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.id != id);
        let replaced = self.entries.len() != before;
        self.entries.push(Entry {
            id,
            notification,
            status: Status::Starting,
            remaining: timeout,
            elapsed: 0.0,
        });
        replaced
    }

    /// Starts `id` leaving. Returns whether it was there and not already
    /// leaving.
    pub(crate) fn dismiss(&mut self, id: NotificationId) -> bool {
        match self
            .entries
            .iter_mut()
            .find(|entry| entry.id == id && entry.status != Status::Ending)
        {
            Some(entry) => {
                entry.status = Status::Ending;
                entry.elapsed = 0.0;
                true
            }
            None => false,
        }
    }

    /// Starts every notification leaving.
    /// Whether any was shown.
    pub(crate) fn dismiss_all(&mut self) -> bool {
        let mut any = false;
        for entry in &mut self.entries {
            if entry.status != Status::Ending {
                entry.status = Status::Ending;
                entry.elapsed = 0.0;
                any = true;
            }
        }
        any
    }

    /// Moves time on by `dt` seconds: entrances finish, timers run down
    /// unless `paused`, and exits finish. Returns the ids that are gone.
    pub(crate) fn advance(
        &mut self,
        dt: f32,
        paused: bool,
        enter: f32,
        exit: f32,
    ) -> Vec<NotificationId> {
        for entry in &mut self.entries {
            match entry.status {
                Status::Starting => {
                    entry.elapsed += dt;
                    if entry.elapsed >= enter {
                        entry.status = Status::Present;
                        entry.elapsed = 0.0;
                    }
                }
                Status::Present if !paused => {
                    if let Some(remaining) = &mut entry.remaining {
                        *remaining = (*remaining - dt).max(0.0);
                        if *remaining <= 0.0 {
                            entry.status = Status::Ending;
                            entry.elapsed = 0.0;
                        }
                    }
                }
                Status::Present => {}
                Status::Ending => entry.elapsed += dt,
            }
        }
        let mut removed = Vec::new();
        self.entries.retain(|entry| {
            let gone = entry.status == Status::Ending && entry.elapsed >= exit;
            if gone {
                removed.push(entry.id);
            }
            !gone
        });
        removed
    }

    /// The indices of the entries to draw: every one leaving, and the
    /// newest `limit` of the rest.
    pub(crate) fn visible(&self, limit: usize) -> Vec<usize> {
        let active = self
            .entries
            .iter()
            .filter(|entry| entry.status != Status::Ending)
            .count();
        let first = active.saturating_sub(limit);
        let mut index = 0;
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(position, entry)| {
                let keep = if entry.status == Status::Ending {
                    true
                } else {
                    let keep = index >= first;
                    index += 1;
                    keep
                };
                keep.then_some(position)
            })
            .collect()
    }
}

/// The stack's collapsed and spread-out heights, and each toast's
/// (collapsed, spread-out) offset from the stack's top, oldest first, as
/// gpui-kit's `stack_geometry`.
pub(crate) fn stack_geometry(
    heights: &[f32],
    gap: f32,
    peek: f32,
    anchored_bottom: bool,
) -> (f32, f32, Vec<(f32, f32)>) {
    let count = heights.len();
    let expanded_height = heights.iter().sum::<f32>() + gap * count.saturating_sub(1) as f32;
    let front_height = heights.last().copied().unwrap_or(0.0);
    let collapsed_height = heights
        .iter()
        .enumerate()
        .map(|(index, height)| height + peek * (count - 1 - index) as f32)
        .fold(
            front_height + peek * count.saturating_sub(1) as f32,
            f32::max,
        );
    let offsets = heights
        .iter()
        .enumerate()
        .map(|(index, height)| {
            let rank = (count - 1 - index) as f32;
            let newer: f32 = heights[index + 1..].iter().sum();
            let expanded = if anchored_bottom {
                expanded_height - newer - gap * rank - height
            } else {
                newer + gap * rank
            };
            let collapsed = if anchored_bottom {
                collapsed_height - height - peek * rank
            } else {
                peek * rank
            };
            (collapsed, expanded)
        })
        .collect();
    (collapsed_height, expanded_height, offsets)
}

/// The CSS `ease` curve gpui-kit moves toasts with,
/// `cubic-bezier(0.25, 0.1, 0.25, 1)`.
fn ease(x: f32) -> f32 {
    cubic_bezier((0.25, 0.1), (0.25, 1.0), x)
}

/// A toast's vertical shift and opacity in its entrance or exit: it drops
/// in from 96 points above (or rises from below at the bottom) and fades,
/// and leaves the way it came.
pub(crate) fn transition(
    status: Status,
    elapsed: f32,
    enter: f32,
    exit: f32,
    anchored_bottom: bool,
) -> (f32, f32) {
    let direction = if anchored_bottom { 1.0 } else { -1.0 };
    let progress = |duration: f32| {
        if duration <= 0.0 {
            1.0
        } else {
            ease((elapsed / duration).clamp(0.0, 1.0))
        }
    };
    match status {
        Status::Starting => {
            let delta = progress(enter);
            (direction * TRAVEL * (1.0 - delta), delta)
        }
        Status::Present => (0.0, 1.0),
        Status::Ending => {
            let delta = progress(exit);
            (direction * TRAVEL * delta, 1.0 - delta)
        }
    }
}

/// How wide a toast's text may run: its width less the padding, the icon
/// and the action button with its margins.
pub(crate) fn text_width(
    padding: Vec2,
    width: f32,
    has_icon: bool,
    action_width: Option<f32>,
) -> f32 {
    let icon = if has_icon { 24.0 } else { 0.0 };
    let action = action_width.map_or(0.0, |action| action + 14.0 + 12.0);
    (width - 2.0 * padding.x - icon - action).max(0.0)
}

/// The animation times a stack uses.
#[derive(Clone, Copy)]
struct Times {
    enter: f32,
    exit: f32,
    geometry: f32,
}

/// A toast laid out at its width.
struct Laid {
    title: Option<Arc<Galley>>,
    message: Option<Arc<Galley>>,
    action: Option<(String, f32)>,
    height: f32,
}

fn lay_out(ctx: &Context, notification: &Notification, width: f32) -> Laid {
    let theme = crate::tokens(ctx);
    let padding = theme.shape.metrics.notification.padding;
    let styles = theme.shape.type_scale;
    let title_font = styles.headline.font_id(ctx);
    let font = styles.body.font_id(ctx);
    let action = notification.action.as_ref().map(|label| {
        let text = ctx.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap(label.clone(), font.clone(), Color32::PLACEHOLDER)
                .size()
                .x
        });
        (
            label.clone(),
            (text + 2.0 * theme.shape.controls.paddings[crate::Size::Small]).ceil(),
        )
    });
    let wrap = text_width(
        padding,
        width,
        notification.kind.is_some(),
        action.as_ref().map(|(_, width)| *width),
    );
    let layout = |text: &Option<String>, font: &egui::FontId| {
        text.as_ref().map(|text| {
            crate::bidi::reorder(ctx.fonts_mut(|fonts| {
                fonts.layout(text.clone(), font.clone(), Color32::PLACEHOLDER, wrap)
            }))
        })
    };
    let title = layout(&notification.title, &title_font);
    let message = layout(&notification.message, &font);
    let text_height = title.as_ref().map_or(0.0, |galley| galley.size().y)
        + message.as_ref().map_or(0.0, |galley| galley.size().y);
    let content = text_height
        .max(if action.is_some() { 24.0 } else { 0.0 })
        .max(20.0);
    Laid {
        title,
        message,
        action,
        height: (content + 2.0 * padding.y).ceil(),
    }
}

/// What a stack drew.
struct Shown {
    memory: StackMemory,
    events: Vec<NotificationEvent>,
    dismiss: Vec<NotificationId>,
}

fn show_stack(
    ctx: &Context,
    theme: &Tokens,
    settings: &NotificationSettings,
    placement: NotificationPlacement,
    entries: &[&Entry],
    memory: Option<&StackMemory>,
    times: Times,
) -> Shown {
    let screen = ctx.content_rect();
    let margin = settings.margin;
    let width = settings
        .width
        .min(screen.width() - 2.0 * margin.x)
        .max(0.0)
        .round();
    let laid: Vec<Laid> = entries
        .iter()
        .map(|entry| lay_out(ctx, &entry.notification, width))
        .collect();
    let heights: Vec<f32> = laid.iter().map(|laid| laid.height).collect();
    let bottom = placement.is_bottom();
    let expanded = memory.is_some_and(|memory| memory.expanded);
    let (collapsed_height, expanded_height, offsets) = stack_geometry(&heights, GAP, PEEK, bottom);
    let stack_id = Id::unique(("fastframe-notifications", placement));
    let stack_height = ctx.animate_value_with_time(
        stack_id.with("height"),
        if expanded {
            expanded_height
        } else {
            collapsed_height
        },
        times.geometry,
    );
    let align = placement.align();
    let x = match align.x() {
        egui::Align::Min => screen.left() + margin.x,
        egui::Align::Center => screen.center().x - width / 2.0,
        egui::Align::Max => screen.right() - margin.x - width,
    };
    let y = if bottom {
        screen.bottom() - margin.y - stack_height
    } else {
        screen.top() + margin.y
    };
    let origin = pos2(x.round(), y.round());
    let stack_rect = Rect::from_min_size(origin, vec2(width, stack_height));
    // While collapsed, the pile's own area spreads it; the rest is the
    // window's.
    let hover_rect = if expanded {
        stack_rect
    } else if bottom {
        Rect::from_min_max(
            pos2(stack_rect.left(), stack_rect.bottom() - collapsed_height),
            stack_rect.max,
        )
    } else {
        Rect::from_min_size(origin, vec2(width, collapsed_height))
    };

    let mut events = Vec::new();
    let mut dismiss = Vec::new();
    let mut focus_inside = false;
    let focused = ctx.memory(|memory| memory.focused());
    let count = entries.len();
    let area = Area::new(stack_id)
        .order(Order::Tooltip)
        .fixed_pos(origin)
        .constrain(false)
        .interactable(true)
        .show(ctx, |ui| {
            ui.set_min_size(stack_rect.size());
            for (index, (entry, laid)) in entries.iter().zip(&laid).enumerate() {
                let rank = count - 1 - index;
                let (collapsed, spread) = offsets[index];
                let entry_id = stack_id.with(entry.id);
                let offset = ctx.animate_value_with_time(
                    entry_id.with("offset"),
                    if expanded { spread } else { collapsed },
                    times.geometry,
                );
                let inset = ctx.animate_value_with_time(
                    entry_id.with("inset"),
                    if expanded {
                        0.0
                    } else {
                        width * SCALE_STEP * rank.min(COLLAPSED_VISIBLE - 1) as f32 / 2.0
                    },
                    times.geometry,
                );
                let shown = ctx.animate_value_with_time(
                    entry_id.with("shown"),
                    if expanded || rank < COLLAPSED_VISIBLE {
                        1.0
                    } else {
                        0.0
                    },
                    times.geometry,
                );
                let (shift, fade) =
                    transition(entry.status, entry.elapsed, times.enter, times.exit, bottom);
                let rect = Rect::from_min_size(
                    pos2(
                        (origin.x + inset).round(),
                        (origin.y + offset + shift).round(),
                    ),
                    vec2((width - 2.0 * inset).round(), laid.height),
                );
                let outcome = toast(
                    ui,
                    theme,
                    entry,
                    laid,
                    rect,
                    (shown * fade).clamp(0.0, 1.0),
                    focused,
                );
                focus_inside |= outcome.focused;
                if let Some(kind) = outcome.event {
                    events.push(NotificationEvent { id: entry.id, kind });
                }
                if outcome.dismiss {
                    dismiss.push(entry.id);
                }
            }
        });
    // Read the pointer before taking memory's lock: asking the context for
    // it again inside that lock waits on the lock itself (Solco).
    let hovered = ctx
        .pointer_hover_pos()
        .filter(|pointer| hover_rect.contains(*pointer))
        .is_some_and(|pointer| {
            ctx.memory(|memory| memory.layer_id_at(pointer))
                .is_some_and(|layer| layer == area.response.layer_id)
        });
    Shown {
        memory: StackMemory {
            placement,
            expanded: (hovered || focus_inside) && count > 0,
        },
        events,
        dismiss,
    }
}

/// What a toast's widgets did.
struct Outcome {
    event: Option<NotificationEventKind>,
    dismiss: bool,
    focused: bool,
}

/// Draws one toast in `rect`: gpui-kit's popover surface with the icon,
/// text, action and the close button that shows on hover.
fn toast(
    ui: &mut Ui,
    theme: &Tokens,
    entry: &Entry,
    laid: &Laid,
    rect: Rect,
    opacity: f32,
    focused: Option<Id>,
) -> Outcome {
    let notification = &entry.notification;
    let leaving = entry.status == Status::Ending;
    let entry_key = Id::unique(entry.id);
    let mut outcome = Outcome {
        event: None,
        dismiss: false,
        focused: false,
    };
    let scope = ui.scope_builder(
        UiBuilder::new()
            .id_salt(entry.id)
            .max_rect(rect)
            .sense(if leaving {
                Sense::hover()
            } else {
                Sense::click()
            }),
        |ui| {
            ui.set_opacity(opacity);
            let painter = ui.painter().clone();
            let metrics = theme.shape.metrics.notification;
            let padding = metrics.padding;
            let radius = CornerRadius::from(metrics.radius.resolve(theme, rect.height()));
            if theme.shape.elevation.casts_shadows() {
                let mut shadow = theme.shadows().notification;
                // Fading with the toast, faster than it.
                shadow.color = Color32::from_black_alpha(
                    (f32::from(shadow.color.a()) * opacity * opacity) as u8,
                );
                painter.add(shadow.as_shape(rect, radius));
            }
            painter.rect(
                rect,
                radius,
                theme.popover,
                Stroke::new(1.0, theme.border),
                egui::StrokeKind::Inside,
            );
            let mut text_left = rect.left() + padding.x;
            if let Some(kind) = notification.kind {
                let icon_rect = Rect::from_min_size(
                    pos2(rect.left() + padding.x, rect.top() + 18.0),
                    Vec2::splat(16.0),
                );
                let (paint, color): (GlyphFn, Color32) = match kind {
                    NotificationType::Info => (icons::info, theme.info.background),
                    NotificationType::Success => (icons::circle_check, theme.success.background),
                    NotificationType::Warning => (icons::triangle_alert, theme.warning.background),
                    NotificationType::Error => (icons::circle_x, theme.danger.background),
                };
                paint(&painter, icon_rect, color);
                text_left += 24.0;
            }
            let text_height = laid.title.as_ref().map_or(0.0, |galley| galley.size().y)
                + laid.message.as_ref().map_or(0.0, |galley| galley.size().y);
            let content_top = rect.top() + padding.y;
            let content_height = rect.height() - 2.0 * padding.y;
            let mut y = (content_top + (content_height - text_height).max(0.0) / 2.0).round();
            for galley in [&laid.title, &laid.message].into_iter().flatten() {
                let height = galley.size().y;
                painter.galley_with_override_text_color(
                    pos2(text_left, y),
                    galley.clone(),
                    theme.popover_foreground,
                );
                y += height;
            }
            if let Some((label, width)) = &laid.action {
                let action_rect = Rect::from_min_size(
                    pos2(
                        rect.right() - padding.x - 14.0 - width,
                        (rect.center().y - 12.0).round(),
                    ),
                    vec2(*width, 24.0),
                );
                let action = ui.place(
                    action_rect,
                    Button::new(label.as_str())
                        .role(crate::ButtonRole::Primary)
                        .small(),
                );
                outcome.focused |= focused == Some(action.id);
                if action.clicked() && !leaving {
                    outcome.event = Some(NotificationEventKind::Action);
                    outcome.dismiss = true;
                }
            }
            // The close button shows while the toast is hovered or the
            // button has focus, and takes clicks either way.
            let close_rect = Rect::from_min_size(
                pos2(rect.right() - 4.0 - 20.0, rect.top() + 4.0),
                Vec2::splat(20.0),
            );
            let hovered = ui.rect_contains_pointer(rect);
            let close_id_key = entry_key.with("close");
            let last_close = ui.ctx().data(|data| data.get_temp::<Id>(close_id_key));
            let close = ui
                .scope(|ui| {
                    if !hovered && (focused.is_none() || focused != last_close) {
                        ui.set_opacity(0.0);
                    }
                    ui.place(
                        close_rect,
                        Button::glyph_only(icons::x)
                            .style(&crate::button_styles::Ghost)
                            .xsmall(),
                    )
                })
                .inner;
            ui.ctx()
                .data_mut(|data| data.insert_temp(close_id_key, close.id));
            close.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Close"));
            outcome.focused |= focused == Some(close.id);
            if close.clicked() && !leaving {
                outcome.dismiss = true;
            }
        },
    );
    let response = scope.response;
    if !leaving && outcome.event.is_none() && !outcome.dismiss {
        if notification.clickable && response.clicked() {
            outcome.event = Some(NotificationEventKind::Clicked);
            outcome.dismiss = true;
        } else if response.middle_clicked() {
            outcome.dismiss = true;
        }
        if notification.clickable {
            response
                .clone()
                .on_hover_cursor(egui::CursorIcon::PointingHand);
        }
    }
    let label = notification.label();
    response.widget_info(|| WidgetInfo::labeled(Role::Alert, true, &label));
    let urgent = matches!(
        notification.kind,
        Some(NotificationType::Error | NotificationType::Warning)
    );
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_live(if urgent {
            egui::accesskit::Live::Assertive
        } else {
            egui::accesskit::Live::Polite
        });
    });
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u32) -> NotificationId {
        NotificationId::new(n)
    }

    #[test]
    fn errors_and_actions_stay_until_closed() {
        assert!(Notification::info("Saved").hides_itself());
        assert!(!Notification::error("Failed").hides_itself());
        assert!(Notification::error("Failed").autohide(true).hides_itself());
        assert!(!Notification::success("Sent").action("Undo").hides_itself());
        assert!(!Notification::info("Hi").autohide(false).hides_itself());
    }

    #[test]
    fn a_notification_comes_in_then_times_out_then_leaves() {
        let mut queue = Queue::default();
        queue.push(id(1), Notification::info("a"), Some(5.0));
        assert!(queue.advance(0.4, false, 0.4, 0.2).is_empty());
        assert_eq!(queue.entries[0].status, Status::Present);
        queue.advance(4.0, false, 0.4, 0.2);
        assert_eq!(queue.entries[0].status, Status::Present);
        queue.advance(1.0, false, 0.4, 0.2);
        assert_eq!(queue.entries[0].status, Status::Ending);
        assert_eq!(queue.advance(0.2, false, 0.4, 0.2), vec![id(1)]);
        assert!(queue.entries.is_empty());
    }

    #[test]
    fn a_paused_timer_does_not_run_down() {
        let mut queue = Queue::default();
        queue.push(id(1), Notification::info("a"), Some(5.0));
        queue.advance(0.4, false, 0.4, 0.2);
        queue.advance(60.0, true, 0.4, 0.2);
        assert_eq!(queue.entries[0].status, Status::Present);
        assert_eq!(queue.entries[0].remaining, Some(5.0));
    }

    #[test]
    fn without_motion_a_notification_shows_and_leaves_at_once() {
        let mut queue = Queue::default();
        queue.push(id(1), Notification::info("a"), None);
        queue.advance(0.0, false, 0.0, 0.0);
        assert_eq!(queue.entries[0].status, Status::Present);
        assert!(queue.dismiss(id(1)));
        assert_eq!(queue.advance(0.0, false, 0.0, 0.0), vec![id(1)]);
    }

    #[test]
    fn pushing_the_same_id_replaces_it_at_the_front() {
        let mut queue = Queue::default();
        assert!(!queue.push(id(1), Notification::info("a"), None));
        queue.push(id(2), Notification::info("b"), None);
        assert!(queue.push(id(1), Notification::info("c"), None));
        let ids: Vec<_> = queue.entries.iter().map(|entry| entry.id).collect();
        assert_eq!(ids, vec![id(2), id(1)]);
        assert_eq!(queue.entries[1].notification.message.as_deref(), Some("c"));
    }

    #[test]
    fn dismissing_twice_does_nothing_the_second_time() {
        let mut queue = Queue::default();
        queue.push(id(1), Notification::info("a"), None);
        assert!(queue.dismiss(id(1)));
        assert!(!queue.dismiss(id(1)));
        assert!(!queue.dismiss(id(9)));
    }

    #[test]
    fn only_the_newest_show_and_leaving_ones_finish_leaving() {
        let mut queue = Queue::default();
        for n in 0..4 {
            queue.push(id(n), Notification::info("x"), None);
        }
        assert_eq!(queue.visible(2), vec![2, 3]);
        queue.dismiss(id(0));
        assert_eq!(queue.visible(2), vec![0, 2, 3]);
    }

    #[test]
    fn a_collapsed_stack_peeks_and_a_spread_one_gaps() {
        let (collapsed, expanded, offsets) = stack_geometry(&[60.0, 80.0, 70.0], 14.0, 14.0, false);
        assert_eq!(expanded, 60.0 + 80.0 + 70.0 + 28.0);
        // The newest is last and in front, at the top.
        assert_eq!(offsets[2], (0.0, 0.0));
        assert_eq!(offsets[1], (14.0, 70.0 + 14.0));
        assert_eq!(offsets[0], (28.0, 150.0 + 28.0));
        // The tallest card behind sets the collapsed height.
        assert_eq!(
            collapsed,
            (80.0_f32 + 14.0).max(70.0 + 28.0).max(60.0 + 28.0)
        );
    }

    #[test]
    fn a_bottom_stack_grows_upwards() {
        let (collapsed, expanded, offsets) = stack_geometry(&[50.0, 50.0], 14.0, 14.0, true);
        assert_eq!(collapsed, 64.0);
        assert_eq!(expanded, 114.0);
        assert_eq!(offsets[1], (14.0, 64.0));
        assert_eq!(offsets[0], (0.0, 0.0));
    }

    #[test]
    fn a_toast_drops_in_and_leaves_upwards_at_the_top() {
        let (shift, fade) = transition(Status::Starting, 0.0, 0.4, 0.2, false);
        assert!((shift + TRAVEL).abs() < 1e-3 && fade.abs() < 1e-3);
        let (shift, fade) = transition(Status::Starting, 0.4, 0.4, 0.2, false);
        assert!(shift.abs() < 1e-3 && (fade - 1.0).abs() < 1e-3);
        let (shift, fade) = transition(Status::Ending, 0.2, 0.4, 0.2, false);
        assert!((shift + TRAVEL).abs() < 1e-3 && fade.abs() < 1e-3);
        let (shift, _) = transition(Status::Starting, 0.0, 0.4, 0.2, true);
        assert_eq!(shift, TRAVEL);
        assert_eq!(
            transition(Status::Starting, 0.0, 0.0, 0.0, false),
            (0.0, 1.0)
        );
    }

    #[test]
    fn the_text_leaves_room_for_the_icon_and_the_action() {
        assert_eq!(text_width(vec2(16.0, 14.0), 382.0, false, None), 350.0);
        assert_eq!(text_width(vec2(16.0, 14.0), 382.0, true, None), 326.0);
        assert_eq!(
            text_width(vec2(16.0, 14.0), 382.0, true, Some(50.0)),
            326.0 - 76.0
        );
    }

    #[test]
    fn the_label_reads_title_then_message() {
        let note = Notification::success("Saved to disk").title("Saved");
        assert_eq!(note.label(), "Saved: Saved to disk");
        assert_eq!(Notification::from("Hi").label(), "Hi");
    }

    fn frame(ctx: &Context, time: f64) -> NotificationsResponse {
        let mut response = NotificationsResponse::default();
        let mut output = ctx.run_ui(
            egui::RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ui| response = Notifications::show(ui.ctx()),
        );
        output.textures_delta.clear();
        response
    }

    #[test]
    fn dismissing_what_is_not_shown_asks_for_no_frame() {
        let ctx = Context::default();
        // egui asks for a few frames of its own at start; let it settle.
        let mut time = 0.0;
        while time < 10.0 {
            frame(&ctx, time);
            time += 1.0;
            if !ctx.has_requested_repaint() {
                break;
            }
        }
        assert!(!ctx.has_requested_repaint());
        Notifications::dismiss(&ctx, NotificationId::new("gone"));
        Notifications::clear(&ctx);
        assert!(!ctx.has_requested_repaint());
        let id = Notifications::push(&ctx, Notification::error("Sync failed"));
        frame(&ctx, 2.0);
        frame(&ctx, 3.0);
        Notifications::dismiss(&ctx, id);
        assert!(ctx.has_requested_repaint());
    }

    #[test]
    fn a_stack_under_the_pointer_does_not_lock_the_context() {
        // The pointer sweeps the window, so it lands on the stack wherever
        // it is placed. Reading it inside memory's lock used to wait on
        // that lock for good (Solco).
        let ctx = Context::default();
        Notifications::push(&ctx, Notification::error("Sync failed"));
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let mut time = 0.0;
        for y in (0..600).step_by(40) {
            for x in (0..800).step_by(40) {
                time += 0.01;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        time: Some(time),
                        screen_rect: Some(screen),
                        events: vec![egui::Event::PointerMoved(egui::pos2(x as f32, y as f32))],
                        ..Default::default()
                    },
                    |ui| {
                        Notifications::show(ui.ctx());
                    },
                );
                output.textures_delta.clear();
            }
        }
        assert_eq!(Notifications::ids(&ctx).len(), 1);
    }

    #[test]
    fn a_pushed_notification_shows_and_times_out() {
        let ctx = Context::default();
        let id = Notifications::push(&ctx, Notification::info("Saved"));
        assert_eq!(Notifications::ids(&ctx), vec![id]);
        frame(&ctx, 0.0);
        frame(&ctx, 0.5);
        frame(&ctx, 6.0);
        let response = frame(&ctx, 6.5);
        assert!(response.closed(id));
        assert!(Notifications::ids(&ctx).is_empty());
    }

    /// Solco's undo banner: the app makes its id once and hands the same
    /// value to the notification and to everything that asks about it, so
    /// the two cannot drift apart.
    #[test]
    fn a_notification_keeps_the_id_the_app_gave_it() {
        let ctx = Context::default();
        let undo = NotificationId::new("undo_banner");
        let first = Notifications::push(&ctx, Notification::info("Moved").id(undo));
        let again = Notifications::push(&ctx, Notification::info("Moved two").id(undo));
        assert_eq!((first, again), (undo, undo));
        assert_eq!(Notifications::ids(&ctx), vec![undo]);
    }

    #[test]
    fn dismiss_and_clear_close_notifications() {
        let ctx = Context::default();
        let a = Notifications::push(&ctx, Notification::error("a"));
        let b = Notifications::push(&ctx, Notification::error("b").id(NotificationId::new("b")));
        assert_eq!(b, NotificationId::new("b"));
        frame(&ctx, 0.0);
        Notifications::dismiss(&ctx, a);
        assert_eq!(Notifications::ids(&ctx), vec![b]);
        Notifications::clear(&ctx);
        assert!(Notifications::ids(&ctx).is_empty());
    }

    #[test]
    fn settings_survive_a_frame() {
        let ctx = Context::default();
        let settings = NotificationSettings {
            placement: NotificationPlacement::BottomRight,
            ..Default::default()
        };
        Notifications::configure(&ctx, settings.clone());
        frame(&ctx, 0.0);
        let kept = Notifications::update(&ctx, |store| store.settings.clone());
        assert_eq!(kept, settings);
    }
}
