//! A carousel in the shadcn look: slides one (or a few) at a time, with
//! round previous and next buttons beside them, indicators below, the arrow
//! keys, looping, and autoplay that pauses while hovered or focused.

use std::borrow::Cow;
use std::time::Duration;

use egui::emath::GuiRounding as _;
use egui::{
    EventFilter, Key, Rect, Response, Role, Sense, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::button::GlyphFn;
use crate::spinner::reduced_motion;
use crate::{Button, Icon, Rounded, Size, paint, tokens};

/// The gap between the slides and the buttons beside them, and between the
/// slides and the indicators (gpui-kit's `mr_4`, `ml_4` and `gap_4`).
const GAP: f32 = 16.0;
/// A dot indicator's diameter.
const DOT: f32 = 8.0;
/// The gap between indicators (gpui-kit's `gap_2`).
const INDICATOR_GAP: f32 = 8.0;
/// A vertical carousel's height unless set.
const VERTICAL_HEIGHT: f32 = 240.0;

/// What a carousel shows below its slides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CarouselIndicators {
    /// Nothing.
    None,
    /// A dot per slide, the current one filled. The default.
    #[default]
    Dots,
    /// A small numbered button per slide, as gpui-kit's story shows.
    Numbers,
}

/// A carousel bound to the index of its current slide.
///
/// It draws each slide on screen with your closure, moving between them
/// with an eased slide (still when the app asks for reduced motion). The
/// round previous and next buttons sit outside the slides, so it keeps
/// their width free on both sides. While it has focus, Left and Right (Up
/// and Down when vertical) move a slide, and Home and End go to the ends.
/// With [`Carousel::autoplay`] it moves on by itself, pausing while the
/// pointer is over it or it has focus. The response is changed whenever
/// the index changes.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::Carousel;
///
/// let mut index = 0;
/// let photos = ["Dunes", "Fjord", "Glacier"];
/// Carousel::new(&mut index, photos.len())
///     .looping(true)
///     .autoplay(std::time::Duration::from_secs(5))
///     .label("Photos")
///     .show(ui, |ui, slide| {
///         ui.centered_and_justified(|ui| ui.heading(photos[slide]));
///     });
/// # }
/// ```
#[must_use = "show it with `carousel.show(ui, |ui, slide| ...)`"]
#[derive(Debug)]
pub struct Carousel<'a> {
    index: &'a mut usize,
    count: usize,
    vertical: bool,
    looping: bool,
    per_view: f32,
    spacing: f32,
    width: Option<f32>,
    height: Option<f32>,
    autoplay: Option<Duration>,
    controls: bool,
    indicators: CarouselIndicators,
    size: Size,
    label: Cow<'a, str>,
    id_salt: Option<egui::IdSalt>,
}

/// What a carousel remembers between frames.
#[derive(Clone, Copy, Debug, Default)]
struct State {
    /// The slide's position counted without wrapping, so a looping
    /// carousel slides on from the last slide to the first.
    position: i64,
    /// The index last frame, to notice the app changing it.
    index: usize,
    /// When the slide last changed or the pause ended, for autoplay.
    since: f64,
    /// Whether the focus came from a pointer, which draws no ring.
    pointer_focus: bool,
}

/// A move the keys or buttons ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Move {
    Previous,
    Next,
    First,
    Last,
}

/// The move a key makes, along the carousel's axis.
pub(crate) fn key_move(key: Key, vertical: bool) -> Option<Move> {
    match (key, vertical) {
        (Key::ArrowLeft, false) | (Key::ArrowUp, true) => Some(Move::Previous),
        (Key::ArrowRight, false) | (Key::ArrowDown, true) => Some(Move::Next),
        (Key::Home, _) => Some(Move::First),
        (Key::End, _) => Some(Move::Last),
        _ => None,
    }
}

/// The last index a slide can start at: with several slides in view and
/// no looping, the carousel stops once the last slide is in view.
pub(crate) fn last_start(count: usize, per_view: f32, looping: bool) -> usize {
    if looping {
        count.saturating_sub(1)
    } else {
        count.saturating_sub(per_view.floor().max(1.0) as usize)
    }
}

/// `index` after `step`, wrapping when looping; `None` at an end.
pub(crate) fn step(
    index: usize,
    count: usize,
    step: i64,
    last: usize,
    looping: bool,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let next = index as i64 + step;
    if looping {
        Some(next.rem_euclid(count as i64) as usize)
    } else if (0..=last as i64).contains(&next) {
        Some(next as usize)
    } else {
        None
    }
}

/// The slide shown at unwrapped `position`.
pub(crate) fn wrap(position: i64, count: usize) -> usize {
    if count == 0 {
        0
    } else {
        position.rem_euclid(count as i64) as usize
    }
}

/// The unwrapped position nearest `position` that shows `index`.
pub(crate) fn realign(position: i64, index: usize, count: usize) -> i64 {
    if count == 0 {
        return 0;
    }
    let count = count as i64;
    let base = position - position.rem_euclid(count) + index as i64;
    // Pick whichever lap of `index` is nearest.
    [base - count, base, base + count]
        .into_iter()
        .min_by_key(|candidate| (candidate - position).abs())
        .unwrap_or(base)
}

/// The length of a slide along the axis, so `per_view` of them and their
/// gaps fill `extent`.
pub(crate) fn slide_extent(extent: f32, per_view: f32, spacing: f32) -> f32 {
    ((extent + spacing) / per_view.max(0.1) - spacing).max(0.0)
}

/// What autoplay does this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Autoplay {
    /// Move to the next slide.
    Advance,
    /// Look again in this many seconds.
    Wait(f32),
    /// Held while hovered or focused.
    Paused,
}

/// Autoplay's decision `elapsed` seconds after the slide last changed.
pub(crate) fn autoplay(elapsed: f64, interval: Duration, paused: bool) -> Autoplay {
    if paused {
        return Autoplay::Paused;
    }
    let interval = interval.as_secs_f64();
    if elapsed >= interval {
        Autoplay::Advance
    } else {
        Autoplay::Wait((interval - elapsed) as f32)
    }
}

impl<'a> Carousel<'a> {
    /// A horizontal carousel of `count` slides showing slide `index`.
    pub fn new(index: &'a mut usize, count: usize) -> Self {
        Self {
            index,
            count,
            vertical: false,
            looping: false,
            per_view: 1.0,
            spacing: 16.0,
            width: None,
            height: None,
            autoplay: None,
            controls: true,
            indicators: CarouselIndicators::Dots,
            size: Size::Medium,
            label: Cow::Borrowed("Carousel"),
            id_salt: None,
        }
    }

    /// Runs top to bottom, with Up and Down for the keys, when `vertical`.
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    /// Wraps from the last slide to the first and back.
    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    /// Shows this many slides at once; a fraction lets the next one peek in.
    pub fn per_view(mut self, slides: f32) -> Self {
        self.per_view = slides.max(1.0);
        self
    }

    /// The gap between slides, in points. 16 unless set.
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing.max(0.0);
        self
    }

    /// The slides' width, in points, instead of the space left once the
    /// buttons have theirs.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// The slides' height, in points. Square slides unless set (240 points
    /// for a vertical carousel).
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Moves to the next slide every `interval`, wrapping at the end, and
    /// holds while the pointer is over it or it has focus, or the app asks
    /// for reduced motion.
    pub fn autoplay(mut self, interval: Duration) -> Self {
        self.autoplay = Some(interval);
        self
    }

    /// Hides the previous and next buttons.
    pub fn no_controls(mut self) -> Self {
        self.controls = false;
        self
    }

    /// What shows below the slides.
    pub fn indicators(mut self, indicators: CarouselIndicators) -> Self {
        self.indicators = indicators;
        self
    }

    /// The size of the buttons and numbered indicators.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// The name assistive technology announces for the carousel.
    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = label.into();
        self
    }

    /// Distinguishes carousels whose position in the layout may change.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }

    /// Shows the carousel, calling `add_slide` with a [`Ui`] the size of
    /// each slide on screen and its index.
    pub fn show(self, ui: &mut Ui, mut add_slide: impl FnMut(&mut Ui, usize)) -> Response {
        let theme = tokens(ui.ctx());
        let count = self.count;
        let enabled = ui.is_enabled();
        let button = theme.shape.controls.heights[self.size];
        let control_space = if self.controls { button + GAP } else { 0.0 };
        let available = if ui.available_width().is_finite() {
            ui.available_width()
        } else {
            400.0
        };
        let frame_size = if self.vertical {
            let width = self.width.unwrap_or(available);
            vec2(width, self.height.unwrap_or(VERTICAL_HEIGHT))
        } else {
            let width = self
                .width
                .unwrap_or(available - 2.0 * control_space)
                .max(0.0);
            let slide = slide_extent(width, self.per_view, self.spacing);
            vec2(width, self.height.unwrap_or(slide))
        };
        let indicator_height = match self.indicators {
            CarouselIndicators::None => 0.0,
            CarouselIndicators::Dots => GAP + 2.0 * DOT,
            CarouselIndicators::Numbers => GAP + theme.shape.controls.heights[Size::XSmall],
        };
        let total = if self.vertical {
            vec2(
                frame_size.x.max(available.min(frame_size.x)),
                frame_size.y + 2.0 * control_space + indicator_height,
            )
        } else {
            vec2(
                available.max(frame_size.x + 2.0 * control_space),
                frame_size.y + indicator_height,
            )
        };
        let (outer, outer_response) = ui.allocate_exact_size(total, Sense::hover());
        let ppp = ui.pixels_per_point();
        let frame_top = if self.vertical {
            outer.top() + control_space
        } else {
            outer.top()
        };
        let frame = Rect::from_min_size(
            pos2(outer.center().x - frame_size.x / 2.0, frame_top),
            frame_size,
        )
        .round_to_pixels(ppp);
        let id = self
            .id_salt
            .map_or(outer_response.id, |salt| ui.make_persistent_id(salt))
            .with("fastframe-carousel");
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let mut response = ui.interact(frame, id, sense);

        let now = ui.input(|input| input.time);
        let mut state: State = ui.data(|data| data.get_temp(id)).unwrap_or(State {
            position: *self.index as i64,
            index: *self.index,
            since: now,
            pointer_focus: false,
        });
        let last = last_start(count, self.per_view, self.looping);
        if count > 0 && *self.index >= count {
            *self.index = count - 1;
        }
        if state.index != *self.index {
            // The app moved it.
            state.position = if self.looping {
                realign(state.position, *self.index, count)
            } else {
                *self.index as i64
            };
            state.index = *self.index;
            state.since = now;
        }

        let mut target: Option<usize> = None;
        let mut moved_by_pointer = false;
        let do_move = |which: Move, target: &mut Option<usize>| {
            let current = target.unwrap_or(*self.index);
            *target = match which {
                Move::Previous => step(current, count, -1, last, self.looping),
                Move::Next => step(current, count, 1, last, self.looping),
                Move::First => Some(0),
                Move::Last => Some(last),
            }
            .or(*target);
        };

        if enabled && response.clicked() {
            response.request_focus();
            state.pointer_focus = true;
        }
        if response.has_focus() {
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    id,
                    EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                );
            });
            let keys: Vec<Key> = ui.input(|input| {
                input
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        egui::Event::Key {
                            key, pressed: true, ..
                        } => Some(*key),
                        _ => None,
                    })
                    .collect()
            });
            for key in keys {
                if let Some(which) = key_move(key, self.vertical) {
                    do_move(which, &mut target);
                    state.pointer_focus = false;
                }
            }
        } else {
            state.pointer_focus = false;
        }

        // Previous and next, outside the slides.
        if self.controls && count > 0 {
            let has_previous = self.looping || *self.index > 0;
            let has_next = self.looping || *self.index < last;
            let (previous_icon, next_icon): (GlyphFn, GlyphFn) = if self.vertical {
                (
                    |p, r, c| Icon::ChevronUp.paint(p, r, c),
                    |p, r, c| Icon::ChevronDown.paint(p, r, c),
                )
            } else {
                (
                    |p, r, c| Icon::ChevronLeft.paint(p, r, c),
                    |p, r, c| Icon::ChevronRight.paint(p, r, c),
                )
            };
            let (previous_at, next_at) = if self.vertical {
                (
                    pos2(frame.center().x, frame.top() - GAP - button / 2.0),
                    pos2(frame.center().x, frame.bottom() + GAP + button / 2.0),
                )
            } else {
                (
                    pos2(frame.left() - GAP - button / 2.0, frame.center().y),
                    pos2(frame.right() + GAP + button / 2.0, frame.center().y),
                )
            };
            for (center, icon, enabled_here, which, name) in [
                (
                    previous_at,
                    previous_icon,
                    has_previous,
                    Move::Previous,
                    "Previous slide",
                ),
                (next_at, next_icon, has_next, Move::Next, "Next slide"),
            ] {
                let rect = Rect::from_center_size(center, Vec2::splat(button)).round_to_pixels(ppp);
                let clicked = ui
                    .place(
                        rect,
                        Button::glyph_only(icon)
                            .size(self.size)
                            .rounded(Rounded::Full)
                            .disabled(!enabled_here),
                    )
                    .on_hover_text(name)
                    .clicked();
                if clicked {
                    do_move(which, &mut target);
                    moved_by_pointer = true;
                }
            }
        }

        // Indicators, below the slides.
        let indicator_top = frame.bottom() + if self.vertical { control_space } else { 0.0 } + GAP;
        match self.indicators {
            CarouselIndicators::None => {}
            CarouselIndicators::Dots => {
                let hit = 2.0 * DOT;
                let width =
                    count as f32 * hit + (count as f32 - 1.0).max(0.0) * (INDICATOR_GAP - DOT);
                let mut x = outer.center().x - width / 2.0;
                for slide in 0..count {
                    let rect = Rect::from_min_size(pos2(x, indicator_top), Vec2::splat(hit));
                    x += hit + INDICATOR_GAP - DOT;
                    let dot = ui.interact(rect, id.with(("dot", slide)), sense);
                    let selected = slide == *self.index;
                    dot.widget_info(|| {
                        WidgetInfo::selected(
                            Role::Button,
                            enabled,
                            selected,
                            format!("Go to slide {}", slide + 1),
                        )
                    });
                    let color = if selected {
                        theme.primary.background
                    } else if dot.hovered() {
                        crate::color::with_opacity(theme.foreground, 0.5)
                    } else {
                        crate::color::with_opacity(theme.foreground, 0.2)
                    };
                    let center = rect.center().round_to_pixels(ppp);
                    ui.painter().circle_filled(center, DOT / 2.0, color);
                    if crate::keyboard_focused(&dot) {
                        paint::focus_ring(
                            ui.painter(),
                            Rect::from_center_size(center, Vec2::splat(DOT)),
                            DOT / 2.0,
                            &theme,
                        );
                    }
                    if dot.clicked() {
                        target = Some(slide.min(last));
                        moved_by_pointer = true;
                    }
                }
            }
            CarouselIndicators::Numbers => {
                let side = theme.shape.controls.heights[Size::XSmall];
                let width = count as f32 * side + (count as f32 - 1.0).max(0.0) * INDICATOR_GAP;
                let mut x = outer.center().x - width / 2.0;
                for slide in 0..count {
                    let rect = Rect::from_min_size(pos2(x, indicator_top), Vec2::splat(side));
                    x += side + INDICATOR_GAP;
                    let clicked = ui
                        .place(
                            rect,
                            Button::new((slide + 1).to_string())
                                .xsmall()
                                .compact()
                                .min_width(side)
                                .selected(slide == *self.index),
                        )
                        .clicked();
                    if clicked {
                        target = Some(slide.min(last));
                        moved_by_pointer = true;
                    }
                }
            }
        }
        if moved_by_pointer && !response.has_focus() {
            // gpui-kit moves focus to the carousel after a click on its
            // controls, so the keys keep working, without drawing the ring.
            response.request_focus();
            state.pointer_focus = true;
        }

        // Autoplay: on to the next slide, wrapping, unless held.
        let still = reduced_motion(ui);
        if let Some(interval) = self.autoplay.filter(|_| enabled && count > 1 && !still) {
            let hovered = ui.rect_contains_pointer(outer);
            let paused = hovered || response.has_focus();
            match autoplay(now - state.since, interval, paused) {
                Autoplay::Advance => {
                    if target.is_none() {
                        target = Some(wrap(*self.index as i64 + 1, count));
                    }
                }
                Autoplay::Wait(seconds) => ui.ctx().request_repaint_after_secs(seconds),
                Autoplay::Paused => state.since = now,
            }
        }

        if let Some(next) = target.filter(|next| *next != *self.index) {
            let current = *self.index;
            state.position = if self.looping || self.autoplay.is_some() {
                // Slide the short way round, so moving on from the last
                // slide to the first goes forward.
                let forward = (next as i64 - current as i64).rem_euclid(count as i64);
                let backward = count as i64 - forward;
                if forward <= backward {
                    state.position + forward
                } else {
                    state.position - backward
                }
            } else {
                next as i64
            };
            *self.index = next;
            state.index = next;
            state.since = now;
            response.mark_changed();
        }
        if !self.looping && self.autoplay.is_none() {
            state.position = *self.index as i64;
        }

        // The slides.
        let animation_time = crate::Speed::Slow.seconds(ui);
        let animated = ui.ctx().animate_value_with_time(
            id.with("position"),
            state.position as f32,
            animation_time,
        );
        let axis_extent = if self.vertical {
            frame.height()
        } else {
            frame.width()
        };
        let slide = slide_extent(axis_extent, self.per_view, self.spacing);
        let stride = slide + self.spacing;
        let wrapping = self.looping || self.autoplay.is_some();
        let offset = if wrapping {
            animated
        } else {
            animated.min((count as f32 - self.per_view).max(0.0))
        };
        if count > 0 && ui.is_rect_visible(frame) {
            let first = offset.floor() as i64 - 1;
            let last_visible = (offset + self.per_view).ceil() as i64 + 1;
            for position in first..=last_visible {
                if !wrapping && !(0..count as i64).contains(&position) {
                    continue;
                }
                let along = (position as f32 - offset) * stride;
                let min = if self.vertical {
                    pos2(frame.left(), frame.top() + along)
                } else {
                    pos2(frame.left() + along, frame.top())
                };
                let size = if self.vertical {
                    vec2(frame.width(), slide)
                } else {
                    vec2(slide, frame.height())
                };
                let rect = Rect::from_min_size(min, size).round_to_pixels(ppp);
                if !rect.intersects(frame) {
                    continue;
                }
                let index = wrap(position, count);
                let mut child = ui.new_child(
                    UiBuilder::new()
                        .id_salt(("slide", position))
                        .max_rect(rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                child.set_clip_rect(frame.intersect(ui.clip_rect()));
                add_slide(&mut child, index);
            }
        }

        if response.has_focus() && !state.pointer_focus {
            paint::focus_ring(ui.painter(), frame, theme.shape.radius, &theme);
        }
        let label = format!(
            "{}, slide {} of {}",
            self.label,
            *self.index + 1,
            count.max(1)
        );
        response.widget_info(|| WidgetInfo::labeled(Role::Region, enabled, &label));
        ui.data_mut(|data| data.insert_temp(id, state));
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_move_along_the_axis() {
        assert_eq!(key_move(Key::ArrowLeft, false), Some(Move::Previous));
        assert_eq!(key_move(Key::ArrowRight, false), Some(Move::Next));
        assert_eq!(key_move(Key::ArrowUp, false), None);
        assert_eq!(key_move(Key::ArrowUp, true), Some(Move::Previous));
        assert_eq!(key_move(Key::ArrowDown, true), Some(Move::Next));
        assert_eq!(key_move(Key::ArrowLeft, true), None);
        assert_eq!(key_move(Key::Home, true), Some(Move::First));
        assert_eq!(key_move(Key::End, false), Some(Move::Last));
    }

    #[test]
    fn steps_stop_at_the_ends_unless_looping() {
        assert_eq!(step(0, 3, -1, 2, false), None);
        assert_eq!(step(2, 3, 1, 2, false), None);
        assert_eq!(step(1, 3, 1, 2, false), Some(2));
        assert_eq!(step(0, 3, -1, 2, true), Some(2));
        assert_eq!(step(2, 3, 1, 2, true), Some(0));
        assert_eq!(step(0, 0, 1, 0, true), None);
    }

    #[test]
    fn several_in_view_stop_once_the_last_is_in_view() {
        assert_eq!(last_start(5, 1.0, false), 4);
        assert_eq!(last_start(5, 3.0, false), 2);
        assert_eq!(last_start(5, 1.5, false), 4);
        assert_eq!(last_start(5, 3.0, true), 4);
        assert_eq!(last_start(2, 3.0, false), 0);
    }

    #[test]
    fn positions_wrap_and_realign_to_the_nearest_lap() {
        assert_eq!(wrap(-1, 3), 2);
        assert_eq!(wrap(7, 3), 1);
        assert_eq!(realign(7, 1, 3), 7);
        assert_eq!(realign(7, 0, 3), 6);
        assert_eq!(realign(8, 0, 3), 9);
        assert_eq!(realign(-1, 0, 3), 0);
    }

    #[test]
    fn slides_and_gaps_fill_the_frame() {
        assert_eq!(slide_extent(300.0, 1.0, 16.0), 300.0);
        let third = slide_extent(300.0, 3.0, 15.0);
        assert!((3.0 * third + 2.0 * 15.0 - 300.0).abs() < 1e-3);
    }

    #[test]
    fn autoplay_waits_advances_and_pauses() {
        let interval = Duration::from_secs(5);
        assert_eq!(autoplay(2.0, interval, false), Autoplay::Wait(3.0));
        assert_eq!(autoplay(5.0, interval, false), Autoplay::Advance);
        assert_eq!(autoplay(9.0, interval, true), Autoplay::Paused);
    }

    fn run(ctx: &egui::Context, index: &mut usize, events: Vec<egui::Event>, focus: bool) {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let response = Carousel::new(index, 3).id_salt("c").show(ui, |ui, slide| {
                ui.label(slide.to_string());
            });
            if focus {
                response.request_focus();
            }
        });
        output.textures_delta.clear();
    }

    fn key(key: Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn a_focused_carousel_follows_the_arrow_keys() {
        let ctx = egui::Context::default();
        let mut index = 0;
        run(&ctx, &mut index, vec![], true);
        // A frame with focus, so the arrows stay with the carousel.
        run(&ctx, &mut index, vec![], false);
        run(&ctx, &mut index, vec![key(Key::ArrowRight)], false);
        assert_eq!(index, 1);
        run(&ctx, &mut index, vec![key(Key::End)], false);
        assert_eq!(index, 2);
        run(&ctx, &mut index, vec![key(Key::ArrowRight)], false);
        assert_eq!(index, 2);
        run(&ctx, &mut index, vec![key(Key::Home)], false);
        assert_eq!(index, 0);
    }

    #[test]
    fn square_slides_fill_the_width_between_the_buttons() {
        let mut rects = Vec::new();
        crate::test_ui(|ui| {
            let mut index = 0;
            let available = ui.available_width();
            Carousel::new(&mut index, 3)
                .indicators(CarouselIndicators::None)
                .show(ui, |ui, _| rects.push((available, ui.max_rect())));
        });
        let (available, slide) = rects[0];
        assert_eq!(slide.width(), available - 2.0 * (36.0 + GAP));
        assert_eq!(slide.width(), slide.height());
    }
}
