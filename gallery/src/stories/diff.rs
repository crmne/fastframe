//! Diff: two texts compared line by line, from fastframe-ui-diff.
use eframe::egui;
use fastframe_ui::{Button, tokens};
use fastframe_ui_diff::{
    Diff, DiffDocument, DiffLayout, DiffRowConfiguration, DiffRowKind, DiffStyle, DiffUiExt,
    diff_styles,
};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Diff",
    slug: "diff",
    description: "Two texts compared line by line, unified or side by side, the changed words highlighted and unchanged runs folded, from the fastframe-ui-diff crate.",
    show,
};

const OLD: &str = r#"use std::collections::HashMap;

/// Counts how often each word appears.
pub fn word_counts(text: &str) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for word in text.split_whitespace() {
        *counts.entry(word.to_string()).or_insert(0) += 1;
    }
    counts
}

/// The most common word, if any.
pub fn most_common(text: &str) -> Option<String> {
    let counts = word_counts(text);
    counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(word, _)| word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_words() {
        let counts = word_counts("a b a");
        assert_eq!(counts["a"], 2);
        assert_eq!(counts["b"], 1);
    }

    #[test]
    fn finds_the_most_common_word() {
        assert_eq!(most_common("a b a").as_deref(), Some("a"));
    }

    #[test]
    fn has_no_most_common_word_in_empty_text() {
        assert_eq!(most_common(""), None);
    }
}
"#;

const NEW: &str = r#"use std::collections::BTreeMap;

/// Counts how often each word appears, ignoring case.
pub fn word_counts(text: &str) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for word in text.split_whitespace() {
        let word = word.to_lowercase();
        *counts.entry(word).or_insert(0) += 1;
    }
    counts
}

/// The most common word, if any.
pub fn most_common(text: &str) -> Option<String> {
    let counts = word_counts(text);
    counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(word, _)| word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_words() {
        let counts = word_counts("a b A");
        assert_eq!(counts["a"], 2);
        assert_eq!(counts["b"], 1);
    }

    #[test]
    fn finds_the_most_common_word() {
        assert_eq!(most_common("a b a").as_deref(), Some("a"));
    }

    #[test]
    fn has_no_most_common_word_in_empty_text() {
        assert_eq!(most_common(""), None);
    }
}
"#;

pub(crate) struct State {
    document: DiffDocument,
    side_by_side: DiffDocument,
    long: DiffDocument,
    gutter: DiffDocument,
    own: DiffDocument,
}

impl Default for State {
    fn default() -> Self {
        Self {
            document: DiffDocument::new(OLD, NEW),
            side_by_side: DiffDocument::new(OLD, NEW),
            long: long_document(),
            gutter: DiffDocument::new(OLD, NEW),
            own: DiffDocument::new(OLD, NEW),
        }
    }
}

/// Five thousand lines with a change every few hundred.
fn long_document() -> DiffDocument {
    let old: String = (1..=5_000)
        .map(|n| format!("    let value_{n} = compute({n}, &table);\n"))
        .collect();
    let new: String = (1..=5_000)
        .map(|n| {
            if n % 250 == 0 {
                format!("    let value_{n} = recompute({n}, &table)?;\n")
            } else {
                format!("    let value_{n} = compute({n}, &table);\n")
            }
        })
        .collect();
    DiffDocument::new(old, new)
}

// docs:begin custom-style
/// Changed lines in their colour, nothing behind them, and a dotted rule
/// for folds: a few lines, because the view still lays out the rows,
/// measures the gutter and opens folds.
struct Ink;

impl DiffStyle for Ink {
    fn paint(&self, ui: &egui::Ui, row: &DiffRowConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let colour = match row.kind {
            DiffRowKind::Inserted => theme.success.background,
            DiffRowKind::Deleted => theme.danger.background,
            _ => theme.foreground,
        };
        row.paint_line_numbers(theme.muted_foreground);
        row.paint_marker(colour);
        row.paint_text(ui, colour, None);
        if row.kind == DiffRowKind::Folded {
            row.painter().hline(
                row.rect.x_range(),
                row.rect.center().y,
                egui::Stroke::new(1.0, theme.border),
            );
            row.paint_fold(theme.muted_foreground);
        }
    }
}
// docs:end

fn summary(ui: &mut egui::Ui, document: &DiffDocument) {
    let theme = tokens(ui.ctx());
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!("+{}", document.insertions()))
                .color(theme.success.background),
        );
        ui.label(
            egui::RichText::new(format!("-{}", document.deletions()))
                .color(theme.danger.background),
        );
    });
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.diff;
    let width = ui.available_width().min(760.0);

    section(ui, "Unified", |ui| {
        // docs:begin unified
        ui.vertical(|ui| {
            ui.set_width(width);
            summary(ui, &state.document);
            Diff::new(&mut state.document)
                .id_salt("unified")
                .max_height(320.0)
                .show(ui);
        });
        // docs:end
    });

    section(ui, "Side by side", |ui| {
        // docs:begin side-by-side
        ui.vertical(|ui| {
            ui.set_width(width);
            Diff::new(&mut state.side_by_side)
                .id_salt("side-by-side")
                .layout(DiffLayout::SideBySide)
                .max_height(320.0)
                .show(ui);
        });
        // docs:end
    });

    section(ui, "Five thousand lines", |ui| {
        // docs:begin long
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                summary(ui, &state.long);
                if ui.add(Button::new("Expand all").small()).clicked() {
                    state.long.expand_all();
                }
                if ui.add(Button::new("Collapse all").small()).clicked() {
                    state.long.collapse_all();
                }
            });
            Diff::new(&mut state.long)
                .id_salt("long")
                .max_height(320.0)
                .show(ui);
        });
        // docs:end
    });

    section(ui, "Gutter style, from the environment", |ui| {
        // docs:begin gutter
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.diff_style(diff_styles::Gutter, |ui| {
                Diff::new(&mut state.gutter)
                    .id_salt("gutter")
                    .max_height(240.0)
                    .show(ui);
            });
        });
        // docs:end
    });

    section(ui, "Your own style", |ui| {
        // docs:begin your-own
        ui.vertical(|ui| {
            ui.set_width(width);
            Diff::new(&mut state.own)
                .id_salt("own")
                .style(&Ink)
                .max_height(240.0)
                .show(ui);
        });
        // docs:end
    });
}
