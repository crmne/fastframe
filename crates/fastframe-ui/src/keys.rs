//! Key presses matched with their modifiers exactly.

use egui::{Event, InputState, Key, Modifiers};

/// Consumes a press of `key` with no modifier held and reports whether
/// there was one.
///
/// egui's `consume_key(Modifiers::NONE, key)` matches logically, so it also
/// takes Shift+`key` and Alt+`key`: Shift+Enter would submit where it should
/// start a new line, and Shift+Escape would act as Escape.
pub(crate) fn consume_plain_key(input: &mut InputState, key: Key) -> bool {
    let mut found = false;
    input.events.retain(|event| {
        let hit = matches!(
            event,
            Event::Key { key: pressed, modifiers, pressed: true, .. }
                if *pressed == key && modifiers.matches_exact(Modifiers::NONE)
        );
        found |= hit;
        !hit
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    /// Whether `consume_plain_key` takes `key` from a frame with `event`,
    /// and how many events are left for the widgets after it.
    fn takes(event: Event, key: Key) -> (bool, usize) {
        let ctx = egui::Context::default();
        let mut result = (false, 0);
        let input = egui::RawInput {
            events: vec![event],
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            result = ui.input_mut(|input| {
                let taken = consume_plain_key(input, key);
                (taken, input.events.len())
            });
        });
        output.textures_delta.clear();
        result
    }

    #[test]
    fn only_a_plain_press_is_taken() {
        assert_eq!(
            takes(press(Key::Enter, Modifiers::NONE), Key::Enter),
            (true, 0)
        );
        for modifiers in [
            Modifiers::SHIFT,
            Modifiers::ALT,
            Modifiers::CTRL,
            Modifiers::COMMAND,
        ] {
            assert_eq!(
                takes(press(Key::Enter, modifiers), Key::Enter),
                (false, 1),
                "{modifiers:?}"
            );
        }
        assert_eq!(
            takes(press(Key::Escape, Modifiers::NONE), Key::Enter),
            (false, 1)
        );
    }
}
