use eframe::egui;
use fastframe_ui::{
    Alert, Button, GroupBox, Questionnaire, QuestionnaireChoice, QuestionnaireEvent,
    QuestionnaireInput, QuestionnaireItem, QuestionnaireShortcuts, QuestionnaireState,
    QuestionnaireSubmission, Size,
};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Questionnaire",
    slug: "questionnaire",
    description: "Asks one question at a time: single and multiple choice, free text, skip, review and submit.",
    show,
};

pub(crate) struct State {
    flow: QuestionnaireState,
    flow_outcome: Option<String>,
    review: QuestionnaireState,
    review_outcome: Option<String>,
    validation: QuestionnaireState,
    shortcuts: QuestionnaireState,
    control: QuestionnaireState,
    card: QuestionnaireState,
    small: QuestionnaireState,
}

fn main_items() -> Vec<QuestionnaireItem> {
    vec![
        QuestionnaireItem::new("direction", "What should we prototype next?")
            .required(true)
            .description("Choose one direction or write your own.")
            .choice(
                QuestionnaireChoice::new("delegation", "Delegation")
                    .description("Show how work moves to a specialist.")
                    .selected(true),
            )
            .choice(
                QuestionnaireChoice::new("questions", "Question prompts")
                    .description("Show choices while the interface waits."),
            )
            .choice(QuestionnaireChoice::new("both", "Both together"))
            .input(
                QuestionnaireInput::new("Another direction").placeholder("Type another direction…"),
            ),
        QuestionnaireItem::new("tools", "Which tools do you use?")
            .multiple(true)
            .description("Choose any that belong in the prototype.")
            .choice(QuestionnaireChoice::new("editor", "Editor"))
            .choice(QuestionnaireChoice::new("terminal", "Terminal"))
            .choice(QuestionnaireChoice::new("browser", "Browser").disabled(true))
            .input(
                QuestionnaireInput::new("Another tool")
                    .placeholder("Add another tool…")
                    .value("Terminal"),
            ),
        QuestionnaireItem::new("tone", "What tone should the interface use?")
            .description("This optional question can be intentionally skipped.")
            .choice(QuestionnaireChoice::new("direct", "Direct"))
            .choice(QuestionnaireChoice::new("warm", "Warm")),
        QuestionnaireItem::new("advanced", "Advanced preferences")
            .disabled(true)
            .choice(QuestionnaireChoice::new(
                "enabled",
                "Enable advanced options",
            )),
    ]
}

fn two_step(first: &str, second: &str) -> Vec<QuestionnaireItem> {
    vec![
        QuestionnaireItem::new(first, "Who can see this workspace?")
            .required(true)
            .choice(QuestionnaireChoice::new("team", "Only my team"))
            .choice(QuestionnaireChoice::new(
                "everyone",
                "Everyone in the company",
            )),
        QuestionnaireItem::new(second, "Send me updates by email?")
            .choice(QuestionnaireChoice::new("yes", "Yes"))
            .choice(QuestionnaireChoice::new("no", "No")),
    ]
}

impl Default for State {
    fn default() -> Self {
        let valid = "the story's questions are valid";
        Self {
            flow: QuestionnaireState::new(main_items()).expect(valid),
            flow_outcome: None,
            review: QuestionnaireState::new(main_items())
                .expect(valid)
                .with_review(true),
            review_outcome: None,
            validation: QuestionnaireState::new(vec![
                QuestionnaireItem::new("handle", "Choose a public handle")
                    .required(true)
                    .description("The validator rejects short handles.")
                    .input(
                        QuestionnaireInput::new("Public handle")
                            .placeholder("At least three characters"),
                    )
                    .validator(|validation| {
                        if validation
                            .answer
                            .text()
                            .is_some_and(|text| text.trim().len() >= 3)
                        {
                            Ok(())
                        } else {
                            Err("Use at least three characters.".into())
                        }
                    }),
                QuestionnaireItem::new("summary", "How should we summarise it?")
                    .choice(QuestionnaireChoice::new("short", "Short"))
                    .choice(QuestionnaireChoice::new("detailed", "Detailed")),
            ])
            .expect(valid),
            shortcuts: QuestionnaireState::new(vec![
                QuestionnaireItem::new("shortcut", "Choose an answer or type your own")
                    .description("Press A, B or C, or use Up and Down to reach the field.")
                    .choice(QuestionnaireChoice::new("first", "First choice"))
                    .choice(QuestionnaireChoice::new("second", "Second choice"))
                    .choice(QuestionnaireChoice::new("third", "Third choice"))
                    .input(
                        QuestionnaireInput::new("Custom answer")
                            .placeholder("Type without triggering A, B or C…"),
                    ),
                QuestionnaireItem::new("keyboard_review", "Confirm the keyboard result")
                    .choice(QuestionnaireChoice::new("keep", "Keep it"))
                    .choice(QuestionnaireChoice::new("change", "Change it")),
            ])
            .expect(valid)
            .with_shortcuts(QuestionnaireShortcuts::Letters),
            control: QuestionnaireState::new(vec![
                QuestionnaireItem::new("runtime", "Where should it run?")
                    .description("Selecting Cloud enables the Environment question.")
                    .required(true)
                    .choice(QuestionnaireChoice::new("local", "Local"))
                    .choice(QuestionnaireChoice::new("cloud", "Cloud")),
                QuestionnaireItem::new("delivery", "How should it ship?")
                    .choice(QuestionnaireChoice::new("guided", "Guided"))
                    .choice(QuestionnaireChoice::new("automatic", "Automatic")),
                QuestionnaireItem::new("environment", "Which environment?")
                    .disabled(true)
                    .choice(QuestionnaireChoice::new("staging", "Staging"))
                    .choice(QuestionnaireChoice::new("production", "Production")),
            ])
            .expect(valid),
            card: QuestionnaireState::new(two_step("card_scope", "card_updates")).expect(valid),
            small: QuestionnaireState::new(two_step("small_scope", "small_updates"))
                .expect(valid)
                .with_shortcuts(QuestionnaireShortcuts::Numbers),
        }
    }
}

fn describe(submission: &QuestionnaireSubmission) -> String {
    submission
        .items
        .iter()
        .map(|item| {
            let mut parts: Vec<String> = item.answer.choices().to_vec();
            parts.extend(item.answer.text().map(str::to_owned));
            let answer = if parts.is_empty() {
                format!("{:?}", item.status).to_lowercase()
            } else {
                parts.join(", ")
            };
            format!("{}: {answer}", item.name)
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// Keeps a story's examples readable at the gallery's width.
fn column(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.set_width(ui.available_width().min(520.0));
        add(ui);
    });
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.questionnaire;

    section(ui, "Complete flow", |ui| {
        column(ui, |ui| {
            // docs:begin flow
            let response = Questionnaire::new(&mut state.flow).show(ui);
            if let Some(submission) = response.submitted() {
                state.flow_outcome = Some(describe(submission));
            }
            if let Some(outcome) = &state.flow_outcome {
                Alert::success(outcome.as_str()).title("Submitted").show(ui);
                if ui.add(Button::new("Start again").small()).clicked() {
                    state.flow.reset();
                    state.flow_outcome = None;
                }
            }
            // docs:end
        });
    });

    section(ui, "Review before submitting", |ui| {
        column(ui, |ui| {
            // docs:begin review
            // `QuestionnaireState::with_review(true)` adds the review step.
            let response = Questionnaire::new(&mut state.review)
                .progress_bar(true)
                .show(ui);
            if let Some(submission) = response.submitted() {
                state.review_outcome = Some(describe(submission));
            }
            if let Some(outcome) = &state.review_outcome {
                Alert::success(outcome.as_str()).title("Submitted").show(ui);
            }
            // docs:end
        });
    });

    section(ui, "Validation and external errors", |ui| {
        column(ui, |ui| {
            // docs:begin validation
            Questionnaire::new(&mut state.validation).show(ui);
            ui.horizontal(|ui| {
                if ui.add(Button::new("Handle is taken").small()).clicked() {
                    let _ = state
                        .validation
                        .set_external_error("handle", "That handle is taken.");
                }
                if ui.add(Button::ghost("Clear").small()).clicked() {
                    let _ = state.validation.clear_external_error("handle");
                }
            });
            // docs:end
        });
    });

    section(ui, "Shortcuts and keyboard", |ui| {
        column(ui, |ui| {
            // docs:begin shortcuts
            // `with_shortcuts(QuestionnaireShortcuts::Letters)` on the state.
            Questionnaire::new(&mut state.shortcuts).show(ui);
            let answer = state.shortcuts.answer("shortcut").unwrap_or_default();
            ui.label(format!(
                "Answer: {:?}, text: {:?}",
                answer.choices(),
                answer.text().unwrap_or("")
            ));
            // docs:end
        });
    });

    section(ui, "Conditional questions and custom actions", |ui| {
        column(ui, |ui| {
            // docs:begin control
            let response = Questionnaire::new(&mut state.control)
                .without_actions()
                .show(ui);
            for event in &response.events {
                if let QuestionnaireEvent::AnswerChanged { item, answer, .. } = event
                    && item == "runtime"
                {
                    let cloud = answer.choices().iter().any(|value| value == "cloud");
                    let _ = state.control.set_item_disabled("environment", !cloud);
                }
            }
            let navigation = state.control.navigation();
            ui.horizontal(|ui| {
                if navigation.previous && ui.add(Button::new("Back")).clicked() {
                    state.control.go_previous();
                }
                if navigation.skip && ui.add(Button::new("Not now")).clicked() {
                    state.control.skip_current();
                }
                let label = if navigation.submit {
                    "Finish"
                } else {
                    "Continue"
                };
                if ui.add(Button::primary(label)).clicked() {
                    state.control.confirm_current();
                }
            });
            // docs:end
        });
    });

    section(ui, "In a card", |ui| {
        column(ui, |ui| {
            // docs:begin card
            GroupBox::new()
                .title("Workspace access")
                .outline()
                .show(ui, |ui| {
                    Questionnaire::new(&mut state.card).show(ui);
                });
            // docs:end
        });
    });

    section(ui, "Small, with number shortcuts", |ui| {
        column(ui, |ui| {
            // docs:begin small
            Questionnaire::new(&mut state.small)
                .size(Size::Small)
                .show(ui);
            // docs:end
        });
    });
}
