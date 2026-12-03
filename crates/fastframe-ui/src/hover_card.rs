//! Hover cards: a popover that opens when the pointer rests on its
//! trigger, as gpui-kit's `HoverCard`.

use std::time::Duration;

use egui::{InnerResponse, Key, Response, Ui, UiKind, accesskit};

use crate::keys::consume_plain_key;
use crate::popover::{
    area_size, forget_overlay, is_topmost, mark_expanded, note_overlay, place, show_area,
    surface_frame,
};
use crate::{PopoverPlacement, tokens};

/// How long the pointer rests on the trigger before the card opens
/// (600 ms, as gpui-kit).
const OPEN_DELAY: Duration = Duration::from_millis(600);

/// How long the card stays after the pointer leaves it and its trigger
/// (300 ms, as gpui-kit), so the pointer can cross the gap into it.
const CLOSE_DELAY: Duration = Duration::from_millis(300);

/// A card of supporting content that opens after the pointer rests on
/// its trigger, or while the trigger has the keyboard focus, and stays
/// while the pointer moves into it. Escape closes it.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::HoverCard;
///
/// let trigger = ui.link("@huacnlee");
/// HoverCard::new().show(&trigger, |ui| {
///     ui.strong("Jason Lee");
///     ui.label("The author of GPUI Component.");
/// });
/// # }
/// ```
#[must_use = "show it with `card.show(&trigger, |ui| ...)`"]
#[derive(Debug)]
pub struct HoverCard {
    placement: PopoverPlacement,
    open_delay: Duration,
    close_delay: Duration,
    id: Option<egui::Id>,
}

impl Default for HoverCard {
    fn default() -> Self {
        Self::new()
    }
}

/// A hover card's state between frames.
#[derive(Clone, Copy, Debug, Default)]
struct HoverState {
    open: bool,
    hovered: bool,
    /// When `hovered` last changed.
    since: f64,
    /// Closed with Escape: stays closed until the pointer leaves.
    dismissed: bool,
}

impl HoverCard {
    /// A card below its trigger, centred.
    pub fn new() -> Self {
        Self {
            placement: PopoverPlacement::Bottom,
            open_delay: OPEN_DELAY,
            close_delay: CLOSE_DELAY,
            id: None,
        }
    }

    /// Which side of the trigger it prefers.
    pub fn placement(mut self, placement: PopoverPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// How long the pointer rests before it opens, instead of 600 ms.
    pub fn open_delay(mut self, delay: Duration) -> Self {
        self.open_delay = delay;
        self
    }

    /// How long it stays after the pointer leaves, instead of 300 ms.
    pub fn close_delay(mut self, delay: Duration) -> Self {
        self.close_delay = delay;
        self
    }

    /// Keeps its state under `id` instead of one made from the trigger's.
    pub fn id(mut self, id: egui::Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Shows the card beside `trigger` while it is open.
    pub fn show<R>(
        self,
        trigger: &Response,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> Option<InnerResponse<R>> {
        let ctx = trigger.ctx.clone();
        let id = self
            .id
            .unwrap_or_else(|| trigger.id.with("fastframe-hover-card"));
        let mut state = ctx
            .data(|data| data.get_temp::<HoverState>(id))
            .unwrap_or_default();
        let now = ctx.input(|input| input.time);
        let card = egui::AreaState::load(&ctx, id)
            .map(|area| area.rect())
            .filter(|_| state.open);
        let pointer = ctx.pointer_hover_pos();
        let hovered = trigger.contains_pointer()
            || trigger.has_focus()
            || card
                .zip(pointer)
                .is_some_and(|(card, at)| card.contains(at));
        if hovered != state.hovered {
            state.hovered = hovered;
            state.since = now;
        }
        if !hovered {
            state.dismissed = false;
        }
        let (mut open, wait) = step(
            state.open,
            hovered && !state.dismissed,
            (now - state.since) as f32,
            self.open_delay.as_secs_f32(),
            self.close_delay.as_secs_f32(),
        );
        if let Some(wait) = wait {
            ctx.request_repaint_after_secs(wait);
        }
        if open && is_topmost(&ctx, id) {
            let escape = ctx.input_mut(|input| consume_plain_key(input, Key::Escape));
            if escape {
                open = false;
                state.dismissed = true;
            }
        }

        let mut shown = None;
        if open {
            note_overlay(&ctx, id, None);
            let theme = tokens(&ctx);
            let (rect, _) = place(
                trigger.rect,
                area_size(&ctx, id),
                ctx.content_rect(),
                self.placement,
                4.0,
            );
            let inner = show_area(
                &ctx,
                id,
                rect.min,
                UiKind::Popup,
                egui::Role::Tooltip,
                |ui| {
                    surface_frame(&theme)
                        .inner_margin(theme.shape.metrics.popover.margin())
                        .show(ui, |ui| {
                            ui.visuals_mut().override_text_color = Some(theme.popover_foreground);
                            crate::environment::with::<crate::environment::BackdropKey, _>(
                                ui,
                                theme.popover,
                                add,
                            )
                        })
                        .inner
                },
            );
            note_overlay(&ctx, id, Some(inner.response.rect));
            shown = Some(inner);
        } else {
            forget_overlay(&ctx, id);
        }
        state.open = open;
        ctx.data_mut(|data| data.insert_temp(id, state));
        mark_expanded(trigger, open, accesskit::HasPopup::Dialog);
        shown
    }
}

/// Whether a hover card is open after this frame, and how long until it
/// should look again: it opens once the pointer has rested `open_delay`
/// seconds and closes once it has been away `close_delay` seconds.
/// `since` is how long the pointer has been where it is now.
pub(crate) fn step(
    open: bool,
    hovered: bool,
    since: f32,
    open_delay: f32,
    close_delay: f32,
) -> (bool, Option<f32>) {
    match (open, hovered) {
        (false, true) if since >= open_delay => (true, None),
        (false, true) => (false, Some(open_delay - since)),
        (true, false) if since >= close_delay => (false, None),
        (true, false) => (true, Some(close_delay - since)),
        (open, _) => (open, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_waits_for_the_pointer_to_rest() {
        assert_eq!(step(false, true, 0.25, 0.5, 0.25), (false, Some(0.25)));
        assert_eq!(step(false, true, 0.6, 0.6, 0.3), (true, None));
        assert_eq!(step(false, false, 5.0, 0.6, 0.3), (false, None));
    }

    #[test]
    fn a_card_lingers_after_the_pointer_leaves() {
        assert_eq!(step(true, false, 0.125, 0.5, 0.25), (true, Some(0.125)));
        assert_eq!(step(true, false, 0.3, 0.6, 0.3), (false, None));
        assert_eq!(step(true, true, 10.0, 0.6, 0.3), (true, None));
    }

    #[test]
    fn an_unhovered_trigger_shows_no_card() {
        let ctx = egui::Context::default();
        let mut shown = false;
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let trigger = ui.label("Hover me");
                shown = HoverCard::new()
                    .open_delay(Duration::ZERO)
                    .show(&trigger, |ui| ui.label("Card"))
                    .is_some();
            });
            output.textures_delta.clear();
        }
        assert!(!shown);
    }

    #[test]
    fn a_card_opens_when_the_pointer_rests_on_its_trigger() {
        let ctx = egui::Context::default();
        let mut shown = false;
        let mut at = egui::Pos2::ZERO;
        for frame in 0..4 {
            let events = if frame > 0 {
                vec![egui::Event::PointerMoved(at)]
            } else {
                Vec::new()
            };
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let trigger = ui.add(crate::Button::new("Hover me"));
                at = trigger.rect.center();
                shown = HoverCard::new()
                    .open_delay(Duration::ZERO)
                    .show(&trigger, |ui| ui.label("Card"))
                    .is_some();
            });
            output.textures_delta.clear();
        }
        assert!(shown);
    }

    #[test]
    fn shift_escape_leaves_a_card_open() {
        let ctx = egui::Context::default();
        let at = std::cell::Cell::new(egui::Pos2::ZERO);
        let run = |events: Vec<egui::Event>| {
            let mut shown = false;
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            crate::input::test_frame(&ctx, input, |ui| {
                let trigger = ui.add(crate::Button::new("Hover me"));
                at.set(trigger.rect.center());
                shown = HoverCard::new()
                    .open_delay(Duration::ZERO)
                    .show(&trigger, |ui| ui.label("Card"))
                    .is_some();
            });
            shown
        };
        run(vec![]);
        let point = at.get();
        for _ in 0..3 {
            run(vec![egui::Event::PointerMoved(point)]);
        }
        assert!(run(vec![]));
        let press = crate::keys::press;
        assert!(run(vec![press(Key::Escape, egui::Modifiers::SHIFT)]));
        run(vec![press(Key::Escape, egui::Modifiers::NONE)]);
        assert!(!run(vec![]));
    }
}
