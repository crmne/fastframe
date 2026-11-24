//! A small Markdown parser: CommonMark's common subset, plus GitHub's
//! tables, strikethrough, task items and bare links.
//!
//! Block structure is found line by line, with containers (block quotes
//! and list items) parsed again from their own stripped lines. Inline
//! spans follow CommonMark's delimiter algorithm, flanking rules and the
//! rule of three included. Left out: reference links and their
//! definitions, raw HTML, footnotes and math.

use std::ops::Range;

/// A block of a Markdown document.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Block {
    /// An ATX (`#`) or setext (underlined) heading, level 1 to 6.
    Heading { level: u8, content: Vec<Inline> },
    /// A paragraph.
    Paragraph(Vec<Inline>),
    /// A fenced or indented code block, with the fence's language.
    Code { lang: Option<String>, text: String },
    /// A block quote.
    Quote(Vec<Block>),
    /// A bulleted or numbered list.
    List(List),
    /// A thematic break.
    Rule,
    /// A GitHub table.
    Table(Table),
}

/// A bulleted or numbered list.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct List {
    /// Numbered rather than bulleted.
    pub(crate) ordered: bool,
    /// The first item's number.
    pub(crate) start: u32,
    /// No blank lines between items or their blocks.
    pub(crate) tight: bool,
    /// The items.
    pub(crate) items: Vec<Item>,
}

/// One item of a list.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
    /// For a task item (`[ ]` or `[x]`), whether it is done.
    pub(crate) task: Option<bool>,
    /// The item's blocks.
    pub(crate) blocks: Vec<Block>,
}

/// How a table column aligns its cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ColumnAlign {
    /// No colon in the delimiter row.
    None,
    /// `:---`.
    Left,
    /// `:---:`.
    Center,
    /// `---:`.
    Right,
}

/// A GitHub table.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Table {
    /// Each column's alignment.
    pub(crate) align: Vec<ColumnAlign>,
    /// The header row's cells.
    pub(crate) head: Vec<Vec<Inline>>,
    /// The body rows, each as wide as the header.
    pub(crate) rows: Vec<Vec<Vec<Inline>>>,
}

/// An inline span.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Inline {
    /// Plain text.
    Text(String),
    /// A code span.
    Code(String),
    /// Emphasis (`*a*`), drawn in italics.
    Emphasis(Vec<Inline>),
    /// Strong emphasis (`**a**`), drawn bold.
    Strong(Vec<Inline>),
    /// Strikethrough (`~~a~~`).
    Strike(Vec<Inline>),
    /// A link: inline, autolink or bare URL.
    Link { url: String, content: Vec<Inline> },
    /// An image, shown as a link to it with its alternative text.
    Image { url: String, alt: String },
    /// A line break in the source, shown as a space.
    SoftBreak,
    /// A hard line break (two trailing spaces or a backslash).
    HardBreak,
}

/// Parses a Markdown document into blocks.
pub(crate) fn parse(source: &str) -> Vec<Block> {
    let lines: Vec<String> = source
        .split('\n')
        .map(|line| expand_tabs(line.strip_suffix('\r').unwrap_or(line)))
        .collect();
    blocks(&lines)
}

/// The text of `inlines` without formatting, as an image's alternative
/// text or a heading's accessible name.
pub(crate) fn plain_text(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            Inline::Text(text) | Inline::Code(text) => out.push_str(text),
            Inline::Emphasis(children) | Inline::Strong(children) | Inline::Strike(children) => {
                out.push_str(&plain_text(children));
            }
            Inline::Link { content, .. } => out.push_str(&plain_text(content)),
            Inline::Image { alt, .. } => out.push_str(alt),
            Inline::SoftBreak => out.push(' '),
            Inline::HardBreak => out.push('\n'),
        }
    }
    out
}

/// Tabs in a line's indentation, as spaces to the next multiple of four.
fn expand_tabs(line: &str) -> String {
    if !line.contains('\t') {
        return line.to_owned();
    }
    let mut out = String::with_capacity(line.len() + 8);
    let mut leading = true;
    for c in line.chars() {
        if leading && c == '\t' {
            let width = 4 - out.chars().count() % 4;
            out.extend(std::iter::repeat_n(' ', width));
        } else {
            if c != ' ' {
                leading = false;
            }
            out.push(c);
        }
    }
    out
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// `line` without up to `count` leading spaces.
fn strip_indent(line: &str, count: usize) -> &str {
    let spaces = indent(line).min(count);
    &line[spaces..]
}

/// A list item's marker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Marker {
    ordered: bool,
    /// The bullet, or the number's delimiter (`.` or `)`).
    symbol: char,
    start: u32,
    /// The marker's own width in bytes.
    width: usize,
    /// Where the item's content starts, from the marker's start.
    content: usize,
    /// Nothing follows the marker on its line.
    empty: bool,
}

fn list_marker(rest: &str) -> Option<Marker> {
    let bytes = rest.as_bytes();
    let (ordered, symbol, start, width) = match bytes.first()? {
        b'-' | b'+' | b'*' => (false, bytes[0] as char, 1, 1),
        b'0'..=b'9' => {
            let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
            if digits > 9 {
                return None;
            }
            let delimiter = *bytes.get(digits)?;
            if delimiter != b'.' && delimiter != b')' {
                return None;
            }
            let start = rest[..digits].parse().ok()?;
            (true, delimiter as char, start, digits + 1)
        }
        _ => return None,
    };
    let after = &rest[width..];
    if !(after.is_empty() || after.starts_with(' ')) {
        return None;
    }
    let empty = after.trim().is_empty();
    let spaces = indent(after);
    let content = if empty || spaces > 4 {
        width + 1
    } else {
        width + spaces
    };
    Some(Marker {
        ordered,
        symbol,
        start,
        width,
        content,
        empty,
    })
}

/// The fence character, its run length and the info string.
fn fence_open(rest: &str) -> Option<(char, usize, String)> {
    let c = rest.chars().next()?;
    if c != '`' && c != '~' {
        return None;
    }
    let run = rest.chars().take_while(|&x| x == c).count();
    if run < 3 {
        return None;
    }
    let info = rest[run..].trim();
    if c == '`' && info.contains('`') {
        return None;
    }
    Some((c, run, info.to_owned()))
}

fn is_fence_close(line: &str, c: char, run: usize) -> bool {
    if indent(line) > 3 {
        return false;
    }
    let rest = line.trim_start();
    let count = rest.chars().take_while(|&x| x == c).count();
    count >= run && rest[count..].trim().is_empty()
}

fn atx(rest: &str) -> Option<(u8, &str)> {
    let level = rest.bytes().take_while(|&b| b == b'#').count();
    if !(1..=6).contains(&level) {
        return None;
    }
    let after = &rest[level..];
    if !(after.is_empty() || after.starts_with(' ')) {
        return None;
    }
    let content = after.trim();
    let without = content.trim_end_matches('#');
    let content = if without.is_empty() {
        ""
    } else if without.ends_with(' ') {
        without.trim_end()
    } else {
        content
    };
    Some((level as u8, content))
}

fn is_rule(rest: &str) -> bool {
    let mut marks = rest.chars().filter(|c| !c.is_whitespace());
    let Some(first) = marks.next() else {
        return false;
    };
    if !matches!(first, '*' | '-' | '_') {
        return false;
    }
    let mut count = 1;
    for c in marks {
        if c != first {
            return false;
        }
        count += 1;
    }
    count >= 3
}

/// The setext level `rest` underlines a paragraph with.
fn setext(rest: &str) -> Option<u8> {
    let line = rest.trim_end();
    if !line.is_empty() && line.bytes().all(|b| b == b'=') {
        Some(1)
    } else if !line.is_empty() && line.bytes().all(|b| b == b'-') {
        Some(2)
    } else {
        None
    }
}

/// Whether `line` starts a block that ends a paragraph (or a lazy
/// continuation line).
fn interrupts(line: &str) -> bool {
    let ind = indent(line);
    if ind > 3 {
        return false;
    }
    let rest = &line[ind..];
    atx(rest).is_some()
        || fence_open(rest).is_some()
        || rest.starts_with('>')
        || is_rule(rest)
        || list_marker(rest)
            .is_some_and(|marker| !marker.empty && (!marker.ordered || marker.start == 1))
}

fn blocks(lines: &[String]) -> Vec<Block> {
    spanned_blocks(lines)
        .into_iter()
        .map(|(block, _)| block)
        .collect()
}

/// The blocks of `lines`, each with the lines it took, trailing blank
/// lines left out, so a caller can tell where blank lines separate them.
fn spanned_blocks(lines: &[String]) -> Vec<(Block, Range<usize>)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = &lines[i];
        if is_blank(line) {
            i += 1;
            continue;
        }
        let start = i;
        let ind = indent(line);
        if ind >= 4 {
            let mut code = Vec::new();
            while i < lines.len() && (is_blank(&lines[i]) || indent(&lines[i]) >= 4) {
                code.push(strip_indent(&lines[i], 4));
                i += 1;
            }
            while code.last().is_some_and(|line| line.trim().is_empty()) {
                code.pop();
                i -= 1;
            }
            out.push((
                Block::Code {
                    lang: None,
                    text: code.join("\n"),
                },
                start..i,
            ));
            continue;
        }
        let rest = &line[ind..];
        if let Some((c, run, info)) = fence_open(rest) {
            i += 1;
            let mut code = Vec::new();
            while i < lines.len() && !is_fence_close(&lines[i], c, run) {
                code.push(strip_indent(&lines[i], ind));
                i += 1;
            }
            i = (i + 1).min(lines.len());
            let lang = info.split_whitespace().next().map(unescape);
            out.push((
                Block::Code {
                    lang,
                    text: code.join("\n"),
                },
                start..i,
            ));
            continue;
        }
        if let Some((level, content)) = atx(rest) {
            out.push((
                Block::Heading {
                    level,
                    content: inlines(content),
                },
                start..i + 1,
            ));
            i += 1;
            continue;
        }
        if is_rule(rest) {
            out.push((Block::Rule, start..i + 1));
            i += 1;
            continue;
        }
        if rest.starts_with('>') {
            let mut content = Vec::new();
            while i < lines.len() {
                let line = &lines[i];
                let ind = indent(line);
                if ind <= 3 && line[ind..].starts_with('>') {
                    let after = &line[ind + 1..];
                    content.push(after.strip_prefix(' ').unwrap_or(after).to_owned());
                } else if !is_blank(line)
                    && content.last().is_some_and(|last: &String| !is_blank(last))
                    && !interrupts(line)
                {
                    // A lazy continuation of the quoted paragraph.
                    content.push(line.trim_start().to_owned());
                } else {
                    break;
                }
                i += 1;
            }
            out.push((Block::Quote(blocks(&content)), start..i));
            continue;
        }
        if list_marker(rest).is_some() {
            let (list, end) = list(lines, i);
            i = end;
            out.push((Block::List(list), start..end));
            continue;
        }
        if let Some((table, end)) = table(lines, i) {
            out.push((Block::Table(table), start..end));
            i = end;
            continue;
        }
        let mut text = vec![line.trim_start()];
        i += 1;
        let mut heading = None;
        while i < lines.len() {
            let line = &lines[i];
            if is_blank(line) {
                break;
            }
            let ind = indent(line);
            if ind <= 3
                && let Some(level) = setext(&line[ind..])
            {
                heading = Some(level);
                i += 1;
                break;
            }
            if interrupts(line) {
                break;
            }
            text.push(line.trim_start());
            i += 1;
        }
        let joined = text.join("\n");
        let content = inlines(joined.trim_end());
        out.push((
            match heading {
                Some(level) => Block::Heading { level, content },
                None => Block::Paragraph(content),
            },
            start..i,
        ));
    }
    out
}

/// Parses the list starting at `lines[start]`, returning it and the line
/// after it (trailing blank lines not included).
fn list(lines: &[String], start: usize) -> (List, usize) {
    let first = list_marker(&lines[start][indent(&lines[start])..]).expect("a list marker");
    let mut items = Vec::new();
    let mut tight = true;
    let mut i = start;
    loop {
        let line = &lines[i];
        let ind = indent(line);
        let marker = list_marker(&line[ind..]).expect("a list marker");
        let width = ind + marker.content;
        let after = &line[ind + marker.width..];
        let mut first_line = strip_indent(after, marker.content - marker.width);
        let mut task = None;
        for (prefix, done) in [("[ ]", false), ("[x]", true), ("[X]", true)] {
            if let Some(rest) = first_line.strip_prefix(prefix)
                && (rest.is_empty() || rest.starts_with(' '))
            {
                task = Some(done);
                first_line = rest.trim_start();
            }
        }
        let mut content = vec![first_line.to_owned()];
        i += 1;
        let mut blank = false;
        while i < lines.len() {
            let line = &lines[i];
            if is_blank(line) {
                if content.len() == 1 && content[0].trim().is_empty() {
                    // An item can start with at most one blank line.
                    break;
                }
                blank = true;
                content.push(String::new());
            } else if indent(line) >= width {
                blank = false;
                content.push(strip_indent(line, width).to_owned());
            } else if !blank
                && !interrupts(line)
                && !(indent(line) <= 3 && list_marker(line.trim_start()).is_some())
                && !content[0].trim().is_empty()
            {
                content.push(line.trim_start().to_owned());
            } else {
                break;
            }
            i += 1;
        }
        let mut trailing = 0;
        while content.len() > 1 && content.last().is_some_and(|line| line.is_empty()) {
            content.pop();
            trailing += 1;
        }
        let spanned = spanned_blocks(&content);
        if spanned
            .windows(2)
            .any(|pair| pair[1].1.start > pair[0].1.end)
        {
            tight = false;
        }
        items.push(Item {
            task,
            blocks: spanned.into_iter().map(|(block, _)| block).collect(),
        });
        let next = lines.get(i).and_then(|line| {
            let ind = indent(line);
            let rest = &line[ind..];
            (ind <= 3 && !is_rule(rest))
                .then(|| list_marker(rest))
                .flatten()
        });
        match next {
            Some(next) if next.ordered == first.ordered && next.symbol == first.symbol => {
                if trailing > 0 {
                    tight = false;
                }
            }
            _ => {
                return (
                    List {
                        ordered: first.ordered,
                        start: first.start,
                        tight,
                        items,
                    },
                    i - trailing,
                );
            }
        }
    }
}

/// The cells of a table row, split on unescaped pipes outside code spans.
fn split_row(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = if line.ends_with('|') && !line.ends_with("\\|") {
        &line[..line.len() - 1]
    } else {
        line
    };
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut chars = line.chars().peekable();
    let mut code = 0;
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                cell.push('|');
            }
            '`' => {
                let mut run = 1;
                while chars.peek() == Some(&'`') {
                    chars.next();
                    run += 1;
                }
                if code == 0 {
                    code = run;
                } else if code == run {
                    code = 0;
                }
                cell.extend(std::iter::repeat_n('`', run));
            }
            '|' if code == 0 => cells.push(std::mem::take(&mut cell)),
            _ => cell.push(c),
        }
    }
    cells.push(cell);
    cells
        .into_iter()
        .map(|cell| cell.trim().to_owned())
        .collect()
}

fn delimiter_row(line: &str) -> Option<Vec<ColumnAlign>> {
    if !line.contains('-') || indent(line) > 3 {
        return None;
    }
    split_row(line)
        .iter()
        .map(|cell| {
            let left = cell.starts_with(':');
            let right = cell.ends_with(':');
            let dashes = cell.trim_matches(':');
            if dashes.is_empty() || !dashes.bytes().all(|b| b == b'-') {
                return None;
            }
            Some(match (left, right) {
                (true, true) => ColumnAlign::Center,
                (true, false) => ColumnAlign::Left,
                (false, true) => ColumnAlign::Right,
                (false, false) => ColumnAlign::None,
            })
        })
        .collect()
}

fn table(lines: &[String], start: usize) -> Option<(Table, usize)> {
    let header = &lines[start];
    if !header.contains('|') {
        return None;
    }
    let align = delimiter_row(lines.get(start + 1)?)?;
    let head = split_row(header);
    if head.len() != align.len() {
        return None;
    }
    let mut i = start + 2;
    let mut rows = Vec::new();
    while i < lines.len() && !is_blank(&lines[i]) && !interrupts(&lines[i]) {
        let mut cells = split_row(&lines[i]);
        cells.resize(align.len(), String::new());
        rows.push(cells.iter().map(|cell| inlines(cell)).collect());
        i += 1;
    }
    Some((
        Table {
            head: head.iter().map(|cell| inlines(cell)).collect(),
            align,
            rows,
        },
        i,
    ))
}

/// Backslash escapes resolved, for an info string.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(&next) = chars.peek()
            && next.is_ascii_punctuation()
        {
            out.push(next);
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

// Inline spans.

/// A run of `*`, `_` or `~` that may open or close emphasis.
#[derive(Clone, Copy, Debug)]
struct Delimiter {
    c: char,
    count: usize,
    original: usize,
    open: bool,
    close: bool,
}

enum Node {
    Text(String),
    Delimiter(Delimiter),
    Bracket { image: bool, active: bool },
    Inline(Inline),
}

fn is_punctuation(c: char) -> bool {
    c.is_ascii_punctuation() || (!c.is_alphanumeric() && !c.is_whitespace() && !c.is_control())
}

/// Parses inline spans.
pub(crate) fn inlines(text: &str) -> Vec<Inline> {
    let chars: Vec<char> = text.chars().collect();
    let mut nodes: Vec<Node> = Vec::new();
    let mut buffer = String::new();
    let flush = |buffer: &mut String, nodes: &mut Vec<Node>| {
        if !buffer.is_empty() {
            nodes.push(Node::Text(std::mem::take(buffer)));
        }
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' => match chars.get(i + 1) {
                Some('\n') => {
                    flush(&mut buffer, &mut nodes);
                    nodes.push(Node::Inline(Inline::HardBreak));
                    i = skip_spaces(&chars, i + 2);
                }
                Some(&next) if next.is_ascii_punctuation() => {
                    buffer.push(next);
                    i += 2;
                }
                _ => {
                    buffer.push('\\');
                    i += 1;
                }
            },
            '`' => {
                let run = run_length(&chars, i, '`');
                match find_code_close(&chars, i + run, run) {
                    Some(close) => {
                        flush(&mut buffer, &mut nodes);
                        let code: String = chars[i + run..close]
                            .iter()
                            .map(|&c| if c == '\n' { ' ' } else { c })
                            .collect();
                        let code = if code.len() >= 2
                            && code.starts_with(' ')
                            && code.ends_with(' ')
                            && !code.trim().is_empty()
                        {
                            code[1..code.len() - 1].to_owned()
                        } else {
                            code
                        };
                        nodes.push(Node::Inline(Inline::Code(code)));
                        i = close + run;
                    }
                    None => {
                        buffer.extend(std::iter::repeat_n('`', run));
                        i += run;
                    }
                }
            }
            '*' | '_' | '~' => {
                let run = run_length(&chars, i, c);
                if c == '~' && run > 2 {
                    buffer.extend(std::iter::repeat_n('~', run));
                    i += run;
                    continue;
                }
                let before = i.checked_sub(1).map(|at| chars[at]);
                let after = chars.get(i + run).copied();
                let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
                let punct = |c: Option<char>| c.is_some_and(is_punctuation);
                let left = !space(after) && (!punct(after) || space(before) || punct(before));
                let right = !space(before) && (!punct(before) || space(after) || punct(after));
                let (open, close) = if c == '_' {
                    (
                        left && (!right || punct(before)),
                        right && (!left || punct(after)),
                    )
                } else {
                    (left, right)
                };
                flush(&mut buffer, &mut nodes);
                nodes.push(Node::Delimiter(Delimiter {
                    c,
                    count: run,
                    original: run,
                    open,
                    close,
                }));
                i += run;
            }
            '!' if chars.get(i + 1) == Some(&'[') => {
                flush(&mut buffer, &mut nodes);
                nodes.push(Node::Bracket {
                    image: true,
                    active: true,
                });
                i += 2;
            }
            '[' => {
                flush(&mut buffer, &mut nodes);
                nodes.push(Node::Bracket {
                    image: false,
                    active: true,
                });
                i += 1;
            }
            ']' => {
                flush(&mut buffer, &mut nodes);
                match close_bracket(&mut nodes, &chars, i) {
                    Some(end) => i = end,
                    None => {
                        buffer.push(']');
                        i += 1;
                    }
                }
            }
            '<' => match autolink(&chars, i) {
                Some((link, end)) => {
                    flush(&mut buffer, &mut nodes);
                    nodes.push(Node::Inline(link));
                    i = end;
                }
                None => {
                    buffer.push('<');
                    i += 1;
                }
            },
            '&' => match entity(&chars, i) {
                Some((decoded, end)) => {
                    buffer.push_str(&decoded);
                    i = end;
                }
                None => {
                    buffer.push('&');
                    i += 1;
                }
            },
            '\n' => {
                let trailing = buffer.len() - buffer.trim_end_matches(' ').len();
                buffer.truncate(buffer.len() - trailing);
                flush(&mut buffer, &mut nodes);
                nodes.push(Node::Inline(if trailing >= 2 {
                    Inline::HardBreak
                } else {
                    Inline::SoftBreak
                }));
                i = skip_spaces(&chars, i + 1);
            }
            'h' | 'w' => match bare_url(&chars, i) {
                Some((link, end)) => {
                    flush(&mut buffer, &mut nodes);
                    nodes.push(Node::Inline(link));
                    i = end;
                }
                None => {
                    buffer.push(c);
                    i += 1;
                }
            },
            _ => {
                buffer.push(c);
                i += 1;
            }
        }
    }
    flush(&mut buffer, &mut nodes);
    process_emphasis(&mut nodes);
    finish(nodes)
}

fn run_length(chars: &[char], at: usize, c: char) -> usize {
    chars[at..].iter().take_while(|&&x| x == c).count()
}

fn skip_spaces(chars: &[char], mut at: usize) -> usize {
    while chars.get(at) == Some(&' ') {
        at += 1;
    }
    at
}

/// Where the backtick run of exactly `run` closing a code span starts.
fn find_code_close(chars: &[char], from: usize, run: usize) -> Option<usize> {
    let mut i = from;
    while i < chars.len() {
        if chars[i] == '`' {
            let length = run_length(chars, i, '`');
            if length == run {
                return Some(i);
            }
            i += length;
        } else {
            i += 1;
        }
    }
    None
}

/// Closes the latest bracket with the `]` at `at`, if a destination
/// follows, returning where parsing resumes.
fn close_bracket(nodes: &mut Vec<Node>, chars: &[char], at: usize) -> Option<usize> {
    let opener = nodes
        .iter()
        .rposition(|node| matches!(node, Node::Bracket { .. }))?;
    let Node::Bracket { image, active } = nodes[opener] else {
        return None;
    };
    let literal = |nodes: &mut Vec<Node>| {
        nodes[opener] = Node::Text(if image { "![" } else { "[" }.to_owned());
    };
    if !active {
        literal(nodes);
        return None;
    }
    let Some((url, end)) = destination(chars, at + 1) else {
        literal(nodes);
        return None;
    };
    let mut content: Vec<Node> = nodes.drain(opener + 1..).collect();
    nodes.pop();
    process_emphasis(&mut content);
    let content = finish(content);
    if image {
        nodes.push(Node::Inline(Inline::Image {
            url,
            alt: plain_text(&content),
        }));
    } else {
        nodes.push(Node::Inline(Inline::Link { url, content }));
        // Links cannot hold links.
        for node in nodes.iter_mut() {
            if let Node::Bracket {
                image: false,
                active,
            } = node
            {
                *active = false;
            }
        }
    }
    Some(end)
}

/// An inline link's `(destination "title")` from `at`, the URL and the
/// index after the closing parenthesis.
fn destination(chars: &[char], at: usize) -> Option<(String, usize)> {
    if chars.get(at) != Some(&'(') {
        return None;
    }
    let skip = |mut i: usize| {
        while chars.get(i).is_some_and(|c| c.is_whitespace()) {
            i += 1;
        }
        i
    };
    let mut i = skip(at + 1);
    let mut url = String::new();
    if chars.get(i) == Some(&'<') {
        i += 1;
        loop {
            match chars.get(i)? {
                '>' => {
                    i += 1;
                    break;
                }
                '\n' | '<' => return None,
                '\\' if chars.get(i + 1).is_some_and(char::is_ascii_punctuation) => {
                    url.push(chars[i + 1]);
                    i += 2;
                }
                &c => {
                    url.push(c);
                    i += 1;
                }
            }
        }
    } else {
        let mut depth = 0;
        while let Some(&c) = chars.get(i) {
            match c {
                '\\' if chars.get(i + 1).is_some_and(char::is_ascii_punctuation) => {
                    url.push(chars[i + 1]);
                    i += 2;
                    continue;
                }
                '(' => depth += 1,
                ')' if depth == 0 => break,
                ')' => depth -= 1,
                c if c.is_whitespace() || c.is_control() => break,
                _ => {}
            }
            url.push(c);
            i += 1;
        }
        if depth != 0 {
            return None;
        }
    }
    let before_title = i;
    i = skip(i);
    if i > before_title
        && let Some(&quote) = chars.get(i)
        && matches!(quote, '"' | '\'' | '(')
    {
        let close = if quote == '(' { ')' } else { quote };
        i += 1;
        loop {
            match chars.get(i)? {
                '\\' => i += 2,
                &c if c == close => {
                    i += 1;
                    break;
                }
                _ => i += 1,
            }
        }
        i = skip(i);
    }
    (chars.get(i) == Some(&')')).then_some((url, i + 1))
}

/// A `<scheme:...>` or `<name@example.com>` autolink at `at`.
fn autolink(chars: &[char], at: usize) -> Option<(Inline, usize)> {
    let close = chars[at + 1..]
        .iter()
        .position(|&c| c == '>' || c == '<' || c.is_whitespace())
        .map(|offset| at + 1 + offset)?;
    if chars[close] != '>' {
        return None;
    }
    let text: String = chars[at + 1..close].iter().collect();
    let scheme = text.split(':').next().unwrap_or_default();
    let is_uri = text.contains(':')
        && (2..=32).contains(&scheme.len())
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'));
    let url = if is_uri {
        text.clone()
    } else if is_email(&text) {
        format!("mailto:{text}")
    } else {
        return None;
    };
    Some((
        Inline::Link {
            url,
            content: vec![Inline::Text(text)],
        },
        close + 1,
    ))
}

fn is_email(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && local
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".!#$%&'*+/=?^_`{|}~-".contains(c))
        && domain.contains('.')
        && domain.split('.').all(|label| {
            !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

/// A bare `https://`, `http://` or `www.` link at `at`, as GitHub links
/// them.
fn bare_url(chars: &[char], at: usize) -> Option<(Inline, usize)> {
    if at > 0 && !(chars[at - 1].is_whitespace() || "*_~(\"'".contains(chars[at - 1])) {
        return None;
    }
    let starts = |prefix: &str| {
        prefix
            .chars()
            .enumerate()
            .all(|(offset, c)| chars.get(at + offset) == Some(&c))
    };
    let prefix = ["https://", "http://", "www."]
        .into_iter()
        .find(|prefix| starts(prefix))?;
    let mut end = at;
    while end < chars.len() && !chars[end].is_whitespace() && chars[end] != '<' {
        end += 1;
    }
    loop {
        let last = chars[end - 1];
        if "?!.,:*_~'\";".contains(last) {
            end -= 1;
        } else if last == ')' {
            let opens = chars[at..end].iter().filter(|&&c| c == '(').count();
            let closes = chars[at..end].iter().filter(|&&c| c == ')').count();
            if closes > opens {
                end -= 1;
            } else {
                break;
            }
        } else {
            break;
        }
    }
    if end <= at + prefix.len() {
        return None;
    }
    let text: String = chars[at..end].iter().collect();
    let url = if prefix == "www." {
        format!("http://{text}")
    } else {
        text.clone()
    };
    Some((
        Inline::Link {
            url,
            content: vec![Inline::Text(text)],
        },
        end,
    ))
}

/// The common named entities, and numeric ones.
fn entity(chars: &[char], at: usize) -> Option<(String, usize)> {
    let semicolon = chars[at + 1..]
        .iter()
        .take(32)
        .position(|&c| c == ';')
        .map(|offset| at + 1 + offset)?;
    let name: String = chars[at + 1..semicolon].iter().collect();
    let decoded = if let Some(number) = name.strip_prefix('#') {
        let value = if let Some(hex) = number.strip_prefix(['x', 'X']) {
            if !(1..=6).contains(&hex.len()) {
                return None;
            }
            u32::from_str_radix(hex, 16).ok()?
        } else {
            if !(1..=7).contains(&number.len()) || !number.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            number.parse().ok()?
        };
        let c = char::from_u32(value)
            .filter(|&c| c != '\0')
            .unwrap_or('\u{FFFD}');
        c.to_string()
    } else {
        let c = match name.as_str() {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            "nbsp" => '\u{a0}',
            "copy" => '©',
            "reg" => '®',
            "trade" => '™',
            "hellip" => '…',
            "mdash" => '\u{2014}',
            "ndash" => '–',
            "lsquo" => '‘',
            "rsquo" => '’',
            "ldquo" => '“',
            "rdquo" => '”',
            "laquo" => '«',
            "raquo" => '»',
            "times" => '×',
            "divide" => '÷',
            "deg" => '°',
            "plusmn" => '±',
            "middot" => '·',
            "bull" => '•',
            "euro" => '€',
            "pound" => '£',
            "yen" => '¥',
            "cent" => '¢',
            "sect" => '§',
            "para" => '¶',
            "larr" => '←',
            "rarr" => '→',
            "uarr" => '↑',
            "darr" => '↓',
            _ => return None,
        };
        c.to_string()
    };
    Some((decoded, semicolon + 1))
}

/// CommonMark's "process emphasis": pairs closers with the nearest
/// matching opener and wraps what lies between.
fn process_emphasis(nodes: &mut Vec<Node>) {
    let mut closer = 0;
    while closer < nodes.len() {
        let Node::Delimiter(close) = nodes[closer] else {
            closer += 1;
            continue;
        };
        if !close.close {
            closer += 1;
            continue;
        }
        let opener = (0..closer).rev().find(|&at| {
            let Node::Delimiter(open) = nodes[at] else {
                return false;
            };
            if open.c != close.c || !open.open {
                return false;
            }
            if close.c == '~' {
                return open.count == close.count;
            }
            let either_both = (open.open && open.close) || (close.open && close.close);
            !(either_both
                && (open.original + close.original) % 3 == 0
                && !(open.original % 3 == 0 && close.original % 3 == 0))
        });
        let Some(opener) = opener else {
            closer += 1;
            continue;
        };
        let Node::Delimiter(open) = nodes[opener] else {
            unreachable!("the opener is a delimiter");
        };
        let used = if close.c == '~' {
            close.count
        } else if open.count >= 2 && close.count >= 2 {
            2
        } else {
            1
        };
        let inner: Vec<Node> = nodes.drain(opener + 1..closer).collect();
        let children = finish(inner);
        let span = match (close.c, used) {
            ('~', _) => Inline::Strike(children),
            (_, 2) => Inline::Strong(children),
            _ => Inline::Emphasis(children),
        };
        nodes.insert(opener + 1, Node::Inline(span));
        let mut close_at = opener + 2;
        if let Node::Delimiter(open) = &mut nodes[opener] {
            open.count -= used;
        }
        if let Node::Delimiter(close) = &mut nodes[close_at] {
            close.count -= used;
        }
        if matches!(nodes[opener], Node::Delimiter(Delimiter { count: 0, .. })) {
            nodes.remove(opener);
            close_at -= 1;
        }
        if matches!(nodes[close_at], Node::Delimiter(Delimiter { count: 0, .. })) {
            nodes.remove(close_at);
        }
        closer = close_at;
    }
}

/// Nodes as spans: unmatched delimiters and brackets become text, and
/// neighbouring text joins up.
fn finish(nodes: Vec<Node>) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let inline = match node {
            Node::Text(text) => Inline::Text(text),
            Node::Delimiter(delimiter) => {
                Inline::Text(std::iter::repeat_n(delimiter.c, delimiter.count).collect())
            }
            Node::Bracket { image, .. } => Inline::Text(if image { "![" } else { "[" }.to_owned()),
            Node::Inline(inline) => inline,
        };
        if let (Some(Inline::Text(last)), Inline::Text(text)) = (out.last_mut(), &inline) {
            last.push_str(text);
        } else if !matches!(&inline, Inline::Text(text) if text.is_empty()) {
            out.push(inline);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Inline {
        Inline::Text(text.to_owned())
    }

    fn para(inlines: Vec<Inline>) -> Block {
        Block::Paragraph(inlines)
    }

    fn link(url: &str, content: Vec<Inline>) -> Inline {
        Inline::Link {
            url: url.to_owned(),
            content,
        }
    }

    #[test]
    fn paragraphs_split_on_blank_lines() {
        assert_eq!(
            parse("one\ntwo\n\nthree"),
            vec![
                para(vec![text("one"), Inline::SoftBreak, text("two")]),
                para(vec![text("three")]),
            ]
        );
        assert_eq!(parse(""), vec![]);
        assert_eq!(parse("\n\n  \n"), vec![]);
    }

    #[test]
    fn trailing_spaces_and_backslashes_break_lines() {
        assert_eq!(
            inlines("a  \nb\\\nc \nd"),
            vec![
                text("a"),
                Inline::HardBreak,
                text("b"),
                Inline::HardBreak,
                text("c"),
                Inline::SoftBreak,
                text("d"),
            ]
        );
    }

    #[test]
    fn atx_headings_take_levels_and_drop_closing_hashes() {
        assert_eq!(
            parse("# One\n### Three ###\n####### seven"),
            vec![
                Block::Heading {
                    level: 1,
                    content: vec![text("One")]
                },
                Block::Heading {
                    level: 3,
                    content: vec![text("Three")]
                },
                para(vec![text("####### seven")]),
            ]
        );
        assert_eq!(parse("#hashtag"), vec![para(vec![text("#hashtag")])]);
        assert_eq!(
            parse("# foo#"),
            vec![Block::Heading {
                level: 1,
                content: vec![text("foo#")]
            }]
        );
        assert_eq!(
            parse("#"),
            vec![Block::Heading {
                level: 1,
                content: vec![]
            }]
        );
    }

    #[test]
    fn setext_underlines_make_headings() {
        assert_eq!(
            parse("Title\nmore\n===\n\nSub\n---"),
            vec![
                Block::Heading {
                    level: 1,
                    content: vec![text("Title"), Inline::SoftBreak, text("more")]
                },
                Block::Heading {
                    level: 2,
                    content: vec![text("Sub")]
                },
            ]
        );
    }

    #[test]
    fn rules_need_three_of_one_mark() {
        assert_eq!(parse("***\n- - -\n___"), vec![Block::Rule; 3]);
        assert_eq!(parse("--"), vec![para(vec![text("--")])]);
        assert_eq!(
            parse("*-*"),
            vec![para(vec![Inline::Emphasis(vec![text("-")])])]
        );
        assert_eq!(
            parse("para\n\n---"),
            vec![para(vec![text("para")]), Block::Rule]
        );
    }

    #[test]
    fn fenced_code_keeps_its_text_and_language() {
        assert_eq!(
            parse("```rust ignore\nfn main() {}\n\n  *x*\n```\nafter"),
            vec![
                Block::Code {
                    lang: Some("rust".to_owned()),
                    text: "fn main() {}\n\n  *x*".to_owned()
                },
                para(vec![text("after")]),
            ]
        );
        assert_eq!(
            parse("~~~~\n~~~\n~~~~"),
            vec![Block::Code {
                lang: None,
                text: "~~~".to_owned()
            }]
        );
        // An unclosed fence runs to the end.
        assert_eq!(
            parse("```\ncode"),
            vec![Block::Code {
                lang: None,
                text: "code".to_owned()
            }]
        );
        // An indented fence takes its indentation off the content.
        assert_eq!(
            parse("  ```\n  a\n    b\n  ```"),
            vec![Block::Code {
                lang: None,
                text: "a\n  b".to_owned()
            }]
        );
        // Backticks in a backtick fence's info make it inline code.
        assert_eq!(parse("``` a`b"), vec![para(vec![text("``` a`b")])]);
    }

    #[test]
    fn indented_code_needs_four_spaces_or_a_tab() {
        assert_eq!(
            parse("    let x = 1;\n\n\tlet y;\n\npara"),
            vec![
                Block::Code {
                    lang: None,
                    text: "let x = 1;\n\nlet y;".to_owned()
                },
                para(vec![text("para")]),
            ]
        );
        // An indented line continues a paragraph instead.
        assert_eq!(
            parse("para\n    more"),
            vec![para(vec![text("para"), Inline::SoftBreak, text("more")])]
        );
    }

    #[test]
    fn block_quotes_nest_and_continue_lazily() {
        assert_eq!(
            parse("> # Title\n> body\nlazy\n>> inner"),
            vec![Block::Quote(vec![
                Block::Heading {
                    level: 1,
                    content: vec![text("Title")]
                },
                para(vec![text("body"), Inline::SoftBreak, text("lazy"),]),
                Block::Quote(vec![para(vec![text("inner")])]),
            ])]
        );
        assert_eq!(
            parse("> a\n\nb"),
            vec![
                Block::Quote(vec![para(vec![text("a")])]),
                para(vec![text("b")])
            ]
        );
    }

    #[test]
    fn bulleted_lists_are_tight_without_blank_lines() {
        let [Block::List(list)] = &parse("- one\n- two\n  more\n- three")[..] else {
            panic!("one list");
        };
        assert!(!list.ordered);
        assert!(list.tight);
        assert_eq!(list.items.len(), 3);
        assert_eq!(
            list.items[1].blocks,
            vec![para(vec![text("two"), Inline::SoftBreak, text("more")])]
        );
    }

    #[test]
    fn blank_lines_between_items_make_a_list_loose() {
        let [Block::List(list)] = &parse("* one\n\n* two")[..] else {
            panic!("one list");
        };
        assert!(!list.tight);
        let [Block::List(list)] = &parse("- one\n\n  second paragraph\n- two")[..] else {
            panic!("one list");
        };
        assert!(!list.tight);
        assert_eq!(list.items[0].blocks.len(), 2);
    }

    #[test]
    fn a_blank_line_inside_a_nested_list_leaves_the_outer_list_tight() {
        let [Block::List(outer)] = &parse("- a\n  - b\n\n  - c\n- d")[..] else {
            panic!("one list");
        };
        assert!(outer.tight);
        let Block::List(inner) = &outer.items[0].blocks[1] else {
            panic!("a nested list");
        };
        assert!(!inner.tight);
        assert_eq!(inner.items.len(), 2);
    }

    #[test]
    fn ordered_lists_keep_their_start_and_delimiter() {
        let blocks = parse("3. three\n4. four\n1) other");
        let [Block::List(first), Block::List(second)] = &blocks[..] else {
            panic!("two lists: {blocks:?}");
        };
        assert!(first.ordered);
        assert_eq!(first.start, 3);
        assert_eq!(first.items.len(), 2);
        assert_eq!(second.start, 1);
    }

    #[test]
    fn a_list_changes_with_its_bullet() {
        assert_eq!(parse("- a\n+ b").len(), 2);
    }

    #[test]
    fn only_a_list_starting_at_one_interrupts_a_paragraph() {
        assert_eq!(
            parse("The year\n1984. was a book"),
            vec![para(vec![
                text("The year"),
                Inline::SoftBreak,
                text("1984. was a book"),
            ])]
        );
        let blocks = parse("Steps:\n1. first");
        assert!(matches!(blocks[1], Block::List(_)));
    }

    #[test]
    fn lists_nest_by_indentation() {
        let [Block::List(outer)] = &parse("1. a\n   - b\n     - c\n2. d")[..] else {
            panic!("one list");
        };
        assert_eq!(outer.items.len(), 2);
        let Block::List(middle) = &outer.items[0].blocks[1] else {
            panic!("nested");
        };
        let Block::List(inner) = &middle.items[0].blocks[1] else {
            panic!("nested twice");
        };
        assert_eq!(inner.items[0].blocks, vec![para(vec![text("c")])]);
    }

    #[test]
    fn task_items_record_whether_they_are_done() {
        let [Block::List(list)] = &parse("- [ ] todo\n- [x] done\n- [link](u)")[..] else {
            panic!("one list");
        };
        assert_eq!(list.items[0].task, Some(false));
        assert_eq!(list.items[0].blocks, vec![para(vec![text("todo")])]);
        assert_eq!(list.items[1].task, Some(true));
        assert_eq!(list.items[2].task, None);
    }

    #[test]
    fn a_rule_ends_a_list() {
        let blocks = parse("- a\n* * *\n- b");
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[1], Block::Rule);
    }

    #[test]
    fn a_list_item_can_hold_code_and_quotes() {
        let [Block::List(list)] = &parse("- ```\n  code\n  ```\n- > quoted")[..] else {
            panic!("one list");
        };
        assert_eq!(
            list.items[0].blocks,
            vec![Block::Code {
                lang: None,
                text: "code".to_owned()
            }]
        );
        assert_eq!(
            list.items[1].blocks,
            vec![Block::Quote(vec![para(vec![text("quoted")])])]
        );
    }

    #[test]
    fn tables_read_alignment_and_pad_rows() {
        let [Block::Table(table)] =
            &parse("| Name | Size | Kind |\n|:-----|-----:|:---:|\n| a | 1 |\n| `x\\|y` | 2 | z |")
                [..]
        else {
            panic!("one table");
        };
        assert_eq!(
            table.align,
            vec![ColumnAlign::Left, ColumnAlign::Right, ColumnAlign::Center]
        );
        assert_eq!(table.head[0], vec![text("Name")]);
        assert_eq!(table.rows.len(), 2);
        assert_eq!(table.rows[0][2], vec![]);
        assert_eq!(table.rows[1][0], vec![Inline::Code("x|y".to_owned())]);
    }

    #[test]
    fn a_table_needs_a_matching_delimiter_row() {
        assert!(matches!(parse("a | b\n--- | ---")[0], Block::Table(_)));
        assert!(matches!(parse("a | b\n---")[0], Block::Heading { .. }));
        assert!(matches!(parse("a | b\nc | d")[0], Block::Paragraph(_)));
    }

    #[test]
    fn emphasis_and_strong_follow_flanking_rules() {
        assert_eq!(
            inlines("*a* **b** _c_ __d__"),
            vec![
                Inline::Emphasis(vec![text("a")]),
                text(" "),
                Inline::Strong(vec![text("b")]),
                text(" "),
                Inline::Emphasis(vec![text("c")]),
                text(" "),
                Inline::Strong(vec![text("d")]),
            ]
        );
        assert_eq!(inlines("a * b * c"), vec![text("a * b * c")]);
        assert_eq!(inlines("snake_case_name"), vec![text("snake_case_name")]);
        assert_eq!(
            inlines("in*ter*word"),
            vec![
                text("in"),
                Inline::Emphasis(vec![text("ter")]),
                text("word")
            ]
        );
        assert_eq!(inlines("**unclosed"), vec![text("**unclosed")]);
    }

    #[test]
    fn emphasis_nests() {
        assert_eq!(
            inlines("***both***"),
            vec![Inline::Emphasis(vec![Inline::Strong(vec![text("both")])])]
        );
        assert_eq!(
            inlines("**bold *and italic***"),
            vec![Inline::Strong(vec![
                text("bold "),
                Inline::Emphasis(vec![text("and italic")]),
            ])]
        );
        assert_eq!(
            inlines("*a **b** c*"),
            vec![Inline::Emphasis(vec![
                text("a "),
                Inline::Strong(vec![text("b")]),
                text(" c"),
            ])]
        );
    }

    #[test]
    fn the_rule_of_three_keeps_runs_apart() {
        assert_eq!(
            inlines("*foo**bar**baz*"),
            vec![Inline::Emphasis(vec![
                text("foo"),
                Inline::Strong(vec![text("bar")]),
                text("baz"),
            ])]
        );
    }

    #[test]
    fn strikethrough_needs_matching_tildes() {
        assert_eq!(
            inlines("~~gone~~ ~one~ ~~~no~~~"),
            vec![
                Inline::Strike(vec![text("gone")]),
                text(" "),
                Inline::Strike(vec![text("one")]),
                text(" ~~~no~~~"),
            ]
        );
    }

    #[test]
    fn code_spans_match_backtick_runs_and_trim_one_space() {
        assert_eq!(
            inlines("`a` `` b`c `` ` `` *not*`"),
            vec![
                Inline::Code("a".to_owned()),
                text(" "),
                Inline::Code("b`c".to_owned()),
                text(" "),
                Inline::Code(" `` *not*".to_owned()),
            ]
        );
        assert_eq!(inlines("``unmatched`"), vec![text("``unmatched`")]);
        assert_eq!(
            inlines("`multi\nline`"),
            vec![Inline::Code("multi line".to_owned())]
        );
    }

    #[test]
    fn backslashes_escape_punctuation_only() {
        assert_eq!(
            inlines(r"\*not\* \[x\] \a \\"),
            vec![text(r"*not* [x] \a \")]
        );
    }

    #[test]
    fn entities_decode() {
        assert_eq!(
            inlines("&amp; &lt;&gt; &copy; &#65;&#x42; &unknown; &#0;"),
            vec![text("& <> © AB &unknown; \u{FFFD}")]
        );
    }

    #[test]
    fn inline_links_take_destination_and_title() {
        assert_eq!(
            inlines(r#"see [the *docs*](https://example.com/a_(b) "Title") now"#),
            vec![
                text("see "),
                link(
                    "https://example.com/a_(b)",
                    vec![text("the "), Inline::Emphasis(vec![text("docs")])]
                ),
                text(" now"),
            ]
        );
        assert_eq!(
            inlines("[a](<with space>)"),
            vec![link("with space", vec![text("a")])]
        );
        assert_eq!(inlines("[empty]()"), vec![link("", vec![text("empty")])]);
        assert_eq!(inlines("[no link] here"), vec![text("[no link] here")]);
        assert_eq!(inlines("[open(x"), vec![text("[open(x")]);
    }

    #[test]
    fn links_cannot_hold_links() {
        assert_eq!(
            inlines("[outer [inner](a)](b)"),
            vec![
                text("[outer "),
                link("a", vec![text("inner")]),
                text("](b)"),
            ]
        );
    }

    #[test]
    fn emphasis_does_not_cross_link_text() {
        assert_eq!(
            inlines("*[a*](u)"),
            vec![text("*"), link("u", vec![text("a*")])]
        );
    }

    #[test]
    fn images_keep_their_alt_text() {
        assert_eq!(
            inlines("![a *cat*](cat.png)"),
            vec![Inline::Image {
                url: "cat.png".to_owned(),
                alt: "a cat".to_owned()
            }]
        );
    }

    #[test]
    fn autolinks_and_bare_urls_become_links() {
        assert_eq!(
            inlines("<https://a.b/c> <me@x.org> <not a link>"),
            vec![
                link("https://a.b/c", vec![text("https://a.b/c")]),
                text(" "),
                link("mailto:me@x.org", vec![text("me@x.org")]),
                text(" <not a link>"),
            ]
        );
        assert_eq!(
            inlines("Visit https://example.com/path, or (www.example.org)."),
            vec![
                text("Visit "),
                link(
                    "https://example.com/path",
                    vec![text("https://example.com/path")]
                ),
                text(", or ("),
                link("http://www.example.org", vec![text("www.example.org")]),
                text(")."),
            ]
        );
        assert_eq!(inlines("shttps://x"), vec![text("shttps://x")]);
        assert_eq!(inlines("https://"), vec![text("https://")]);
    }

    #[test]
    fn tabs_expand_in_indentation() {
        assert_eq!(expand_tabs("\tx"), "    x");
        assert_eq!(expand_tabs("  \tx\ty"), "    x\ty");
    }

    #[test]
    fn plain_text_drops_formatting() {
        assert_eq!(
            plain_text(&inlines("**a** [b](u) `c`\nd")),
            "a b c d".to_owned()
        );
    }

    #[test]
    fn windows_line_endings_parse_like_unix_ones() {
        assert_eq!(parse("# a\r\nb\r\n"), parse("# a\nb\n"));
    }

    #[test]
    fn pathological_input_does_not_hang() {
        let text = "*a ".repeat(2000) + &"[".repeat(2000) + &"_".repeat(2000);
        let blocks = parse(&text);
        assert_eq!(blocks.len(), 1);
    }
}
