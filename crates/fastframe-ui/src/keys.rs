//! Key presses matched with their modifiers exactly.

use egui::{Event, InputState, Key, Modifiers};

/// Consumes a press of `key` with no modifier held and reports whether
/// there was one.
///
/// egui's `consume_key(Modifiers::NONE, key)` matches logically, so it also
/// takes Shift+`key` and Alt+`key`: Shift+Enter would submit where it should
/// start a new line, and Shift+Escape would act as Escape.
pub(crate) fn consume_plain_key(input: &mut InputState, key: Key) -> bool {
    consume_exact_key(input, Modifiers::NONE, key)
}

/// Consumes a press of `key` with exactly `modifiers` held, and reports
/// whether there was one: Shift+F10 takes no Alt+Shift+F10.
pub(crate) fn consume_exact_key(input: &mut InputState, modifiers: Modifiers, key: Key) -> bool {
    count_and_consume_exact_key(input, modifiers, key) > 0
}

/// Consumes every press of `key` with no modifier held this frame, held
/// key repeats included, and reports how many there were.
pub(crate) fn count_and_consume_plain_key(input: &mut InputState, key: Key) -> usize {
    count_and_consume_exact_key(input, Modifiers::NONE, key)
}

fn count_and_consume_exact_key(input: &mut InputState, modifiers: Modifiers, key: Key) -> usize {
    let mut found = 0;
    input.events.retain(|event| {
        let hit = matches!(
            event,
            Event::Key { key: pressed, modifiers: held, pressed: true, .. }
                if *pressed == key && held.matches_exact(modifiers)
        );
        found += usize::from(hit);
        !hit
    });
    found
}

/// A press of `key` with `modifiers` held, for tests.
#[cfg(test)]
pub(crate) fn press(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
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

    #[test]
    fn an_exact_press_takes_no_other_modifier() {
        let exact = |event: Event| {
            let ctx = egui::Context::default();
            let mut taken = false;
            let input = egui::RawInput {
                events: vec![event],
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                taken = ui.input_mut(|input| consume_exact_key(input, Modifiers::SHIFT, Key::F10));
            });
            output.textures_delta.clear();
            taken
        };
        assert!(exact(press(Key::F10, Modifiers::SHIFT)));
        assert!(!exact(press(Key::F10, Modifiers::NONE)));
        assert!(!exact(press(Key::F10, Modifiers::SHIFT | Modifiers::ALT)));
        assert!(!exact(press(
            Key::F10,
            Modifiers::SHIFT | Modifiers::COMMAND
        )));
    }

    #[test]
    fn counting_takes_every_plain_press_and_no_other() {
        let ctx = egui::Context::default();
        let mut counted = (0, 0);
        let input = egui::RawInput {
            events: vec![
                press(Key::ArrowDown, Modifiers::NONE),
                press(Key::ArrowDown, Modifiers::SHIFT),
                press(Key::ArrowDown, Modifiers::NONE),
                press(Key::ArrowDown, Modifiers::ALT),
            ],
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            counted = ui.input_mut(|input| {
                (
                    count_and_consume_plain_key(input, Key::ArrowDown),
                    input.events.len(),
                )
            });
        });
        output.textures_delta.clear();
        assert_eq!(counted, (2, 2));
    }
}
