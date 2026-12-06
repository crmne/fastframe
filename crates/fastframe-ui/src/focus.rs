//! Whether a control's focus should show: only when the person is using
//! the keyboard, as macOS draws its focus ring and browsers match
//! `:focus-visible`.
//!
//! egui gives focus to a control when Tab or an arrow key moves it there,
//! and also when a component or the app asks for it after a click. A ring
//! after a click reads as a stuck selection, so the components draw theirs
//! only while the last thing the person did was on the keyboard (or
//! through assistive technology): a key press turns rings on, a press of
//! the pointer or a touch turns them off.

use std::sync::LazyLock;

use egui::{Context, Event, Id, Response};

/// Whether `response`'s control has focus that should show a ring: it has
/// focus, and the person's last input was a key (Tab, an arrow, any key)
/// or an assistive technology's request, not the pointer.
///
/// The components read this for their focus rings; a custom widget reads
/// it to draw the same ring at the same moments, as
/// [`Control`](crate::Control) does for it.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// let response = ui.allocate_response(egui::vec2(24.0, 24.0), egui::Sense::click());
/// if fastframe_ui::keyboard_focused(&response) {
///     let theme = fastframe_ui::tokens(ui.ctx());
///     fastframe_ui::paint::focus_ring(ui.painter(), response.rect, 4.0, &theme);
/// }
/// # }
/// ```
#[must_use]
pub fn keyboard_focused(response: &Response) -> bool {
    response.has_focus() && keyboard_active(&response.ctx)
}

/// Whether the person's last input was on the keyboard rather than the
/// pointer. Starts watching the input the first time it is asked, and
/// reads the current frame's events then, so a Tab that moved focus in
/// this very frame counts.
pub(crate) fn keyboard_active(ctx: &Context) -> bool {
    if ctx.plugin_opt::<FocusInput>().is_none() {
        ctx.add_plugin(FocusInput);
        let events = ctx.input(|input| input.events.clone());
        record(ctx, &events);
    }
    ctx.data(|data| data.get_temp::<bool>(state_id()))
        .unwrap_or(false)
}

fn state_id() -> Id {
    // Hashed once: every focusable component asks every frame.
    static ID: LazyLock<Id> = LazyLock::new(|| Id::unique("fastframe_ui::keyboard_focus"));
    *ID
}

/// What `events` say about the input in use: `Some(true)` for a key press
/// or an assistive technology's request, `Some(false)` for a press of the
/// pointer or a touch, `None` when they say neither. The last one wins.
pub(crate) fn modality(events: &[Event]) -> Option<bool> {
    events.iter().rev().find_map(|event| match event {
        Event::Key { pressed: true, .. } | Event::AccessKitActionRequest(_) => Some(true),
        Event::PointerButton { pressed: true, .. }
        | Event::Touch {
            phase: egui::TouchPhase::Start,
            ..
        } => Some(false),
        _ => None,
    })
}

fn record(ctx: &Context, events: &[Event]) {
    if let Some(keyboard) = modality(events) {
        ctx.data_mut(|data| data.insert_temp(state_id(), keyboard));
    }
}

/// Watches each frame's input before the frame runs, so the components
/// know which input is in use when they draw.
struct FocusInput;

impl egui::Plugin for FocusInput {
    fn debug_name(&self) -> &'static str {
        "fastframe-ui keyboard focus"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut egui::RawInput) {
        record(ctx, &input.events);
    }
}

/// Input events for tests: a key press, and a press and release of the
/// primary pointer button at `pos`.
#[cfg(test)]
pub(crate) mod testing {
    use egui::{Event, Key, Modifiers, PointerButton, Pos2};

    /// A press of `key`.
    pub(crate) fn key(key: Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    /// A press of the primary button at `pos`.
    pub(crate) fn press(pos: Pos2) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Key, Pos2, RawInput, Sense, vec2};

    #[test]
    fn the_last_input_decides() {
        use testing::{key, press};
        assert_eq!(modality(&[]), None);
        assert_eq!(modality(&[key(Key::Tab)]), Some(true));
        assert_eq!(modality(&[press(Pos2::ZERO)]), Some(false));
        assert_eq!(modality(&[press(Pos2::ZERO), key(Key::Tab)]), Some(true));
        assert_eq!(modality(&[key(Key::Tab), press(Pos2::ZERO)]), Some(false));
        let release = Event::PointerButton {
            pos: Pos2::ZERO,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        };
        assert_eq!(modality(&[key(Key::Tab), release]), Some(true));
    }

    /// Runs frames of one focusable control, each with the given events,
    /// focusing it by request in the first, and says whether its focus
    /// showed in each.
    fn shown(frames: &[Vec<Event>]) -> Vec<bool> {
        let ctx = egui::Context::default();
        let mut shown = Vec::new();
        for (index, events) in frames.iter().enumerate() {
            let input = RawInput {
                events: events.clone(),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let response = ui.allocate_response(vec2(40.0, 20.0), Sense::click());
                if index == 0 {
                    response.request_focus();
                }
                shown.push(keyboard_focused(&response));
            });
            output.textures_delta.clear();
        }
        shown
    }

    #[test]
    fn focus_shows_only_after_the_keyboard() {
        use testing::{key, press};
        // Focused by a request after a click: no ring, until a key is
        // pressed; a press of the pointer hides it again.
        let far = Pos2::new(500.0, 500.0);
        let frames = [vec![], vec![], vec![key(Key::A)], vec![], vec![press(far)]];
        assert_eq!(shown(&frames), [false, false, true, true, false]);
    }

    #[test]
    fn a_tab_in_the_first_frame_watched_counts() {
        // The watcher starts when first asked, and reads that frame's
        // events too.
        assert_eq!(shown(&[vec![testing::key(Key::Tab)]]), [true]);
    }
}
