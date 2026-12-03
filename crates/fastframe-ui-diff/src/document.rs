//! The diff itself: which lines were kept, removed and added, which words
//! changed inside a changed line, and which runs of unchanged lines are
//! folded away. Computed once, when the texts change, never per frame.

use std::ops::Range;

use similar::{Algorithm, DiffOp};

/// Unchanged lines shown either side of a change unless a document says
/// otherwise, as `git diff` shows.
pub const DEFAULT_CONTEXT: usize = 3;

/// A fold must hide at least this many lines: folding one line away
/// would put a row in its place that says so.
const MIN_FOLDED: usize = 2;

/// Lines longer than this, in bytes, get no word highlights: comparing
/// their words would cost more than it shows.
const MAX_EMPHASIS_LINE: usize = 2_000;

/// What happened to a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LineKind {
    /// In both texts.
    Unchanged,
    /// Only in the old text.
    Deleted,
    /// Only in the new text.
    Inserted,
}

/// One line of a diff, in the order a unified diff shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    /// Whether it was kept, removed or added.
    pub kind: LineKind,
    /// Its number in the old text, from 1, unless it was added.
    pub old_number: Option<u32>,
    /// Its number in the new text, from 1, unless it was removed.
    pub new_number: Option<u32>,
    /// Its bytes in the old text (kept and removed lines) or the new one
    /// (added lines), without the line break.
    text: Range<u32>,
    /// Its word highlights, as indices into the document's list of them.
    emphasis: Range<u32>,
}

/// How a [`Diff`](crate::Diff) lays the two texts out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DiffLayout {
    /// One column: removed lines, then the lines that replace them. The
    /// default.
    #[default]
    Unified,
    /// The old text on the left and the new one on the right, changed
    /// lines side by side.
    SideBySide,
}

/// One row of a laid-out diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffRow {
    /// A line, by its index in [`DiffDocument::lines`] (unified).
    Line(u32),
    /// The old side's line and the new side's, either missing where the
    /// other side has more lines (side by side). An unchanged line is on
    /// both sides.
    Pair {
        /// The old text's line, by index in [`DiffDocument::lines`].
        old: Option<u32>,
        /// The new text's line, by index in [`DiffDocument::lines`].
        new: Option<u32>,
    },
    /// A run of unchanged lines folded away, by its index in
    /// [`DiffDocument::folds`].
    Folded(u32),
}

/// A run of unchanged lines that can be folded away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fold {
    /// The lines it hides, as indices into [`DiffDocument::lines`].
    pub lines: Range<u32>,
    /// Whether it is open, showing its lines.
    pub expanded: bool,
}

impl Fold {
    /// How many lines it hides.
    #[must_use]
    pub fn len(&self) -> usize {
        (self.lines.end - self.lines.start) as usize
    }

    /// Whether it hides no lines. Never true of a fold a document made.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

/// Two texts compared line by line, ready for a [`Diff`](crate::Diff) to
/// show.
///
/// Build one when the texts change and keep it: comparing is the slow
/// part, showing reads what it worked out. Changed lines that replace
/// each other are also compared word by word, so a row can highlight just
/// the words that changed. Long runs of unchanged lines are folded down to
/// [`DEFAULT_CONTEXT`] lines either side of each change; a fold opens when
/// its row is clicked, or with [`DiffDocument::expand`].
///
/// ```
/// use fastframe_ui_diff::{DiffDocument, LineKind};
///
/// let document = DiffDocument::new("one\ntwo\nthree\n", "one\n2\nthree\n");
/// assert_eq!(document.deletions(), 1);
/// assert_eq!(document.insertions(), 1);
/// let kinds: Vec<LineKind> = document.lines().iter().map(|line| line.kind).collect();
/// assert_eq!(
///     kinds,
///     [LineKind::Unchanged, LineKind::Deleted, LineKind::Inserted, LineKind::Unchanged]
/// );
/// ```
#[derive(Clone, Debug)]
pub struct DiffDocument {
    old: String,
    new: String,
    lines: Vec<DiffLine>,
    emphasis: Vec<Range<u32>>,
    folds: Vec<Fold>,
    context: usize,
    unified: Vec<DiffRow>,
    side_by_side: Vec<DiffRow>,
    insertions: usize,
    deletions: usize,
    widest: usize,
}

impl DiffDocument {
    /// Compares `old` with `new`, with [`DEFAULT_CONTEXT`] lines of
    /// context around each change.
    pub fn new(old: impl Into<String>, new: impl Into<String>) -> Self {
        Self::with_context(old, new, DEFAULT_CONTEXT)
    }

    /// Compares `old` with `new`, keeping `context` unchanged lines either
    /// side of each change and folding away the rest.
    pub fn with_context(old: impl Into<String>, new: impl Into<String>, context: usize) -> Self {
        let old = old.into();
        let new = new.into();
        let old_lines = line_ranges(&old);
        let new_lines = line_ranges(&new);
        let mut builder = Builder {
            old: &old,
            new: &new,
            old_lines: &old_lines,
            new_lines: &new_lines,
            lines: Vec::with_capacity(old_lines.len().max(new_lines.len())),
            emphasis: Vec::new(),
            pending_deleted: 0..0,
            pending_inserted: 0..0,
        };
        {
            let old_slices: Vec<&str> = old_lines.iter().map(|range| &old[range.clone()]).collect();
            let new_slices: Vec<&str> = new_lines.iter().map(|range| &new[range.clone()]).collect();
            let ops = similar::capture_diff_slices(Algorithm::Myers, &old_slices, &new_slices);
            for op in &ops {
                builder.op(op);
            }
            builder.flush();
        }
        let Builder {
            lines, emphasis, ..
        } = builder;
        let insertions = lines
            .iter()
            .filter(|line| line.kind == LineKind::Inserted)
            .count();
        let deletions = lines
            .iter()
            .filter(|line| line.kind == LineKind::Deleted)
            .count();
        let widest = lines.iter().map(|line| line.text.len()).max().unwrap_or(0);
        let mut document = Self {
            old,
            new,
            lines,
            emphasis,
            folds: Vec::new(),
            context,
            unified: Vec::new(),
            side_by_side: Vec::new(),
            insertions,
            deletions,
            widest,
        };
        document.fold();
        document
    }

    /// The old text.
    #[must_use]
    pub fn old_text(&self) -> &str {
        &self.old
    }

    /// The new text.
    #[must_use]
    pub fn new_text(&self) -> &str {
        &self.new
    }

    /// Every line, in unified order: each change's removed lines, then the
    /// lines added in their place.
    #[must_use]
    pub fn lines(&self) -> &[DiffLine] {
        &self.lines
    }

    /// A line's text, without its line break.
    #[must_use]
    pub fn text(&self, line: &DiffLine) -> &str {
        let source = if line.kind == LineKind::Inserted {
            &self.new
        } else {
            &self.old
        };
        &source[line.text.start as usize..line.text.end as usize]
    }

    /// The bytes of a changed line's text that differ from the line it
    /// replaces, in order and apart. Empty for unchanged lines, for lines
    /// with nothing opposite them, and for lines so different that
    /// highlighting words would mark nearly all of them.
    #[must_use]
    pub fn emphasis(&self, line: &DiffLine) -> &[Range<u32>] {
        &self.emphasis[line.emphasis.start as usize..line.emphasis.end as usize]
    }

    /// The runs of unchanged lines that fold away.
    #[must_use]
    pub fn folds(&self) -> &[Fold] {
        &self.folds
    }

    /// The rows to show in `layout`, with the folded runs closed.
    #[must_use]
    pub fn rows(&self, layout: DiffLayout) -> &[DiffRow] {
        match layout {
            DiffLayout::Unified => &self.unified,
            DiffLayout::SideBySide => &self.side_by_side,
        }
    }

    /// How many lines were added.
    #[must_use]
    pub fn insertions(&self) -> usize {
        self.insertions
    }

    /// How many lines were removed.
    #[must_use]
    pub fn deletions(&self) -> usize {
        self.deletions
    }

    /// Whether the two texts have the same lines.
    #[must_use]
    pub fn is_unchanged(&self) -> bool {
        self.insertions == 0 && self.deletions == 0
    }

    /// The longest line's length, in bytes.
    #[must_use]
    pub fn widest_line(&self) -> usize {
        self.widest
    }

    /// The highest line number either side, for sizing the gutter.
    #[must_use]
    pub fn last_line_number(&self) -> u32 {
        self.lines
            .iter()
            .map(|line| {
                line.old_number
                    .unwrap_or(0)
                    .max(line.new_number.unwrap_or(0))
            })
            .max()
            .unwrap_or(0)
    }

    /// The unchanged lines kept either side of a change.
    #[must_use]
    pub fn context(&self) -> usize {
        self.context
    }

    /// Keeps `context` unchanged lines either side of each change, folding
    /// the rest. Closes every fold.
    pub fn set_context(&mut self, context: usize) {
        if context != self.context {
            self.context = context;
            self.fold();
        }
    }

    /// Opens a fold, showing its lines. Out-of-range folds are ignored.
    pub fn expand(&mut self, fold: usize) {
        if let Some(fold) = self.folds.get_mut(fold)
            && !fold.expanded
        {
            fold.expanded = true;
            self.lay_out();
        }
    }

    /// Opens every fold, showing every line.
    pub fn expand_all(&mut self) {
        for fold in &mut self.folds {
            fold.expanded = true;
        }
        self.lay_out();
    }

    /// Closes every fold.
    pub fn collapse_all(&mut self) {
        for fold in &mut self.folds {
            fold.expanded = false;
        }
        self.lay_out();
    }

    /// Finds the runs of unchanged lines to fold, then lays the rows out.
    fn fold(&mut self) {
        self.folds.clear();
        let count = self.lines.len();
        let mut start = 0;
        while start < count {
            if self.lines[start].kind != LineKind::Unchanged {
                start += 1;
                continue;
            }
            let mut end = start;
            while end < count && self.lines[end].kind == LineKind::Unchanged {
                end += 1;
            }
            let head = if start > 0 { self.context } else { 0 };
            let tail = if end < count { self.context } else { 0 };
            let run = end - start;
            if run >= head + tail + MIN_FOLDED {
                self.folds.push(Fold {
                    lines: to_u32(start + head)..to_u32(end - tail),
                    expanded: false,
                });
            }
            start = end;
        }
        self.lay_out();
    }

    /// Lays out both layouts' rows from the lines and the folds.
    fn lay_out(&mut self) {
        self.unified.clear();
        self.side_by_side.clear();
        let mut folds = self.folds.iter().enumerate().peekable();
        let count = self.lines.len();
        let mut index = 0;
        while index < count {
            if let Some((fold_index, fold)) = folds.peek()
                && fold.lines.start as usize == index
            {
                let (fold_index, fold) = (*fold_index, *fold);
                folds.next();
                if !fold.expanded {
                    self.unified.push(DiffRow::Folded(to_u32(fold_index)));
                    self.side_by_side.push(DiffRow::Folded(to_u32(fold_index)));
                    index = fold.lines.end as usize;
                    continue;
                }
            }
            let line = &self.lines[index];
            if line.kind == LineKind::Unchanged {
                self.unified.push(DiffRow::Line(to_u32(index)));
                self.side_by_side.push(DiffRow::Pair {
                    old: Some(to_u32(index)),
                    new: Some(to_u32(index)),
                });
                index += 1;
                continue;
            }
            // A change: its removed lines, then its added ones. Folds only
            // ever start on unchanged lines, so none starts inside it.
            let deleted_start = index;
            while index < count && self.lines[index].kind == LineKind::Deleted {
                index += 1;
            }
            let inserted_start = index;
            while index < count && self.lines[index].kind == LineKind::Inserted {
                index += 1;
            }
            let deleted = inserted_start - deleted_start;
            let inserted = index - inserted_start;
            for row in deleted_start..index {
                self.unified.push(DiffRow::Line(to_u32(row)));
            }
            for pair in 0..deleted.max(inserted) {
                self.side_by_side.push(DiffRow::Pair {
                    old: (pair < deleted).then(|| to_u32(deleted_start + pair)),
                    new: (pair < inserted).then(|| to_u32(inserted_start + pair)),
                });
            }
        }
    }
}

/// Collects the lines from the diff's operations, holding each change's
/// removed and added lines until the change ends so it can pair them up.
struct Builder<'a> {
    old: &'a str,
    new: &'a str,
    old_lines: &'a [Range<usize>],
    new_lines: &'a [Range<usize>],
    lines: Vec<DiffLine>,
    emphasis: Vec<Range<u32>>,
    pending_deleted: Range<usize>,
    pending_inserted: Range<usize>,
}

impl Builder<'_> {
    fn op(&mut self, op: &DiffOp) {
        match *op {
            DiffOp::Equal {
                old_index,
                new_index,
                len,
            } => {
                self.flush();
                for offset in 0..len {
                    let old = old_index + offset;
                    let new = new_index + offset;
                    self.lines.push(DiffLine {
                        kind: LineKind::Unchanged,
                        old_number: Some(to_u32(old + 1)),
                        new_number: Some(to_u32(new + 1)),
                        text: to_u32_range(&self.old_lines[old]),
                        emphasis: 0..0,
                    });
                }
            }
            DiffOp::Delete {
                old_index, old_len, ..
            } => self.pend(old_index..old_index + old_len, None),
            DiffOp::Insert {
                new_index, new_len, ..
            } => self.pend(0..0, Some(new_index..new_index + new_len)),
            DiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => self.pend(
                old_index..old_index + old_len,
                Some(new_index..new_index + new_len),
            ),
        }
    }

    /// Adds removed and added lines to the change being collected.
    fn pend(&mut self, deleted: Range<usize>, inserted: Option<Range<usize>>) {
        if !deleted.is_empty() {
            if self.pending_deleted.is_empty() {
                self.pending_deleted = deleted;
            } else {
                self.pending_deleted.end = deleted.end;
            }
        }
        if let Some(inserted) = inserted.filter(|range| !range.is_empty()) {
            if self.pending_inserted.is_empty() {
                self.pending_inserted = inserted;
            } else {
                self.pending_inserted.end = inserted.end;
            }
        }
    }

    /// Writes out the change being collected: its removed lines, then its
    /// added ones, each pair compared word by word.
    fn flush(&mut self) {
        let deleted = std::mem::replace(&mut self.pending_deleted, 0..0);
        let inserted = std::mem::replace(&mut self.pending_inserted, 0..0);
        if deleted.is_empty() && inserted.is_empty() {
            return;
        }
        let first_deleted = self.lines.len();
        for old in deleted.clone() {
            self.lines.push(DiffLine {
                kind: LineKind::Deleted,
                old_number: Some(to_u32(old + 1)),
                new_number: None,
                text: to_u32_range(&self.old_lines[old]),
                emphasis: 0..0,
            });
        }
        let first_inserted = self.lines.len();
        for new in inserted.clone() {
            self.lines.push(DiffLine {
                kind: LineKind::Inserted,
                old_number: None,
                new_number: Some(to_u32(new + 1)),
                text: to_u32_range(&self.new_lines[new]),
                emphasis: 0..0,
            });
        }
        for pair in 0..deleted.len().min(inserted.len()) {
            let old_text = &self.old[self.old_lines[deleted.start + pair].clone()];
            let new_text = &self.new[self.new_lines[inserted.start + pair].clone()];
            let Some((old_words, new_words)) = changed_words(old_text, new_text) else {
                continue;
            };
            let start = to_u32(self.emphasis.len());
            self.emphasis.extend(old_words);
            self.lines[first_deleted + pair].emphasis = start..to_u32(self.emphasis.len());
            let start = to_u32(self.emphasis.len());
            self.emphasis.extend(new_words);
            self.lines[first_inserted + pair].emphasis = start..to_u32(self.emphasis.len());
        }
    }
}

/// The byte ranges of `text`'s lines, without their line breaks (`\n`
/// or `\r\n`). A final line break does not start another line.
pub(crate) fn line_ranges(text: &str) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for (index, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            let end = if index > start && text.as_bytes()[index - 1] == b'\r' {
                index - 1
            } else {
                index
            };
            lines.push(start..end);
            start = index + 1;
        }
    }
    if start < text.len() {
        lines.push(start..text.len());
    }
    lines
}

/// Splits a line into words, runs of spaces, and single other characters,
/// as byte ranges.
fn words(text: &str) -> Vec<Range<usize>> {
    #[derive(PartialEq)]
    enum Class {
        Word,
        Space,
        Other,
    }
    let class = |c: char| {
        if c.is_alphanumeric() || c == '_' {
            Class::Word
        } else if c.is_whitespace() {
            Class::Space
        } else {
            Class::Other
        }
    };
    let mut words: Vec<Range<usize>> = Vec::new();
    let mut current: Option<(usize, Class)> = None;
    for (index, c) in text.char_indices() {
        let next = class(c);
        match &current {
            Some((_, previous)) if *previous == next && next != Class::Other => {}
            _ => {
                if let Some((start, _)) = current.take() {
                    words.push(start..index);
                }
                current = Some((index, next));
            }
        }
    }
    if let Some((start, _)) = current {
        words.push(start..text.len());
    }
    words
}

/// The changed byte ranges of a removed line and of the line added in its
/// place.
type ChangedWords = (Vec<Range<u32>>, Vec<Range<u32>>);

/// The words of `old` and `new` that differ, as merged byte ranges, or
/// `None` when the lines share too little for highlighting words to help.
fn changed_words(old: &str, new: &str) -> Option<ChangedWords> {
    if old.len() > MAX_EMPHASIS_LINE || new.len() > MAX_EMPHASIS_LINE {
        return None;
    }
    let old_words = words(old);
    let new_words = words(new);
    let old_slices: Vec<&str> = old_words.iter().map(|range| &old[range.clone()]).collect();
    let new_slices: Vec<&str> = new_words.iter().map(|range| &new[range.clone()]).collect();
    let ops = similar::capture_diff_slices(Algorithm::Myers, &old_slices, &new_slices);
    let mut kept = 0;
    let mut old_changed = Vec::new();
    let mut new_changed = Vec::new();
    for op in &ops {
        let (_, old_range, new_range) = op.as_tag_tuple();
        if matches!(op, DiffOp::Equal { .. }) {
            kept += old_range
                .clone()
                .map(|word| old_words[word].len())
                .sum::<usize>();
            continue;
        }
        if !old_range.is_empty() {
            push_merged(
                &mut old_changed,
                old_words[old_range.start].start..old_words[old_range.end - 1].end,
            );
        }
        if !new_range.is_empty() {
            push_merged(
                &mut new_changed,
                new_words[new_range.start].start..new_words[new_range.end - 1].end,
            );
        }
    }
    // Highlighting words helps when most of the line stayed. When little
    // did, the whole line is the change.
    let longer = old.trim().len().max(new.trim().len());
    if longer == 0 || kept * 3 < longer {
        return None;
    }
    Some((old_changed, new_changed))
}

fn push_merged(ranges: &mut Vec<Range<u32>>, range: Range<usize>) {
    let range = to_u32_range(&range);
    if let Some(last) = ranges.last_mut()
        && last.end == range.start
    {
        last.end = range.end;
        return;
    }
    ranges.push(range);
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "texts over 4 GiB are not shown in a diff view"
)]
fn to_u32(value: usize) -> u32 {
    value as u32
}

fn to_u32_range(range: &Range<usize>) -> Range<u32> {
    to_u32(range.start)..to_u32(range.end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(document: &DiffDocument) -> Vec<LineKind> {
        document.lines().iter().map(|line| line.kind).collect()
    }

    fn numbered(count: usize) -> String {
        (1..=count).map(|n| format!("line {n}\n")).collect()
    }

    #[test]
    fn the_document_keeps_both_texts() {
        let document = DiffDocument::new("a\nb\n", "a\nc\n");
        assert_eq!(document.old_text(), "a\nb\n");
        assert_eq!(document.new_text(), "a\nc\n");
    }

    #[test]
    fn lines_split_on_either_line_break_and_a_final_break_ends_the_last() {
        assert_eq!(line_ranges("a\nb"), [0..1, 2..3]);
        assert_eq!(line_ranges("a\r\nb\n"), [0..1, 3..4]);
        assert_eq!(line_ranges("\n\n"), [0..0, 1..1]);
        assert!(line_ranges("").is_empty());
    }

    #[test]
    fn a_change_lists_its_removed_lines_then_its_added_ones() {
        let document = DiffDocument::new("a\nb\nc\nd\n", "a\nB\nC\nd\ne\n");
        use LineKind::{Deleted as D, Inserted as I, Unchanged as U};
        assert_eq!(kinds(&document), [U, D, D, I, I, U, I]);
        assert_eq!(document.deletions(), 2);
        assert_eq!(document.insertions(), 3);
        let numbers: Vec<_> = document
            .lines()
            .iter()
            .map(|line| (line.old_number, line.new_number))
            .collect();
        assert_eq!(
            numbers,
            [
                (Some(1), Some(1)),
                (Some(2), None),
                (Some(3), None),
                (None, Some(2)),
                (None, Some(3)),
                (Some(4), Some(4)),
                (None, Some(5)),
            ]
        );
        let texts: Vec<_> = document
            .lines()
            .iter()
            .map(|line| document.text(line))
            .collect();
        assert_eq!(texts, ["a", "b", "c", "B", "C", "d", "e"]);
    }

    #[test]
    fn a_missing_final_line_break_is_not_a_change() {
        let document = DiffDocument::new("a\nb", "a\nb\n");
        assert!(document.is_unchanged());
    }

    #[test]
    fn side_by_side_pairs_a_changes_lines_and_pads_the_shorter_side() {
        let document = DiffDocument::new("a\nb\nc\nd\n", "a\nB\nC\nX\nd\n");
        let rows = document.rows(DiffLayout::SideBySide);
        assert_eq!(
            rows,
            [
                DiffRow::Pair {
                    old: Some(0),
                    new: Some(0)
                },
                DiffRow::Pair {
                    old: Some(1),
                    new: Some(3)
                },
                DiffRow::Pair {
                    old: Some(2),
                    new: Some(4)
                },
                DiffRow::Pair {
                    old: None,
                    new: Some(5)
                },
                DiffRow::Pair {
                    old: Some(6),
                    new: Some(6)
                },
            ]
        );
        assert_eq!(
            document.rows(DiffLayout::Unified).len(),
            document.lines().len()
        );
    }

    #[test]
    fn long_unchanged_runs_fold_down_to_their_context() {
        let old = numbered(40);
        let new = old.replace("line 20\n", "line twenty\n");
        let document = DiffDocument::new(old, new);
        // Lines 1 to 16 fold, 17 to 19 stay, the change, 21 to 23 stay, the
        // rest fold.
        assert_eq!(document.folds().len(), 2);
        assert_eq!(document.folds()[0].lines, 0..16);
        assert_eq!(document.folds()[1].len(), 17);
        let rows = document.rows(DiffLayout::Unified);
        assert_eq!(rows.first(), Some(&DiffRow::Folded(0)));
        assert_eq!(rows.last(), Some(&DiffRow::Folded(1)));
        assert_eq!(rows.len(), 1 + 3 + 2 + 3 + 1);
    }

    #[test]
    fn a_fold_never_hides_a_single_line() {
        let old = numbered(8);
        let new = old.replace("line 5\n", "line five\n");
        // Four lines before the change: three of context and one more.
        let document = DiffDocument::new(old, new);
        assert!(document.folds().is_empty());
    }

    #[test]
    fn identical_texts_fold_into_one_row() {
        let text = numbered(100);
        let document = DiffDocument::new(text.clone(), text);
        assert!(document.is_unchanged());
        assert_eq!(document.rows(DiffLayout::Unified), [DiffRow::Folded(0)]);
        assert_eq!(document.folds()[0].len(), 100);
    }

    #[test]
    fn expanding_a_fold_shows_its_lines_and_context_refolds() {
        let old = numbered(40);
        let new = old.replace("line 20\n", "line twenty\n");
        let mut document = DiffDocument::new(old, new);
        document.expand(0);
        assert!(document.folds()[0].expanded);
        assert_eq!(document.rows(DiffLayout::Unified).len(), 16 + 3 + 2 + 3 + 1);
        document.expand(99);
        document.expand_all();
        assert_eq!(document.rows(DiffLayout::Unified).len(), 41);
        document.collapse_all();
        assert_eq!(document.rows(DiffLayout::Unified).len(), 10);
        document.set_context(0);
        assert_eq!(document.rows(DiffLayout::Unified).len(), 4);
    }

    #[test]
    fn replaced_lines_highlight_only_the_words_that_changed() {
        let document = DiffDocument::new(
            "let total = price * count;\n",
            "let total = price * quantity;\n",
        );
        let lines = document.lines();
        let old = &lines[0];
        let new = &lines[1];
        let highlighted = |line: &DiffLine| -> Vec<&str> {
            document
                .emphasis(line)
                .iter()
                .map(|range| &document.text(line)[range.start as usize..range.end as usize])
                .collect()
        };
        assert_eq!(highlighted(old), ["count"]);
        assert_eq!(highlighted(new), ["quantity"]);
    }

    #[test]
    fn lines_with_little_in_common_get_no_word_highlights() {
        let document = DiffDocument::new("fn alpha() {}\n", "struct Beta;\n");
        for line in document.lines() {
            assert!(document.emphasis(line).is_empty());
        }
    }

    #[test]
    fn several_thousand_lines_diff_quickly() {
        let old: String = (0..5_000)
            .map(|n| format!("    let value_{n} = compute({n});\n"))
            .collect();
        let new = old
            .lines()
            .enumerate()
            .map(|(n, line)| {
                if n % 97 == 0 {
                    format!("{}\n", line.replace("compute", "recompute"))
                } else {
                    format!("{line}\n")
                }
            })
            .collect::<String>();
        let document = DiffDocument::new(old, new);
        assert_eq!(document.deletions(), 52);
        assert_eq!(document.insertions(), 52);
        assert!(document.rows(DiffLayout::Unified).len() < 52 * 8 + 53);
    }
}
