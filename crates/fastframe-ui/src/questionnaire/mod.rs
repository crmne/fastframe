//! A questionnaire, one question at a time, as gpui-kit's `Questionnaire`
//! (the ReUI `base-nova` skin): single and multiple choice cards, a
//! free-text answer, skip, progress, an optional review step and submit.

mod keyboard;
mod state;

use std::sync::Arc;
use std::time::Duration;

use egui::text::LayoutJob;
use egui::{
    Align, Color32, CornerRadius, EventFilter, FontId, Galley, Id, Layout, Margin, Rect, Response,
    Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

pub use state::{
    QuestionnaireAnswer, QuestionnaireChoice, QuestionnaireError, QuestionnaireEvent,
    QuestionnaireInput, QuestionnaireItem, QuestionnaireNavigation, QuestionnaireSchemaError,
    QuestionnaireShortcuts, QuestionnaireState, QuestionnaireStatus, QuestionnaireSubmission,
    QuestionnaireSubmissionItem, QuestionnaireValidation, QuestionnaireValidator,
};

use crate::checkbox::{Mark, input_background, paint_mark};
use crate::color::with_opacity;
use crate::{Button, Size, Tokens, paint, tokens};
use keyboard::{Action, Context, Mods};
use state::{FocusTarget, Focused};

/// The words a questionnaire shows, in English by default. `{current}`
/// and `{total}` in [`progress`](Self::progress) are replaced with the
/// question's number and the count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionnaireLabels {
    /// "Question {current} of {total}".
    pub progress: String,
    /// "Previous".
    pub previous: String,
    /// "Next".
    pub next: String,
    /// "Skip".
    pub skip: String,
    /// "Submit".
    pub submit: String,
    /// "Review", the last question's action when review is on.
    pub review: String,
    /// "Review your answers", the review step's title.
    pub review_title: String,
    /// "Edit", beside each answer in the review.
    pub edit: String,
    /// "Skipped", for a skipped question in the review.
    pub skipped: String,
    /// "No answer".
    pub no_answer: String,
    /// The error under a required question left empty.
    pub required: String,
    /// The error under an optional question left empty and not skipped.
    pub unanswered: String,
}

impl Default for QuestionnaireLabels {
    fn default() -> Self {
        Self {
            progress: "Question {current} of {total}".into(),
            previous: "Previous".into(),
            next: "Next".into(),
            skip: "Skip".into(),
            submit: "Submit".into(),
            review: "Review".into(),
            review_title: "Review your answers".into(),
            edit: "Edit".into(),
            skipped: "Skipped".into(),
            no_answer: "No answer".into(),
            required: "Choose an answer to continue.".into(),
            unanswered: "Choose an answer or skip this question.".into(),
        }
    }
}

impl QuestionnaireLabels {
    fn progress_text(&self, current: usize, total: usize) -> String {
        self.progress
            .replace("{current}", &current.to_string())
            .replace("{total}", &total.to_string())
    }

    fn error_text(&self, error: &QuestionnaireError) -> String {
        match error {
            QuestionnaireError::Required => self.required.clone(),
            QuestionnaireError::Unanswered => self.unanswered.clone(),
            QuestionnaireError::Message(message) => message.clone(),
        }
    }
}

/// Draws a [`QuestionnaireState`]: the progress line, the current question
/// with its answers and error, and the Previous, Skip and Next (or Review,
/// or Submit) buttons; or, once reviewing, every answer with an Edit button.
///
/// Choosing a new single answer moves on by itself after a moment. The
/// keyboard follows gpui-kit: Tab reaches each answer, Up and Down move
/// between answers (radio buttons select as they go), Left and Right move
/// between questions, Space chooses, Enter confirms a chosen answer, the
/// command key with Enter confirms from anywhere, and with
/// [`QuestionnaireState::with_shortcuts`] a letter or digit chooses.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, state: &mut fastframe_ui::QuestionnaireState) {
/// use fastframe_ui::Questionnaire;
///
/// let response = Questionnaire::new(state).show(ui);
/// if let Some(submission) = response.submitted() {
///     let _tone = submission.answer("tone");
/// }
/// # }
/// ```
#[must_use = "draw it with `.show(ui)`"]
#[derive(Debug)]
pub struct Questionnaire<'a> {
    state: &'a mut QuestionnaireState,
    size: Size,
    labels: QuestionnaireLabels,
    id_salt: Option<Id>,
    progress_bar: bool,
    actions: bool,
}

/// What a [`Questionnaire`] did this frame.
#[derive(Debug)]
pub struct QuestionnaireResponse {
    /// The whole questionnaire.
    pub response: Response,
    /// What happened, oldest first.
    pub events: Vec<QuestionnaireEvent>,
}

impl QuestionnaireResponse {
    /// The answers, when they were submitted this frame.
    pub fn submitted(&self) -> Option<&QuestionnaireSubmission> {
        self.events.iter().find_map(|event| match event {
            QuestionnaireEvent::Submit(submission) => Some(submission),
            _ => None,
        })
    }
}

impl<'a> Questionnaire<'a> {
    /// A questionnaire over `state`.
    pub fn new(state: &'a mut QuestionnaireState) -> Self {
        Self {
            state,
            size: Size::Medium,
            labels: QuestionnaireLabels::default(),
            id_salt: None,
            progress_bar: false,
            actions: true,
        }
    }

    /// The size of its text, cards and buttons.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// The words it shows.
    pub fn labels(mut self, labels: QuestionnaireLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Tells apart two questionnaires in one `Ui`.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id_salt = Some(Id::unique(salt));
        self
    }

    /// Draws a progress bar under the progress line.
    pub fn progress_bar(mut self, progress_bar: bool) -> Self {
        self.progress_bar = progress_bar;
        self
    }

    /// Leaves out the navigation buttons, for an app that draws its own
    /// from [`QuestionnaireState::navigation`].
    pub fn without_actions(mut self) -> Self {
        self.actions = false;
        self
    }

    /// Draws it and handles its keys.
    pub fn show(self, ui: &mut Ui) -> QuestionnaireResponse {
        let Self {
            state,
            size,
            labels,
            id_salt,
            progress_bar,
            actions,
        } = self;
        let theme = tokens(ui.ctx());
        let metrics = metrics(size, &theme);
        let enabled = ui.is_enabled();
        let ids =
            Ids(ui.make_persistent_id(id_salt.unwrap_or(Id::unique("fastframe_questionnaire"))));

        let now = ui.input(|input| input.time);
        state.tick(now, crate::spinner::reduced_motion(ui));

        // Keys first, so what they change paints this frame.
        let mut keyboard_moved = false;
        if enabled && !state.is_reviewing() {
            keyboard_moved = handle_keys(ui, state, ids);
        }
        if keyboard_moved {
            apply_focus(ui, state, ids);
        }

        let mut interacted = false;
        let inner = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(metrics.choices_gap, metrics.root_gap);
            if state.is_reviewing() {
                interacted |= show_review(ui, state, &labels, &metrics, &theme, size);
            } else {
                let (current, total) = state.progress();
                let text = labels.progress_text(current, total);
                let galley = text_galley(
                    ui,
                    &text,
                    medium_font(ui, metrics.progress_text.0),
                    metrics.progress_text.1,
                    ui.available_width(),
                );
                let progress = paint_galley(ui, galley, theme.muted_foreground);
                progress.widget_info(|| {
                    let mut info = WidgetInfo::labeled(Role::ProgressIndicator, enabled, &text);
                    info.value = Some(current as f64);
                    info
                });
                if progress_bar && total > 0 {
                    let percent = current as f32 / total as f32 * 100.0;
                    ui.add(
                        crate::Progress::new()
                            .value(percent)
                            .style(&crate::progress_styles::Linear)
                            .label(text),
                    );
                }
                if let Some(ix) = state.current_ix() {
                    interacted |= show_item(ui, state, ix, ids, &labels, &metrics, &theme, size);
                }
                if actions {
                    interacted |= show_actions(ui, state, &labels, &metrics, size);
                }
            }
        });

        // A click from the keyboard (Space or Enter on a focused control)
        // carries focus along; a pointer click leaves it, so no focus ring
        // appears under the mouse.
        let pointer_click = ui.input(|input| input.pointer.any_click());
        if interacted && !pointer_click {
            apply_focus(ui, state, ids);
            ui.ctx().request_repaint();
        } else {
            // Keep a request from the app or a pointer click from stealing
            // focus later.
            state.take_focus_request();
        }
        if interacted {
            ui.ctx().request_repaint();
        }
        if let Some(remaining) = state.has_pending_confirm() {
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f64(remaining.max(0.001)));
        }

        ui.data_mut(|data| data.insert_temp(ids.0, inner.response.rect));
        let response = ui.interact(inner.response.rect, ids.0, Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Form, enabled, ""));
        QuestionnaireResponse {
            response,
            events: state.take_events(),
        }
    }
}

/// The ids of a questionnaire's focusable parts.
#[derive(Clone, Copy)]
struct Ids(Id);

impl Ids {
    fn choice(self, item: usize, choice: usize) -> Id {
        self.0.with(("choice", item, choice))
    }

    fn input(self, item: usize) -> Id {
        self.0.with(("input", item))
    }
}

/// The questionnaire's geometry at a size, from gpui-kit's
/// `QuestionnaireMetrics` (its spacing tokens are 2, 4, 8, 12, 16, 24 and
/// 32 points; its radii come from the theme).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Metrics {
    root_gap: f32,
    item_gap: f32,
    choices_gap: f32,
    choice_gap: f32,
    content_gap: f32,
    choice_padding: Vec2,
    choice_min_height: f32,
    choice_radius: f32,
    indicator: f32,
    indicator_mark: f32,
    indicator_check: f32,
    shortcut: f32,
    shortcut_text: f32,
    shortcut_radius: f32,
    /// Answer text: size and line height.
    answer_text: (f32, f32),
    /// Descriptions and errors.
    secondary_text: (f32, f32),
    progress_text: (f32, f32),
    title_text: (f32, f32),
}

fn metrics(size: Size, theme: &Tokens) -> Metrics {
    let radius_sm = theme.shape.radius * 0.5;
    let radius_md = theme.shape.radius;
    let radius_lg = theme.shape.radius_lg;
    let radius_xl = theme.shape.radius_lg * 1.5;
    let (xs, sm, md, lg, xl) = (
        (12.0, 16.0),
        (14.0, 20.0),
        (16.0, 24.0),
        (18.0, 28.0),
        (20.0, 28.0),
    );
    match size {
        Size::XSmall => Metrics {
            root_gap: 8.0,
            item_gap: 8.0,
            choices_gap: 4.0,
            choice_gap: 6.0,
            content_gap: 2.0,
            choice_padding: vec2(8.0, 4.0),
            choice_min_height: 28.0,
            choice_radius: radius_md,
            indicator: 12.0,
            indicator_mark: 5.0,
            indicator_check: 10.0,
            shortcut: 16.0,
            shortcut_text: 8.0,
            shortcut_radius: radius_sm,
            answer_text: xs,
            secondary_text: xs,
            progress_text: xs,
            title_text: sm,
        },
        Size::Small => Metrics {
            root_gap: 12.0,
            item_gap: 12.0,
            choices_gap: 6.0,
            choice_gap: 8.0,
            content_gap: 2.0,
            choice_padding: vec2(10.0, 8.0),
            choice_min_height: 36.0,
            choice_radius: radius_lg,
            indicator: 14.0,
            indicator_mark: 6.0,
            indicator_check: 12.0,
            shortcut: 18.0,
            shortcut_text: 9.0,
            shortcut_radius: radius_md,
            answer_text: sm,
            secondary_text: xs,
            progress_text: xs,
            title_text: md,
        },
        Size::Medium => Metrics {
            root_gap: 16.0,
            item_gap: 16.0,
            choices_gap: 8.0,
            choice_gap: 10.0,
            content_gap: 2.0,
            choice_padding: vec2(12.0, 10.0),
            choice_min_height: 44.0,
            choice_radius: radius_lg,
            indicator: 16.0,
            indicator_mark: 8.0,
            indicator_check: 14.0,
            shortcut: 20.0,
            shortcut_text: 10.0,
            shortcut_radius: radius_md,
            answer_text: md,
            secondary_text: sm,
            progress_text: xs,
            title_text: lg,
        },
        Size::Large => Metrics {
            root_gap: 24.0,
            item_gap: 24.0,
            choices_gap: 10.0,
            choice_gap: 12.0,
            content_gap: 4.0,
            choice_padding: vec2(16.0, 12.0),
            choice_min_height: 48.0,
            choice_radius: radius_xl,
            indicator: 18.0,
            indicator_mark: 10.0,
            indicator_check: 16.0,
            shortcut: 24.0,
            shortcut_text: 12.0,
            shortcut_radius: radius_lg,
            answer_text: lg,
            secondary_text: md,
            progress_text: sm,
            title_text: xl,
        },
    }
}

/// The colours of a choice card, following gpui-kit's `style_choice_card`
/// and default indicator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ChoiceLook {
    background: Color32,
    border: Color32,
    indicator_fill: Color32,
    indicator_border: Color32,
    mark: Color32,
    label: Color32,
    description: Color32,
}

fn choice_look(
    theme: &Tokens,
    selected: bool,
    hovered: bool,
    disabled: bool,
    invalid: bool,
) -> ChoiceLook {
    let mut background = if selected {
        theme.muted
    } else if theme.dark {
        with_opacity(theme.input, 0.2)
    } else {
        Color32::TRANSPARENT
    };
    if hovered && !disabled {
        background = with_opacity(theme.muted, 0.5);
    }
    let border = if invalid {
        theme.danger.background
    } else if selected {
        with_opacity(theme.primary.background, 0.4)
    } else {
        theme.input
    };
    let (indicator_fill, indicator_border) = if selected {
        (theme.primary.background, theme.primary.background)
    } else {
        (input_background(theme), theme.input)
    };
    let look = ChoiceLook {
        background,
        border,
        indicator_fill,
        indicator_border,
        mark: theme.primary.foreground,
        label: theme.foreground,
        description: theme.muted_foreground,
    };
    if disabled {
        let dim = |color| with_opacity(color, 0.5);
        ChoiceLook {
            background: dim(look.background),
            border: dim(look.border),
            indicator_fill: dim(look.indicator_fill),
            indicator_border: dim(look.indicator_border),
            mark: dim(look.mark),
            label: dim(look.label),
            description: dim(look.description),
        }
    } else {
        look
    }
}

fn medium_font(ui: &Ui, size: f32) -> FontId {
    crate::alert::weighted_font(ui.ctx(), size, "inter-medium")
}

/// `text` laid out in `font` with gpui-kit's line height, wrapping at
/// `width`.
fn text_galley(ui: &Ui, text: &str, font: FontId, line_height: f32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple(text.to_owned(), font, Color32::PLACEHOLDER, width);
    for section in &mut job.sections {
        section.format.line_height = Some(line_height);
    }
    crate::bidi::reorder(ui.painter().layout_job(job))
}

/// Allocates the available width and the galley's height, and paints it.
fn paint_galley(ui: &mut Ui, galley: Arc<Galley>, color: Color32) -> Response {
    let size = vec2(ui.available_width(), galley.size().y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter()
            .galley_with_override_text_color(rect.min, galley, color);
    }
    response
}

/// Reads this frame's keys while focus is on the current question's
/// answers and applies them. Returns whether any did something.
fn handle_keys(ui: &mut Ui, state: &mut QuestionnaireState, ids: Ids) -> bool {
    let Some(ix) = state.current_ix() else {
        return false;
    };
    let item = &state.items()[ix];
    let focused = match ui.memory(|memory| memory.focused()) {
        Some(focus_id) => {
            let focused = if item.input_field().is_some() && focus_id == ids.input(ix) {
                Focused::Input
            } else if let Some(choice) =
                (0..item.choice_list().len()).find(|&choice| ids.choice(ix, choice) == focus_id)
            {
                Focused::Choice(choice)
            } else {
                return false;
            };
            // The arrows belong to the questionnaire, not to egui's focus
            // moves.
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    focus_id,
                    EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                );
            });
            focused
        }
        // With nothing focused, keys reach the questionnaire under the
        // pointer, as they reach gpui-kit's focused root: after a click on
        // an answer, a shortcut or an arrow works without a Tab first.
        None => {
            let last = ui.data(|data| data.get_temp::<Rect>(ids.0));
            let hovered = ui.input(|input| input.pointer.hover_pos());
            match (last, hovered) {
                (Some(rect), Some(pos)) if rect.contains(pos) => Focused::Item,
                _ => return false,
            }
        }
    };
    let keys: Vec<(egui::Key, egui::Modifiers)> = ui.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| match event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } => Some((*key, *modifiers)),
                _ => None,
            })
            .collect()
    });
    for (key, modifiers) in keys {
        let Some(questionnaire_key) = keyboard::from_egui(key) else {
            continue;
        };
        let context = Context {
            focused,
            single: !state.items()[ix].is_multiple(),
            input_has_text: !state.text_at(ix).trim().is_empty(),
            focused_filled: match focused {
                Focused::Choice(choice) => state.is_choice_selected(ix, choice),
                Focused::Input => state.effective_answer(ix).text().is_some(),
                Focused::Item => false,
            },
            confirmable: state.navigation().confirmable,
        };
        let mods = Mods {
            command_only: modifiers.command_only(),
            any: modifiers.any(),
        };
        let Some(action) = keyboard::action(questionnaire_key, mods, context) else {
            continue;
        };
        let handled = match action {
            Action::Confirm => state.confirm_current(),
            Action::MoveAnswer(direction) => state.move_answer(focused, direction),
            Action::MoveRadio(direction) => {
                let choice = match focused {
                    Focused::Choice(choice) => Some(choice),
                    _ => None,
                };
                state.move_radio(choice, direction)
            }
            Action::Previous => state.go_previous(),
            Action::Next => state.go_next(),
            Action::Shortcut(c) => state.activate_shortcut(c),
        };
        if handled {
            ui.input_mut(|input| input.consume_key(modifiers, key));
            // One key a frame: the next sees where this one left focus.
            return true;
        }
    }
    false
}

/// Moves keyboard focus where the state asks.
fn apply_focus(ui: &Ui, state: &mut QuestionnaireState, ids: Ids) {
    let Some(target) = state.take_focus_request() else {
        return;
    };
    let id = match target {
        FocusTarget::Choice(ix, choice) => Some(ids.choice(ix, choice)),
        FocusTarget::Input(ix) => Some(ids.input(ix)),
        FocusTarget::Item(ix) => {
            let count = state.items()[ix].choice_list().len();
            let has_input =
                state.items()[ix].input_field().is_some() && !state.is_input_disabled(ix);
            let enabled = |choice: &usize| !state.is_choice_disabled(ix, *choice);
            (0..count)
                .filter(enabled)
                .find(|&choice| state.is_choice_selected(ix, choice))
                .map(|choice| ids.choice(ix, choice))
                .or_else(|| {
                    (has_input && state.effective_answer(ix).text().is_some())
                        .then(|| ids.input(ix))
                })
                .or_else(|| {
                    (0..count)
                        .find(enabled)
                        .map(|choice| ids.choice(ix, choice))
                })
                .or_else(|| has_input.then(|| ids.input(ix)))
        }
    };
    if let Some(id) = id {
        ui.memory_mut(|memory| memory.request_focus(id));
    }
}

/// The current question: title, description, answers and error. Returns
/// whether the person changed anything.
#[allow(clippy::too_many_arguments)]
fn show_item(
    ui: &mut Ui,
    state: &mut QuestionnaireState,
    ix: usize,
    ids: Ids,
    labels: &QuestionnaireLabels,
    metrics: &Metrics,
    theme: &Tokens,
    size: Size,
) -> bool {
    let mut changed = false;
    let item = state.items()[ix].clone();
    let width = ui.available_width();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = metrics.item_gap;
        let title = text_galley(
            ui,
            item.label(),
            medium_font(ui, metrics.title_text.0),
            metrics.title_text.1,
            width,
        );
        let title = paint_galley(ui, title, theme.foreground);
        title.widget_info(|| WidgetInfo::labeled(Role::Group, ui.is_enabled(), item.label()));
        match item.description_text() {
            Some(description) => {
                let galley = text_galley(
                    ui,
                    description,
                    FontId::proportional(metrics.secondary_text.0),
                    metrics.secondary_text.1,
                    width,
                );
                paint_galley(ui, galley, theme.muted_foreground);
            }
            // A title with no description closes the gap the description
            // would have filled, so the answers never crowd the question.
            None => ui.add_space(metrics.item_gap),
        }

        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = metrics.choices_gap;
            for choice in 0..item.choice_list().len() {
                let response = show_choice(ui, state, ix, choice, ids, metrics, theme);
                if response.clicked() {
                    state.choose_at(ix, choice);
                    changed = true;
                }
            }
            if item.input_field().is_some() {
                changed |= show_input(ui, state, ix, ids, metrics, theme, size);
            }
        });

        if let Some(error) = state.error_at(ix) {
            let text = labels.error_text(error);
            // gpui-kit's 8-point margin on top of the item gap.
            let space = crate::theme::spacing(ui.ctx());
            ui.add_space(space.small);
            let galley = text_galley(
                ui,
                &text,
                FontId::proportional(metrics.secondary_text.0),
                metrics.secondary_text.1,
                width,
            );
            let response = paint_galley(ui, galley, theme.danger.background);
            response.widget_info(|| WidgetInfo::labeled(Role::Alert, true, &text));
        }
    });
    changed
}

/// One answer card: indicator, label, description and shortcut.
fn show_choice(
    ui: &mut Ui,
    state: &QuestionnaireState,
    ix: usize,
    choice: usize,
    ids: Ids,
    metrics: &Metrics,
    theme: &Tokens,
) -> Response {
    let item = &state.items()[ix];
    let definition = &item.choice_list()[choice];
    let multiple = item.is_multiple();
    let selected = state.is_choice_selected(ix, choice);
    let disabled = !ui.is_enabled() || state.is_choice_disabled(ix, choice);
    let invalid = state.error_at(ix).is_some();
    let shortcut = state.shortcut_at(ix, choice);
    let m = metrics;

    let width = ui.available_width();
    let shortcut_width = if shortcut.is_some() {
        m.choice_gap + m.shortcut
    } else {
        0.0
    };
    let text_width =
        (width - 2.0 * m.choice_padding.x - m.indicator - m.choice_gap - shortcut_width).max(1.0);
    let label = text_galley(
        ui,
        definition.label(),
        FontId::proportional(m.answer_text.0),
        m.answer_text.1,
        text_width,
    );
    let description = definition.description_text().map(|text| {
        text_galley(
            ui,
            text,
            FontId::proportional(m.secondary_text.0),
            m.secondary_text.1,
            text_width,
        )
    });
    let content_height = label.size().y
        + description
            .as_ref()
            .map_or(0.0, |galley| m.content_gap + galley.size().y);
    let height = (content_height + 2.0 * m.choice_padding.y)
        .max(m.choice_min_height)
        .round();
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let sense = if disabled {
        Sense::hover()
    } else {
        Sense::click()
    };
    let response = ui.interact(rect, ids.choice(ix, choice), sense);
    let role = if multiple {
        Role::CheckBox
    } else {
        Role::RadioButton
    };
    response.widget_info(|| WidgetInfo::selected(role, !disabled, selected, definition.label()));
    if !ui.is_rect_visible(rect) {
        return response;
    }

    let look = choice_look(theme, selected, response.hovered(), disabled, invalid);
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::from(m.choice_radius),
        look.background,
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    if crate::keyboard_focused(&response) {
        paint::focus_ring(painter, rect, m.choice_radius, theme);
    }

    let top = rect.top() + m.choice_padding.y;
    let x = rect.left() + m.choice_padding.x;
    // The indicator and shortcut centre on the label's first line.
    let line = m.answer_text.1;
    let indicator = Rect::from_min_size(
        pos2(x, (top + (line - m.indicator) / 2.0).round()),
        Vec2::splat(m.indicator),
    );
    let indicator_radius = if multiple {
        theme.shape.radius * 0.5
    } else {
        m.indicator / 2.0
    };
    painter.rect(
        indicator,
        CornerRadius::from(indicator_radius),
        look.indicator_fill,
        Stroke::new(1.0, look.indicator_border),
        StrokeKind::Inside,
    );
    if selected {
        if multiple {
            let check = Rect::from_center_size(indicator.center(), Vec2::splat(m.indicator_check));
            paint_mark(painter, check, Mark::Check, look.mark);
        } else {
            painter.circle_filled(indicator.center(), m.indicator_mark / 2.0, look.mark);
        }
    }

    let text_x = indicator.right() + m.choice_gap;
    painter.galley_with_override_text_color(pos2(text_x, top), label.clone(), look.label);
    if let Some(description) = description {
        let y = top + label.size().y + m.content_gap;
        painter.galley_with_override_text_color(pos2(text_x, y), description, look.description);
    }

    if let Some(shortcut) = shortcut {
        let badge = Rect::from_min_size(
            pos2(
                rect.right() - m.choice_padding.x - m.shortcut,
                (top + (line - m.shortcut) / 2.0).round(),
            ),
            Vec2::splat(m.shortcut),
        );
        let dim = |color| {
            if disabled {
                with_opacity(color, 0.5)
            } else {
                color
            }
        };
        painter.rect(
            badge,
            CornerRadius::from(m.shortcut_radius),
            dim(theme.background),
            Stroke::new(1.0, dim(theme.input)),
            StrokeKind::Inside,
        );
        let galley = painter.layout_no_wrap(
            shortcut,
            FontId::monospace(m.shortcut_text),
            theme.muted_foreground,
        );
        let at = badge.center() - galley.size() / 2.0;
        painter.galley_with_override_text_color(
            pos2(at.x.round(), at.y.round()),
            galley,
            dim(theme.muted_foreground),
        );
    }
    response
}

/// The free-text answer, styled as one of the answers. Returns whether its
/// text changed.
fn show_input(
    ui: &mut Ui,
    state: &mut QuestionnaireState,
    ix: usize,
    ids: Ids,
    metrics: &Metrics,
    theme: &Tokens,
    size: Size,
) -> bool {
    let Some(input) = state.items()[ix].input_field().cloned() else {
        return false;
    };
    let disabled = !ui.is_enabled() || state.is_input_disabled(ix);
    let invalid = state.error_at(ix).is_some();
    let height = theme.shape.controls.heights[size];
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let radius = metrics.choice_radius;
    let border = if invalid {
        theme.danger.background
    } else {
        theme.input
    };
    let dim = |color| {
        if disabled {
            with_opacity(color, 0.5)
        } else {
            color
        }
    };
    ui.painter().rect(
        rect,
        CornerRadius::from(radius),
        dim(input_background(theme)),
        Stroke::new(1.0, dim(border)),
        StrokeKind::Inside,
    );
    let id = ids.input(ix);
    let mut text = state.text_at(ix).to_owned();
    let field = rect.shrink2(vec2(metrics.choice_padding.x, 0.0));
    let response = ui
        .scope_builder(
            UiBuilder::new()
                .max_rect(field)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                if disabled {
                    ui.disable();
                }
                let mut edit = egui::TextEdit::singleline(&mut text)
                    .id(id)
                    .frame(egui::Frame::NONE)
                    .margin(Margin::ZERO)
                    .font(FontId::proportional(theme.shape.controls.text_sizes[size]))
                    .text_color(theme.foreground)
                    .desired_width(field.width());
                if let Some(placeholder) = input.placeholder_text() {
                    edit = edit.hint_text(
                        egui::RichText::new(placeholder)
                            .color(theme.muted_foreground)
                            .font(FontId::proportional(theme.shape.controls.text_sizes[size])),
                    );
                }
                ui.add(edit)
            },
        )
        .inner;
    if response.has_focus() {
        paint::focus_ring(ui.painter(), rect, radius, theme);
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
    }
    if response.changed() {
        state.edit_text(ix, text, true);
        return true;
    }
    false
}

/// Previous on the left; Skip and Next (or Review, or Submit) on the right.
fn show_actions(
    ui: &mut Ui,
    state: &mut QuestionnaireState,
    labels: &QuestionnaireLabels,
    metrics: &Metrics,
    size: Size,
) -> bool {
    let navigation = state.navigation();
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = metrics.choices_gap;
        if navigation.previous && ui.add(Button::new(&labels.previous).size(size)).clicked() {
            state.go_previous();
            clicked = true;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let primary = if navigation.submit {
                Some((&labels.submit, true))
            } else if navigation.review {
                Some((&labels.review, false))
            } else if navigation.next {
                Some((&labels.next, false))
            } else {
                None
            };
            if let Some((label, submit)) = primary
                && ui.add(Button::primary(label).size(size)).clicked()
            {
                if submit {
                    state.submit();
                } else {
                    state.confirm_current();
                }
                clicked = true;
            }
            if navigation.skip && ui.add(Button::new(&labels.skip).size(size)).clicked() {
                state.skip_current();
                clicked = true;
            }
        });
    });
    clicked
}

/// The review step: every enabled question with its answer and an Edit
/// button, then Previous and Submit.
fn show_review(
    ui: &mut Ui,
    state: &mut QuestionnaireState,
    labels: &QuestionnaireLabels,
    metrics: &Metrics,
    theme: &Tokens,
    size: Size,
) -> bool {
    let mut clicked = false;
    let width = ui.available_width();
    let title = text_galley(
        ui,
        &labels.review_title,
        medium_font(ui, metrics.title_text.0),
        metrics.title_text.1,
        width,
    );
    paint_galley(ui, title, theme.foreground)
        .widget_info(|| WidgetInfo::labeled(Role::Group, true, &labels.review_title));
    let mut edit = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = metrics.choices_gap;
        let rows: Vec<usize> = state.enabled().collect();
        for ix in rows {
            let item = &state.items()[ix];
            let summary = answer_summary(state, ix, labels);
            egui::Frame::new()
                .stroke(Stroke::new(1.0, theme.input))
                .corner_radius(CornerRadius::from(metrics.choice_radius))
                .inner_margin(Margin::symmetric(
                    metrics.choice_padding.x as i8,
                    metrics.choice_padding.y as i8,
                ))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let button = Button::ghost(&labels.edit).size(Size::Small);
                        if ui
                            .add(button)
                            .on_hover_text(format!("{} {}", labels.edit, item.label()))
                            .clicked()
                        {
                            edit = Some(item.name().to_owned());
                        }
                        ui.with_layout(Layout::top_down(Align::Min), |ui| {
                            ui.spacing_mut().item_spacing.y = metrics.content_gap;
                            let width = ui.available_width();
                            let label = text_galley(
                                ui,
                                item.label(),
                                medium_font(ui, metrics.secondary_text.0),
                                metrics.secondary_text.1,
                                width,
                            );
                            paint_galley(ui, label, theme.foreground);
                            let galley = text_galley(
                                ui,
                                &summary,
                                FontId::proportional(metrics.secondary_text.0),
                                metrics.secondary_text.1,
                                width,
                            );
                            paint_galley(ui, galley, theme.muted_foreground);
                        });
                    });
                });
        }
    });
    if let Some(name) = edit {
        let _ = state.set_current_item(&name);
        clicked = true;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = metrics.choices_gap;
        if ui.add(Button::new(&labels.previous).size(size)).clicked() {
            state.go_previous();
            clicked = true;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(Button::primary(&labels.submit).size(size)).clicked() {
                state.submit();
                clicked = true;
            }
        });
    });
    clicked
}

/// A question's answer in words: its chosen labels and text, "Skipped",
/// or "No answer".
fn answer_summary(state: &QuestionnaireState, ix: usize, labels: &QuestionnaireLabels) -> String {
    if state.status_at(ix) == QuestionnaireStatus::Skipped {
        return labels.skipped.clone();
    }
    let item = &state.items()[ix];
    let answer = state.effective_answer(ix);
    let mut parts: Vec<&str> = item
        .choice_list()
        .iter()
        .filter(|choice| answer.choices().iter().any(|value| value == choice.value()))
        .map(QuestionnaireChoice::label)
        .collect();
    if let Some(text) = answer.text() {
        parts.push(text.trim());
    }
    if parts.is_empty() {
        labels.no_answer.clone()
    } else {
        parts.join(", ")
    }
}

#[cfg(test)]
mod tests;
