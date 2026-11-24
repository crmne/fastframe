//! The questionnaire's behaviour, free of drawing: answers, validation,
//! navigation, review and shortcuts, as gpui-kit's
//! `gpui_base::questionnaire::QuestionnaireState`.

use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

/// How long a newly chosen single answer stays on screen, selected, before
/// the question confirms, in seconds (gpui-kit's 150 ms).
pub(crate) const CHOICE_CONFIRM_DELAY: f64 = 0.15;

/// Checks one question's answer, returning the sentence to show when it is
/// not acceptable.
pub type QuestionnaireValidator =
    Arc<dyn Fn(&QuestionnaireValidation<'_>) -> Result<(), String> + Send + Sync>;

/// One answer a question offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionnaireChoice {
    value: String,
    label: String,
    description: Option<String>,
    disabled: bool,
    default_selected: bool,
}

impl QuestionnaireChoice {
    /// A choice that answers with `value` and reads `label`.
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
            disabled: false,
            default_selected: false,
        }
    }

    /// Secondary text under the label.
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Greys the choice out so it cannot be chosen.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Starts the questionnaire with this choice selected.
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.default_selected = selected;
        self
    }

    /// The value the answer records.
    pub fn value(&self) -> &str {
        &self.value
    }

    /// The text shown and announced.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The secondary text, if any.
    pub fn description_text(&self) -> Option<&str> {
        self.description.as_deref()
    }
}

/// A free-text answer a question accepts beside (or instead of) its choices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionnaireInput {
    label: String,
    placeholder: Option<String>,
    value: String,
    disabled: bool,
}

impl QuestionnaireInput {
    /// A text field announced as `label`.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            placeholder: None,
            value: String::new(),
            disabled: false,
        }
    }

    /// Grey text shown while the field is empty.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// The text the field starts with.
    #[must_use]
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    /// Greys the field out.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The field's accessible name.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The placeholder, if any.
    pub fn placeholder_text(&self) -> Option<&str> {
        self.placeholder.as_deref()
    }
}

/// One question: a title, choices, an optional free-text field and the
/// rules its answer must follow.
#[derive(Clone)]
pub struct QuestionnaireItem {
    name: String,
    label: String,
    description: Option<String>,
    required: bool,
    multiple: bool,
    disabled: bool,
    choices: Vec<QuestionnaireChoice>,
    input: Option<QuestionnaireInput>,
    validator: Option<QuestionnaireValidator>,
}

impl fmt::Debug for QuestionnaireItem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("QuestionnaireItem")
            .field("name", &self.name)
            .field("label", &self.label)
            .field("description", &self.description)
            .field("required", &self.required)
            .field("multiple", &self.multiple)
            .field("disabled", &self.disabled)
            .field("choices", &self.choices)
            .field("input", &self.input)
            .field("validator", &self.validator.as_ref().map(|_| "<validator>"))
            .finish()
    }
}

impl QuestionnaireItem {
    /// A question named `name` (the key its answer is recorded under), with
    /// `label` as its title.
    pub fn new(name: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            label: label.into(),
            description: None,
            required: false,
            multiple: false,
            disabled: false,
            choices: Vec::new(),
            input: None,
            validator: None,
        }
    }

    /// Secondary text under the title.
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Requires an answer: the question cannot be skipped.
    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Allows several choices (checkboxes) instead of one (radio buttons).
    #[must_use]
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Leaves the question out of the flow until enabled.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Adds a choice.
    #[must_use]
    pub fn choice(mut self, choice: QuestionnaireChoice) -> Self {
        self.choices.push(choice);
        self
    }

    /// Replaces the choices.
    #[must_use]
    pub fn choices(mut self, choices: impl IntoIterator<Item = QuestionnaireChoice>) -> Self {
        self.choices = choices.into_iter().collect();
        self
    }

    /// Accepts a free-text answer too.
    #[must_use]
    pub fn input(mut self, input: QuestionnaireInput) -> Self {
        self.input = Some(input);
        self
    }

    /// Checks the answer before the questionnaire moves on.
    #[must_use]
    pub fn validator(
        mut self,
        validator: impl Fn(&QuestionnaireValidation<'_>) -> Result<(), String> + Send + Sync + 'static,
    ) -> Self {
        self.validator = Some(Arc::new(validator));
        self
    }

    /// The key the answer is recorded under.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The title.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The secondary text, if any.
    pub fn description_text(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// Whether an answer is required.
    pub fn is_required(&self) -> bool {
        self.required
    }

    /// Whether several choices may be chosen.
    pub fn is_multiple(&self) -> bool {
        self.multiple
    }

    /// The choices, in order.
    pub fn choice_list(&self) -> &[QuestionnaireChoice] {
        &self.choices
    }

    /// The free-text field, if any.
    pub fn input_field(&self) -> Option<&QuestionnaireInput> {
        self.input.as_ref()
    }
}

/// What a question was answered with: the chosen values, in the
/// question's order, and any free text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuestionnaireAnswer {
    choices: Vec<String>,
    text: Option<String>,
}

impl QuestionnaireAnswer {
    /// No answer.
    pub fn new() -> Self {
        Self::default()
    }

    /// These choices, each once.
    #[must_use]
    pub fn with_choices(mut self, choices: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.choices.clear();
        for choice in choices.into_iter().map(Into::into) {
            if !self.choices.contains(&choice) {
                self.choices.push(choice);
            }
        }
        self
    }

    /// This free text; blank text counts as none.
    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        self.text = (!text.trim().is_empty()).then_some(text);
        self
    }

    /// The chosen values.
    pub fn choices(&self) -> &[String] {
        &self.choices
    }

    /// The free text, if any.
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// Whether nothing was chosen or written.
    pub fn is_empty(&self) -> bool {
        self.choices.is_empty() && self.text.is_none()
    }
}

/// Where a question stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QuestionnaireStatus {
    /// Not answered yet.
    #[default]
    Unanswered,
    /// Answered.
    Answered,
    /// Skipped on purpose.
    Skipped,
}

/// Which keys choose an answer directly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestionnaireShortcuts {
    /// A, B, C and so on.
    Letters,
    /// 1 to 9.
    Numbers,
}

/// Which navigation actions the current step offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuestionnaireNavigation {
    /// Back to the previous question (or from the review to the last one).
    pub previous: bool,
    /// On to the next question.
    pub next: bool,
    /// Skip an optional question.
    pub skip: bool,
    /// Submit the answers.
    pub submit: bool,
    /// Go to the review step, on the last question when review is on.
    pub review: bool,
    /// Whether the current question has an answer (or was skipped), so the
    /// primary action can go ahead.
    pub confirmable: bool,
}

/// What a validator sees.
#[derive(Clone, Copy, Debug)]
pub struct QuestionnaireValidation<'a> {
    /// The question's name.
    pub item: &'a str,
    /// Its answer.
    pub answer: &'a QuestionnaireAnswer,
    /// Every enabled question's answer, in order.
    pub answers: &'a [(String, QuestionnaireAnswer)],
}

/// Why a question's answer is not accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum QuestionnaireError {
    /// A required question has no answer.
    Required,
    /// An optional question has no answer and was not skipped.
    Unanswered,
    /// A validator or the app wrote this.
    Message(String),
}

/// A question list, answer or name that does not fit the questions.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum QuestionnaireSchemaError {
    /// Two questions share a name.
    DuplicateItem(String),
    /// Two choices of one question share a value.
    DuplicateChoice {
        /// The question.
        item: String,
        /// The repeated value.
        choice: String,
    },
    /// A single-choice question starts with several choices selected.
    MultipleDefaults(String),
    /// No question has this name.
    UnknownItem(String),
    /// The question has no choice with this value.
    UnknownChoice {
        /// The question.
        item: String,
        /// The value.
        choice: String,
    },
    /// The answer has more than one part for a single-choice question, free
    /// text for a question without a field, or a disabled choice.
    AnswerDoesNotMatchItem(String),
}

impl fmt::Display for QuestionnaireSchemaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateItem(item) => write!(formatter, "duplicate questionnaire item `{item}`"),
            Self::DuplicateChoice { item, choice } => {
                write!(formatter, "duplicate choice `{choice}` in item `{item}`")
            }
            Self::MultipleDefaults(item) => write!(
                formatter,
                "single-choice item `{item}` has more than one default answer"
            ),
            Self::UnknownItem(item) => write!(formatter, "unknown questionnaire item `{item}`"),
            Self::UnknownChoice { item, choice } => {
                write!(formatter, "unknown choice `{choice}` in item `{item}`")
            }
            Self::AnswerDoesNotMatchItem(item) => {
                write!(formatter, "answer does not match item `{item}`")
            }
        }
    }
}

impl std::error::Error for QuestionnaireSchemaError {}

/// One question in a submission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionnaireSubmissionItem {
    /// The question's name.
    pub name: String,
    /// Answered or skipped.
    pub status: QuestionnaireStatus,
    /// The answer (empty when skipped).
    pub answer: QuestionnaireAnswer,
}

/// Every enabled question's final answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuestionnaireSubmission {
    /// The questions, in order.
    pub items: Vec<QuestionnaireSubmissionItem>,
}

impl QuestionnaireSubmission {
    /// The answer to the question named `name`.
    pub fn answer(&self, name: &str) -> Option<&QuestionnaireAnswer> {
        self.items
            .iter()
            .find_map(|item| (item.name == name).then_some(&item.answer))
    }
}

/// Something that happened, for the app to react to.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum QuestionnaireEvent {
    /// The current question changed.
    CurrentItemChanged {
        /// The question before.
        previous: Option<String>,
        /// The question now.
        current: Option<String>,
    },
    /// A question's answer or status changed through the questionnaire.
    AnswerChanged {
        /// The question.
        item: String,
        /// Its answer now.
        answer: QuestionnaireAnswer,
        /// Its status now.
        status: QuestionnaireStatus,
    },
    /// Every answer validated and the review step opened.
    ReviewStarted,
    /// The answers were submitted for the first time since they last changed.
    Completed(QuestionnaireSubmission),
    /// The answers were submitted.
    Submit(QuestionnaireSubmission),
}

/// What should hold keyboard focus once the questionnaire draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FocusTarget {
    /// The question: its first filled answer, else its first answer.
    Item(usize),
    /// A choice of a question.
    Choice(usize, usize),
    /// A question's text field.
    Input(usize),
}

/// What has focus inside the current question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Focused {
    /// Nothing inside the question's answers.
    Item,
    /// This choice.
    Choice(usize),
    /// The text field.
    Input,
}

#[derive(Clone, Debug)]
struct Runtime {
    disabled: bool,
    choice_disabled: Vec<bool>,
    input_disabled: bool,
    answer: QuestionnaireAnswer,
    initial_answer: QuestionnaireAnswer,
    text: String,
    initial_text: String,
    skipped: bool,
    attempted: bool,
    internal_error: Option<QuestionnaireError>,
    external_error: Option<QuestionnaireError>,
}

/// The questionnaire's answers, validation and navigation. The app owns it
/// and hands it to [`crate::Questionnaire`] each frame.
///
/// ```
/// use fastframe_ui::{QuestionnaireChoice, QuestionnaireItem, QuestionnaireState};
///
/// let state = QuestionnaireState::new(vec![
///     QuestionnaireItem::new("tone", "Which tone?")
///         .required(true)
///         .choice(QuestionnaireChoice::new("direct", "Direct"))
///         .choice(QuestionnaireChoice::new("warm", "Warm")),
/// ])
/// .expect("the questions are valid");
/// assert_eq!(state.current_item(), Some("tone"));
/// ```
#[derive(Clone, Debug)]
pub struct QuestionnaireState {
    items: Vec<QuestionnaireItem>,
    runtime: Vec<Runtime>,
    current: Option<usize>,
    initial_current: Option<usize>,
    shortcuts: Option<QuestionnaireShortcuts>,
    review: bool,
    reviewing: bool,
    complete: bool,
    pending_confirm: Option<(usize, f64)>,
    now: f64,
    still: bool,
    events: Vec<QuestionnaireEvent>,
    focus_request: Option<FocusTarget>,
}

impl QuestionnaireState {
    /// A questionnaire over `items`, starting at the first enabled one.
    ///
    /// # Errors
    ///
    /// A [`QuestionnaireSchemaError`] when two questions share a name, two
    /// choices of one question share a value, or a single-choice question
    /// starts with more than one choice selected.
    pub fn new(items: Vec<QuestionnaireItem>) -> Result<Self, QuestionnaireSchemaError> {
        validate_schema(&items)?;
        let runtime: Vec<Runtime> = items
            .iter()
            .map(|item| {
                let mut answer = QuestionnaireAnswer::new().with_choices(
                    item.choices
                        .iter()
                        .filter(|choice| choice.default_selected && !choice.disabled)
                        .map(|choice| choice.value.clone()),
                );
                let text = item
                    .input
                    .as_ref()
                    .map(|input| input.value.clone())
                    .unwrap_or_default();
                let input_disabled = item.input.as_ref().is_none_or(|input| input.disabled);
                if !text.trim().is_empty() && !input_disabled {
                    if !item.multiple {
                        answer = QuestionnaireAnswer::new();
                    }
                    answer.text = Some(text.clone());
                }
                Runtime {
                    disabled: item.disabled,
                    choice_disabled: item.choices.iter().map(|choice| choice.disabled).collect(),
                    input_disabled,
                    initial_answer: answer.clone(),
                    answer,
                    initial_text: text.clone(),
                    text,
                    skipped: false,
                    attempted: false,
                    internal_error: None,
                    external_error: None,
                }
            })
            .collect();
        let current = runtime.iter().position(|item| !item.disabled);
        Ok(Self {
            items,
            runtime,
            current,
            initial_current: current,
            shortcuts: None,
            review: false,
            reviewing: false,
            complete: false,
            pending_confirm: None,
            now: 0.0,
            still: false,
            events: Vec::new(),
            focus_request: None,
        })
    }

    /// Starts at the question named `name` instead.
    ///
    /// # Errors
    ///
    /// [`QuestionnaireSchemaError::UnknownItem`] when no question has that name.
    pub fn with_current_item(mut self, name: &str) -> Result<Self, QuestionnaireSchemaError> {
        let ix = self.item_ix(name)?;
        if !self.runtime[ix].disabled {
            self.current = Some(ix);
            self.initial_current = Some(ix);
        }
        Ok(self)
    }

    /// Lets letter or number keys choose answers.
    #[must_use]
    pub fn with_shortcuts(mut self, shortcuts: QuestionnaireShortcuts) -> Self {
        self.shortcuts = Some(shortcuts);
        self
    }

    /// Shows a review of every answer after the last question, before
    /// submitting.
    #[must_use]
    pub fn with_review(mut self, review: bool) -> Self {
        self.review = review;
        self
    }

    /// Every question, in order.
    pub fn items(&self) -> &[QuestionnaireItem] {
        &self.items
    }

    /// The question named `name`.
    pub fn item(&self, name: &str) -> Option<&QuestionnaireItem> {
        self.items.iter().find(|item| item.name == name)
    }

    /// The current question's name.
    pub fn current_item(&self) -> Option<&str> {
        self.current.map(|ix| self.items[ix].name.as_str())
    }

    /// Whether the review step is showing.
    pub fn is_reviewing(&self) -> bool {
        self.reviewing
    }

    /// Whether the answers were submitted and have not changed since.
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    /// The current question's place among the enabled ones, counting from
    /// one, and how many are enabled.
    pub fn progress(&self) -> (usize, usize) {
        (self.current_position().map_or(0, |ix| ix + 1), self.total())
    }

    /// How many questions are enabled.
    pub fn total(&self) -> usize {
        self.enabled().count()
    }

    /// The answer to the question named `name`.
    pub fn answer(&self, name: &str) -> Option<QuestionnaireAnswer> {
        self.item_ix_opt(name).map(|ix| self.effective_answer(ix))
    }

    /// Every enabled question's answer, in order.
    pub fn answers(&self) -> Vec<(String, QuestionnaireAnswer)> {
        self.enabled()
            .map(|ix| (self.items[ix].name.clone(), self.effective_answer(ix)))
            .collect()
    }

    /// Where the question named `name` stands.
    pub fn status(&self, name: &str) -> Option<QuestionnaireStatus> {
        self.item_ix_opt(name).map(|ix| self.status_at(ix))
    }

    /// Why the question named `name` is not accepted, once it has been
    /// checked (or the app set an error).
    pub fn error(&self, name: &str) -> Option<&QuestionnaireError> {
        self.item_ix_opt(name).and_then(|ix| self.error_at(ix))
    }

    /// The text in the question's field, typed or not yet accepted.
    pub fn text(&self, name: &str) -> Option<&str> {
        let ix = self.item_ix_opt(name)?;
        self.items[ix].input.as_ref()?;
        Some(&self.runtime[ix].text)
    }

    /// Whether the question named `name` is disabled.
    pub fn is_item_disabled(&self, name: &str) -> Option<bool> {
        self.item_ix_opt(name).map(|ix| self.runtime[ix].disabled)
    }

    /// The actions the current step offers.
    pub fn navigation(&self) -> QuestionnaireNavigation {
        if self.reviewing {
            return QuestionnaireNavigation {
                previous: true,
                submit: true,
                confirmable: true,
                ..Default::default()
            };
        }
        let (Some(position), Some(ix)) = (self.current_position(), self.current) else {
            return QuestionnaireNavigation::default();
        };
        let last = position + 1 == self.total();
        QuestionnaireNavigation {
            previous: position > 0,
            next: !last,
            skip: !self.items[ix].required,
            submit: last && !self.review,
            review: last && self.review,
            confirmable: self.status_at(ix) != QuestionnaireStatus::Unanswered,
        }
    }

    /// The shortcut key that chooses `value` in `item`, while shortcuts
    /// are on and the choice is enabled.
    pub fn shortcut(&self, item: &str, value: &str) -> Option<String> {
        let ix = self.item_ix_opt(item)?;
        let choice = self.choice_ix_opt(ix, value)?;
        self.shortcut_at(ix, choice)
    }

    /// Makes the question named `name` current, leaving the review.
    ///
    /// # Errors
    ///
    /// [`QuestionnaireSchemaError::UnknownItem`] when no question has that name.
    pub fn set_current_item(&mut self, name: &str) -> Result<(), QuestionnaireSchemaError> {
        let ix = self.item_ix(name)?;
        if !self.runtime[ix].disabled {
            self.pending_confirm = None;
            self.reviewing = false;
            self.change_current(Some(ix), false);
            self.focus_request = Some(FocusTarget::Item(ix));
        }
        Ok(())
    }

    /// Replaces a question's answer, as the app sees fit. Emits no event.
    ///
    /// # Errors
    ///
    /// When the question or a choice is unknown, or the answer does not fit
    /// the question (see [`QuestionnaireSchemaError::AnswerDoesNotMatchItem`]).
    pub fn set_answer(
        &mut self,
        item: &str,
        mut answer: QuestionnaireAnswer,
    ) -> Result<(), QuestionnaireSchemaError> {
        let ix = self.item_ix(item)?;
        let before = (self.effective_answer(ix), self.status_at(ix));
        if answer
            .text
            .as_ref()
            .is_some_and(|text| text.trim().is_empty())
        {
            answer.text = None;
        }
        self.check_answer(ix, &answer)?;
        answer.choices = self.items[ix]
            .choices
            .iter()
            .filter(|choice| answer.choices.contains(&choice.value))
            .map(|choice| choice.value.clone())
            .collect();
        if let Some(text) = &answer.text {
            self.runtime[ix].text = text.clone();
        }
        self.runtime[ix].answer = answer;
        self.runtime[ix].skipped = false;
        if before != (self.effective_answer(ix), self.status_at(ix)) {
            self.answer_did_change(ix, false);
        }
        Ok(())
    }

    /// Sets the text in a question's field. Emits no event.
    ///
    /// # Errors
    ///
    /// When the question is unknown or has no field.
    pub fn set_text(
        &mut self,
        item: &str,
        text: impl Into<String>,
    ) -> Result<(), QuestionnaireSchemaError> {
        let ix = self.item_ix(item)?;
        if self.items[ix].input.is_none() {
            return Err(QuestionnaireSchemaError::AnswerDoesNotMatchItem(
                self.items[ix].name.clone(),
            ));
        }
        self.edit_text(ix, text.into(), false);
        Ok(())
    }

    /// Enables or disables a question. A disabled question leaves the flow:
    /// it is not counted, shown or submitted.
    ///
    /// # Errors
    ///
    /// [`QuestionnaireSchemaError::UnknownItem`] when no question has that name.
    pub fn set_item_disabled(
        &mut self,
        name: &str,
        disabled: bool,
    ) -> Result<(), QuestionnaireSchemaError> {
        let ix = self.item_ix(name)?;
        if self.runtime[ix].disabled == disabled {
            return Ok(());
        }
        self.runtime[ix].disabled = disabled;
        self.pending_confirm = None;
        self.complete = false;
        if self.current == Some(ix) && disabled {
            let next = self
                .enabled()
                .find(|candidate| *candidate > ix)
                .or_else(|| self.enabled().rev().find(|candidate| *candidate < ix));
            self.current = next;
            self.focus_request = next.map(FocusTarget::Item);
        } else if self.current.is_none() && !disabled {
            self.current = Some(ix);
        }
        Ok(())
    }

    /// Enables or disables one choice of a question.
    ///
    /// # Errors
    ///
    /// When the question or the choice is unknown.
    pub fn set_choice_disabled(
        &mut self,
        item: &str,
        value: &str,
        disabled: bool,
    ) -> Result<(), QuestionnaireSchemaError> {
        let ix = self.item_ix(item)?;
        let choice = self.choice_ix(ix, value)?;
        if self.runtime[ix].choice_disabled[choice] != disabled {
            self.runtime[ix].choice_disabled[choice] = disabled;
            self.answer_did_change(ix, false);
        }
        Ok(())
    }

    /// Shows the app's own error on a question, such as a server's reply,
    /// until cleared.
    ///
    /// # Errors
    ///
    /// [`QuestionnaireSchemaError::UnknownItem`] when no question has that name.
    pub fn set_external_error(
        &mut self,
        item: &str,
        error: impl Into<String>,
    ) -> Result<(), QuestionnaireSchemaError> {
        let ix = self.item_ix(item)?;
        self.runtime[ix].external_error = Some(QuestionnaireError::Message(error.into()));
        self.complete = false;
        Ok(())
    }

    /// Clears the app's error on a question.
    ///
    /// # Errors
    ///
    /// [`QuestionnaireSchemaError::UnknownItem`] when no question has that name.
    pub fn clear_external_error(&mut self, item: &str) -> Result<(), QuestionnaireSchemaError> {
        let ix = self.item_ix(item)?;
        self.runtime[ix].external_error = None;
        Ok(())
    }

    /// Puts every answer back as it started and returns to the first
    /// question.
    pub fn reset(&mut self) {
        for runtime in &mut self.runtime {
            runtime.answer = runtime.initial_answer.clone();
            runtime.text = runtime.initial_text.clone();
            runtime.skipped = false;
            runtime.attempted = false;
            runtime.internal_error = None;
        }
        self.complete = false;
        self.reviewing = false;
        self.pending_confirm = None;
        self.current = self
            .initial_current
            .filter(|ix| !self.runtime[*ix].disabled)
            .or_else(|| self.enabled().next());
        self.focus_request = self.current.map(FocusTarget::Item);
    }

    /// Chooses `value` in `item`, as a click does: toggles it in a
    /// multiple-choice question, selects it in a single-choice one. A newly
    /// chosen single answer on the current question confirms it (moves on,
    /// reviews or submits) after a short pause the widget times; choosing
    /// the selected answer again confirms at once.
    ///
    /// # Errors
    ///
    /// When the question or the choice is unknown.
    pub fn choose(&mut self, item: &str, value: &str) -> Result<(), QuestionnaireSchemaError> {
        let ix = self.item_ix(item)?;
        let choice = self.choice_ix(ix, value)?;
        self.choose_at(ix, choice);
        Ok(())
    }

    /// Confirms the current question: on to the next, or to the review or
    /// submission after the last. Returns whether it went ahead.
    pub fn confirm_current(&mut self) -> bool {
        if self.reviewing {
            return self.submit();
        }
        let Some(position) = self.current_position() else {
            return false;
        };
        if position + 1 == self.total() {
            if self.review {
                self.start_review()
            } else {
                self.submit()
            }
        } else {
            self.go_next()
        }
    }

    /// Back to the previous question, or from the review to the last one.
    pub fn go_previous(&mut self) -> bool {
        self.pending_confirm = None;
        if self.reviewing {
            self.reviewing = false;
            self.focus_request = self.current.map(FocusTarget::Item);
            return true;
        }
        let Some(position) = self.current_position() else {
            return false;
        };
        if position == 0 {
            return false;
        }
        let enabled: Vec<_> = self.enabled().collect();
        self.change_current(Some(enabled[position - 1]), true);
        true
    }

    /// On to the next question once the current one validates; an invalid
    /// one shows its error instead.
    pub fn go_next(&mut self) -> bool {
        self.pending_confirm = None;
        let Some(current) = self.current else {
            return false;
        };
        if !self.validate(current) {
            self.focus_invalid(current);
            return false;
        }
        let Some(position) = self.current_position() else {
            return false;
        };
        let enabled: Vec<_> = self.enabled().collect();
        if position + 1 >= enabled.len() {
            return false;
        }
        self.change_current(Some(enabled[position + 1]), true);
        true
    }

    /// Skips an optional question, clearing its answer, and moves on.
    pub fn skip_current(&mut self) -> bool {
        let Some(ix) = self.current else {
            return false;
        };
        if self.items[ix].required || self.reviewing {
            return false;
        }
        self.runtime[ix].answer = QuestionnaireAnswer::new();
        self.runtime[ix].skipped = true;
        self.complete = false;
        self.emit_answer_changed(ix);
        self.confirm_current()
    }

    /// Validates every question and opens the review step; an invalid
    /// question becomes current with its error instead.
    pub fn start_review(&mut self) -> bool {
        self.pending_confirm = None;
        if !self.validate_all() {
            return false;
        }
        if !self.reviewing {
            self.reviewing = true;
            self.events.push(QuestionnaireEvent::ReviewStarted);
        }
        true
    }

    /// Validates every question and submits; an invalid question becomes
    /// current with its error instead.
    pub fn submit(&mut self) -> bool {
        self.pending_confirm = None;
        if !self.validate_all() {
            return false;
        }
        let submission = self.submission();
        if !self.complete {
            self.complete = true;
            self.events
                .push(QuestionnaireEvent::Completed(submission.clone()));
        }
        self.events.push(QuestionnaireEvent::Submit(submission));
        true
    }

    /// The events since the last call, oldest first. The widget hands them
    /// out in its response, so an app using it need not call this.
    pub fn take_events(&mut self) -> Vec<QuestionnaireEvent> {
        std::mem::take(&mut self.events)
    }

    // Crate-private helpers for the widget and the keyboard.

    pub(crate) fn current_ix(&self) -> Option<usize> {
        self.current
    }

    pub(crate) fn has_pending_confirm(&self) -> Option<f64> {
        self.pending_confirm
            .map(|(_, due)| (due - self.now).max(0.0))
    }

    /// Moves the clock to `now` seconds and runs a confirm that is due.
    /// `still` (reduced motion) confirms a chosen answer without a pause.
    pub(crate) fn tick(&mut self, now: f64, still: bool) {
        self.now = now;
        self.still = still;
        if let Some((ix, due)) = self.pending_confirm
            && (still || now >= due)
        {
            self.pending_confirm = None;
            if self.current == Some(ix) {
                self.confirm_current();
            }
        }
    }

    pub(crate) fn take_focus_request(&mut self) -> Option<FocusTarget> {
        self.focus_request.take()
    }

    pub(crate) fn is_choice_selected(&self, ix: usize, choice: usize) -> bool {
        self.runtime[ix]
            .answer
            .choices
            .contains(&self.items[ix].choices[choice].value)
    }

    pub(crate) fn is_choice_disabled(&self, ix: usize, choice: usize) -> bool {
        self.runtime[ix].disabled || self.runtime[ix].choice_disabled[choice]
    }

    pub(crate) fn is_input_disabled(&self, ix: usize) -> bool {
        self.runtime[ix].disabled || self.runtime[ix].input_disabled
    }

    pub(crate) fn text_at(&self, ix: usize) -> &str {
        &self.runtime[ix].text
    }

    pub(crate) fn error_at(&self, ix: usize) -> Option<&QuestionnaireError> {
        let runtime = &self.runtime[ix];
        if runtime.skipped || runtime.disabled {
            return None;
        }
        runtime.external_error.as_ref().or_else(|| {
            runtime
                .attempted
                .then_some(runtime.internal_error.as_ref())
                .flatten()
        })
    }

    pub(crate) fn status_at(&self, ix: usize) -> QuestionnaireStatus {
        if self.runtime[ix].skipped {
            QuestionnaireStatus::Skipped
        } else if self.effective_answer(ix).is_empty() {
            QuestionnaireStatus::Unanswered
        } else {
            QuestionnaireStatus::Answered
        }
    }

    pub(crate) fn effective_answer(&self, ix: usize) -> QuestionnaireAnswer {
        let runtime = &self.runtime[ix];
        if runtime.disabled {
            return QuestionnaireAnswer::new();
        }
        QuestionnaireAnswer {
            choices: self.items[ix]
                .choices
                .iter()
                .enumerate()
                .filter(|(choice_ix, choice)| {
                    runtime.answer.choices.contains(&choice.value)
                        && !runtime.choice_disabled[*choice_ix]
                })
                .map(|(_, choice)| choice.value.clone())
                .collect(),
            text: (!runtime.input_disabled)
                .then(|| runtime.answer.text.clone())
                .flatten(),
        }
    }

    pub(crate) fn enabled(&self) -> impl DoubleEndedIterator<Item = usize> + '_ {
        self.runtime
            .iter()
            .enumerate()
            .filter_map(|(ix, runtime)| (!runtime.disabled).then_some(ix))
    }

    pub(crate) fn shortcut_at(&self, ix: usize, choice: usize) -> Option<String> {
        let mode = self.shortcuts?;
        if self.is_choice_disabled(ix, choice) {
            return None;
        }
        let position = (0..=choice)
            .filter(|other| !self.runtime[ix].choice_disabled[*other])
            .count()
            .checked_sub(1)?;
        match mode {
            QuestionnaireShortcuts::Letters if position < 26 => {
                Some(char::from(b'A' + position as u8).to_string())
            }
            QuestionnaireShortcuts::Numbers if position < 9 => Some((position + 1).to_string()),
            _ => None,
        }
    }

    /// Chooses the current question's answer whose shortcut is `key`.
    pub(crate) fn activate_shortcut(&mut self, key: char) -> bool {
        let Some(ix) = self.current else {
            return false;
        };
        let found = (0..self.items[ix].choices.len()).find(|&choice| {
            self.shortcut_at(ix, choice).is_some_and(|shortcut| {
                shortcut
                    .chars()
                    .next()
                    .is_some_and(|c| c.eq_ignore_ascii_case(&key))
                    && shortcut.chars().count() == 1
            })
        });
        match found {
            Some(choice) => {
                self.choose_at(ix, choice);
                true
            }
            None => false,
        }
    }

    pub(crate) fn choose_at(&mut self, ix: usize, choice: usize) {
        if self.is_choice_disabled(ix, choice) {
            return;
        }
        let before = self.effective_answer(ix);
        self.activate(ix, choice);
        self.focus_request = Some(FocusTarget::Choice(ix, choice));
        if self.items[ix].multiple || self.current != Some(ix) {
            return;
        }
        // Choosing the selected answer again, or reduced motion, confirms
        // at once; a new answer shows itself selected for a moment first.
        if before == self.effective_answer(ix) || self.still {
            self.confirm_current();
        } else {
            self.pending_confirm = Some((ix, self.now + CHOICE_CONFIRM_DELAY));
        }
    }

    /// Selects (or toggles) a choice without confirming.
    pub(crate) fn activate(&mut self, ix: usize, choice: usize) {
        if self.is_choice_disabled(ix, choice) {
            return;
        }
        let before = (self.effective_answer(ix), self.status_at(ix));
        let value = self.items[ix].choices[choice].value.clone();
        let runtime = &mut self.runtime[ix];
        if self.items[ix].multiple {
            if let Some(at) = runtime.answer.choices.iter().position(|c| *c == value) {
                runtime.answer.choices.remove(at);
            } else {
                runtime.answer.choices.push(value);
            }
        } else {
            runtime.answer.choices = vec![value];
            runtime.answer.text = None;
        }
        runtime.skipped = false;
        if before != (self.effective_answer(ix), self.status_at(ix)) {
            self.answer_did_change(ix, true);
        }
    }

    /// The text field changed to `text`.
    pub(crate) fn edit_text(&mut self, ix: usize, text: String, emit: bool) {
        self.runtime[ix].text = text;
        if self.is_input_disabled(ix) {
            return;
        }
        let before = (self.effective_answer(ix), self.status_at(ix));
        let multiple = self.items[ix].multiple;
        let runtime = &mut self.runtime[ix];
        if runtime.text.trim().is_empty() {
            runtime.answer.text = None;
        } else {
            if !multiple {
                runtime.answer.choices.clear();
            }
            runtime.answer.text = Some(runtime.text.clone());
            runtime.skipped = false;
        }
        if before != (self.effective_answer(ix), self.status_at(ix)) {
            self.answer_did_change(ix, emit);
        }
    }

    /// Moves focus to the previous (`direction < 0`) or next answer of the
    /// current question, in order: the enabled choices, then the field.
    /// Between two radio buttons it also selects, as native radio groups
    /// do. From outside the answers it goes to the first (or last) filled
    /// one.
    pub(crate) fn move_answer(&mut self, focused: Focused, direction: isize) -> bool {
        let Some(ix) = self.current else {
            return false;
        };
        #[derive(Clone, Copy, PartialEq)]
        enum Target {
            Choice(usize),
            Input,
        }
        let mut targets: Vec<Target> = (0..self.items[ix].choices.len())
            .filter(|choice| !self.is_choice_disabled(ix, *choice))
            .map(Target::Choice)
            .collect();
        if self.items[ix].input.is_some() && !self.is_input_disabled(ix) {
            targets.push(Target::Input);
        }
        if targets.is_empty() {
            return false;
        }
        let position = targets.iter().position(|target| match (target, focused) {
            (Target::Choice(a), Focused::Choice(b)) => *a == b,
            (Target::Input, Focused::Input) => true,
            _ => false,
        });
        let filled = |target: &Target| match target {
            Target::Choice(choice) => self.is_choice_selected(ix, *choice),
            Target::Input => self.runtime[ix].answer.text.is_some(),
        };
        let target = match position {
            None => {
                let pick = if direction < 0 {
                    targets.iter().rev().find(|target| filled(target))
                } else {
                    targets.iter().find(|target| filled(target))
                };
                match pick {
                    Some(target) => {
                        self.focus_request = Some(match *target {
                            Target::Choice(choice) => FocusTarget::Choice(ix, choice),
                            Target::Input => FocusTarget::Input(ix),
                        });
                        return true;
                    }
                    None if direction < 0 => targets.len() - 1,
                    None => 0,
                }
            }
            Some(at) if direction < 0 => at.checked_sub(1).unwrap_or(targets.len() - 1),
            Some(at) => (at + 1) % targets.len(),
        };
        match targets[target] {
            Target::Choice(choice) => {
                if !self.items[ix].multiple {
                    self.activate(ix, choice);
                }
                self.focus_request = Some(FocusTarget::Choice(ix, choice));
            }
            Target::Input => self.focus_request = Some(FocusTarget::Input(ix)),
        }
        true
    }

    /// Selects the previous or next enabled choice of a single-choice
    /// question, wrapping round, from the focused (or selected) one.
    pub(crate) fn move_radio(&mut self, focused: Option<usize>, direction: isize) -> bool {
        let Some(ix) = self.current else {
            return false;
        };
        if self.items[ix].multiple {
            return false;
        }
        let enabled: Vec<usize> = (0..self.items[ix].choices.len())
            .filter(|choice| !self.is_choice_disabled(ix, *choice))
            .collect();
        if enabled.is_empty() {
            return false;
        }
        let at = focused
            .and_then(|focused| enabled.iter().position(|choice| *choice == focused))
            .or_else(|| {
                enabled
                    .iter()
                    .position(|choice| self.is_choice_selected(ix, *choice))
            });
        let target = match at {
            Some(at) if direction < 0 => at.checked_sub(1).unwrap_or(enabled.len() - 1),
            Some(at) => (at + 1) % enabled.len(),
            None if direction < 0 => enabled.len() - 1,
            None => 0,
        };
        self.activate(ix, enabled[target]);
        self.focus_request = Some(FocusTarget::Choice(ix, enabled[target]));
        true
    }

    // Private helpers.

    fn current_position(&self) -> Option<usize> {
        let current = self.current?;
        self.enabled().position(|ix| ix == current)
    }

    fn item_ix_opt(&self, name: &str) -> Option<usize> {
        self.items.iter().position(|item| item.name == name)
    }

    fn item_ix(&self, name: &str) -> Result<usize, QuestionnaireSchemaError> {
        self.item_ix_opt(name)
            .ok_or_else(|| QuestionnaireSchemaError::UnknownItem(name.to_owned()))
    }

    fn choice_ix_opt(&self, ix: usize, value: &str) -> Option<usize> {
        self.items[ix]
            .choices
            .iter()
            .position(|choice| choice.value == value)
    }

    fn choice_ix(&self, ix: usize, value: &str) -> Result<usize, QuestionnaireSchemaError> {
        self.choice_ix_opt(ix, value)
            .ok_or_else(|| QuestionnaireSchemaError::UnknownChoice {
                item: self.items[ix].name.clone(),
                choice: value.to_owned(),
            })
    }

    fn check_answer(
        &self,
        ix: usize,
        answer: &QuestionnaireAnswer,
    ) -> Result<(), QuestionnaireSchemaError> {
        let item = &self.items[ix];
        let parts = answer.choices.len() + usize::from(answer.text.is_some());
        let mismatch = || QuestionnaireSchemaError::AnswerDoesNotMatchItem(item.name.clone());
        if (!item.multiple && parts > 1) || (answer.text.is_some() && item.input.is_none()) {
            return Err(mismatch());
        }
        for choice in &answer.choices {
            if self.runtime[ix].choice_disabled[self.choice_ix(ix, choice)?] {
                return Err(mismatch());
            }
        }
        Ok(())
    }

    fn answer_did_change(&mut self, ix: usize, emit: bool) {
        self.pending_confirm = None;
        if self.runtime[ix].attempted {
            self.validate(ix);
        } else {
            self.runtime[ix].internal_error = None;
        }
        self.complete = false;
        if emit {
            self.emit_answer_changed(ix);
        }
    }

    fn emit_answer_changed(&mut self, ix: usize) {
        self.events.push(QuestionnaireEvent::AnswerChanged {
            item: self.items[ix].name.clone(),
            answer: self.effective_answer(ix),
            status: self.status_at(ix),
        });
    }

    fn validate(&mut self, ix: usize) -> bool {
        if self.runtime[ix].disabled || self.runtime[ix].skipped {
            return true;
        }
        self.runtime[ix].attempted = true;
        let answer = self.effective_answer(ix);
        let error = if answer.is_empty() {
            Some(if self.items[ix].required {
                QuestionnaireError::Required
            } else {
                QuestionnaireError::Unanswered
            })
        } else if let Some(validator) = self.items[ix].validator.clone() {
            let answers = self.answers();
            validator(&QuestionnaireValidation {
                item: &self.items[ix].name,
                answer: &answer,
                answers: &answers,
            })
            .err()
            .map(QuestionnaireError::Message)
        } else {
            None
        };
        self.runtime[ix].internal_error = error;
        self.error_at(ix).is_none()
    }

    fn validate_all(&mut self) -> bool {
        let enabled: Vec<_> = self.enabled().collect();
        let mut first_invalid = None;
        for ix in enabled {
            if !self.validate(ix) && first_invalid.is_none() {
                first_invalid = Some(ix);
            }
        }
        match first_invalid {
            Some(ix) => {
                self.reviewing = false;
                self.change_current(Some(ix), true);
                self.focus_invalid(ix);
                false
            }
            None => true,
        }
    }

    fn submission(&self) -> QuestionnaireSubmission {
        QuestionnaireSubmission {
            items: self
                .enabled()
                .map(|ix| QuestionnaireSubmissionItem {
                    name: self.items[ix].name.clone(),
                    status: self.status_at(ix),
                    answer: self.effective_answer(ix),
                })
                .collect(),
        }
    }

    /// Focuses the part of an invalid question to fix: its text, a chosen
    /// answer, the first answer, or the field.
    fn focus_invalid(&mut self, ix: usize) {
        let runtime = &self.runtime[ix];
        let target = if runtime.answer.text.is_some() && !self.is_input_disabled(ix) {
            FocusTarget::Input(ix)
        } else if let Some(choice) = (0..self.items[ix].choices.len())
            .find(|&choice| self.is_choice_selected(ix, choice) && !runtime.choice_disabled[choice])
        {
            FocusTarget::Choice(ix, choice)
        } else if let Some(choice) = runtime
            .choice_disabled
            .iter()
            .position(|disabled| !disabled)
        {
            FocusTarget::Choice(ix, choice)
        } else if self.items[ix].input.is_some() && !self.is_input_disabled(ix) {
            FocusTarget::Input(ix)
        } else {
            FocusTarget::Item(ix)
        };
        self.focus_request = Some(target);
    }

    fn change_current(&mut self, next: Option<usize>, emit: bool) {
        if self.current == next {
            return;
        }
        self.pending_confirm = None;
        let previous = self.current.map(|ix| self.items[ix].name.clone());
        self.current = next;
        self.focus_request = next.map(FocusTarget::Item);
        if emit {
            self.events.push(QuestionnaireEvent::CurrentItemChanged {
                previous,
                current: next.map(|ix| self.items[ix].name.clone()),
            });
        }
    }
}

fn validate_schema(items: &[QuestionnaireItem]) -> Result<(), QuestionnaireSchemaError> {
    let mut names = HashSet::new();
    for item in items {
        if !names.insert(item.name.as_str()) {
            return Err(QuestionnaireSchemaError::DuplicateItem(item.name.clone()));
        }
        let mut values = HashSet::new();
        let mut defaults = 0;
        for choice in &item.choices {
            if !values.insert(choice.value.as_str()) {
                return Err(QuestionnaireSchemaError::DuplicateChoice {
                    item: item.name.clone(),
                    choice: choice.value.clone(),
                });
            }
            defaults += usize::from(choice.default_selected);
        }
        if !item.multiple && defaults > 1 {
            return Err(QuestionnaireSchemaError::MultipleDefaults(
                item.name.clone(),
            ));
        }
    }
    Ok(())
}
