//! Code editor: line numbers, syntax colours and find, from
//! fastframe-ui-editor.
use eframe::egui;
use fastframe_ui::{Button, Tokens};
use fastframe_ui_editor::{
    CodeEditor, CodeEditorStyle, CodeEditorUiExt, EditorColors, Language, TokenKind,
    code_editor_styles,
};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Code editor",
    slug: "code-editor",
    description: "Edits code with line numbers, syntax colours for common languages, the current line highlighted and find, from the fastframe-ui-editor crate.",
    show,
};

const RUST: &str = r#"use std::collections::HashMap;

/// Counts how often each word appears.
pub fn word_counts(text: &str) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for word in text.split_whitespace() {
        *counts.entry(word.to_lowercase()).or_insert(0) += 1;
    }
    counts
}

fn main() {
    let counts = word_counts("the cat and the hat");
    println!("{} distinct words", counts.len()); // 4
}
"#;

const SAMPLES: [(Language, &str); 7] = [
    (
        Language::Python,
        "@dataclass\nclass Track:\n    title: str\n    plays: int = 0\n\n    def play(self) -> None:\n        \"\"\"Counts one more play.\"\"\"\n        self.plays += 1  # saved later\n",
    ),
    (
        Language::Ruby,
        "class Chat < ApplicationRecord\n  has_many :messages\n\n  def ask(question)\n    @asked = true\n    messages.create!(role: :user, content: question)\n  end\nend\n",
    ),
    (
        Language::JavaScript,
        "export async function load(url) {\n  const response = await fetch(url);\n  if (!response.ok) throw new Error(`HTTP ${response.status}`);\n  return response.json(); // parsed\n}\n",
    ),
    (
        Language::Json,
        "{\n  \"name\": \"fastframe\",\n  \"version\": \"0.17.1\",\n  \"private\": true,\n  \"workers\": 4\n}\n",
    ),
    (
        Language::Toml,
        "[package]\nname = \"fastframe-ui-editor\"\nversion.workspace = true\n\n[dependencies]\negui = { version = \"0.38\", default-features = false } # no fonts\n",
    ),
    (
        Language::Yaml,
        "name: CI\non:\n  push:\n    branches: [main]\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo test --locked  # everything\n",
    ),
    (
        Language::Shell,
        "#!/usr/bin/env bash\nset -euo pipefail\nfor file in \"$@\"; do\n  if [ -f \"$file\" ]; then\n    echo \"${file}: $(wc -l < \"$file\") lines\"\n  fi\ndone\n",
    ),
];

pub(crate) struct State {
    rust: String,
    language: usize,
    samples: Vec<String>,
    find: String,
    find_opened: bool,
    readonly: String,
    monochrome: String,
    long: String,
    own: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            rust: RUST.to_owned(),
            language: 0,
            samples: SAMPLES.iter().map(|(_, text)| (*text).to_owned()).collect(),
            find: RUST.to_owned(),
            find_opened: false,
            readonly: RUST.to_owned(),
            monochrome: RUST.to_owned(),
            long: (1..=3_000)
                .map(|n| format!("    let value_{n} = compute({n}, &table); // step {n}\n"))
                .collect(),
            own: SAMPLES[0].1.to_owned(),
        }
    }
}

// docs:begin custom-style
/// Green on black, as a terminal: the editor still edits, finds and
/// numbers its lines; the style only picks colours.
struct Terminal;

impl CodeEditorStyle for Terminal {
    fn token_color(&self, _theme: &Tokens, kind: TokenKind) -> egui::Color32 {
        match kind {
            TokenKind::Comment => egui::Color32::from_rgb(60, 140, 60),
            TokenKind::Keyword | TokenKind::Function => egui::Color32::from_rgb(140, 255, 140),
            _ => egui::Color32::from_rgb(60, 220, 60),
        }
    }

    fn colors(&self, theme: &Tokens) -> EditorColors {
        EditorColors {
            background: egui::Color32::from_rgb(8, 12, 8),
            gutter: egui::Color32::from_rgb(8, 12, 8),
            line_number: egui::Color32::from_rgb(40, 100, 40),
            current_line_number: egui::Color32::from_rgb(60, 220, 60),
            current_line: egui::Color32::from_rgb(16, 32, 16),
            ..EditorColors::from_theme(theme)
        }
    }
}
// docs:end

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.code_editor;
    let width = ui.available_width().min(720.0);

    section(ui, "Rust", |ui| {
        // docs:begin rust
        ui.vertical(|ui| {
            ui.set_width(width);
            CodeEditor::new(&mut state.rust)
                .id_salt("rust")
                .language(Language::Rust)
                .show(ui);
        });
        // docs:end
    });

    section(ui, "Languages", |ui| {
        // docs:begin languages
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.horizontal_wrapped(|ui| {
                for (index, (language, _)) in SAMPLES.iter().enumerate() {
                    let button = Button::new(language.name())
                        .small()
                        .selected(state.language == index);
                    if ui.add(button).clicked() {
                        state.language = index;
                    }
                }
            });
            ui.add_space(8.0);
            let (language, _) = SAMPLES[state.language];
            CodeEditor::new(&mut state.samples[state.language])
                .id_salt(("sample", state.language))
                .language(language)
                .rows(9)
                .show(ui);
        });
        // docs:end
    });

    section(ui, "Find", |ui| {
        // docs:begin find
        ui.vertical(|ui| {
            ui.set_width(width);
            let open = ui.add(Button::new("Find (Ctrl+F)").small()).clicked();
            ui.add_space(8.0);
            // Opens once by itself, so the bar shows here.
            let first = !std::mem::replace(&mut state.find_opened, true);
            CodeEditor::new(&mut state.find)
                .id_salt("find")
                .language(Language::Rust)
                .open_find(open || first)
                .show(ui);
        });
        // docs:end
    });

    section(ui, "Read only", |ui| {
        // docs:begin readonly
        ui.vertical(|ui| {
            ui.set_width(width);
            CodeEditor::new(&mut state.readonly)
                .id_salt("readonly")
                .language(Language::Rust)
                .readonly(true)
                .rows(4)
                .max_height(160.0)
                .show(ui);
        });
        // docs:end
    });

    section(ui, "Three thousand lines", |ui| {
        // docs:begin long
        ui.vertical(|ui| {
            ui.set_width(width);
            CodeEditor::new(&mut state.long)
                .id_salt("long")
                .language(Language::Rust)
                .max_height(240.0)
                .show(ui);
        });
        // docs:end
    });

    section(ui, "Monochrome style, from the environment", |ui| {
        // docs:begin monochrome
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.code_editor_style(code_editor_styles::Monochrome, |ui| {
                CodeEditor::new(&mut state.monochrome)
                    .id_salt("monochrome")
                    .language(Language::Rust)
                    .rows(6)
                    .max_height(200.0)
                    .show(ui);
            });
        });
        // docs:end
    });

    section(ui, "Your own style", |ui| {
        // docs:begin your-own
        ui.vertical(|ui| {
            ui.set_width(width);
            CodeEditor::new(&mut state.own)
                .id_salt("own")
                .language(Language::Python)
                .style(&Terminal)
                .rows(8)
                .show(ui);
        });
        // docs:end
    });
}
