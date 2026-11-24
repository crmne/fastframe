//! What a key does in a questionnaire, as a pure function: gpui-kit's
//! `gpui_base::questionnaire::handle_key_down`.

use super::state::Focused;

/// A key the questionnaire listens to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    /// A letter or digit, for shortcuts.
    Char(char),
}

/// The modifiers held with a key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Mods {
    /// Only the platform's command key (Cmd on macOS, Ctrl elsewhere).
    pub(crate) command_only: bool,
    /// Any modifier at all.
    pub(crate) any: bool,
}

/// What the keyboard sees of the current question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Context {
    pub(crate) focused: Focused,
    /// The current question takes one answer.
    pub(crate) single: bool,
    /// The focused field holds text.
    pub(crate) input_has_text: bool,
    /// The focused answer is chosen (or the focused field has an answer).
    pub(crate) focused_filled: bool,
    /// The question can go ahead (see `QuestionnaireNavigation::confirmable`).
    pub(crate) confirmable: bool,
}

/// What a key asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// Confirm the current question.
    Confirm,
    /// Focus the previous (`-1`) or next (`1`) answer.
    MoveAnswer(isize),
    /// Select the previous or next radio button.
    MoveRadio(isize),
    /// Back to the previous question.
    Previous,
    /// On to the next question.
    Next,
    /// Choose the answer with this shortcut.
    Shortcut(char),
}

/// The action `key` with `mods` asks for in `context`, if any. Up and Down
/// move between answers; Left and Right choose between radio buttons when
/// one has focus and move between questions otherwise; Enter confirms a
/// filled answer and the command key with Enter confirms from anywhere; a
/// bare letter or digit is a shortcut, except while typing.
pub(crate) fn action(key: Key, mods: Mods, context: Context) -> Option<Action> {
    if key == Key::Enter && mods.command_only {
        return Some(Action::Confirm);
    }
    if mods.any {
        return None;
    }
    let radio_focused = context.single && matches!(context.focused, Focused::Choice(_));
    if context.focused == Focused::Input {
        return match key {
            Key::Enter if context.focused_filled => Some(Action::Confirm),
            Key::Up if !context.input_has_text => Some(Action::MoveAnswer(-1)),
            Key::Down if !context.input_has_text => Some(Action::MoveAnswer(1)),
            _ => None,
        };
    }
    match key {
        Key::Up => Some(Action::MoveAnswer(-1)),
        Key::Down => Some(Action::MoveAnswer(1)),
        Key::Left if radio_focused => Some(Action::MoveRadio(-1)),
        Key::Right if radio_focused => Some(Action::MoveRadio(1)),
        Key::Left => Some(Action::Previous),
        Key::Right if context.confirmable => Some(Action::Next),
        Key::Right => None,
        Key::Enter if context.focused_filled => Some(Action::Confirm),
        Key::Enter => None,
        Key::Char(c) => Some(Action::Shortcut(c)),
    }
}

/// The questionnaire key for an egui key, if it listens to it.
pub(crate) fn from_egui(key: egui::Key) -> Option<Key> {
    use egui::Key as K;
    Some(match key {
        K::ArrowUp => Key::Up,
        K::ArrowDown => Key::Down,
        K::ArrowLeft => Key::Left,
        K::ArrowRight => Key::Right,
        K::Enter => Key::Enter,
        _ => {
            let name = key.name();
            let mut chars = name.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_alphanumeric() => Key::Char(c),
                _ => return None,
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(focused: Focused) -> Context {
        Context {
            focused,
            single: true,
            input_has_text: false,
            focused_filled: false,
            confirmable: false,
        }
    }

    const NONE: Mods = Mods {
        command_only: false,
        any: false,
    };

    #[test]
    fn arrows_move_between_answers_and_radios() {
        let on_radio = context(Focused::Choice(0));
        assert_eq!(
            action(Key::Down, NONE, on_radio),
            Some(Action::MoveAnswer(1))
        );
        assert_eq!(
            action(Key::Up, NONE, on_radio),
            Some(Action::MoveAnswer(-1))
        );
        assert_eq!(
            action(Key::Left, NONE, on_radio),
            Some(Action::MoveRadio(-1))
        );
        assert_eq!(
            action(Key::Right, NONE, on_radio),
            Some(Action::MoveRadio(1))
        );
    }

    #[test]
    fn left_and_right_move_between_questions_off_a_radio() {
        let checkbox = Context {
            single: false,
            ..context(Focused::Choice(1))
        };
        assert_eq!(action(Key::Left, NONE, checkbox), Some(Action::Previous));
        assert_eq!(action(Key::Right, NONE, checkbox), None);
        let answered = Context {
            confirmable: true,
            ..checkbox
        };
        assert_eq!(action(Key::Right, NONE, answered), Some(Action::Next));
    }

    #[test]
    fn enter_confirms_only_a_filled_answer() {
        let empty = context(Focused::Choice(0));
        assert_eq!(action(Key::Enter, NONE, empty), None);
        let filled = Context {
            focused_filled: true,
            ..empty
        };
        assert_eq!(action(Key::Enter, NONE, filled), Some(Action::Confirm));
        let command = Mods {
            command_only: true,
            any: true,
        };
        assert_eq!(action(Key::Enter, command, empty), Some(Action::Confirm));
    }

    #[test]
    fn other_modifiers_are_ignored() {
        let shift = Mods {
            command_only: false,
            any: true,
        };
        let on_radio = context(Focused::Choice(0));
        assert_eq!(action(Key::Down, shift, on_radio), None);
        assert_eq!(action(Key::Char('A'), shift, on_radio), None);
    }

    #[test]
    fn letters_are_shortcuts_except_while_typing() {
        assert_eq!(
            action(Key::Char('B'), NONE, context(Focused::Item)),
            Some(Action::Shortcut('B'))
        );
        assert_eq!(action(Key::Char('B'), NONE, context(Focused::Input)), None);
    }

    #[test]
    fn a_field_with_text_keeps_its_arrows() {
        let typing = Context {
            input_has_text: true,
            ..context(Focused::Input)
        };
        assert_eq!(action(Key::Up, NONE, typing), None);
        assert_eq!(action(Key::Left, NONE, typing), None);
        let empty = context(Focused::Input);
        assert_eq!(action(Key::Up, NONE, empty), Some(Action::MoveAnswer(-1)));
        assert_eq!(action(Key::Down, NONE, empty), Some(Action::MoveAnswer(1)));
        let filled = Context {
            focused_filled: true,
            input_has_text: true,
            ..empty
        };
        assert_eq!(action(Key::Enter, NONE, filled), Some(Action::Confirm));
    }

    #[test]
    fn egui_keys_map_to_questionnaire_keys() {
        assert_eq!(from_egui(egui::Key::ArrowUp), Some(Key::Up));
        assert_eq!(from_egui(egui::Key::Enter), Some(Key::Enter));
        assert_eq!(from_egui(egui::Key::B), Some(Key::Char('B')));
        assert_eq!(from_egui(egui::Key::Num3), Some(Key::Char('3')));
        assert_eq!(from_egui(egui::Key::Escape), None);
        assert_eq!(from_egui(egui::Key::Space), None);
    }
}
