//! Solco's token query field (ui/query_field.rs:425): finished `field:value`
//! rules become chips, the rule being typed gets fuzzy suggestions of fields
//! then values, a rule that does not parse turns red, and Backspace in the
//! empty box reopens the last chip. The query language here is a small
//! stand-in for Solco's `crate::search`, enough to tell rules from words.

use eframe::egui::{self, Color32, RichText, Stroke};
use fastframe_ui::Icon;

use super::super::super::{Story, section};
use super::palette::{MENU_ROW_HEIGHT, Pal, grouped_count, icon_at, medium};

pub(crate) const STORY: Story = Story {
    name: "Token query field",
    slug: "solco-query-field",
    description: "A search field where finished field:value rules become chips, the rule being typed is a chip-shaped box with fuzzy suggestions (Tab or Enter takes one), invalid rules show red and Backspace reopens the last chip. From Solco, ui/query_field.rs:425 and the rules editor at ui.rs:28184.",
    show,
};

pub(crate) struct State {
    search: String,
    rules: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            search: "style:\"deep house\" bpm:120..126 ".to_owned(),
            rules: "style:disco bpm:fast energy:>=65 ".to_owned(),
        }
    }
}

/// The fields, by the names the columns use, with what each one is.
const FIELDS: &[(&str, &str)] = &[
    ("style", "Solco's reading of the style"),
    ("genre", "file genre tag"),
    ("bpm", "tempo"),
    ("key", "Camelot key"),
    ("energy", "0 to 100"),
    ("drive", "0 to 100"),
    ("peak", "0 to 100"),
    ("mood", "dark 0, bright 100"),
    ("dance", "listening 0, dancing 100"),
    ("vocals", "0 to 100"),
    ("rating", "1 to 5 stars"),
    ("added", "when it came in"),
    ("tempo", "steady or changing"),
    ("title", "text"),
    ("artist", "text"),
    ("label", "record label"),
    ("year", "release year"),
    ("has", "what a track has"),
];

/// A made-up library's styles, genres and labels, most common first.
const STYLES: &[(&str, usize)] = &[
    ("deep house", 1_284),
    ("disco", 911),
    ("tech house", 640),
    ("nu disco", 402),
    ("techno", 388),
    ("minimal", 120),
];
const GENRES: &[(&str, usize)] = &[
    ("House", 2_013),
    ("Electronic", 1_502),
    ("Dance", 377),
    ("Funk / Soul", 96),
];
const LABELS: &[(&str, usize)] = &[
    ("Paper Moon Records", 64),
    ("Lantern Works", 41),
    ("Harbour Audio", 12),
];
const KEYS: [&str; 24] = [
    "A♭ minor",
    "B major",
    "E♭ minor",
    "F♯ major",
    "B♭ minor",
    "D♭ major",
    "F minor",
    "A♭ major",
    "C minor",
    "E♭ major",
    "G minor",
    "B♭ major",
    "D minor",
    "F major",
    "A minor",
    "C major",
    "E minor",
    "G major",
    "B minor",
    "D major",
    "F♯ minor",
    "A major",
    "D♭ minor",
    "E major",
];

const NUMERIC: &[&str] = &[
    "bpm", "energy", "drive", "peak", "mood", "dance", "vocals", "rating", "year",
];

fn is_rule_field(field: &str) -> bool {
    FIELDS
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case(field))
}

/// Words and rules, split at spaces outside quotes; `None` while a quote is
/// open.
fn tokenize(input: &str) -> Option<Vec<String>> {
    let mut tokens = Vec::new();
    let mut token = String::new();
    let (mut quoted, mut escaped) = (false, false);
    for character in input.chars() {
        if escaped {
            token.push(character);
            escaped = false;
            continue;
        }
        if character == '\\' && quoted {
            escaped = true;
        } else if character == '"' {
            quoted = !quoted;
        } else if character.is_whitespace() && !quoted {
            if !token.is_empty() {
                tokens.push(std::mem::take(&mut token));
            }
        } else {
            token.push(character);
        }
    }
    if quoted {
        return None;
    }
    if !token.is_empty() {
        tokens.push(token);
    }
    Some(tokens)
}

/// Whether one numeric value reads: `120`, `>=65`, `<100`, `118..124`.
fn numeric_value(value: &str) -> bool {
    let number = |text: &str| !text.is_empty() && text.parse::<f64>().is_ok();
    if let Some((low, high)) = value.split_once("..") {
        return number(low) && number(high);
    }
    let bare = value.trim_start_matches(['<', '>', '=']);
    number(bare) && value.len() - bare.len() <= 2
}

/// Whether a query parses: every rule names a field and a value it takes.
fn parses(query: &str) -> bool {
    let Some(tokens) = tokenize(query) else {
        return false;
    };
    tokens.iter().all(|token| match token.split_once(':') {
        Some((field, value)) if is_rule_field(field) => {
            let field = field.to_ascii_lowercase();
            !value.is_empty()
                && if NUMERIC.contains(&field.as_str()) {
                    numeric_value(value)
                } else if field == "key" {
                    value.len() >= 2
                        && value[..value.len() - 1]
                            .parse::<u8>()
                            .is_ok_and(|n| (1..=12).contains(&n))
                        && value.ends_with(['A', 'B', 'a', 'b'])
                } else {
                    true
                }
        }
        _ => true,
    })
}

/// How well `needle` matches `candidate`: a prefix, a word start, any
/// substring, then the letters in order. Lower is better.
fn fuzzy_score(candidate: &str, needle: &str) -> Option<u8> {
    if needle.is_empty() {
        return Some(3);
    }
    let candidate = candidate.to_lowercase();
    let needle = needle.to_lowercase();
    if candidate.starts_with(&needle) {
        return Some(0);
    }
    if candidate
        .split([' ', '-', '/'])
        .any(|word| word.starts_with(&needle))
    {
        return Some(1);
    }
    if candidate.contains(&needle) {
        return Some(2);
    }
    let mut letters = candidate.chars();
    needle
        .chars()
        .all(|wanted| letters.any(|letter| letter == wanted))
        .then_some(4)
}

struct Suggestion {
    label: String,
    hint: String,
    /// A field completes to `field:` and keeps typing; a value finishes it.
    field: bool,
}

fn text_field(field: &str) -> bool {
    matches!(
        field.to_ascii_lowercase().as_str(),
        "genre" | "style" | "label" | "title" | "artist"
    )
}

fn quote_value(value: &str) -> String {
    if value.contains(char::is_whitespace) || value.contains(['"', '\\']) {
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        value.to_owned()
    }
}

fn value_text(value: &str) -> String {
    if value.starts_with('"')
        && let Some(parts) = tokenize(value)
        && parts.len() <= 1
    {
        return parts.into_iter().next().unwrap_or_default();
    }
    value.to_owned()
}

fn plain_text(typing: &str) -> Option<String> {
    if !(typing.len() >= 2 && typing.starts_with('"') && typing.ends_with('"')) {
        return None;
    }
    let mut parts = tokenize(typing)?;
    (parts.len() == 1).then(|| parts.remove(0))
}

/// What the box's text means: words stay one piece until a rule starts.
fn typed_text(text: &str) -> String {
    let text = text.trim_start();
    if text.contains('"') {
        return text.to_owned();
    }
    let mut start = 0;
    for word in text.split_inclusive(char::is_whitespace) {
        if word
            .split_once(':')
            .is_some_and(|(field, _)| is_rule_field(field))
        {
            return match text[..start].trim_end() {
                "" => text.to_owned(),
                words => format!("{} {}", quote_value(words), &text[start..]),
            };
        }
        start += word.len();
    }
    quote_value(text)
}

fn finished_rule(typing: &str) -> String {
    plain_text(typing).map_or_else(|| typing.to_owned(), |text| quote_value(text.trim()))
}

fn suggestions(typing: &str) -> Vec<Suggestion> {
    if typing.starts_with('"') {
        return Vec::new();
    }
    let mut found = Vec::new();
    let listed = |items: &[(&str, usize)]| -> Vec<(String, String)> {
        items
            .iter()
            .map(|(name, count)| ((*name).to_owned(), grouped_count(*count)))
            .collect()
    };
    let fixed = |items: &[(&str, &str)]| -> Vec<(String, String)> {
        items
            .iter()
            .map(|(value, hint)| ((*value).to_owned(), (*hint).to_owned()))
            .collect()
    };
    match typing.split_once(':') {
        None => {
            for (field, hint) in FIELDS {
                if let Some(score) = fuzzy_score(field, typing) {
                    found.push((
                        score,
                        Suggestion {
                            label: (*field).to_owned(),
                            hint: (*hint).to_owned(),
                            field: true,
                        },
                    ));
                }
            }
        }
        Some((field, value)) => {
            let value = value_text(value);
            let values = match field.to_ascii_lowercase().as_str() {
                "style" => listed(STYLES),
                "genre" => listed(GENRES),
                "label" => listed(LABELS),
                "key" => (0..24)
                    .map(|index| {
                        (
                            format!(
                                "{}{}",
                                index / 2 + 1,
                                if index % 2 == 0 { "A" } else { "B" }
                            ),
                            KEYS[index].to_owned(),
                        )
                    })
                    .collect(),
                "tempo" => fixed(&[
                    ("steady", "one tempo"),
                    ("changing", "a tempo map"),
                    ("uncertain", "needs a look"),
                ]),
                "has" => fixed(&[
                    ("bpm", "a tempo"),
                    ("key", "a key"),
                    ("rating", "a rating"),
                    ("beatgrid", "a beatgrid"),
                ]),
                "added" => fixed(&[
                    ("today", ""),
                    ("7d", "the last week"),
                    ("30d", "the last month"),
                ]),
                "rating" => fixed(&[
                    (">=4", "4 or 5 stars"),
                    ("5", "5 stars"),
                    ("3..5", "3 to 5"),
                ]),
                "bpm" => fixed(&[
                    ("120..126", "a range"),
                    (">=124", "at least"),
                    ("<100", "under"),
                ]),
                "energy" | "drive" | "peak" | "mood" | "dance" | "vocals" => {
                    fixed(&[(">=70", "high"), ("40..70", "middle"), ("<=30", "low")])
                }
                _ => Vec::new(),
            };
            for (name, hint) in values {
                if let Some(score) = fuzzy_score(&name, &value) {
                    found.push((
                        score,
                        Suggestion {
                            label: name,
                            hint,
                            field: false,
                        },
                    ));
                }
            }
        }
    }
    found.sort_by_key(|(score, _)| *score);
    found
        .into_iter()
        .map(|(_, suggestion)| suggestion)
        .take(8)
        .collect()
}

fn split_rules(query: &str) -> (Vec<String>, String) {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let (mut quoted, mut escaped) = (false, false);
    for character in query.chars() {
        if escaped {
            current.push(character);
            escaped = false;
            continue;
        }
        if character == '\\' && quoted {
            escaped = true;
        } else if character == '"' {
            quoted = !quoted;
        }
        if character.is_whitespace() && !quoted {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(character);
        }
    }
    (tokens, current)
}

/// A rule as a chip's label and value: "Style" "deep house" (ui.rs:28348).
fn chip_parts(token: &str) -> (String, String) {
    let unquoted = |value: &str| value_text(value);
    match token.split_once(':') {
        Some((field, value)) if is_rule_field(field) => {
            let label = match field.to_ascii_lowercase().as_str() {
                "bpm" => "BPM".to_owned(),
                other => {
                    let mut characters = other.chars();
                    characters
                        .next()
                        .map(|first| first.to_uppercase().chain(characters).collect())
                        .unwrap_or_default()
                }
            };
            (label, unquoted(value))
        }
        _ => (String::new(), unquoted(token)),
    }
}

/// One rule as a chip: the field dim, the value bright, a quiet fill and
/// hairline; red when it does not parse (query_field.rs:843).
fn rule_chip(
    ui: &mut egui::Ui,
    pal: &Pal,
    label: &str,
    value: &str,
    valid: bool,
) -> egui::Response {
    let mut job = egui::text::LayoutJob::default();
    if !label.is_empty() {
        job.append(
            label,
            0.0,
            egui::TextFormat::simple(egui::FontId::proportional(12.0), pal.secondary),
        );
    }
    job.append(
        value,
        if label.is_empty() { 0.0 } else { 5.0 },
        egui::TextFormat::simple(medium(12.0), if valid { pal.text } else { pal.danger }),
    );
    let galley = ui.painter().layout_job(job);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(galley.size().x + 16.0, 22.0),
        egui::Sense::click(),
    );
    ui.painter().rect(
        rect,
        egui::CornerRadius::same(4),
        if response.hovered() {
            pal.active
        } else {
            pal.hover
        },
        Stroke::new(1.0, pal.line),
        egui::StrokeKind::Inside,
    );
    ui.painter().galley(
        egui::pos2(rect.left() + 8.0, rect.center().y - galley.size().y / 2.0),
        galley,
        pal.text,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A row in the suggestion list (theme.rs:4366).
fn menu_suggestion(
    ui: &mut egui::Ui,
    pal: &Pal,
    label: &str,
    hint: &str,
    highlighted: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), MENU_ROW_HEIGHT),
        egui::Sense::click(),
    );
    if highlighted {
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(5), pal.active);
    }
    let mut right = rect.right() - 10.0;
    if !hint.is_empty() {
        let galley =
            ui.painter()
                .layout_no_wrap(hint.to_owned(), egui::FontId::proportional(12.0), pal.dim);
        right -= galley.size().x;
        ui.painter().galley(
            egui::pos2(right, rect.center().y - galley.size().y / 2.0),
            galley,
            pal.dim,
        );
        right -= 16.0;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(
        label.to_owned(),
        egui::FontId::proportional(13.0),
        pal.text,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width((right - rect.left() - 10.0).max(20.0));
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        egui::pos2(rect.left() + 10.0, rect.center().y - galley.size().y / 2.0),
        galley,
        pal.text,
    );
    response
}

/// The field itself (query_field.rs:425). `query` is the whole search
/// text; finished rules are chips, the one being typed the text box.
/// Returns whether Escape cancelled it.
#[allow(clippy::too_many_lines)]
fn query_field(ui: &mut egui::Ui, pal: &Pal, id: egui::Id, query: &mut String, hint: &str) -> bool {
    let mut cancelled = false;
    let (mut tokens, mut typing) = split_rules(query);
    if (query.ends_with(char::is_whitespace) || query.is_empty())
        && !typing.is_empty()
        && tokenize(&typing).is_some()
    {
        tokens.push(std::mem::take(&mut typing));
    }
    let highlight_id = id.with("highlight");
    let mut highlight = ui
        .data_mut(|data| data.get_temp::<usize>(highlight_id))
        .unwrap_or(0);
    let edit_id = id.with("typing");
    // Read before the box draws, so Tab takes a suggestion instead of
    // moving focus on.
    let focused_before = ui.memory(|memory| memory.has_focus(edit_id));
    let early_list = if focused_before && !typing.is_empty() {
        suggestions(&typing)
    } else {
        Vec::new()
    };
    let interacting_with_suggestions = !early_list.is_empty()
        && ui
            .memory(|memory| memory.area_rect(id.with("suggestions")))
            .is_some_and(|rect| {
                ui.ctx().rect_contains_pointer(
                    egui::LayerId::new(egui::Order::Foreground, id.with("suggestions")),
                    rect,
                )
            });
    let finishable = focused_before && !typing.is_empty() && parses(&typing);
    let (key_down, key_up, key_tab, key_enter) = if focused_before {
        ui.input_mut(|input| {
            (
                !early_list.is_empty()
                    && input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                !early_list.is_empty()
                    && input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                (!early_list.is_empty() || finishable)
                    && input.consume_key(egui::Modifiers::NONE, egui::Key::Tab),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            )
        })
    } else {
        (false, false, false, false)
    };
    let mut reopen = None;
    let typing_was_empty = typing.is_empty();
    let mut caret_to_end = false;
    let mut field_rect = egui::Rect::NOTHING;
    let mut edit_focused = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
        for (index, token) in tokens.iter().enumerate() {
            let (label, value) = chip_parts(token);
            if rule_chip(ui, pal, &label, &value, parses(token))
                .on_hover_text("Click to edit")
                .clicked()
            {
                reopen = Some(index);
            }
        }
        let in_progress = !typing.is_empty();
        let known_field = typing.split_once(':').and_then(|(field, value)| {
            is_rule_field(field).then(|| {
                (
                    field.to_owned(),
                    value.to_owned(),
                    chip_parts(&format!("{field}:x")).0,
                )
            })
        });
        let chip_font = medium(12.0);
        let typed_width = |text: &str, font: egui::FontId| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font, pal.text)
                .size()
                .x
        };
        let literal_editor = known_field
            .as_ref()
            .is_some_and(|(field, value, _)| text_field(field) && tokenize(value).is_some());
        let mut value_edit = known_field
            .as_ref()
            .map_or_else(String::new, |(_, value, _)| {
                if literal_editor {
                    value_text(value)
                } else {
                    value.clone()
                }
            });
        let shown = plain_text(&typing).unwrap_or_else(|| typing.clone());
        let edit = if let Some((field, _, label)) = &known_field {
            // Once a field is chosen its name leads and only the value is typed.
            let width = typed_width(&value_edit, chip_font.clone()).max(12.0) + 4.0;
            let response = egui::Frame::new()
                .fill(pal.hover)
                .stroke(Stroke::new(1.0, pal.accent))
                .corner_radius(4)
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    ui.label(RichText::new(label).size(12.0).color(pal.secondary));
                    ui.add(
                        egui::TextEdit::singleline(&mut value_edit)
                            .id(edit_id)
                            .frame(egui::Frame::NONE)
                            .font(chip_font.clone())
                            .lock_focus(true)
                            .desired_width(width)
                            .margin(egui::Margin::ZERO),
                    )
                })
                .inner;
            if response.has_focus()
                && value_edit.is_empty()
                && ui.input(|input| input.key_pressed(egui::Key::Backspace))
                && known_field
                    .as_ref()
                    .is_some_and(|(_, value, _)| value.is_empty())
            {
                // Backspace in an empty value goes back to the field name.
                typing = field.clone();
                caret_to_end = true;
            } else {
                typing = format!(
                    "{field}:{}",
                    if literal_editor {
                        quote_value(&value_edit)
                    } else {
                        value_edit
                    }
                );
            }
            response
        } else {
            let row_left = ui.max_rect().right() - ui.cursor().left();
            let room = if row_left >= 60.0 {
                row_left
            } else {
                ui.available_width().max(60.0)
            };
            let box_width = if in_progress {
                (typed_width(&shown, egui::FontId::proportional(13.0)) + 14.0).min(room)
            } else {
                room
            };
            let mut text = shown.clone();
            let response = egui::Frame::new()
                .fill(if in_progress {
                    pal.hover
                } else {
                    Color32::TRANSPARENT
                })
                .stroke(Stroke::new(
                    1.0,
                    if in_progress {
                        pal.accent
                    } else {
                        Color32::TRANSPARENT
                    },
                ))
                .corner_radius(4)
                .inner_margin(if in_progress {
                    egui::Margin::symmetric(8, 3)
                } else {
                    egui::Margin::ZERO
                })
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut text)
                            .id(edit_id)
                            .frame(egui::Frame::NONE)
                            .hint_text(if tokens.is_empty() { hint } else { "" })
                            .font(egui::FontId::proportional(13.0))
                            .lock_focus(true)
                            .desired_width(if in_progress {
                                box_width - 16.0
                            } else {
                                box_width
                            })
                            .margin(egui::Margin::ZERO),
                    )
                })
                .inner;
            if text != shown {
                typing = typed_text(&text);
            }
            response
        };
        // Clicking the empty rest of the row starts a new rule.
        let rest_width = ui.max_rect().right() - ui.cursor().left();
        if rest_width >= 1.0 {
            let rest = ui.allocate_response(egui::vec2(rest_width, 22.0), egui::Sense::click());
            if rest.clicked() {
                edit.request_focus();
            }
        }
        field_rect = ui.min_rect();
        edit_focused = edit.has_focus();
    });
    if interacting_with_suggestions {
        ui.memory_mut(|memory| memory.request_focus(edit_id));
        edit_focused = true;
    }

    let list = if key_tab || key_down || key_up || key_enter {
        early_list
    } else if edit_focused && !typing.is_empty() {
        suggestions(&typing)
    } else {
        Vec::new()
    };
    highlight = highlight.min(list.len().saturating_sub(1));
    let mut accept = None;
    if key_enter && !list.is_empty() {
        accept = Some(highlight);
    }
    if edit_focused {
        let (escape, backspace) = ui.input(|input| {
            (
                input.key_pressed(egui::Key::Escape),
                input.key_pressed(egui::Key::Backspace),
            )
        });
        if key_down {
            highlight = (highlight + 1).min(list.len().saturating_sub(1));
        }
        if key_up {
            highlight = highlight.saturating_sub(1);
        }
        if (key_tab || key_enter) && !list.is_empty() {
            accept = Some(highlight);
        } else if (key_enter || key_tab) && finishable {
            tokens.push(finished_rule(&std::mem::take(&mut typing)));
            caret_to_end = true;
        }
        if escape {
            cancelled = true;
        }
        if backspace
            && typing_was_empty
            && typing.is_empty()
            && reopen.is_none()
            && let Some(last) = tokens.pop()
        {
            typing = last;
            caret_to_end = true;
        }
    }

    if !list.is_empty() {
        let mut clicked = None;
        egui::Area::new(id.with("suggestions"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(field_rect.left(), field_rect.bottom() + 8.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    ui.set_width(268.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (index, suggestion) in list.iter().enumerate() {
                        let label = if suggestion.field {
                            format!("{}:", suggestion.label)
                        } else {
                            suggestion.label.clone()
                        };
                        let row =
                            menu_suggestion(ui, pal, &label, &suggestion.hint, index == highlight);
                        if row.hovered() {
                            highlight = index;
                        }
                        if row.clicked() {
                            clicked = Some(index);
                        }
                    }
                });
            });
        if clicked.is_some() {
            accept = clicked;
        }
    }
    if let Some(index) = accept
        && let Some(suggestion) = list.get(index)
    {
        if suggestion.field {
            typing = format!("{}:", suggestion.label);
        } else {
            let field = typing.split_once(':').map_or("", |(field, _)| field);
            tokens.push(format!("{field}:{}", quote_value(&suggestion.label)));
            typing.clear();
        }
        highlight = 0;
        ui.memory_mut(|memory| memory.request_focus(edit_id));
        caret_to_end = true;
    }
    if let Some(index) = reopen {
        let chip = tokens.remove(index);
        if !typing.is_empty() {
            tokens.push(finished_rule(&std::mem::take(&mut typing)));
        }
        typing = chip;
        ui.memory_mut(|memory| memory.request_focus(edit_id));
        caret_to_end = true;
    }
    if caret_to_end && let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), edit_id) {
        let text = plain_text(&typing).unwrap_or_else(|| {
            typing.split_once(':').map_or_else(
                || typing.clone(),
                |(field, value)| {
                    if text_field(field) {
                        value_text(value)
                    } else {
                        value.to_owned()
                    }
                },
            )
        });
        let end = egui::text::CCursor::new(text.chars().count());
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(end)));
        state.store(ui.ctx(), edit_id);
    }
    ui.data_mut(|data| data.insert_temp(highlight_id, highlight));

    // A space after a rule finishes it; words keep theirs in quotes.
    let (typed_tokens, rest) = split_rules(&typing);
    let finished = typing.ends_with(char::is_whitespace) && tokenize(&rest).is_some();
    tokens.extend(typed_tokens);
    let mut rebuilt = tokens.join(" ");
    if !rest.is_empty() {
        if !rebuilt.is_empty() {
            rebuilt.push(' ');
        }
        rebuilt.push_str(&rest);
        if finished {
            rebuilt.push(' ');
        }
    } else if !rebuilt.is_empty() {
        rebuilt.push(' ');
    }
    if rebuilt != *query {
        *query = rebuilt;
    }
    cancelled
}

/// A painted icon button, as Solco's `section_icon_button`.
fn icon_button(ui: &mut egui::Ui, pal: &Pal, icon: Icon, tip: &str, enabled: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(24.0, 24.0),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    if enabled && response.hovered() {
        ui.painter().rect_filled(rect, 5, pal.hover);
    }
    icon_at(
        ui,
        icon,
        rect.center(),
        14.0,
        if enabled { pal.secondary } else { pal.faint },
    );
    response.on_hover_text(tip).clicked() && enabled
}

fn show(ui: &mut egui::Ui, all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    let state = &mut all.specimens.solco.query;
    section(
        ui,
        "Search field: type `en`, Tab, `>=7`, space; Backspace reopens",
        |ui| {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width().min(560.0));
                egui::Frame::new()
                    .fill(pal.surface)
                    .stroke(Stroke::new(1.0, pal.line))
                    .corner_radius(7)
                    .inner_margin(egui::Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            icon_at(
                                ui,
                                Icon::Search,
                                ui.cursor().min + egui::vec2(7.0, 11.0),
                                14.0,
                                pal.dim,
                            );
                            ui.add_space(20.0);
                            query_field(
                                ui,
                                &pal,
                                egui::Id::unique("solco-search"),
                                &mut state.search,
                                "Search, or style:disco bpm:120..126",
                            );
                        });
                    });
            });
        },
    );
    section(
        ui,
        "Smart playlist rules: an invalid rule shows red",
        |ui| {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width().min(560.0));
                let valid = !state.rules.trim().is_empty() && parses(&state.rules);
                egui::Frame::new()
                    .fill(pal.surface)
                    .stroke(Stroke::new(1.0, pal.accent))
                    .corner_radius(7)
                    .inner_margin(egui::Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            icon_at(
                                ui,
                                Icon::Filter,
                                ui.cursor().min + egui::vec2(7.0, 11.0),
                                14.0,
                                pal.accent,
                            );
                            ui.add_space(14.0);
                            let width = (ui.available_width() - 60.0).max(80.0);
                            let cancelled = ui
                                .allocate_ui_with_layout(
                                    egui::vec2(width, 160.0),
                                    egui::Layout::left_to_right(egui::Align::Min)
                                        .with_main_wrap(true),
                                    |ui| {
                                        ui.set_min_width(width);
                                        query_field(
                                            ui,
                                            &pal,
                                            egui::Id::unique("solco-rules"),
                                            &mut state.rules,
                                            "style:disco bpm:118..124 energy:>=65",
                                        )
                                    },
                                )
                                .inner;
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    if icon_button(ui, &pal, Icon::X, "Cancel · Esc", true)
                                        || cancelled
                                    {
                                        state.rules = State::default().rules;
                                    }
                                    icon_button(ui, &pal, Icon::Check, "Save · Enter", valid);
                                },
                            );
                        });
                    });
            });
        },
    );
    section(ui, "Chips", |ui| {
        rule_chip(ui, &pal, "Style", "deep house", true);
        rule_chip(ui, &pal, "BPM", "120..126", true);
        rule_chip(ui, &pal, "Energy", ">=65", true);
        rule_chip(ui, &pal, "", "lantern", true);
        rule_chip(ui, &pal, "BPM", "fast", false);
    });
}
