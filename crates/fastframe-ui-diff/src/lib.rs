//! A text diff view for [fastframe-ui](https://docs.rs/fastframe-ui):
//! unified or side by side, changed lines tinted and the changed words in
//! them highlighted, long unchanged runs folded away, in the theme's
//! colours.
//!
//! [`DiffDocument`] compares two texts once, with the
//! [`similar`](https://docs.rs/similar) crate; [`Diff`] shows it, laying
//! out only the rows in view, so files of many thousands of lines scroll
//! as quickly as short ones.
//!
//! ```
//! # fn ui(ui: &mut egui::Ui) {
//! use fastframe_ui_diff::{Diff, DiffDocument, DiffLayout};
//!
//! // Build the document when the texts change, not every frame.
//! let mut document = DiffDocument::new("one\ntwo\nthree\n", "one\n2\nthree\n");
//! Diff::new(&mut document)
//!     .layout(DiffLayout::SideBySide)
//!     .max_height(400.0)
//!     .show(ui);
//! # }
//! ```
//!
//! As in fastframe-ui, the view says what it shows and a [`DiffStyle`]
//! decides how each row looks: set one for a view with [`Diff::style`], or
//! for every diff in a part of the window with
//! [`DiffUiExt::diff_style`].

#![warn(missing_debug_implementations)]

mod document;

use std::ops::Range;
use std::sync::Arc;

use egui::text::CharIndex;
use egui::{
    Align2, Color32, FontId, Galley, Painter, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo, pos2, vec2,
};
use fastframe_ui::environment::{self, Key};
use fastframe_ui::{Tokens, VirtualList, tokens};

pub use document::{DEFAULT_CONTEXT, DiffDocument, DiffLayout, DiffLine, DiffRow, Fold, LineKind};

/// What a row (or one side of a side-by-side row) shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffRowKind {
    /// A line in both texts.
    Unchanged,
    /// A line only in the old text.
    Deleted,
    /// A line only in the new text.
    Inserted,
    /// The blank side of a side-by-side row whose other side has a line.
    Empty,
    /// A run of unchanged lines folded away; clicking it opens it.
    Folded,
}

impl From<LineKind> for DiffRowKind {
    fn from(kind: LineKind) -> Self {
        match kind {
            LineKind::Unchanged => Self::Unchanged,
            LineKind::Deleted => Self::Deleted,
            LineKind::Inserted => Self::Inserted,
        }
    }
}

/// What the pointer and keyboard are doing to a row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiffRowState {
    /// The pointer is over it.
    pub hovered: bool,
    /// It has keyboard focus (only folded rows take focus).
    pub focused: bool,
}

/// Draws a [`Diff`]'s rows, like fastframe-ui's `ButtonStyle` draws a
/// button.
///
/// The view does everything else: it compares nothing (the
/// [`DiffDocument`] did), lays out only the rows in view, measures the
/// gutter, opens folds when clicked and tells screen readers what each row
/// is. The style is handed one row at a time in a [`DiffRowConfiguration`]
/// and paints it; its helpers draw the parts every style repeats.
///
/// ```
/// use fastframe_ui_diff::{DiffRowConfiguration, DiffRowKind, DiffStyle};
///
/// /// Coloured text on the window's background, nothing else.
/// struct Ink;
///
/// impl DiffStyle for Ink {
///     fn paint(&self, ui: &egui::Ui, row: &DiffRowConfiguration<'_>) {
///         let theme = fastframe_ui::tokens(ui.ctx());
///         let colour = match row.kind {
///             DiffRowKind::Inserted => theme.success.background,
///             DiffRowKind::Deleted => theme.danger.background,
///             _ => theme.foreground,
///         };
///         row.paint_line_numbers(theme.muted_foreground);
///         row.paint_text(ui, colour, None);
///         row.paint_fold(theme.muted_foreground);
///     }
/// }
/// ```
pub trait DiffStyle: Send + Sync + std::any::Any {
    /// Paints one row: its background, line numbers, marker and text.
    fn paint(&self, ui: &Ui, row: &DiffRowConfiguration<'_>);
}

/// Everything a [`DiffStyle`] needs to draw one row.
pub struct DiffRowConfiguration<'a> {
    /// The row, or one side of a side-by-side row.
    pub rect: Rect,
    /// What it shows.
    pub kind: DiffRowKind,
    /// The line's number in the old text, if it has one and the gutter
    /// shows it.
    pub old_number: Option<u32>,
    /// The line's number in the new text, if it has one and the gutter
    /// shows it.
    pub new_number: Option<u32>,
    /// The line, without its line break. Empty for empty and folded rows.
    pub text: &'a str,
    /// The bytes of `text` that changed from the line opposite it.
    pub emphasis: &'a [Range<u32>],
    /// How many lines a folded row hides.
    pub folded_lines: usize,
    /// What the pointer and keyboard are doing to it.
    pub state: DiffRowState,
    /// The monospaced font the text is set in.
    pub font: &'a FontId,
    /// The gutter: the line numbers' columns and the marker's.
    pub gutter: Rect,
    /// Where the `+` or `-` goes, at the gutter's right.
    pub marker: Rect,
    /// Where the text goes.
    pub text_rect: Rect,
    old_column: Option<Rect>,
    new_column: Option<Rect>,
    painter: Painter,
}

impl std::fmt::Debug for DiffRowConfiguration<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiffRowConfiguration")
            .field("rect", &self.rect)
            .field("kind", &self.kind)
            .field("old_number", &self.old_number)
            .field("new_number", &self.new_number)
            .field("text", &self.text)
            .field("emphasis", &self.emphasis)
            .field("folded_lines", &self.folded_lines)
            .field("state", &self.state)
            .field("font", &self.font)
            .field("gutter", &self.gutter)
            .field("marker", &self.marker)
            .field("text_rect", &self.text_rect)
            .finish_non_exhaustive()
    }
}

impl DiffRowConfiguration<'_> {
    /// A painter clipped to the row.
    #[must_use]
    pub fn painter(&self) -> &Painter {
        &self.painter
    }

    /// Fills the row.
    pub fn paint_background(&self, color: Color32) {
        self.painter.rect_filled(self.rect, 0.0, color);
    }

    /// Fills the gutter.
    pub fn paint_gutter(&self, color: Color32) {
        self.painter.rect_filled(self.gutter, 0.0, color);
    }

    /// The line numbers, right-aligned in their columns, in `color`.
    pub fn paint_line_numbers(&self, color: Color32) {
        for (column, number) in [
            (self.old_column, self.old_number),
            (self.new_column, self.new_number),
        ] {
            if let (Some(column), Some(number)) = (column, number) {
                self.painter.text(
                    pos2(column.right() - GUTTER_PADDING, column.center().y),
                    Align2::RIGHT_CENTER,
                    number,
                    self.font.clone(),
                    color,
                );
            }
        }
    }

    /// The `+` of an added line or the `-` of a removed one, in `color`.
    pub fn paint_marker(&self, color: Color32) {
        let marker = match self.kind {
            DiffRowKind::Inserted => "+",
            DiffRowKind::Deleted => "-",
            _ => return,
        };
        self.painter.text(
            self.marker.center(),
            Align2::CENTER_CENTER,
            marker,
            self.font.clone(),
            color,
        );
    }

    /// The line's text in `color`, clipped to the row, with the changed
    /// words filled with `emphasis` behind it. Returns the laid-out text,
    /// or `None` for rows without any.
    pub fn paint_text(
        &self,
        ui: &Ui,
        color: Color32,
        emphasis: Option<Color32>,
    ) -> Option<Arc<Galley>> {
        if self.text.is_empty() {
            return None;
        }
        let galley = ui.fonts_mut(|fonts| {
            fonts.layout_no_wrap(self.text.to_owned(), self.font.clone(), color)
        });
        let top = self.text_rect.center().y - galley.size().y / 2.0;
        let origin = pos2(self.text_rect.left(), top);
        let painter = self
            .painter
            .with_clip_rect(self.text_rect.intersect(self.painter.clip_rect()));
        if let (Some(fill), Some(row)) = (emphasis, galley.rows.first()) {
            for range in self.emphasis {
                let start = self.text[..range.start as usize].chars().count();
                let end = start
                    + self.text[range.start as usize..range.end as usize]
                        .chars()
                        .count();
                let left = origin.x + row.x_offset(CharIndex(start));
                let right = origin.x + row.x_offset(CharIndex(end));
                let highlight = Rect::from_min_max(
                    pos2(left, self.rect.top() + 1.0),
                    pos2(right, self.rect.bottom() - 1.0),
                );
                painter.rect_filled(highlight, 2.0, fill);
            }
        }
        painter.galley(origin, galley.clone(), color);
        Some(galley)
    }

    /// A folded row's label, "N unchanged lines", in `color`. Does
    /// nothing for other rows.
    pub fn paint_fold(&self, color: Color32) {
        if self.kind != DiffRowKind::Folded {
            return;
        }
        let label = if self.folded_lines == 1 {
            "1 unchanged line".to_owned()
        } else {
            format!("{} unchanged lines", self.folded_lines)
        };
        self.painter.text(
            pos2(self.text_rect.left(), self.rect.center().y),
            Align2::LEFT_CENTER,
            label,
            self.font.clone(),
            color,
        );
    }

    /// The theme's focus ring inside the row, while it has focus.
    pub fn paint_focus_ring(&self, theme: &Tokens) {
        if self.state.focused {
            self.painter.rect_stroke(
                self.rect.shrink(1.0),
                2.0,
                Stroke::new(2.0, theme.ring.gamma_multiply(0.6)),
                StrokeKind::Inside,
            );
        }
    }
}

/// The diff styles that come with the crate.
pub mod diff_styles {
    use egui::Color32;

    use super::{DiffRowConfiguration, DiffRowKind, DiffStyle};

    /// Added lines washed green and removed ones red, their changed words
    /// filled more strongly, as code review tools show them. The default.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Tinted;

    /// The window's background with a coloured bar down the gutter's edge
    /// for changed lines, and only the changed words filled: quieter, for
    /// long diffs read for their content.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Gutter;

    /// The colour a changed row's kind is drawn in, if any.
    fn tint(theme: &fastframe_ui::Tokens, kind: DiffRowKind) -> Option<Color32> {
        match kind {
            DiffRowKind::Inserted => Some(theme.success.background),
            DiffRowKind::Deleted => Some(theme.danger.background),
            _ => None,
        }
    }

    /// The fold row's look, shared by both styles.
    fn paint_folded(theme: &fastframe_ui::Tokens, row: &DiffRowConfiguration<'_>) {
        let fill = if row.state.hovered {
            theme.accent
        } else {
            theme.muted
        };
        row.paint_background(fill);
        let text = if row.state.hovered {
            theme.accent_foreground
        } else {
            theme.muted_foreground
        };
        row.paint_fold(text);
        row.paint_focus_ring(theme);
    }

    impl DiffStyle for Tinted {
        fn paint(&self, ui: &egui::Ui, row: &DiffRowConfiguration<'_>) {
            let theme = fastframe_ui::tokens(ui.ctx());
            match row.kind {
                DiffRowKind::Folded => return paint_folded(&theme, row),
                DiffRowKind::Empty => {
                    row.paint_background(theme.muted.gamma_multiply(0.5));
                    return;
                }
                _ => {}
            }
            let tint = tint(&theme, row.kind);
            if let Some(tint) = tint {
                row.paint_background(tint.gamma_multiply(0.12));
                row.paint_gutter(tint.gamma_multiply(0.12));
            }
            row.paint_line_numbers(theme.muted_foreground);
            if let Some(tint) = tint {
                row.paint_marker(tint);
            }
            row.paint_text(
                ui,
                theme.foreground,
                tint.map(|tint| tint.gamma_multiply(0.3)),
            );
        }
    }

    impl DiffStyle for Gutter {
        fn paint(&self, ui: &egui::Ui, row: &DiffRowConfiguration<'_>) {
            let theme = fastframe_ui::tokens(ui.ctx());
            match row.kind {
                DiffRowKind::Folded => return paint_folded(&theme, row),
                DiffRowKind::Empty => return,
                _ => {}
            }
            let tint = tint(&theme, row.kind);
            if let Some(tint) = tint {
                let bar = egui::Rect::from_min_max(
                    egui::pos2(row.gutter.right() - 3.0, row.rect.top()),
                    egui::pos2(row.gutter.right(), row.rect.bottom()),
                );
                row.painter().rect_filled(bar, 0.0, tint);
            }
            row.paint_line_numbers(theme.muted_foreground);
            row.paint_text(
                ui,
                theme.foreground,
                tint.map(|tint| tint.gamma_multiply(0.25)),
            );
        }
    }
}

/// The key of the [`DiffStyle`] set around a point, so an app's
/// [`Look`](fastframe_ui::Look) can give one:
/// `look.replace(diff_styles::Tinted, ..)`.
#[derive(Debug)]
pub struct DiffStyleKey;

impl Key for DiffStyleKey {
    type Value = Arc<dyn DiffStyle>;
    const NAME: &'static str = "fastframe-ui-diff-env-diff-style";
}

impl environment::StyleKey for DiffStyleKey {
    type Style = dyn DiffStyle;

    fn type_of(style: &Self::Style) -> std::any::TypeId {
        let style: &dyn std::any::Any = style;
        style.type_id()
    }
}

impl<S: DiffStyle> environment::Holds<S> for DiffStyleKey {
    fn hold(style: S) -> Arc<dyn DiffStyle> {
        Arc::new(style)
    }
}

impl environment::BuiltInStyle for diff_styles::Tinted {
    type Key = DiffStyleKey;
}

impl environment::BuiltInStyle for diff_styles::Gutter {
    type Key = DiffStyleKey;
}

/// Sets the diff style for a part of the window.
pub trait DiffUiExt {
    /// Draws every [`Diff`] inside `add_contents` that does not choose a
    /// style of its own with [`Diff::style`].
    fn diff_style<R>(
        &mut self,
        style: impl DiffStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R;
}

impl DiffUiExt for Ui {
    fn diff_style<R>(
        &mut self,
        style: impl DiffStyle + 'static,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        environment::with::<DiffStyleKey, R>(self, Arc::new(style), add_contents)
    }
}

/// Space either side of the line numbers, in points.
const GUTTER_PADDING: f32 = 8.0;

/// What a [`Diff`] did this frame.
#[derive(Clone, Debug)]
pub struct DiffResponse {
    /// The fold opened this frame, by its index in
    /// [`DiffDocument::folds`].
    pub expanded: Option<usize>,
    /// The rows in view, as indices into
    /// [`DiffDocument::rows`] for the view's layout.
    pub visible: Range<usize>,
    /// Where the view is on screen.
    pub rect: Rect,
}

/// Shows a [`DiffDocument`], laying out only the rows in view.
///
/// Rows are one monospaced line tall; a line longer than the view is
/// clipped. Clicking a folded row (or pressing Enter or Space on it)
/// opens it.
#[must_use = "show it with `.show(ui)`"]
pub struct Diff<'a> {
    document: &'a mut DiffDocument,
    layout: DiffLayout,
    style: Option<&'a (dyn DiffStyle + 'static)>,
    line_numbers: bool,
    max_height: f32,
    font: Option<FontId>,
    id_salt: egui::IdSalt,
}

impl std::fmt::Debug for Diff<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Diff")
            .field("document", &self.document)
            .field("layout", &self.layout)
            .field("line_numbers", &self.line_numbers)
            .field("max_height", &self.max_height)
            .field("font", &self.font)
            .finish_non_exhaustive()
    }
}

impl<'a> Diff<'a> {
    /// A unified view of `document`, at most 400 points tall.
    pub fn new(document: &'a mut DiffDocument) -> Self {
        Self {
            document,
            layout: DiffLayout::Unified,
            style: None,
            line_numbers: true,
            max_height: 400.0,
            font: None,
            id_salt: egui::IdSalt::new("fastframe_diff"),
        }
    }

    /// Unified or side by side.
    pub fn layout(mut self, layout: DiffLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Draws it with `style` instead of the style set around it.
    pub fn style(mut self, style: &'a (dyn DiffStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// Whether the gutter shows line numbers (it does by default).
    pub fn line_numbers(mut self, show: bool) -> Self {
        self.line_numbers = show;
        self
    }

    /// At most this tall, in points; longer diffs scroll.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = height;
        self
    }

    /// The font for the text and line numbers. By default, egui's
    /// monospaced font a point smaller than the theme's text.
    pub fn font(mut self, font: FontId) -> Self {
        self.font = Some(font);
        self
    }

    /// Tells two diffs in the same place apart.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.id_salt = egui::IdSalt::new(salt);
        self
    }

    /// Shows the diff.
    pub fn show(self, ui: &mut Ui) -> DiffResponse {
        let Self {
            document,
            layout,
            style,
            line_numbers,
            max_height,
            font,
            id_salt,
        } = self;
        let theme = tokens(ui.ctx());
        let resolved = environment::style::<DiffStyleKey>(ui.ctx(), style, &diff_styles::Tinted);
        let style: &dyn DiffStyle = &*resolved;
        let font = font.unwrap_or_else(|| FontId::monospace(theme.shape.font_size() - 1.0));
        let (row_height, digit) =
            ui.fonts_mut(|fonts| (fonts.row_height(&font), fonts.glyph_width(&font, '0')));
        let row_height = (row_height + 6.0).round();
        let digits = digit_count(document.last_line_number());
        let column = if line_numbers {
            (digits as f32).mul_add(digit, GUTTER_PADDING * 2.0)
        } else {
            0.0
        };
        let marker = (digit * 2.0).round();

        let count = document.rows(layout).len();
        let mut expanded = None;
        let document_ref: &DiffDocument = document;
        let shown = VirtualList::new(count)
            .id_salt(id_salt)
            .row_height(row_height)
            .max_height(max_height)
            .show(ui, |ui, index| {
                let row = document_ref.rows(layout)[index];
                let rect = ui.max_rect();
                let painter = ui.painter_at(rect);
                match row {
                    DiffRow::Folded(fold) => {
                        let response = ui.allocate_rect(rect, Sense::click());
                        let hidden = document_ref.folds()[fold as usize].len();
                        response.widget_info(|| {
                            WidgetInfo::labeled(
                                Role::Button,
                                true,
                                format!("Show {hidden} unchanged lines"),
                            )
                        });
                        if response.clicked() {
                            expanded = Some(fold as usize);
                        }
                        let gutter_width = match layout {
                            DiffLayout::Unified => column * 2.0 + marker,
                            DiffLayout::SideBySide => column + marker,
                        };
                        let gutter =
                            Rect::from_min_size(rect.min, vec2(gutter_width, rect.height()));
                        let configuration = DiffRowConfiguration {
                            rect,
                            kind: DiffRowKind::Folded,
                            old_number: None,
                            new_number: None,
                            text: "",
                            emphasis: &[],
                            folded_lines: hidden,
                            state: state_of(&response),
                            font: &font,
                            gutter,
                            marker: Rect::from_min_size(
                                pos2(gutter.right() - marker, rect.top()),
                                vec2(marker, rect.height()),
                            ),
                            text_rect: Rect::from_min_max(
                                pos2(gutter.right() + GUTTER_PADDING / 2.0, rect.top()),
                                rect.max,
                            ),
                            old_column: None,
                            new_column: None,
                            painter,
                        };
                        style.paint(ui, &configuration);
                    }
                    DiffRow::Line(line) => {
                        let response = ui.allocate_rect(rect, Sense::hover());
                        let line = &document_ref.lines()[line as usize];
                        let columns = line_numbers.then(|| {
                            (
                                Rect::from_min_size(rect.min, vec2(column, rect.height())),
                                Rect::from_min_size(
                                    pos2(rect.left() + column, rect.top()),
                                    vec2(column, rect.height()),
                                ),
                            )
                        });
                        let cell = Cell {
                            rect,
                            old_column: columns.map(|(old, _)| old),
                            new_column: columns.map(|(_, new)| new),
                            marker,
                        };
                        paint_line(
                            ui,
                            style,
                            document_ref,
                            Some(line),
                            &cell,
                            &font,
                            &painter,
                            &response,
                        );
                    }
                    DiffRow::Pair { old, new } => {
                        let response = ui.allocate_rect(rect, Sense::hover());
                        let half = (rect.width() / 2.0).floor();
                        let left =
                            Rect::from_min_max(rect.min, pos2(rect.left() + half, rect.bottom()));
                        let right = Rect::from_min_max(pos2(left.right(), rect.top()), rect.max);
                        for (side, line, is_old) in [(left, old, true), (right, new, false)] {
                            let number_column = line_numbers.then(|| {
                                Rect::from_min_size(side.min, vec2(column, side.height()))
                            });
                            let cell = Cell {
                                rect: side,
                                old_column: if is_old { number_column } else { None },
                                new_column: if is_old { None } else { number_column },
                                marker,
                            };
                            let line = line.map(|line| &document_ref.lines()[line as usize]);
                            paint_line(
                                ui,
                                style,
                                document_ref,
                                line,
                                &cell,
                                &font,
                                &painter.with_clip_rect(side.intersect(painter.clip_rect())),
                                &response,
                            );
                        }
                        painter.vline(right.left(), rect.y_range(), Stroke::new(1.0, theme.border));
                    }
                }
            });
        if let Some(fold) = expanded {
            document.expand(fold);
            ui.ctx().request_repaint();
        }
        DiffResponse {
            expanded,
            visible: shown.visible,
            rect: shown.inner_rect,
        }
    }
}

/// Where one line's parts go.
struct Cell {
    rect: Rect,
    old_column: Option<Rect>,
    new_column: Option<Rect>,
    marker: f32,
}

#[expect(
    clippy::too_many_arguments,
    reason = "a private helper shared by both layouts' rows"
)]
fn paint_line(
    ui: &Ui,
    style: &dyn DiffStyle,
    document: &DiffDocument,
    line: Option<&DiffLine>,
    cell: &Cell,
    font: &FontId,
    painter: &Painter,
    response: &Response,
) {
    let numbers_right = cell
        .new_column
        .or(cell.old_column)
        .map_or(cell.rect.left(), |column| column.right());
    let marker = Rect::from_min_size(
        pos2(numbers_right, cell.rect.top()),
        vec2(cell.marker, cell.rect.height()),
    );
    let gutter = Rect::from_min_max(cell.rect.min, pos2(marker.right(), cell.rect.bottom()));
    let text_rect = Rect::from_min_max(
        pos2(gutter.right() + GUTTER_PADDING / 2.0, cell.rect.top()),
        cell.rect.max,
    );
    let (kind, text, emphasis, old_number, new_number) = match line {
        Some(line) => (
            DiffRowKind::from(line.kind),
            document.text(line),
            document.emphasis(line),
            cell.old_column.and(line.old_number),
            cell.new_column.and(line.new_number),
        ),
        None => (DiffRowKind::Empty, "", &[][..], None, None),
    };
    if let Some(line) = line {
        response.widget_info(|| {
            WidgetInfo::labeled(Role::Label, true, accessible_label(document, line))
        });
    }
    let configuration = DiffRowConfiguration {
        rect: cell.rect,
        kind,
        old_number,
        new_number,
        text,
        emphasis,
        folded_lines: 0,
        state: state_of(response),
        font,
        gutter,
        marker,
        text_rect,
        old_column: cell.old_column,
        new_column: cell.new_column,
        painter: painter.clone(),
    };
    style.paint(ui, &configuration);
}

fn accessible_label(document: &DiffDocument, line: &DiffLine) -> String {
    let text = document.text(line);
    match line.kind {
        LineKind::Unchanged => format!("Line {}: {text}", line.new_number.unwrap_or(0)),
        LineKind::Deleted => format!("Removed line {}: {text}", line.old_number.unwrap_or(0)),
        LineKind::Inserted => format!("Added line {}: {text}", line.new_number.unwrap_or(0)),
    }
}

fn state_of(response: &Response) -> DiffRowState {
    DiffRowState {
        hovered: response.hovered(),
        focused: response.has_focus(),
    }
}

/// How many digits `number` has, at least two so short files keep a
/// steady gutter.
fn digit_count(number: u32) -> u32 {
    number.max(10).ilog10() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, input: egui::RawInput, add: impl FnMut(&mut Ui)) {
        let mut add = add;
        let mut output = ctx.run_ui(input, |ui| add(ui));
        output.textures_delta.clear();
    }

    fn sample() -> DiffDocument {
        let old: String = (1..=60).map(|n| format!("line {n}\n")).collect();
        let new = old.replace("line 30\n", "line thirty\n");
        DiffDocument::new(old, new)
    }

    #[test]
    fn the_gutter_has_room_for_the_last_line_number() {
        assert_eq!(digit_count(0), 2);
        assert_eq!(digit_count(9), 2);
        assert_eq!(digit_count(99), 2);
        assert_eq!(digit_count(100), 3);
        assert_eq!(digit_count(12_345), 5);
    }

    #[test]
    fn a_style_paints_every_row_in_view() {
        struct Count(std::sync::atomic::AtomicUsize);
        impl DiffStyle for Count {
            fn paint(&self, _: &Ui, _: &DiffRowConfiguration<'_>) {
                self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
        }
        let ctx = egui::Context::default();
        let mut document = sample();
        let count = Count(0.into());
        for layout in [DiffLayout::Unified, DiffLayout::SideBySide] {
            frame(&ctx, egui::RawInput::default(), |ui| {
                Diff::new(&mut document)
                    .layout(layout)
                    .style(&count)
                    .show(ui);
            });
        }
        // Unified: fold, 3, the change's 2 lines, 3, fold. Side by side:
        // the change is one row of two sides, and the others have two
        // sides each except the folds.
        assert_eq!(count.0.into_inner(), 10 + (2 + 2 * 7));
    }

    #[test]
    fn the_environment_style_is_used_unless_a_view_names_its_own() {
        struct Flag(std::sync::atomic::AtomicBool);
        impl DiffStyle for Flag {
            fn paint(&self, _: &Ui, _: &DiffRowConfiguration<'_>) {
                self.0.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        static AROUND: Flag = Flag(std::sync::atomic::AtomicBool::new(false));
        struct Around;
        impl DiffStyle for Around {
            fn paint(&self, ui: &Ui, row: &DiffRowConfiguration<'_>) {
                AROUND.paint(ui, row);
            }
        }
        let own = Flag(false.into());
        let ctx = egui::Context::default();
        let mut document = sample();
        frame(&ctx, egui::RawInput::default(), |ui| {
            ui.diff_style(Around, |ui| {
                Diff::new(&mut document).style(&own).show(ui);
            });
        });
        assert!(own.0.load(std::sync::atomic::Ordering::Relaxed));
        assert!(!AROUND.0.load(std::sync::atomic::Ordering::Relaxed));
        frame(&ctx, egui::RawInput::default(), |ui| {
            ui.diff_style(Around, |ui| {
                Diff::new(&mut document).show(ui);
            });
        });
        assert!(AROUND.0.load(std::sync::atomic::Ordering::Relaxed));
    }

    #[test]
    fn clicking_a_fold_opens_it() {
        let ctx = egui::Context::default();
        let mut document = sample();
        let mut first_row = Rect::NOTHING;
        frame(&ctx, egui::RawInput::default(), |ui| {
            let shown = Diff::new(&mut document).show(ui);
            first_row = shown.rect;
        });
        let point = first_row.left_top() + vec2(40.0, 4.0);
        let click = |pressed| egui::Event::PointerButton {
            pos: point,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut expanded = None;
        for events in [
            vec![egui::Event::PointerMoved(point)],
            vec![click(true)],
            vec![click(false)],
        ] {
            frame(
                &ctx,
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    expanded = expanded.or(Diff::new(&mut document).show(ui).expanded);
                },
            );
        }
        assert_eq!(expanded, Some(0));
        assert!(document.folds()[0].expanded);
    }
}
