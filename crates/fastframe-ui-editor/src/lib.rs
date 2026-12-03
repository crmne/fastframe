//! A code editor for [fastframe-ui](https://docs.rs/fastframe-ui): line
//! numbers, syntax colours for a handful of common languages, the current
//! line highlighted, and find, in the theme's colours.
//!
//! It is egui's own multi-line `TextEdit`, so the cursor, selection, the
//! clipboard, undo and IME work as in any egui field, with a small
//! highlighter of its own (see [`Language`]) instead of a grammar engine:
//! syntect would add 1.4 MB to a browser build to colour a few languages
//! a little better.
//!
//! ```
//! # fn ui(ui: &mut egui::Ui, code: &mut String) {
//! use fastframe_ui_editor::{CodeEditor, Language};
//!
//! CodeEditor::new(code)
//!     .language(Language::Rust)
//!     .max_height(320.0)
//!     .show(ui);
//! # }
//! ```
//!
//! Press Ctrl+F (Cmd+F on a Mac) in the editor to find: Enter and
//! Shift+Enter move between matches, Escape closes the bar.
//!
//! As in fastframe-ui, the editor says what it edits and a
//! [`CodeEditorStyle`] picks its colours: set one for an editor with
//! [`CodeEditor::style`], or for every editor in a part of the window with
//! [`CodeEditorUiExt::code_editor_style`].

#![warn(missing_debug_implementations)]

mod highlight;

use std::ops::Range;
use std::sync::{Arc, Mutex};

use egui::text::{CCursor, CCursorRange, CharIndex, LayoutJob, LayoutSection, TextFormat};
use egui::text_edit::TextEditState;
use egui::{
    Align, Align2, Color32, FontId, Galley, Id, Key, KeyboardShortcut, Margin, Modifiers, Rect,
    Response, Sense, Shape, Stroke, StrokeKind, TextBuffer, Ui, Vec2, pos2, vec2,
};
use fastframe_ui::environment::{self, Key as EnvironmentKey};
use fastframe_ui::{Icon, Input, Scrollable, Size, Tokens};

pub use highlight::{Language, TokenKind, tokens};

/// The colours of an editor's parts, from its [`CodeEditorStyle`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EditorColors {
    /// Behind the text.
    pub background: Color32,
    /// The outline.
    pub border: Color32,
    /// The outline while the editor has the keyboard.
    pub focused_border: Color32,
    /// Behind the line numbers.
    pub gutter: Color32,
    /// The line numbers.
    pub line_number: Color32,
    /// The current line's number.
    pub current_line_number: Color32,
    /// Behind the line the cursor is on.
    pub current_line: Color32,
    /// Behind each match while finding.
    pub find_match: Color32,
    /// Behind the match the find bar is on.
    pub current_match: Color32,
}

impl EditorColors {
    /// The colours fastframe-ui's own fields use: the theme's background
    /// and input border, muted line numbers, and a faint accent for the
    /// current line.
    #[must_use]
    pub fn from_theme(theme: &Tokens) -> Self {
        Self {
            background: theme.background,
            border: theme.input,
            focused_border: theme.ring,
            gutter: theme.background,
            line_number: theme.muted_foreground,
            current_line_number: theme.foreground,
            current_line: theme.muted.gamma_multiply(0.7),
            find_match: theme.warning.background.gamma_multiply(0.3),
            current_match: theme.warning.background.gamma_multiply(0.7),
        }
    }
}

/// Picks an editor's colours: the syntax colours and its parts', like
/// fastframe-ui's styles decide how a component looks.
///
/// The editor does everything else: egui's `TextEdit` draws the text, the
/// cursor and the selection, and the editor lays out the gutter, the
/// current line and the find bar around it. Both methods are called once a
/// frame; the highlighted text is cached until the text, the language or a
/// colour changes.
///
/// ```
/// use egui::Color32;
/// use fastframe_ui::Tokens;
/// use fastframe_ui_editor::{CodeEditorStyle, TokenKind};
///
/// /// Green on black, comments dimmed.
/// struct Terminal;
///
/// impl CodeEditorStyle for Terminal {
///     fn token_color(&self, _theme: &Tokens, kind: TokenKind) -> Color32 {
///         match kind {
///             TokenKind::Comment => Color32::from_rgb(0, 120, 0),
///             _ => Color32::from_rgb(0, 230, 0),
///         }
///     }
///
///     fn colors(&self, theme: &Tokens) -> fastframe_ui_editor::EditorColors {
///         fastframe_ui_editor::EditorColors {
///             background: Color32::BLACK,
///             gutter: Color32::BLACK,
///             ..fastframe_ui_editor::EditorColors::from_theme(theme)
///         }
///     }
/// }
/// ```
pub trait CodeEditorStyle: Send + Sync + std::any::Any {
    /// The colour text of this kind is drawn in.
    fn token_color(&self, theme: &Tokens, kind: TokenKind) -> Color32;

    /// The colours of the editor's parts.
    fn colors(&self, theme: &Tokens) -> EditorColors {
        EditorColors::from_theme(theme)
    }
}

/// The editor styles that come with the crate.
pub mod code_editor_styles {
    use egui::Color32;
    use fastframe_ui::Tokens;

    use super::{CodeEditorStyle, TokenKind};

    /// Syntax colours from the theme's hues: keywords magenta, strings
    /// green, numbers and constants yellow, types cyan, calls blue,
    /// comments muted. The default.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Themed;

    /// No syntax colours: the text in the theme's foreground, comments
    /// muted and keywords a little stronger, for prose and quiet panes.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Monochrome;

    impl CodeEditorStyle for Themed {
        fn token_color(&self, theme: &Tokens, kind: TokenKind) -> Color32 {
            let hues = &theme.hues;
            // The light variants read on dark backgrounds, the full ones
            // on light backgrounds.
            let pick = |full: Color32, light: Color32| if theme.dark { light } else { full };
            match kind {
                TokenKind::Plain => theme.foreground,
                TokenKind::Keyword => pick(hues.magenta, hues.magenta_light),
                TokenKind::Type => pick(hues.cyan, hues.cyan_light),
                TokenKind::Function => pick(hues.blue, hues.blue_light),
                TokenKind::Property => pick(hues.red, hues.red_light),
                TokenKind::String => pick(hues.green, hues.green_light),
                TokenKind::Number | TokenKind::Constant => pick(hues.yellow, hues.yellow_light),
                TokenKind::Comment => theme.muted_foreground,
                TokenKind::Punctuation => theme.foreground.gamma_multiply(0.75),
            }
        }
    }

    impl CodeEditorStyle for Monochrome {
        fn token_color(&self, theme: &Tokens, kind: TokenKind) -> Color32 {
            match kind {
                TokenKind::Comment => theme.muted_foreground,
                TokenKind::Punctuation => theme.foreground.gamma_multiply(0.75),
                _ => theme.foreground,
            }
        }
    }
}

/// The key of the [`CodeEditorStyle`] set around a point, so an app's
/// [`Look`](fastframe_ui::Look) can give one:
/// `look.replace(code_editor_styles::Themed, ..)`.
#[derive(Debug)]
pub struct CodeEditorStyleKey;

impl EnvironmentKey for CodeEditorStyleKey {
    type Value = Arc<dyn CodeEditorStyle>;
    const NAME: &'static str = "fastframe-ui-editor-env-code-editor-style";
}

impl environment::StyleKey for CodeEditorStyleKey {
    type Style = dyn CodeEditorStyle;

    fn type_of(style: &Self::Style) -> std::any::TypeId {
        let style: &dyn std::any::Any = style;
        style.type_id()
    }
}

impl<S: CodeEditorStyle> environment::Holds<S> for CodeEditorStyleKey {
    fn hold(style: S) -> Arc<dyn CodeEditorStyle> {
        Arc::new(style)
    }
}

impl environment::BuiltInStyle for code_editor_styles::Themed {
    type Key = CodeEditorStyleKey;
}

impl environment::BuiltInStyle for code_editor_styles::Monochrome {
    type Key = CodeEditorStyleKey;
}

/// Sets the code editor style for a part of the window.
pub trait CodeEditorUiExt {
    /// Draws every [`CodeEditor`] inside `add_contents` that does not
    /// choose a style of its own with [`CodeEditor::style`].
    fn code_editor_style<R>(
        &mut self,
        style: impl CodeEditorStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;
}

impl CodeEditorUiExt for Ui {
    fn code_editor_style<R>(
        &mut self,
        style: impl CodeEditorStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        environment::with::<CodeEditorStyleKey, R>(self, Arc::new(style), add_contents)
    }
}

/// The find bar's words, for apps that translate them. They borrow the
/// app's strings, so giving them each frame allocates nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FindLabels<'a> {
    /// The field's placeholder.
    pub placeholder: &'a str,
    /// Shown when nothing matches.
    pub no_results: &'a str,
    /// Between the current match's number and the count: "3 of 12".
    pub of: &'a str,
    /// The previous-match button, for screen readers.
    pub previous: &'a str,
    /// The next-match button, for screen readers.
    pub next: &'a str,
    /// The close button, for screen readers.
    pub close: &'a str,
}

impl FindLabels<'static> {
    /// The English words, which an editor without
    /// [`find_labels`](CodeEditor::find_labels) shows.
    pub const ENGLISH: Self = Self {
        placeholder: "Find",
        no_results: "No results",
        of: "of",
        previous: "Previous match",
        next: "Next match",
        close: "Close find",
    };
}

impl Default for FindLabels<'static> {
    fn default() -> Self {
        Self::ENGLISH
    }
}

/// What a [`CodeEditor`] did this frame.
#[derive(Clone, Debug)]
pub struct CodeEditorResponse {
    /// The text field's response: `changed()` when the text changed,
    /// `has_focus()` while it has the keyboard.
    pub response: Response,
    /// The cursor's line and column, from 0, while there is a cursor.
    pub cursor: Option<(usize, usize)>,
    /// Whether the find bar is open.
    pub finding: bool,
}

/// Matches the find bar shows at most, so a one-letter search in a large
/// file stays quick.
const MAX_MATCHES: usize = 10_000;

/// Space either side of the line numbers, in points.
const GUTTER_PADDING: f32 = 8.0;

/// What the find bar holds between frames.
#[derive(Clone, Debug, Default)]
struct FindState {
    open: bool,
    query: String,
    /// The match the bar is on.
    current: usize,
    /// Focus the field this frame.
    focus: bool,
    /// The field had the keyboard last frame.
    had_focus: bool,
}

/// What the find bar asked for this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FindAction {
    None,
    Next,
    Previous,
    /// The query changed: go to the first match from the cursor.
    Search,
    Close,
}

/// A code editor: egui's multi-line `TextEdit` with line numbers, syntax
/// colours, the current line highlighted and a find bar.
///
/// Lines do not wrap; the editor scrolls both ways, the line numbers
/// staying put. Tab inserts a tab rather than moving focus.
#[must_use = "show it with `.show(ui)`"]
pub struct CodeEditor<'a> {
    text: &'a mut String,
    language: Language,
    style: Option<&'a (dyn CodeEditorStyle + 'static)>,
    line_numbers: bool,
    readonly: bool,
    find: bool,
    rows: usize,
    max_height: f32,
    font: Option<FontId>,
    id_salt: egui::IdSalt,
    labels: FindLabels<'a>,
    open_find: bool,
}

impl std::fmt::Debug for CodeEditor<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CodeEditor")
            .field("language", &self.language)
            .field("line_numbers", &self.line_numbers)
            .field("readonly", &self.readonly)
            .field("find", &self.find)
            .field("rows", &self.rows)
            .field("max_height", &self.max_height)
            .field("font", &self.font)
            .finish_non_exhaustive()
    }
}

impl<'a> CodeEditor<'a> {
    /// An editor for `text`, in plain text, ten lines tall and at most 360
    /// points.
    pub fn new(text: &'a mut String) -> Self {
        Self {
            text,
            language: Language::Plain,
            style: None,
            line_numbers: true,
            readonly: false,
            find: true,
            rows: 10,
            max_height: 360.0,
            font: None,
            id_salt: egui::IdSalt::new("fastframe_code_editor"),
            labels: FindLabels::ENGLISH,
            open_find: false,
        }
    }

    /// The language to colour the text as.
    pub fn language(mut self, language: Language) -> Self {
        self.language = language;
        self
    }

    /// Picks its colours with `style` instead of the style set around it.
    pub fn style(mut self, style: &'a (dyn CodeEditorStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// Whether to show line numbers (it does by default).
    pub fn line_numbers(mut self, show: bool) -> Self {
        self.line_numbers = show;
        self
    }

    /// Lets the text be selected, copied and searched, but not changed.
    pub fn readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }

    /// Whether Ctrl+F (Cmd+F) opens the find bar (it does by default).
    pub fn find(mut self, find: bool) -> Self {
        self.find = find;
        self
    }

    /// At least this many lines tall.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    /// At most this tall, in points; longer text scrolls.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = height;
        self
    }

    /// The font. By default, egui's monospaced font a point smaller than
    /// the theme's text.
    pub fn font(mut self, font: FontId) -> Self {
        self.font = Some(font);
        self
    }

    /// Tells two editors in the same place apart.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id_salt = egui::IdSalt::new(salt);
        self
    }

    /// The find bar's words, for a translated app.
    pub fn find_labels(mut self, labels: FindLabels<'a>) -> Self {
        self.labels = labels;
        self
    }

    /// Opens the find bar and focuses its field when `open` is true, as
    /// Ctrl+F does: pass true in the frame a menu item or button asks for
    /// it.
    pub fn open_find(mut self, open: bool) -> Self {
        self.open_find = open;
        self
    }

    /// Shows the editor.
    pub fn show(self, ui: &mut Ui) -> CodeEditorResponse {
        let Self {
            text,
            language,
            style,
            line_numbers,
            readonly,
            find: find_enabled,
            rows,
            max_height,
            font,
            id_salt,
            labels,
            open_find,
        } = self;
        let theme = fastframe_ui::tokens(ui.ctx());
        let resolved =
            environment::style::<CodeEditorStyleKey>(ui.ctx(), style, &code_editor_styles::Themed);
        let style: &dyn CodeEditorStyle = &*resolved;
        let colors = style.colors(&theme);
        let palette = Palette::new(style, &theme);
        let font = font.unwrap_or_else(|| FontId::monospace(theme.shape.font_size() - 1.0));

        let id = ui.make_persistent_id(id_salt);
        let text_id = id.with("text");
        let mut find = ui
            .data_mut(|data| data.remove_temp::<FindState>(id))
            .unwrap_or_default();
        let editor_focused = ui.memory(|memory| memory.has_focus(text_id));
        let shortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::F);
        if open_find
            || (find_enabled
                && (editor_focused || find.had_focus)
                && ui.input_mut(|input| input.consume_shortcut(&shortcut)))
        {
            find.open = true;
            find.focus = true;
        }
        if find.open && find.had_focus && ui.input(|input| input.key_pressed(Key::Escape)) {
            find.open = false;
            ui.memory_mut(|memory| memory.request_focus(text_id));
        }
        if !find_enabled {
            find.open = false;
        }

        let digit = ui.fonts_mut(|fonts| fonts.glyph_width(&font, '0'));
        let line_count = text.bytes().filter(|byte| *byte == b'\n').count() + 1;
        let gutter = if line_numbers {
            (digit_count(line_count) as f32)
                .mul_add(digit, GUTTER_PADDING * 2.0)
                .ceil()
                .min(120.0)
        } else {
            0.0
        };

        let mut finding = false;
        let frame = egui::Frame::new()
            .fill(colors.background)
            .corner_radius(theme.shape.radius)
            .inner_margin(Margin::same(1));
        let shown = frame.show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            // Matches as character ranges, so they map onto the galley.
            let search = |find: &FindState| {
                if find.open && !find.query.is_empty() {
                    find_matches(text, &find.query)
                } else {
                    Vec::new()
                }
            };
            let mut matches = search(&find);
            let mut action = FindAction::None;
            if find.open {
                action = find_bar(ui, id, &mut find, matches.len(), &labels, &theme);
                if action == FindAction::Search {
                    matches = search(&find);
                    // The count beside the field catches up next frame.
                    ui.ctx().request_repaint();
                }
            }
            finding = find.open;
            let mut jump = None;
            if !matches.is_empty() {
                let cursor = TextEditState::load(ui.ctx(), text_id)
                    .and_then(|state| state.cursor.char_range())
                    .map_or(0, |range| {
                        range.primary.index.0.min(range.secondary.index.0)
                    });
                find.current = match action {
                    FindAction::Next => (find.current + 1) % matches.len(),
                    FindAction::Previous => (find.current + matches.len() - 1) % matches.len(),
                    FindAction::Search => matches
                        .iter()
                        .position(|range| range.start >= cursor)
                        .unwrap_or(0),
                    FindAction::None | FindAction::Close => find.current.min(matches.len() - 1),
                };
                if action != FindAction::None && action != FindAction::Close {
                    jump = Some(matches[find.current].clone());
                }
            }
            if action == FindAction::Close {
                find.open = false;
                ui.memory_mut(|memory| memory.request_focus(text_id));
            }
            if let Some(range) = &jump {
                // egui keeps a selection only while its field has the
                // keyboard, so the match is highlighted by the editor and
                // the cursor waits at its start, where Escape leaves it.
                let mut state = TextEditState::load(ui.ctx(), text_id).unwrap_or_default();
                state
                    .cursor
                    .set_char_range(Some(CCursorRange::one(CCursor::new(range.start))));
                state.store(ui.ctx(), text_id);
            }

            let scroll = Scrollable::both()
                .id_salt(id.with("scroll"))
                .max_height(max_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let line_slot = ui.painter().add(Shape::Noop);
                    let match_slot = ui.painter().add(Shape::Noop);
                    let cache = ui.data_mut(|data| {
                        data.get_temp_mut_or_default::<Arc<Mutex<Highlighted>>>(id.with("galley"))
                            .clone()
                    });
                    let mut layouter = |ui: &Ui, buffer: &dyn TextBuffer, _wrap: f32| {
                        highlighted(ui, &cache, buffer.as_str(), language, palette, &font)
                    };
                    let margin = Margin {
                        left: gutter_margin(gutter),
                        right: 8,
                        top: 4,
                        bottom: 4,
                    };
                    let mut readonly_text: &str = text.as_str();
                    let buffer: &mut dyn TextBuffer =
                        if readonly { &mut readonly_text } else { text };
                    let output = egui::TextEdit::multiline(buffer)
                        .id(text_id)
                        .font(font.clone())
                        .frame(egui::Frame::NONE.inner_margin(margin))
                        .desired_width(f32::INFINITY)
                        .desired_rows(rows)
                        .lock_focus(true)
                        .layouter(&mut layouter)
                        .show(ui);
                    let galley = output.galley.clone();
                    let origin = output.galley_pos;
                    let viewport = ui.clip_rect();
                    let focused = output.response.response.has_focus();
                    let cursor = output.cursor_range.map(|range| range.primary);
                    let cursor_row = cursor.map(|cursor| galley.layout_from_cursor(cursor));

                    if let Some(layout) = cursor_row.filter(|_| focused)
                        && let Some(row) = galley.rows.get(layout.row)
                    {
                        let rect = Rect::from_x_y_ranges(
                            viewport.x_range(),
                            (origin.y + row.min_y())..=(origin.y + row.max_y()),
                        );
                        ui.painter().set(
                            line_slot,
                            Shape::rect_filled(rect, 0.0, colors.current_line),
                        );
                    }
                    if !matches.is_empty() {
                        let shapes = match_shapes(
                            &galley,
                            origin,
                            viewport,
                            &matches,
                            find.current,
                            &colors,
                        );
                        ui.painter().set(match_slot, Shape::Vec(shapes));
                    }
                    if let Some(range) = &jump {
                        let rect = galley
                            .pos_from_cursor(CCursor::new(range.start))
                            .translate(origin.to_vec2());
                        ui.scroll_to_rect(
                            rect.expand2(vec2(gutter + 24.0, 24.0)),
                            Some(Align::Center),
                        );
                    }
                    (
                        output.response.response,
                        galley,
                        origin,
                        cursor_row,
                        focused,
                    )
                });
            let (response, galley, origin, cursor_row, focused) = scroll.inner;
            if line_numbers {
                paint_gutter(
                    ui,
                    scroll.inner_rect.intersect(ui.min_rect()),
                    gutter,
                    &galley,
                    origin,
                    cursor_row.filter(|_| focused).map(|layout| layout.row),
                    &font,
                    &colors,
                    &theme,
                );
            }
            (response, cursor_row)
        });
        let (response, cursor_row) = shown.inner;
        let border = if response.has_focus() || find.had_focus {
            colors.focused_border
        } else {
            colors.border
        };
        ui.painter().rect_stroke(
            shown.response.rect,
            theme.shape.radius,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        ui.data_mut(|data| data.insert_temp(id, find));
        CodeEditorResponse {
            cursor: cursor_row.map(|layout| (layout.row, layout.column.0)),
            response,
            finding,
        }
    }
}

/// The find bar: the field, the match count, previous and next, close.
fn find_bar(
    ui: &mut Ui,
    id: Id,
    find: &mut FindState,
    count: usize,
    labels: &FindLabels<'_>,
    theme: &Tokens,
) -> FindAction {
    let mut action = FindAction::None;
    let bar = egui::Frame::new()
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let field = Input::search(&mut find.query)
                    .small()
                    .width(220.0)
                    .id_salt(id.with("find"))
                    .placeholder(labels.placeholder)
                    .accessibility_label(labels.placeholder)
                    .show(ui);
                if find.focus {
                    field.response.request_focus();
                    find.focus = false;
                }
                if field.response.changed() {
                    action = FindAction::Search;
                }
                if field.submitted {
                    let back = ui.input(|input| input.modifiers.shift);
                    action = if back {
                        FindAction::Previous
                    } else {
                        FindAction::Next
                    };
                    field.response.request_focus();
                }
                find.had_focus = field.response.has_focus();
                if !find.query.is_empty() {
                    let label = if count == 0 {
                        labels.no_results.to_owned()
                    } else {
                        format!("{} {} {count}", find.current.min(count - 1) + 1, labels.of)
                    };
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(label)
                            .color(theme.muted_foreground)
                            .small(),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::X, labels.close, theme).clicked() {
                        action = FindAction::Close;
                    }
                    if icon_button(ui, Icon::ChevronDown, labels.next, theme).clicked() {
                        action = FindAction::Next;
                    }
                    if icon_button(ui, Icon::ChevronUp, labels.previous, theme).clicked() {
                        action = FindAction::Previous;
                    }
                });
            });
        });
    let rect = bar.response.rect;
    ui.painter().hline(
        rect.x_range(),
        rect.bottom(),
        Stroke::new(1.0, theme.border),
    );
    action
}

/// A small square button showing `icon`, quiet until hovered, as
/// fastframe-ui's ghost buttons are.
fn icon_button(ui: &mut Ui, icon: Icon, label: &str, theme: &Tokens) -> Response {
    let size = theme.shape.controls.heights[Size::XSmall];
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.is_pointer_button_down_on() {
            painter.rect_filled(rect, theme.shape.radius, theme.secondary.active);
        } else if response.hovered() {
            painter.rect_filled(rect, theme.shape.radius, theme.secondary.hover);
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect,
                theme.shape.radius,
                Stroke::new(2.0, theme.ring.gamma_multiply(0.6)),
                StrokeKind::Outside,
            );
        }
        let icon_rect = Rect::from_center_size(
            rect.center(),
            Vec2::splat(theme.shape.controls.icon_sizes[Size::XSmall]),
        );
        icon.paint(painter, icon_rect, theme.foreground);
    }
    response
}

/// Every place `query` occurs in `text`, ignoring ASCII case, as
/// character ranges, at most [`MAX_MATCHES`].
fn find_matches(text: &str, query: &str) -> Vec<Range<usize>> {
    let needle = query.as_bytes();
    let query_chars = query.chars().count();
    let bytes = text.as_bytes();
    let mut matches = Vec::new();
    let mut skip_until = 0;
    for (chars, (index, _)) in text.char_indices().enumerate() {
        if index >= skip_until
            && bytes.len() - index >= needle.len()
            && bytes[index..index + needle.len()].eq_ignore_ascii_case(needle)
        {
            matches.push(chars..chars + query_chars);
            if matches.len() == MAX_MATCHES {
                break;
            }
            skip_until = index + needle.len();
        }
    }
    matches
}

/// The rectangles behind the matches in view.
fn match_shapes(
    galley: &Galley,
    origin: egui::Pos2,
    viewport: Rect,
    matches: &[Range<usize>],
    current: usize,
    colors: &EditorColors,
) -> Vec<Shape> {
    let mut shapes = Vec::new();
    let mut row_start = 0;
    for row in &galley.rows {
        let row_chars = row.char_count_including_newline().0;
        let top = origin.y + row.min_y();
        let bottom = origin.y + row.max_y();
        if bottom >= viewport.top() && top <= viewport.bottom() {
            let row_end = row_start + row_chars;
            let first = matches.partition_point(|range| range.end <= row_start);
            for (index, range) in matches.iter().enumerate().skip(first) {
                if range.start >= row_end {
                    break;
                }
                let start = range.start.max(row_start) - row_start;
                let end = range.end.min(row_end) - row_start;
                let left = origin.x + row.pos.x + row.x_offset(CharIndex(start));
                let right = origin.x + row.pos.x + row.x_offset(CharIndex(end));
                let fill = if index == current {
                    colors.current_match
                } else {
                    colors.find_match
                };
                shapes.push(Shape::rect_filled(
                    Rect::from_min_max(pos2(left, top), pos2(right.max(left + 2.0), bottom)),
                    2.0,
                    fill,
                ));
            }
        }
        if top > viewport.bottom() {
            break;
        }
        row_start += row_chars;
    }
    shapes
}

#[expect(
    clippy::too_many_arguments,
    reason = "a private helper of show, which has these at hand"
)]
fn paint_gutter(
    ui: &Ui,
    viewport: Rect,
    width: f32,
    galley: &Galley,
    origin: egui::Pos2,
    current_row: Option<usize>,
    font: &FontId,
    colors: &EditorColors,
    theme: &Tokens,
) {
    let rect = Rect::from_min_size(viewport.min, vec2(width, viewport.height()));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, colors.gutter);
    painter.vline(
        rect.right() - 0.5,
        rect.y_range(),
        Stroke::new(1.0, theme.border),
    );
    let first = galley
        .rows
        .partition_point(|row| origin.y + row.max_y() < viewport.top());
    for (index, row) in galley.rows.iter().enumerate().skip(first) {
        let top = origin.y + row.min_y();
        if top > viewport.bottom() {
            break;
        }
        let color = if current_row == Some(index) {
            colors.current_line_number
        } else {
            colors.line_number
        };
        painter.text(
            pos2(
                rect.right() - GUTTER_PADDING,
                (top + origin.y + row.max_y()) / 2.0,
            ),
            Align2::RIGHT_CENTER,
            index + 1,
            font.clone(),
            color,
        );
    }
}

fn gutter_margin(gutter: f32) -> i8 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the gutter is capped at 120 points, inside i8"
    )]
    let points = (gutter + 6.0).min(127.0) as i8;
    points.max(6)
}

/// How many digits `count` has, at least two so short files keep a
/// steady gutter.
fn digit_count(count: usize) -> u32 {
    count.max(10).ilog10() + 1
}

/// The syntax colours for one frame, by token kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Palette([Color32; 10]);

impl Palette {
    fn new(style: &dyn CodeEditorStyle, theme: &Tokens) -> Self {
        Self(KINDS.map(|kind| style.token_color(theme, kind)))
    }

    fn color(&self, kind: TokenKind) -> Color32 {
        self.0[kind as usize]
    }
}

/// Every kind, in declaration order, so `kind as usize` indexes it.
const KINDS: [TokenKind; 10] = [
    TokenKind::Plain,
    TokenKind::Keyword,
    TokenKind::Type,
    TokenKind::Function,
    TokenKind::Property,
    TokenKind::String,
    TokenKind::Number,
    TokenKind::Constant,
    TokenKind::Comment,
    TokenKind::Punctuation,
];

/// An editor's highlighted text, kept from frame to frame.
///
/// egui's own galley cache would hold it too, but it finds it again by
/// hashing the whole layout job every frame, and a job has a section per
/// coloured run: a few thousand lines of code took over a millisecond a
/// frame. This keeps the galley and compares the text instead, which is a
/// `memcmp`.
#[derive(Default)]
struct Highlighted {
    text: String,
    language: Language,
    palette: Option<Palette>,
    font: Option<FontId>,
    pixels_per_point: f32,
    /// What the font atlas looked like when the galley was laid out. egui
    /// clears the atlas when it fills up or its options change, and the
    /// galley's glyphs then point at nothing: the atlas's fill ratio
    /// drops (egui documents that it only falls then), or a new atlas
    /// starts smaller.
    atlas: Option<(f32, [usize; 2], egui::epaint::text::TextOptions)>,
    galley: Option<Arc<Galley>>,
}

/// The highlighted galley for `text`, from `cache` while nothing it
/// depends on has changed.
fn highlighted(
    ui: &Ui,
    cache: &Mutex<Highlighted>,
    text: &str,
    language: Language,
    palette: Palette,
    font: &FontId,
) -> Arc<Galley> {
    let pixels_per_point = ui.ctx().pixels_per_point();
    let atlas = ui.fonts(|fonts| {
        (
            fonts.font_atlas_fill_ratio(),
            fonts.font_image_resolution(),
            *fonts.options(),
        )
    });
    let Ok(mut cached) = cache.lock() else {
        let job = layout_job(text, language, &palette, font);
        return ui.fonts_mut(|fonts| fonts.layout_job(job));
    };
    let atlas_kept = cached.atlas.is_some_and(|(fill, size, options)| {
        atlas.0 >= fill && atlas.1[0] >= size[0] && atlas.1[1] >= size[1] && atlas.2 == options
    });
    if let Some(galley) = &cached.galley
        && atlas_kept
        && cached.text == text
        && cached.language == language
        && cached.palette == Some(palette)
        && cached.font.as_ref() == Some(font)
        && cached.pixels_per_point == pixels_per_point
    {
        return Arc::clone(galley);
    }
    let job = layout_job(text, language, &palette, font);
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    // Laying out may have added glyphs: note the atlas after it.
    let atlas = ui.fonts(|fonts| {
        (
            fonts.font_atlas_fill_ratio(),
            fonts.font_image_resolution(),
            *fonts.options(),
        )
    });
    cached.text.clear();
    cached.text.push_str(text);
    cached.language = language;
    cached.palette = Some(palette);
    cached.font = Some(font.clone());
    cached.pixels_per_point = pixels_per_point;
    cached.atlas = Some(atlas);
    cached.galley = Some(Arc::clone(&galley));
    galley
}

/// The text as one layout job, one section per run of a colour.
fn layout_job(text: &str, language: Language, palette: &Palette, font: &FontId) -> LayoutJob {
    let mut job = LayoutJob {
        text: text.to_owned(),
        ..Default::default()
    };
    job.wrap.max_width = f32::INFINITY;
    let mut run: Option<(Range<usize>, Color32)> = None;
    let push = |range: Range<usize>, color: Color32, job: &mut LayoutJob| {
        job.sections.push(LayoutSection::new(
            egui::text::ByteIndex(range.start)..egui::text::ByteIndex(range.end),
            TextFormat::simple(font.clone(), color),
        ));
    };
    tokens(text, language, |range, kind| {
        // Spaces take the colour around them, so runs stay long.
        let color = if kind == TokenKind::Plain && text[range.clone()].trim().is_empty() {
            run.as_ref()
                .map_or(palette.color(kind), |(_, color)| *color)
        } else {
            palette.color(kind)
        };
        match &mut run {
            Some((current, current_color)) if *current_color == color => {
                current.end = range.end;
            }
            _ => {
                if let Some((current, current_color)) = run.take() {
                    push(current, current_color, &mut job);
                }
                run = Some((range, color));
            }
        }
    });
    if let Some((current, color)) = run {
        push(current, color, &mut job);
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, input: egui::RawInput, add: impl FnMut(&mut Ui)) {
        let mut add = add;
        let mut output = ctx.run_ui(input, |ui| add(ui));
        output.textures_delta.clear();
    }

    #[test]
    fn matches_ignore_ascii_case_and_count_characters() {
        assert_eq!(find_matches("Ab ab AB", "ab"), [0..2, 3..5, 6..8]);
        assert_eq!(find_matches("é ab", "AB"), vec![2..4]);
        assert_eq!(find_matches("aaaa", "aa"), [0..2, 2..4]);
        assert!(find_matches("abc", "abcd").is_empty());
    }

    #[test]
    fn a_layout_job_covers_the_text_in_runs_of_one_colour() {
        let palette = Palette::new(&code_editor_styles::Themed, &Tokens::dark());
        let font = FontId::monospace(13.0);
        let text = "fn main() { let x = 1; } // done";
        let job = layout_job(text, Language::Rust, &palette, &font);
        assert_eq!(job.text, text);
        let mut end = 0;
        for section in &job.sections {
            assert_eq!(section.byte_range.start.0, end);
            end = section.byte_range.end.0;
        }
        assert_eq!(end, text.len());
        for pair in job.sections.windows(2) {
            assert_ne!(pair[0].format.color, pair[1].format.color);
        }
        let comment = job.sections.last().map(|section| section.format.color);
        assert_eq!(comment, Some(Tokens::dark().muted_foreground));
    }

    #[test]
    fn monochrome_leaves_code_in_the_foreground() {
        let theme = Tokens::light();
        let style = code_editor_styles::Monochrome;
        assert_eq!(
            style.token_color(&theme, TokenKind::Keyword),
            theme.foreground
        );
        assert_eq!(
            style.token_color(&theme, TokenKind::Comment),
            theme.muted_foreground
        );
    }

    #[test]
    fn the_gutter_fits_the_last_line_number() {
        assert_eq!(digit_count(1), 2);
        assert_eq!(digit_count(100), 3);
        assert_eq!(digit_count(9_999), 4);
    }

    #[test]
    fn the_environment_style_is_used_unless_an_editor_names_its_own() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        struct Counting;
        impl CodeEditorStyle for Counting {
            fn token_color(&self, theme: &Tokens, _: TokenKind) -> Color32 {
                ASKED.fetch_add(1, Ordering::Relaxed);
                theme.foreground
            }
        }
        let ctx = egui::Context::default();
        let mut code = String::from("fn main() {}\n");
        frame(&ctx, egui::RawInput::default(), |ui| {
            ui.code_editor_style(Counting, |ui| {
                CodeEditor::new(&mut code)
                    .style(&code_editor_styles::Monochrome)
                    .show(ui);
            });
        });
        assert_eq!(ASKED.load(Ordering::Relaxed), 0);
        frame(&ctx, egui::RawInput::default(), |ui| {
            ui.code_editor_style(Counting, |ui| {
                CodeEditor::new(&mut code).show(ui);
            });
        });
        assert_eq!(ASKED.load(Ordering::Relaxed), KINDS.len());
    }

    #[test]
    fn readonly_text_does_not_change() {
        let ctx = egui::Context::default();
        let mut code = String::from("let x = 1;");
        let events = |events| egui::RawInput {
            events,
            ..Default::default()
        };
        // Focus it, then type.
        frame(&ctx, egui::RawInput::default(), |ui| {
            let response = CodeEditor::new(&mut code).readonly(true).show(ui);
            response.response.request_focus();
        });
        frame(&ctx, events(vec![egui::Event::Text("zzz".into())]), |ui| {
            CodeEditor::new(&mut code).readonly(true).show(ui);
        });
        assert_eq!(code, "let x = 1;");
        frame(&ctx, events(vec![egui::Event::Text("y".into())]), |ui| {
            CodeEditor::new(&mut code).show(ui);
        });
        assert!(code.contains('y'));
    }

    #[test]
    fn find_selects_each_match_in_turn_and_escape_closes_it() {
        let ctx = egui::Context::default();
        let mut code = String::from("one two\none two\none\n");
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let mut text_id = Id::NULL;
        let mut run = |events: Vec<egui::Event>, open: bool| {
            let mut finding = false;
            frame(
                &ctx,
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let response = CodeEditor::new(&mut code)
                        .id_salt("find")
                        .open_find(open)
                        .show(ui);
                    finding = response.finding;
                    text_id = response.response.id;
                },
            );
            let cursor = TextEditState::load(&ctx, text_id)
                .and_then(|state| state.cursor.char_range())
                .map(|range| range.primary.index.0);
            (finding, cursor)
        };
        assert!(!run(vec![], false).0);
        assert!(run(vec![], true).0, "open_find opens the bar");
        // The field has the keyboard now: typing searches from the cursor
        // and moves it to the first match.
        assert_eq!(
            run(vec![egui::Event::Text("ONE".into())], false),
            (true, Some(0))
        );
        assert_eq!(run(vec![key(Key::Enter)], false).1, Some(8));
        assert_eq!(run(vec![key(Key::Enter)], false).1, Some(16));
        assert_eq!(run(vec![key(Key::Enter)], false).1, Some(0), "wraps round");
        assert!(
            !run(vec![key(Key::Escape)], false).0,
            "Escape closes the bar"
        );
    }

    /// The find bar says what the app gives it, borrowed from strings the
    /// app holds (a translation's, say) for just that frame.
    #[test]
    fn the_find_bar_says_the_apps_words() {
        fn texts(shape: &egui::Shape, out: &mut Vec<String>) {
            match shape {
                egui::Shape::Text(text) => out.push(text.galley.text().to_owned()),
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| texts(shape, out)),
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        let mut code = String::from("one two\n");
        let mut drawn = Vec::new();
        for (events, open) in [
            (vec![], true),
            (vec![egui::Event::Text("zzz".into())], false),
        ] {
            let no_results = String::from("Keine Treffer");
            let labels = FindLabels {
                no_results: &no_results,
                ..FindLabels::ENGLISH
            };
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    CodeEditor::new(&mut code)
                        .find_labels(labels)
                        .open_find(open)
                        .show(ui);
                },
            );
            output.textures_delta.clear();
            drawn.clear();
            for clipped in &output.shapes {
                texts(&clipped.shape, &mut drawn);
            }
        }
        assert!(
            drawn.iter().any(|text| text == "Keine Treffer"),
            "{drawn:?}"
        );
        assert_eq!(FindLabels::default(), FindLabels::ENGLISH);
    }

    #[test]
    fn the_highlighted_galley_is_kept_until_the_text_changes() {
        let ctx = egui::Context::default();
        let cache = Mutex::new(Highlighted::default());
        let palette = Palette::new(&code_editor_styles::Themed, &Tokens::dark());
        let font = FontId::monospace(13.0);
        let mut galleys = Vec::new();
        for text in ["fn a() {}", "fn a() {}", "fn b() {}"] {
            frame(&ctx, egui::RawInput::default(), |ui| {
                galleys.push(highlighted(
                    ui,
                    &cache,
                    text,
                    Language::Rust,
                    palette,
                    &font,
                ));
            });
        }
        assert!(Arc::ptr_eq(&galleys[0], &galleys[1]));
        assert!(!Arc::ptr_eq(&galleys[1], &galleys[2]));
        assert_eq!(galleys[2].text(), "fn b() {}");
        frame(&ctx, egui::RawInput::default(), |ui| {
            let plain = highlighted(ui, &cache, "fn b() {}", Language::Plain, palette, &font);
            assert!(
                !Arc::ptr_eq(&plain, &galleys[2]),
                "a new language lays out again"
            );
        });
    }
}
