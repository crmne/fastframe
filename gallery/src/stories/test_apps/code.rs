//! A code tool: a toolbar with a breadcrumb, a dock holding a file tree,
//! an editor, a diff and a problems list, and a status bar.

use eframe::egui;
use fastframe_ui::{
    Breadcrumb, Button, DropdownButton, Label, List, ListState, Separator, Size, StatusBar,
    TextRole, TitleBar, Toolbar, Tree, TreeItem, TreeState, tokens,
};
use fastframe_ui_diff::{Diff, DiffDocument};
use fastframe_ui_dock::{Dock, DockState, NodeIndex, TabViewer};
use fastframe_ui_editor::{
    CodeEditor, CodeEditorStyle, EditorColors, Language, TokenKind, code_editor_styles,
};

use super::super::Story;
use super::{Probe, TestApp};

pub(crate) const APP: TestApp = TestApp {
    name: "Code",
    slug: "test-code",
    click: None,
    draw,
};

pub(crate) const STORY: Story = Story {
    name: "Code",
    slug: "test-code",
    description: "A code tool: a dock with a file tree, an editor, a diff and problems, and a status bar.",
    show: |ui, state| super::window(ui, state, &APP),
};

const SOURCE: &str = r#"//! Counts the words in a file.

use std::collections::BTreeMap;

/// How often each word appears in `text`, ignoring case.
pub fn count(text: &str) -> BTreeMap<String, usize> {
    let mut words = BTreeMap::new();
    for word in text.split_whitespace() {
        let word = word.to_lowercase();
        *words.entry(word).or_insert(0) += 1;
    }
    words
}

#[cfg(test)]
mod tests {
    #[test]
    fn counts_each_word_once_per_use() {
        let words = super::count("a b a");
        assert_eq!(words["a"], 2);
    }
}
"#;

const OLD: &str = "pub fn count(text: &str) -> usize {\n    text.split(' ').count()\n}\n";
const NEW: &str = "pub fn count(text: &str) -> usize {\n    text.split_whitespace().count()\n}\n\npub fn is_empty(text: &str) -> bool {\n    count(text) == 0\n}\n";

/// What a dock tab shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pane {
    Files,
    Editor,
    Changes,
    Problems,
}

impl Pane {
    fn title(self) -> &'static str {
        match self {
            Self::Files => "Files",
            Self::Editor => "count.rs",
            Self::Changes => "Changes",
            Self::Problems => "Problems",
        }
    }
}

pub(crate) struct State {
    dock: DockState<Pane>,
    source: String,
    diff: DiffDocument,
    tree: TreeState,
    items: Vec<TreeItem>,
    problems: ListState,
}

impl Default for State {
    fn default() -> Self {
        let mut dock = DockState::new(vec![Pane::Editor, Pane::Changes]);
        let surface = dock.main_surface_mut();
        let [editor, _files] = surface.split_left(NodeIndex::root(), 0.24, vec![Pane::Files]);
        surface.split_below(editor, 0.72, vec![Pane::Problems]);
        let items = vec![
            TreeItem::new("src", "src").children([
                TreeItem::new("src/count.rs", "count.rs"),
                TreeItem::new("src/lib.rs", "lib.rs"),
                TreeItem::new("src/cli", "cli").children([
                    TreeItem::new("src/cli/args.rs", "args.rs"),
                    TreeItem::new("src/cli/main.rs", "main.rs"),
                ]),
            ]),
            TreeItem::new("tests", "tests").children([TreeItem::new("tests/words.rs", "words.rs")]),
            TreeItem::new("Cargo.toml", "Cargo.toml"),
            TreeItem::new("README.md", "README.md"),
        ];
        let mut tree = TreeState::default();
        tree.expand("src");
        tree.expand("src/cli");
        tree.selected = Some("src/count.rs".to_owned());
        Self {
            dock,
            source: SOURCE.to_owned(),
            diff: DiffDocument::new(OLD, NEW),
            tree,
            items,
            problems: ListState::default(),
        }
    }
}

const PROBLEMS: [(&str, &str); 3] = [
    ("warning", "unused import: `BTreeMap` in lib.rs:3"),
    ("warning", "function `is_empty` is never used, count.rs:5"),
    ("note", "consider `chars().count()` for Unicode, count.rs:2"),
];

/// The editor as an IDE's pane shows it: the look's syntax colours, with
/// no outline of its own, since the pane's edges already frame it.
struct InPane;

impl CodeEditorStyle for InPane {
    fn token_color(&self, theme: &fastframe_ui::Tokens, kind: TokenKind) -> egui::Color32 {
        code_editor_styles::Themed.token_color(theme, kind)
    }

    fn colors(&self, theme: &fastframe_ui::Tokens) -> EditorColors {
        EditorColors {
            border: egui::Color32::TRANSPARENT,
            focused_border: egui::Color32::TRANSPARENT,
            ..EditorColors::from_theme(theme)
        }
    }
}

struct Panes<'a> {
    source: &'a mut String,
    diff: &'a mut DiffDocument,
    tree: &'a mut TreeState,
    items: &'a [TreeItem],
    problems: &'a mut ListState,
    probe: &'a mut Probe,
}

impl TabViewer for Panes<'_> {
    type Tab = Pane;

    fn id(&mut self, tab: &mut Pane) -> egui::Id {
        egui::Id::unique(tab.title())
    }

    fn title(&mut self, tab: &mut Pane) -> egui::WidgetText {
        tab.title().into()
    }

    // The tree's and the list's rows sit in from the pane's sides and
    // pad their own tops, and the editor and the diff run edge to edge
    // with their line numbers at the pane's start, as in an IDE: padded
    // again by the dock, everything would start twice as far in as the
    // tabs, and the first rows a gap below them.
    fn tab_style_override(
        &self,
        tab: &Pane,
        style: &fastframe_ui_dock::egui_dock::TabStyle,
    ) -> Option<fastframe_ui_dock::egui_dock::TabStyle> {
        let mut style = fastframe_ui_dock::flush_sides(style);
        style.tab_body.inner_margin.top = 0;
        if matches!(tab, Pane::Editor | Pane::Changes) {
            style.tab_body.inner_margin = egui::Margin::ZERO;
        }
        Some(style)
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Pane) {
        let spacing = tokens(ui.ctx()).shape.spacing;
        match tab {
            Pane::Files => {
                Tree::new(self.tree, self.items)
                    .id_salt("test-code-files")
                    .accessibility_label("Files")
                    .show(ui);
            }
            Pane::Editor => {
                CodeEditor::new(self.source)
                    .id_salt("test-code-editor")
                    .style(&InPane)
                    .language(Language::Rust)
                    .max_height(ui.available_height())
                    .show(ui);
            }
            Pane::Changes => {
                Diff::new(self.diff)
                    .id_salt("test-code-diff")
                    .max_height(ui.available_height())
                    .show(ui);
            }
            Pane::Problems => {
                let muted = tokens(ui.ctx()).muted_foreground;
                List::new(self.problems, PROBLEMS.len())
                    .id_salt("test-code-problems")
                    .accessibility_label("Problems")
                    .show(ui, |ui, row| {
                        let (kind, text) = PROBLEMS[row.index.row];
                        ui.spacing_mut().item_spacing.x = spacing.small;
                        // The severities share one column, as wide as the
                        // widest, so the messages start in one line.
                        let caption = tokens(ui.ctx()).shape.type_scale.caption.font_id(ui.ctx());
                        let column = PROBLEMS
                            .iter()
                            .map(|(kind, _)| {
                                ui.painter()
                                    .layout_no_wrap((*kind).to_owned(), caption.clone(), muted)
                                    .size()
                                    .x
                            })
                            .fold(0.0, f32::max)
                            .ceil();
                        let kind = ui.add(Label::new(kind).font(TextRole::Caption).color(muted));
                        ui.add_space((column - kind.rect.width()).max(0.0));
                        let text = ui.add(Label::new(text));
                        self.probe
                            .capitals(format!("problem {}", row.index.row), [&kind, &text]);
                        self.probe.left_edge("problem messages", &text);
                    });
            }
        }
    }
}

fn draw(ui: &mut egui::Ui, state: &mut super::State, probe: &mut Probe) {
    let state = &mut state.code;
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    TitleBar::new().title("Code").show(ui, |bar| {
        bar.center(|ui| {
            ui.add(Label::new("words, main").font(TextRole::Subheadline));
        });
    });
    let toolbar = Toolbar::new().size(Size::Small).show(ui, |bar| {
        let ui = bar.ui();
        let trail = Breadcrumb::new()
            .item("words")
            .item("src")
            .item("count.rs")
            .show(ui)
            .response;
        bar.right(|bar| {
            let test = bar.button(Button::new("Test"));
            let run =
                DropdownButton::split(Button::primary("Run").small()).show(bar.ui(), |menu| {
                    menu.item("Run release");
                    menu.item("Run with arguments");
                });
            probe.bar("code toolbar", [&test, &run.response]);
            [trail, run.caret]
        })
    });
    probe.bar_edges("toolbar", toolbar.response.rect, &toolbar.inner);
    let body = ui.available_rect_before_wrap();
    let status_height = tokens(ui.ctx()).shape.metrics.status_bar.height;
    let dock =
        egui::Rect::from_min_max(body.min, egui::pos2(body.max.x, body.max.y - status_height));
    let mut dock_ui = ui.new_child(egui::UiBuilder::new().max_rect(dock));
    let mut panes = Panes {
        source: &mut state.source,
        diff: &mut state.diff,
        tree: &mut state.tree,
        items: &state.items,
        problems: &mut state.problems,
        probe,
    };
    Dock::new(&mut state.dock)
        .id_salt("test-code-dock")
        .show(&mut dock_ui, &mut panes);
    let status = egui::Rect::from_min_max(egui::pos2(body.min.x, dock.max.y), body.max);
    let mut status_ui = ui.new_child(egui::UiBuilder::new().max_rect(status));
    let status = StatusBar::new()
        .label("Editor status")
        .show(&mut status_ui, |bar| {
            let branch = bar.left(|ui| {
                let branch = ui.add(Button::ghost("main").xsmall());
                ui.add(Separator::vertical().length(12.0));
                let problems = ui.add(Label::new("2 warnings"));
                probe.centred("status left", [&branch, &problems]);
                branch
            });
            bar.right(|ui| {
                let line = ui.add(Button::ghost("Ln 7, Col 18").xsmall());
                let encoding = ui.add(Button::ghost("UTF-8").xsmall());
                let language = ui.add(Button::ghost("Rust").xsmall());
                probe.bar("status right", [&line, &encoding, &language]);
                [branch, language]
            })
        });
    probe.bar_edges("status bar", status.response.rect, &status.inner);
}
