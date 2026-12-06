use super::state::{CHOICE_CONFIRM_DELAY, FocusTarget, Focused};
use super::*;

fn choices(item: QuestionnaireItem, values: &[&str]) -> QuestionnaireItem {
    values.iter().fold(item, |item, value| {
        item.choice(QuestionnaireChoice::new(*value, value.to_uppercase()))
    })
}

/// A required single choice, an optional multiple choice with a field, an
/// optional single choice, and a disabled question.
fn survey() -> QuestionnaireState {
    QuestionnaireState::new(vec![
        choices(
            QuestionnaireItem::new("direction", "What next?").required(true),
            &["delegation", "questions", "both"],
        )
        .input(QuestionnaireInput::new("Another direction")),
        choices(
            QuestionnaireItem::new("tools", "Which tools?").multiple(true),
            &["editor", "terminal"],
        )
        .choice(QuestionnaireChoice::new("browser", "Browser").disabled(true))
        .input(QuestionnaireInput::new("Another tool")),
        choices(
            QuestionnaireItem::new("tone", "Which tone?"),
            &["direct", "warm"],
        ),
        choices(
            QuestionnaireItem::new("advanced", "Advanced").disabled(true),
            &["on"],
        ),
    ])
    .expect("valid")
}

/// Settles a pending confirm.
fn settle(state: &mut QuestionnaireState) {
    let later = state.has_pending_confirm().unwrap_or(0.0) + 1.0;
    state.tick(later, false);
}

#[test]
fn the_schema_rejects_duplicates_and_extra_defaults() {
    let duplicate = QuestionnaireState::new(vec![
        QuestionnaireItem::new("a", "A"),
        QuestionnaireItem::new("a", "Again"),
    ]);
    assert_eq!(
        duplicate.err(),
        Some(QuestionnaireSchemaError::DuplicateItem("a".into()))
    );
    let choice =
        QuestionnaireState::new(vec![choices(QuestionnaireItem::new("a", "A"), &["x", "x"])]);
    assert!(matches!(
        choice.err(),
        Some(QuestionnaireSchemaError::DuplicateChoice { .. })
    ));
    let defaults = QuestionnaireState::new(vec![
        QuestionnaireItem::new("a", "A")
            .choice(QuestionnaireChoice::new("x", "X").selected(true))
            .choice(QuestionnaireChoice::new("y", "Y").selected(true)),
    ]);
    assert_eq!(
        defaults.err(),
        Some(QuestionnaireSchemaError::MultipleDefaults("a".into()))
    );
    let multiple = QuestionnaireState::new(vec![
        QuestionnaireItem::new("a", "A")
            .multiple(true)
            .choice(QuestionnaireChoice::new("x", "X").selected(true))
            .choice(QuestionnaireChoice::new("y", "Y").selected(true)),
    ])
    .expect("several defaults are fine with multiple");
    assert_eq!(multiple.answer("a").unwrap().choices(), ["x", "y"]);
}

#[test]
fn disabled_questions_leave_the_count() {
    let state = survey();
    assert_eq!(state.current_item(), Some("direction"));
    assert_eq!(state.progress(), (1, 3));
    assert_eq!(state.answers().len(), 3);
}

#[test]
fn defaults_and_initial_text_make_the_first_answer() {
    let state = QuestionnaireState::new(vec![
        QuestionnaireItem::new("a", "A")
            .choice(QuestionnaireChoice::new("x", "X").selected(true))
            .input(QuestionnaireInput::new("Other").value("typed")),
    ])
    .unwrap();
    // A single-choice question keeps one answer: the text wins.
    let answer = state.answer("a").unwrap();
    assert!(answer.choices().is_empty());
    assert_eq!(answer.text(), Some("typed"));
}

#[test]
fn a_required_question_will_not_advance_empty() {
    let mut state = survey();
    assert!(!state.go_next());
    assert_eq!(
        state.error("direction"),
        Some(&QuestionnaireError::Required)
    );
    assert_eq!(state.current_item(), Some("direction"));
    assert!(!state.navigation().skip);
    assert!(!state.skip_current());
}

#[test]
fn an_optional_empty_question_asks_to_choose_or_skip() {
    let mut state = survey();
    state.set_current_item("tone").unwrap();
    assert!(!state.go_next());
    assert_eq!(state.error("tone"), Some(&QuestionnaireError::Unanswered));
}

#[test]
fn the_error_clears_once_answered() {
    let mut state = survey();
    state.go_next();
    assert!(state.error("direction").is_some());
    state.choose("direction", "both").unwrap();
    assert!(state.error("direction").is_none());
}

#[test]
fn a_new_single_answer_confirms_after_a_pause() {
    let mut state = survey();
    state.tick(10.0, false);
    state.choose("direction", "questions").unwrap();
    assert_eq!(state.current_item(), Some("direction"));
    let remaining = state.has_pending_confirm().unwrap();
    assert!((remaining - CHOICE_CONFIRM_DELAY).abs() < 1e-9);
    state.tick(10.05, false);
    assert_eq!(state.current_item(), Some("direction"));
    state.tick(10.0 + CHOICE_CONFIRM_DELAY, false);
    assert_eq!(state.current_item(), Some("tools"));
    assert!(state.has_pending_confirm().is_none());
}

#[test]
fn reduced_motion_confirms_at_once() {
    let mut state = survey();
    state.tick(0.0, true);
    state.choose("direction", "both").unwrap();
    assert_eq!(state.current_item(), Some("tools"));
}

#[test]
fn choosing_the_selected_answer_again_confirms_at_once() {
    let mut state = survey();
    state.choose("direction", "both").unwrap();
    state.go_previous();
    state.set_current_item("direction").unwrap();
    state.choose("direction", "both").unwrap();
    assert_eq!(state.current_item(), Some("tools"));
}

#[test]
fn changing_the_question_drops_a_pending_confirm() {
    let mut state = survey();
    state.choose("direction", "both").unwrap();
    state.set_current_item("tone").unwrap();
    settle(&mut state);
    assert_eq!(state.current_item(), Some("tone"));
}

#[test]
fn multiple_choice_toggles_and_keeps_schema_order() {
    let mut state = survey();
    state.choose("tools", "terminal").unwrap();
    state.choose("tools", "editor").unwrap();
    assert_eq!(
        state.answer("tools").unwrap().choices(),
        ["editor", "terminal"]
    );
    state.choose("tools", "terminal").unwrap();
    assert_eq!(state.answer("tools").unwrap().choices(), ["editor"]);
    // A disabled choice cannot be chosen.
    state.choose("tools", "browser").unwrap();
    assert_eq!(state.answer("tools").unwrap().choices(), ["editor"]);
    assert!(state.choose("tools", "nope").is_err());
}

#[test]
fn text_replaces_a_single_choice_but_joins_multiple() {
    let mut state = survey();
    state.choose("direction", "both").unwrap();
    state.set_current_item("direction").unwrap();
    state.set_text("direction", "Something else").unwrap();
    let answer = state.answer("direction").unwrap();
    assert!(answer.choices().is_empty());
    assert_eq!(answer.text(), Some("Something else"));
    // Choosing again clears the text from the answer, not from the field.
    state.choose("direction", "questions").unwrap();
    assert_eq!(state.answer("direction").unwrap().text(), None);
    assert_eq!(state.text("direction"), Some("Something else"));

    state.choose("tools", "editor").unwrap();
    state.set_text("tools", "Vim").unwrap();
    let tools = state.answer("tools").unwrap();
    assert_eq!(tools.choices(), ["editor"]);
    assert_eq!(tools.text(), Some("Vim"));
    // Blank text is no answer.
    state.set_text("tools", "   ").unwrap();
    assert_eq!(state.answer("tools").unwrap().text(), None);
    assert!(state.set_text("tone", "x").is_err());
}

#[test]
fn skipping_clears_the_answer_and_moves_on() {
    let mut state = survey();
    state.set_current_item("tools").unwrap();
    state.choose("tools", "editor").unwrap();
    assert!(state.navigation().skip);
    assert!(state.skip_current());
    assert_eq!(state.status("tools"), Some(QuestionnaireStatus::Skipped));
    assert!(state.answer("tools").unwrap().is_empty());
    assert_eq!(state.current_item(), Some("tone"));
    // Answering a skipped question un-skips it.
    state.choose("tools", "editor").unwrap();
    assert_eq!(state.status("tools"), Some(QuestionnaireStatus::Answered));
}

#[test]
fn navigation_follows_the_step() {
    let mut state = survey();
    let first = state.navigation();
    assert!(!first.previous && first.next && !first.submit && !first.confirmable);
    state.tick(0.0, true);
    state.choose("direction", "both").unwrap();
    let second = state.navigation();
    assert!(second.previous && second.next && second.skip);
    state.set_current_item("tone").unwrap();
    let last = state.navigation();
    assert!(last.submit && !last.next && !last.review);
    assert_eq!(state.progress(), (3, 3));
}

#[test]
fn previous_goes_back_and_stops_at_the_first() {
    let mut state = survey();
    assert!(!state.go_previous());
    state.set_current_item("tone").unwrap();
    assert!(state.go_previous());
    assert_eq!(state.current_item(), Some("tools"));
}

#[test]
fn submit_finds_the_first_invalid_question() {
    let mut state = survey();
    state.set_current_item("tone").unwrap();
    state.choose("tone", "warm").unwrap();
    assert!(!state.submit());
    assert_eq!(state.current_item(), Some("direction"));
    assert!(state.error("direction").is_some());
}

#[test]
fn a_full_flow_submits_once_and_reports_events() {
    let mut state = survey();
    state.tick(0.0, true);
    state.choose("direction", "delegation").unwrap();
    state.choose("tools", "editor").unwrap();
    assert!(state.go_next());
    assert!(state.skip_current());
    assert!(state.is_complete());
    let events = state.take_events();
    let submission = events
        .iter()
        .find_map(|event| match event {
            QuestionnaireEvent::Submit(submission) => Some(submission),
            _ => None,
        })
        .expect("submitted");
    assert_eq!(submission.items.len(), 3);
    assert_eq!(
        submission.answer("direction").unwrap().choices(),
        ["delegation"]
    );
    assert_eq!(submission.items[2].status, QuestionnaireStatus::Skipped);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, QuestionnaireEvent::Completed(_)))
    );
    assert!(events.iter().any(|event| matches!(
        event,
        QuestionnaireEvent::CurrentItemChanged { current: Some(name), .. } if name == "tools"
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        QuestionnaireEvent::AnswerChanged { item, .. } if item == "tools"
    )));
    // Submitting again reports Submit but not Completed.
    assert!(state.submit());
    let again = state.take_events();
    assert_eq!(again.len(), 1);
    assert!(matches!(again[0], QuestionnaireEvent::Submit(_)));
}

#[test]
fn review_comes_between_the_last_question_and_submit() {
    let mut state = survey().with_review(true);
    state.tick(0.0, true);
    state.choose("direction", "both").unwrap();
    state.skip_current();
    state.choose("tone", "direct").unwrap();
    assert!(state.is_reviewing());
    assert!(!state.is_complete());
    let navigation = state.navigation();
    assert!(navigation.previous && navigation.submit && !navigation.next && !navigation.skip);
    assert!(
        state
            .take_events()
            .contains(&QuestionnaireEvent::ReviewStarted)
    );
    // Back returns to the last question.
    assert!(state.go_previous());
    assert!(!state.is_reviewing());
    assert_eq!(state.current_item(), Some("tone"));
    assert!(state.navigation().review);
    assert!(state.confirm_current());
    assert!(state.is_reviewing());
    // Edit jumps to a question and leaves the review.
    state.set_current_item("tools").unwrap();
    assert!(!state.is_reviewing());
    state.start_review();
    assert!(state.submit());
    assert!(state.is_complete());
}

#[test]
fn review_will_not_open_over_an_invalid_question() {
    let mut state = survey().with_review(true);
    state.set_current_item("tone").unwrap();
    state.choose("tone", "warm").unwrap();
    assert!(!state.start_review());
    assert!(!state.is_reviewing());
    assert_eq!(state.current_item(), Some("direction"));
}

#[test]
fn validators_see_the_answer_and_every_answer() {
    let mut state = QuestionnaireState::new(vec![
        QuestionnaireItem::new("handle", "Handle")
            .required(true)
            .input(QuestionnaireInput::new("Handle"))
            .validator(|validation| {
                assert_eq!(validation.item, "handle");
                assert_eq!(validation.answers.len(), 2);
                if validation.answer.text().is_some_and(|text| text.len() >= 3) {
                    Ok(())
                } else {
                    Err("Use at least three characters.".into())
                }
            }),
        QuestionnaireItem::new("other", "Other").choice(QuestionnaireChoice::new("x", "X")),
    ])
    .unwrap();
    state.set_text("handle", "ab").unwrap();
    assert!(!state.go_next());
    assert_eq!(
        state.error("handle"),
        Some(&QuestionnaireError::Message(
            "Use at least three characters.".into()
        ))
    );
    // Once checked, the error follows each edit.
    state.set_text("handle", "abc").unwrap();
    assert!(state.error("handle").is_none());
    assert!(state.go_next());
}

#[test]
fn external_errors_stay_until_cleared() {
    let mut state = survey();
    state.choose("direction", "both").unwrap();
    state.set_external_error("direction", "Taken").unwrap();
    assert_eq!(
        state.error("direction"),
        Some(&QuestionnaireError::Message("Taken".into()))
    );
    assert!(!state.go_next());
    state.clear_external_error("direction").unwrap();
    assert!(state.go_next());
    assert!(state.set_external_error("nope", "x").is_err());
}

#[test]
fn set_answer_checks_the_answer_fits() {
    let mut state = survey();
    let two = QuestionnaireAnswer::new().with_choices(["delegation", "both"]);
    assert!(matches!(
        state.set_answer("direction", two),
        Err(QuestionnaireSchemaError::AnswerDoesNotMatchItem(_))
    ));
    let text = QuestionnaireAnswer::new().with_text("x");
    assert!(state.set_answer("tone", text).is_err());
    let disabled = QuestionnaireAnswer::new().with_choices(["browser"]);
    assert!(state.set_answer("tools", disabled).is_err());
    let unknown = QuestionnaireAnswer::new().with_choices(["nope"]);
    assert!(matches!(
        state.set_answer("tools", unknown),
        Err(QuestionnaireSchemaError::UnknownChoice { .. })
    ));
    let ordered = QuestionnaireAnswer::new().with_choices(["terminal", "editor"]);
    state.set_answer("tools", ordered).unwrap();
    assert_eq!(
        state.answer("tools").unwrap().choices(),
        ["editor", "terminal"]
    );
    // The app's own change is not an event.
    assert!(state.take_events().is_empty());
}

#[test]
fn disabling_the_current_question_moves_to_a_neighbour() {
    let mut state = survey();
    state.set_current_item("tone").unwrap();
    state.set_item_disabled("tone", true).unwrap();
    assert_eq!(state.current_item(), Some("tools"));
    assert_eq!(state.total(), 2);
    state.set_item_disabled("advanced", false).unwrap();
    assert_eq!(state.total(), 3);
    assert_eq!(state.is_item_disabled("advanced"), Some(false));
}

#[test]
fn a_disabled_choice_drops_out_of_the_answer() {
    let mut state = survey();
    state.choose("tools", "editor").unwrap();
    state.set_choice_disabled("tools", "editor", true).unwrap();
    assert!(state.answer("tools").unwrap().is_empty());
    state.set_choice_disabled("tools", "editor", false).unwrap();
    assert_eq!(state.answer("tools").unwrap().choices(), ["editor"]);
}

#[test]
fn reset_restores_the_start() {
    let mut state = survey();
    state.tick(0.0, true);
    state.choose("direction", "both").unwrap();
    state.set_text("tools", "Vim").unwrap();
    state.reset();
    assert_eq!(state.current_item(), Some("direction"));
    assert!(state.answer("direction").unwrap().is_empty());
    assert_eq!(state.text("tools"), Some(""));
    assert!(!state.is_complete());
}

#[test]
fn shortcuts_skip_disabled_choices() {
    let state = survey().with_shortcuts(QuestionnaireShortcuts::Letters);
    assert_eq!(state.shortcut("tools", "editor").as_deref(), Some("A"));
    assert_eq!(state.shortcut("tools", "terminal").as_deref(), Some("B"));
    assert_eq!(state.shortcut("tools", "browser"), None);
    let numbers = survey().with_shortcuts(QuestionnaireShortcuts::Numbers);
    assert_eq!(numbers.shortcut("direction", "both").as_deref(), Some("3"));
    assert_eq!(survey().shortcut("direction", "both"), None);
}

#[test]
fn a_shortcut_chooses_its_answer_in_either_case() {
    let mut state = survey().with_shortcuts(QuestionnaireShortcuts::Letters);
    assert!(state.activate_shortcut('b'));
    assert_eq!(state.answer("direction").unwrap().choices(), ["questions"]);
    assert!(!state.activate_shortcut('z'));
    let mut numbers = survey().with_shortcuts(QuestionnaireShortcuts::Numbers);
    assert!(numbers.activate_shortcut('1'));
    assert!(!numbers.activate_shortcut('a'));
}

#[test]
fn arrows_step_through_answers_then_the_field() {
    let mut state = survey();
    // Between radios the selection moves with focus.
    assert!(state.move_answer(Focused::Choice(0), 1));
    assert_eq!(state.answer("direction").unwrap().choices(), ["questions"]);
    assert_eq!(state.take_focus_request(), Some(FocusTarget::Choice(0, 1)));
    // Past the last radio comes the field, which selects nothing.
    assert!(state.move_answer(Focused::Choice(2), 1));
    assert_eq!(state.take_focus_request(), Some(FocusTarget::Input(0)));
    // And past the field, the first answer again.
    assert!(state.move_answer(Focused::Input, 1));
    assert_eq!(state.take_focus_request(), Some(FocusTarget::Choice(0, 0)));
}

#[test]
fn from_outside_the_answers_arrows_go_to_the_filled_one() {
    let mut state = survey();
    state.choose("direction", "both").unwrap();
    state.take_focus_request();
    assert!(state.move_answer(Focused::Item, 1));
    assert_eq!(state.take_focus_request(), Some(FocusTarget::Choice(0, 2)));
    let mut empty = survey();
    assert!(empty.move_answer(Focused::Item, -1));
    assert_eq!(empty.take_focus_request(), Some(FocusTarget::Input(0)));
}

#[test]
fn checkbox_arrows_move_focus_without_choosing() {
    let mut state = survey();
    state.set_current_item("tools").unwrap();
    assert!(state.move_answer(Focused::Choice(0), 1));
    // The disabled browser choice is passed over, to the field.
    assert!(state.answer("tools").unwrap().is_empty());
    assert!(state.move_answer(Focused::Choice(1), 1));
    assert_eq!(state.take_focus_request(), Some(FocusTarget::Input(1)));
    assert!(!state.move_radio(Some(0), 1));
}

#[test]
fn radio_moves_wrap_round() {
    let mut state = survey();
    assert!(state.move_radio(None, -1));
    assert_eq!(state.answer("direction").unwrap().choices(), ["both"]);
    assert!(state.move_radio(Some(2), 1));
    assert_eq!(state.answer("direction").unwrap().choices(), ["delegation"]);
    // Moving a radio does not confirm.
    settle(&mut state);
    assert_eq!(state.current_item(), Some("direction"));
}

#[test]
fn an_invalid_question_focuses_what_to_fix() {
    let mut state = survey();
    state.go_next();
    assert_eq!(state.take_focus_request(), Some(FocusTarget::Choice(0, 0)));
}

#[test]
fn the_summary_names_choices_and_text() {
    let labels = QuestionnaireLabels::default();
    let mut state = survey();
    state.choose("tools", "terminal").unwrap();
    state.choose("tools", "editor").unwrap();
    state.set_text("tools", " Vim ").unwrap();
    assert_eq!(answer_summary(&state, 1, &labels), "EDITOR, TERMINAL, Vim");
    assert_eq!(answer_summary(&state, 0, &labels), "No answer");
    state.set_current_item("tone").unwrap();
    state.skip_current();
    assert_eq!(answer_summary(&state, 2, &labels), "Skipped");
}

#[test]
fn labels_fill_in_the_progress() {
    let labels = QuestionnaireLabels::default();
    assert_eq!(labels.progress_text(2, 5), "Question 2 of 5");
    assert_eq!(
        labels.error_text(&QuestionnaireError::Required),
        "Choose an answer to continue."
    );
}

#[test]
fn a_selected_choice_is_muted_with_a_primary_border() {
    let theme = Tokens::light();
    let selected = choice_look(&theme, true, false, false, false);
    assert_eq!(selected.background, theme.muted);
    assert_eq!(selected.border, with_opacity(theme.primary.background, 0.4));
    assert_eq!(selected.indicator_fill, theme.primary.background);
    let idle = choice_look(&theme, false, false, false, false);
    assert_eq!(idle.background, Color32::TRANSPARENT);
    assert_eq!(idle.border, theme.input);
    let invalid = choice_look(&theme, true, false, false, true);
    assert_eq!(invalid.border, theme.danger.background);
    let hovered = choice_look(&theme, false, true, false, false);
    assert_eq!(hovered.background, with_opacity(theme.muted, 0.5));
    let dark = choice_look(&Tokens::dark(), false, false, false, false);
    assert_eq!(dark.background, with_opacity(Tokens::dark().input, 0.2));
    let disabled = choice_look(&theme, false, true, true, false);
    assert_eq!(disabled.label, with_opacity(theme.foreground, 0.5));
    assert_eq!(disabled.background, Color32::TRANSPARENT);
}

#[test]
fn metrics_grow_with_size() {
    let theme = Tokens::light();
    let medium = metrics(Size::Medium, &theme);
    assert_eq!(medium.choice_min_height, 44.0);
    assert_eq!(medium.choice_padding, vec2(12.0, 10.0));
    assert_eq!(medium.answer_text, (16.0, 24.0));
    assert_eq!(medium.choice_radius, theme.shape.radius_lg);
    let heights: Vec<f32> = [Size::XSmall, Size::Small, Size::Medium, Size::Large]
        .into_iter()
        .map(|size| metrics(size, &theme).choice_min_height)
        .collect();
    assert!(heights.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn a_choice_card_is_at_least_its_minimum_height() {
    let mut state = survey();
    let mut rects = Vec::new();
    crate::test_ui(|ui| {
        ui.set_width(400.0);
        let ids = Ids(Id::unique("q"));
        let theme = Tokens::light();
        let metrics = metrics(Size::Medium, &theme);
        rects.push(show_choice(ui, &state, 0, 0, ids, &metrics, &theme).rect);
    });
    assert_eq!(rects[0].height(), 44.0);
    assert_eq!(rects[0].width(), 400.0);
    // And the whole questionnaire draws without the state complaining.
    crate::test_ui(|ui| {
        let response = Questionnaire::new(&mut state).show(ui);
        assert!(response.events.is_empty());
        assert!(response.submitted().is_none());
    });
}

#[test]
fn the_review_draws_every_question() {
    let mut state = survey().with_review(true);
    state.tick(0.0, true);
    state.choose("direction", "both").unwrap();
    state.skip_current();
    state.skip_current();
    assert!(state.is_reviewing());
    let mut height = 0.0;
    crate::test_ui(|ui| {
        height = Questionnaire::new(&mut state)
            .show(ui)
            .response
            .rect
            .height();
    });
    assert!(height > 150.0, "review height {height}");
}
