//! A small highlighter: one pass over the text, splitting it into
//! comments, strings, numbers, keywords and the rest by each language's
//! few rules. It is not a parser, and it does not need to be: an editor
//! colours what it can recognise at a glance.

use std::ops::Range;

/// A language the editor colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Language {
    /// No colours: every token is [`TokenKind::Plain`]. The default.
    #[default]
    Plain,
    /// Rust.
    Rust,
    /// Python.
    Python,
    /// Ruby.
    Ruby,
    /// JavaScript and TypeScript.
    JavaScript,
    /// JSON.
    Json,
    /// TOML.
    Toml,
    /// YAML.
    Yaml,
    /// Shell scripts: sh, Bash, Zsh.
    Shell,
}

impl Language {
    /// Every language, for a picker.
    pub const ALL: [Self; 9] = [
        Self::Plain,
        Self::Rust,
        Self::Python,
        Self::Ruby,
        Self::JavaScript,
        Self::Json,
        Self::Toml,
        Self::Yaml,
        Self::Shell,
    ];

    /// The language a file extension (without its dot) or a common name
    /// says, ignoring case: `rs`, `py`, `rb`, `js`, `ts`, `tsx`, `json`,
    /// `toml`, `yml`, `sh`, `bash`, `zsh` and so on. Anything else is
    /// [`Language::Plain`].
    #[must_use]
    pub fn from_extension(extension: &str) -> Self {
        match extension.to_ascii_lowercase().as_str() {
            "rs" | "rust" => Self::Rust,
            "py" | "pyi" | "python" => Self::Python,
            "rb" | "rake" | "gemspec" | "ruby" => Self::Ruby,
            "js" | "mjs" | "cjs" | "jsx" | "ts" | "mts" | "cts" | "tsx" | "javascript"
            | "typescript" => Self::JavaScript,
            "json" | "jsonc" | "json5" => Self::Json,
            "toml" => Self::Toml,
            "yml" | "yaml" => Self::Yaml,
            "sh" | "bash" | "zsh" | "shell" => Self::Shell,
            _ => Self::Plain,
        }
    }

    /// The language's name, for a picker.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Plain => "Plain text",
            Self::Rust => "Rust",
            Self::Python => "Python",
            Self::Ruby => "Ruby",
            Self::JavaScript => "JavaScript",
            Self::Json => "JSON",
            Self::Toml => "TOML",
            Self::Yaml => "YAML",
            Self::Shell => "Shell",
        }
    }

    fn rules(self) -> Option<&'static Rules> {
        match self {
            Self::Plain => None,
            Self::Rust => Some(&RUST),
            Self::Python => Some(&PYTHON),
            Self::Ruby => Some(&RUBY),
            Self::JavaScript => Some(&JAVASCRIPT),
            Self::Json => Some(&JSON),
            Self::Toml => Some(&TOML),
            Self::Yaml => Some(&YAML),
            Self::Shell => Some(&SHELL),
        }
    }
}

/// What a run of text is, for its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenKind {
    /// Anything not recognised: names, operators, spaces.
    Plain,
    /// A reserved word: `fn`, `def`, `if`, `return`.
    Keyword,
    /// A type's name: a capitalised name, or a built-in type such as
    /// `u32` or `str`.
    Type,
    /// A name being called, or a Rust macro.
    Function,
    /// A key or field: a JSON or TOML key, a YAML key, a Ruby instance
    /// variable, a shell variable.
    Property,
    /// A string or character literal, quotes included.
    String,
    /// A number.
    Number,
    /// A literal constant: `true`, `false`, `nil`, `None`, a Ruby symbol.
    Constant,
    /// A comment.
    Comment,
    /// Brackets, commas and other marks.
    Punctuation,
}

/// What one language's highlighting needs to know.
struct Rules {
    line_comments: &'static [&'static str],
    block_comment: Option<(&'static str, &'static str)>,
    /// Longest first, so `"""` is not read as an empty `""`.
    strings: &'static [&'static str],
    /// Sorted, for a binary search.
    keywords: &'static [&'static str],
    /// Sorted.
    constants: &'static [&'static str],
    /// Sorted.
    types: &'static [&'static str],
    /// A capitalised name is a type (Rust, Python, JavaScript, Ruby).
    capitalised_types: bool,
    /// `name(` is a call.
    calls: bool,
    /// A name followed by `:` or `=` at the start of a line is a key.
    line_keys: bool,
    /// A string followed by `:` is a key (JSON).
    string_keys: bool,
    /// `$name` and `${name}` are variables (shell).
    dollar_variables: bool,
    /// `@name` is a property (Ruby) and `:name` a symbol.
    ruby_sigils: bool,
    /// `'a` is a lifetime, `name!` a macro, `r"..."` a raw string (Rust).
    rust: bool,
    /// `@name` starts a decorator, highlighted as a call (Python).
    decorators: bool,
}

const NO_WORDS: &[&str] = &[];

const RUST: Rules = Rules {
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    strings: &["\""],
    keywords: &[
        "Self", "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else",
        "enum", "extern", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move",
        "mut", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "type",
        "union", "unsafe", "use", "where", "while", "yield",
    ],
    constants: &["false", "true"],
    types: &[
        "bool", "char", "f32", "f64", "i128", "i16", "i32", "i64", "i8", "isize", "str", "u128",
        "u16", "u32", "u64", "u8", "usize",
    ],
    capitalised_types: true,
    calls: true,
    line_keys: false,
    string_keys: false,
    dollar_variables: false,
    ruby_sigils: false,
    rust: true,
    decorators: false,
};

const PYTHON: Rules = Rules {
    line_comments: &["#"],
    block_comment: None,
    strings: &["\"\"\"", "'''", "\"", "'"],
    keywords: &[
        "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
        "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is",
        "lambda", "match", "nonlocal", "not", "or", "pass", "raise", "return", "self", "try",
        "while", "with", "yield",
    ],
    constants: &["False", "None", "True"],
    types: &[
        "bool", "bytes", "dict", "float", "int", "list", "object", "set", "str", "tuple",
    ],
    capitalised_types: true,
    calls: true,
    line_keys: false,
    string_keys: false,
    dollar_variables: false,
    ruby_sigils: false,
    rust: false,
    decorators: true,
};

const RUBY: Rules = Rules {
    line_comments: &["#"],
    block_comment: None,
    strings: &["\"", "'", "`"],
    keywords: &[
        "BEGIN", "END", "alias", "and", "begin", "break", "case", "class", "def", "defined?", "do",
        "else", "elsif", "end", "ensure", "for", "if", "in", "module", "next", "not", "or", "redo",
        "rescue", "retry", "return", "self", "super", "then", "undef", "unless", "until", "when",
        "while", "yield",
    ],
    constants: &["false", "nil", "true"],
    types: NO_WORDS,
    capitalised_types: true,
    calls: true,
    line_keys: false,
    string_keys: false,
    dollar_variables: false,
    ruby_sigils: true,
    rust: false,
    decorators: false,
};

const JAVASCRIPT: Rules = Rules {
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    strings: &["\"", "'", "`"],
    keywords: &[
        "as",
        "async",
        "await",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "debugger",
        "default",
        "delete",
        "do",
        "else",
        "enum",
        "export",
        "extends",
        "finally",
        "for",
        "from",
        "function",
        "if",
        "implements",
        "import",
        "in",
        "instanceof",
        "interface",
        "let",
        "new",
        "of",
        "private",
        "protected",
        "public",
        "readonly",
        "return",
        "static",
        "super",
        "switch",
        "this",
        "throw",
        "try",
        "type",
        "typeof",
        "var",
        "void",
        "while",
        "with",
        "yield",
    ],
    constants: &["NaN", "false", "null", "true", "undefined"],
    types: &[
        "any", "bigint", "boolean", "never", "number", "object", "string", "symbol", "unknown",
    ],
    capitalised_types: true,
    calls: true,
    line_keys: false,
    string_keys: false,
    dollar_variables: false,
    ruby_sigils: false,
    rust: false,
    decorators: false,
};

const JSON: Rules = Rules {
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    strings: &["\""],
    keywords: NO_WORDS,
    constants: &["false", "null", "true"],
    types: NO_WORDS,
    capitalised_types: false,
    calls: false,
    line_keys: false,
    string_keys: true,
    dollar_variables: false,
    ruby_sigils: false,
    rust: false,
    decorators: false,
};

const TOML: Rules = Rules {
    line_comments: &["#"],
    block_comment: None,
    strings: &["\"\"\"", "'''", "\"", "'"],
    keywords: NO_WORDS,
    constants: &["false", "inf", "nan", "true"],
    types: NO_WORDS,
    capitalised_types: false,
    calls: false,
    line_keys: true,
    string_keys: false,
    dollar_variables: false,
    ruby_sigils: false,
    rust: false,
    decorators: false,
};

const YAML: Rules = Rules {
    line_comments: &["#"],
    block_comment: None,
    strings: &["\"", "'"],
    keywords: NO_WORDS,
    constants: &[
        "False", "No", "Null", "True", "Yes", "false", "no", "null", "true", "yes",
    ],
    types: NO_WORDS,
    capitalised_types: false,
    calls: false,
    line_keys: true,
    string_keys: false,
    dollar_variables: false,
    ruby_sigils: false,
    rust: false,
    decorators: false,
};

const SHELL: Rules = Rules {
    line_comments: &["#"],
    block_comment: None,
    strings: &["\"", "'"],
    keywords: &[
        "case", "do", "done", "elif", "else", "esac", "exit", "export", "fi", "for", "function",
        "if", "in", "local", "return", "select", "then", "until", "while",
    ],
    constants: &["false", "true"],
    types: NO_WORDS,
    capitalised_types: false,
    calls: false,
    line_keys: false,
    string_keys: false,
    dollar_variables: true,
    ruby_sigils: false,
    rust: false,
    decorators: false,
};

/// Splits `text` into tokens, calling `token` with each one's byte range
/// and kind, in order and covering the whole text. Neighbouring tokens may
/// share a kind.
pub fn tokens(text: &str, language: Language, mut token: impl FnMut(Range<usize>, TokenKind)) {
    let Some(rules) = language.rules() else {
        if !text.is_empty() {
            token(0..text.len(), TokenKind::Plain);
        }
        return;
    };
    let bytes = text.as_bytes();
    let mut at = 0;
    // Whether only spaces lie between the last line break and `at`.
    let mut line_start = true;
    while at < text.len() {
        let rest = &text[at..];
        let start = at;
        let first = bytes[at];

        if first == b'\n' {
            at += 1;
            line_start = true;
            token(start..at, TokenKind::Plain);
            continue;
        }
        if first == b' ' || first == b'\t' || first == b'\r' {
            at += rest
                .find(|c: char| !matches!(c, ' ' | '\t' | '\r'))
                .unwrap_or(rest.len());
            token(start..at, TokenKind::Plain);
            continue;
        }
        let was_line_start = line_start;
        line_start = false;

        // Comments.
        if rules.line_comments.iter().any(|marker| {
            rest.starts_with(marker)
                && (*marker != "#" || start == 0 || !is_word_byte(bytes[start - 1]))
                && !(rules.dollar_variables && start > 0 && bytes[start - 1] == b'$')
        }) {
            at += rest.find('\n').unwrap_or(rest.len());
            token(start..at, TokenKind::Comment);
            continue;
        }
        if let Some((open, close)) = rules.block_comment
            && rest.starts_with(open)
        {
            at += rest[open.len()..]
                .find(close)
                .map_or(rest.len(), |end| open.len() + end + close.len());
            token(start..at, TokenKind::Comment);
            continue;
        }

        // Rust's raw and byte strings, lifetimes and character literals.
        if rules.rust {
            if let Some(length) = rust_raw_string(rest) {
                at += length;
                token(start..at, TokenKind::String);
                continue;
            }
            if first == b'\'' {
                if let Some(length) = rust_char(rest) {
                    at += length;
                    token(start..at, TokenKind::String);
                } else {
                    // A lifetime or a label.
                    at += 1 + word_length(&rest[1..]);
                    token(start..at, TokenKind::Type);
                }
                continue;
            }
        }

        // Strings.
        if let Some(delimiter) = rules
            .strings
            .iter()
            .find(|delimiter| rest.starts_with(**delimiter))
        {
            at += string_length(rest, delimiter);
            let kind = if rules.string_keys && followed_by(text, at, b':') {
                TokenKind::Property
            } else {
                TokenKind::String
            };
            token(start..at, kind);
            continue;
        }

        // Numbers.
        if first.is_ascii_digit()
            || (first == b'.' && bytes.get(at + 1).is_some_and(u8::is_ascii_digit))
            || (first == b'-'
                && !rules.calls
                && bytes.get(at + 1).is_some_and(u8::is_ascii_digit)
                && (start == 0 || !is_word_byte(bytes[start - 1])))
        {
            at += 1 + rest[1..]
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
                .unwrap_or(rest.len() - 1);
            token(start..at, TokenKind::Number);
            continue;
        }

        // Sigils: shell variables, Ruby's instance variables and symbols,
        // Python's decorators.
        if rules.dollar_variables && first == b'$' {
            at += 1 + if rest[1..].starts_with('{') {
                rest[1..].find('}').map_or(rest.len() - 1, |end| end + 1)
            } else {
                word_length(&rest[1..]).max(usize::from(rest.len() > 1))
            };
            token(start..at, TokenKind::Property);
            continue;
        }
        if rules.ruby_sigils && first == b'@' {
            let sigils = if rest.starts_with("@@") { 2 } else { 1 };
            at += sigils + word_length(&rest[sigils..]);
            token(start..at, TokenKind::Property);
            continue;
        }
        if rules.ruby_sigils
            && first == b':'
            && bytes.get(at + 1).is_some_and(|byte| is_word_start(*byte))
            && (start == 0 || bytes[start - 1] != b':')
        {
            at += 1 + word_length(&rest[1..]);
            token(start..at, TokenKind::Constant);
            continue;
        }
        if rules.decorators && first == b'@' {
            at += 1 + word_length(&rest[1..]);
            token(start..at, TokenKind::Function);
            continue;
        }

        // Words.
        if is_word_start(first) || first >= 0x80 {
            let mut length = word_length(rest).max(rest.chars().next().map_or(1, char::len_utf8));
            // Ruby's `defined?`, `empty?`, `save!`.
            if rules.ruby_sigils && matches!(bytes.get(at + length), Some(b'?' | b'!')) {
                length += 1;
            }
            let word = &rest[..length];
            at += length;
            let kind = word_kind(rules, text, start..at, word, was_line_start);
            token(start..at, kind);
            continue;
        }

        // Anything else is one mark. A YAML list item's dash leaves the
        // key after it at the start of its line.
        if rules.line_keys && was_line_start && rest.starts_with("- ") {
            line_start = true;
        }
        at += rest.chars().next().map_or(1, char::len_utf8);
        token(start..at, TokenKind::Punctuation);
    }
}

fn word_kind(
    rules: &Rules,
    text: &str,
    range: Range<usize>,
    word: &str,
    line_start: bool,
) -> TokenKind {
    let end = range.end;
    let bytes = text.as_bytes();
    // A key starts its line, or continues a dotted key (`a.b = 1`).
    let dotted = range.start > 0 && bytes[range.start - 1] == b'.';
    if rules.line_keys && (line_start || dotted) && key_follows(text, end) {
        return TokenKind::Property;
    }
    if rules.keywords.binary_search(&word).is_ok() {
        return TokenKind::Keyword;
    }
    if rules.constants.binary_search(&word).is_ok() {
        return TokenKind::Constant;
    }
    if rules.types.binary_search(&word).is_ok() {
        return TokenKind::Type;
    }
    if rules.rust && bytes.get(end) == Some(&b'!') && bytes.get(end + 1) != Some(&b'=') {
        return TokenKind::Function;
    }
    if rules.calls && bytes.get(end) == Some(&b'(') {
        return TokenKind::Function;
    }
    if rules.capitalised_types && word.starts_with(|c: char| c.is_ascii_uppercase()) {
        return TokenKind::Type;
    }
    TokenKind::Plain
}

/// Whether a TOML or YAML key ends at `end`: `=` or `:` follows after
/// spaces, or a dotted key continues.
fn key_follows(text: &str, end: usize) -> bool {
    let rest = text[end..].trim_start_matches([' ', '\t']);
    rest.starts_with('=')
        || rest.starts_with('.')
        || rest.starts_with(": ")
        || rest.starts_with(":\n")
        || rest == ":"
        || rest.starts_with(":\r")
}

/// Whether `byte` comes next after `end`, past spaces.
fn followed_by(text: &str, end: usize, byte: u8) -> bool {
    text[end..]
        .bytes()
        .find(|b| !matches!(b, b' ' | b'\t'))
        .is_some_and(|b| b == byte)
}

fn is_word_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The byte length of the word at the start of `text` (letters, digits,
/// `_` and any non-ASCII letters).
fn word_length(text: &str) -> usize {
    text.find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(text.len())
}

/// The byte length of the string at the start of `text`, both delimiters
/// included. A backslash escapes the next character. A string with a
/// one-character delimiter ends at its line's end if it is not closed.
fn string_length(text: &str, delimiter: &str) -> usize {
    let body = &text[delimiter.len()..];
    let mut chars = body.char_indices();
    while let Some((index, c)) = chars.next() {
        if c == '\\' {
            chars.next();
        } else if body[index..].starts_with(delimiter) {
            return delimiter.len() + index + delimiter.len();
        } else if c == '\n' && delimiter.len() == 1 && delimiter != "`" {
            return delimiter.len() + index;
        }
    }
    text.len()
}

/// The length of a Rust raw or byte string at the start of `text`:
/// `r"..."`, `r#"..."#`, `b"..."`, `br"..."`.
fn rust_raw_string(text: &str) -> Option<usize> {
    let after_b = text.strip_prefix('b').unwrap_or(text);
    let prefix = text.len() - after_b.len();
    if let Some(raw) = after_b.strip_prefix('r') {
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        let body = raw[hashes..].strip_prefix('"')?;
        let mut close = String::with_capacity(1 + hashes);
        close.push('"');
        close.extend(std::iter::repeat_n('#', hashes));
        let end = body
            .find(&close)
            .map_or(body.len(), |end| end + close.len());
        return Some(prefix + 1 + hashes + 1 + end);
    }
    if prefix == 1 && after_b.starts_with(['"', '\'']) {
        let delimiter = &after_b[..1];
        return Some(1 + string_length(after_b, delimiter));
    }
    None
}

/// The length of a Rust character literal at the start of `text`
/// (`'a'`, `'\n'`, `'\u{1F600}'`), or `None` for a lifetime.
fn rust_char(text: &str) -> Option<usize> {
    let body = &text[1..];
    let mut chars = body.chars();
    let first = chars.next()?;
    if first == '\\' {
        let end = body.find('\'')?;
        // `'\''` escapes its quote.
        if end == 1 {
            return body[2..].find('\'').map(|close| 1 + 2 + close + 1);
        }
        return Some(1 + end + 1);
    }
    (chars.next() == Some('\'')).then(|| 1 + first.len_utf8() + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str, language: Language) -> Vec<(&str, TokenKind)> {
        let mut out = Vec::new();
        let mut covered = 0;
        tokens(text, language, |range, kind| {
            assert_eq!(range.start, covered, "tokens cover the text in order");
            covered = range.end;
            if !text[range.clone()].trim().is_empty() {
                out.push((&text[range], kind));
            }
        });
        assert_eq!(covered, text.len());
        out
    }

    fn of(text: &str, language: Language, kind: TokenKind) -> Vec<&str> {
        kinds(text, language)
            .into_iter()
            .filter(|(_, k)| *k == kind)
            .map(|(word, _)| word)
            .collect()
    }

    #[test]
    fn word_lists_are_sorted_for_binary_search() {
        for language in Language::ALL {
            if let Some(rules) = language.rules() {
                for list in [rules.keywords, rules.constants, rules.types] {
                    assert!(list.is_sorted(), "{language:?}: {list:?}");
                }
            }
        }
    }

    #[test]
    fn extensions_name_their_languages() {
        assert_eq!(Language::from_extension("RS"), Language::Rust);
        assert_eq!(Language::from_extension("tsx"), Language::JavaScript);
        assert_eq!(Language::from_extension("yml"), Language::Yaml);
        assert_eq!(Language::from_extension("md"), Language::Plain);
    }

    #[test]
    fn plain_text_is_one_token() {
        assert_eq!(
            kinds("fn main() {}", Language::Plain),
            [("fn main() {}", TokenKind::Plain)]
        );
        assert!(kinds("", Language::Rust).is_empty());
    }

    #[test]
    fn rust() {
        let code = r##"// A comment
fn main() -> Result<u32, Error> {
    let s: &'static str = r#"raw "quoted""#;
    let c = '\'';
    println!("{} {}", 'x', 0x1F_u8); /* done */
}"##;
        assert_eq!(
            of(code, Language::Rust, TokenKind::Comment),
            ["// A comment", "/* done */"]
        );
        assert_eq!(
            of(code, Language::Rust, TokenKind::Keyword),
            ["fn", "let", "let"]
        );
        assert_eq!(
            of(code, Language::Rust, TokenKind::Function),
            ["main", "println"]
        );
        assert_eq!(
            of(code, Language::Rust, TokenKind::Type),
            ["Result", "u32", "Error", "'static", "str"]
        );
        assert_eq!(
            of(code, Language::Rust, TokenKind::String),
            [r##"r#"raw "quoted""#"##, r"'\''", r#""{} {}""#, "'x'"]
        );
        assert_eq!(of(code, Language::Rust, TokenKind::Number), ["0x1F_u8"]);
    }

    #[test]
    fn python() {
        let code = "@cache\ndef area(r: float) -> float:\n    \"\"\"Docs.\"\"\"\n    return None  # nothing\n";
        assert_eq!(
            of(code, Language::Python, TokenKind::Function),
            ["@cache", "area"]
        );
        assert_eq!(
            of(code, Language::Python, TokenKind::Keyword),
            ["def", "return"]
        );
        assert_eq!(
            of(code, Language::Python, TokenKind::Type),
            ["float", "float"]
        );
        assert_eq!(
            of(code, Language::Python, TokenKind::String),
            ["\"\"\"Docs.\"\"\""]
        );
        assert_eq!(of(code, Language::Python, TokenKind::Constant), ["None"]);
        assert_eq!(
            of(code, Language::Python, TokenKind::Comment),
            ["# nothing"]
        );
    }

    #[test]
    fn ruby() {
        let code = "class Chat\n  def ask?(text) = @@count + @lines.size # count\n  STATUS = :ready\nend\n";
        assert_eq!(
            of(code, Language::Ruby, TokenKind::Keyword),
            ["class", "def", "end"]
        );
        assert_eq!(of(code, Language::Ruby, TokenKind::Function), ["ask?"]);
        assert_eq!(
            of(code, Language::Ruby, TokenKind::Property),
            ["@@count", "@lines"]
        );
        assert_eq!(of(code, Language::Ruby, TokenKind::Constant), [":ready"]);
        assert_eq!(
            of(code, Language::Ruby, TokenKind::Type),
            ["Chat", "STATUS"]
        );
        assert_eq!(of(code, Language::Ruby, TokenKind::Comment), ["# count"]);
    }

    #[test]
    fn javascript() {
        let code = "const total = items.map((item) => item.price * 2); // sum\nconst s = `a ${b}`;";
        assert_eq!(
            of(code, Language::JavaScript, TokenKind::Keyword),
            ["const", "const"]
        );
        assert_eq!(of(code, Language::JavaScript, TokenKind::Function), ["map"]);
        assert_eq!(of(code, Language::JavaScript, TokenKind::Number), ["2"]);
        assert_eq!(
            of(code, Language::JavaScript, TokenKind::String),
            ["`a ${b}`"]
        );
        assert_eq!(
            of(code, Language::JavaScript, TokenKind::Comment),
            ["// sum"]
        );
    }

    #[test]
    fn json_keys_are_properties_and_values_strings() {
        let code = r#"{"name": "fastframe", "count": -3, "ok": true}"#;
        assert_eq!(
            of(code, Language::Json, TokenKind::Property),
            [r#""name""#, r#""count""#, r#""ok""#]
        );
        assert_eq!(
            of(code, Language::Json, TokenKind::String),
            [r#""fastframe""#]
        );
        assert_eq!(of(code, Language::Json, TokenKind::Number), ["-3"]);
        assert_eq!(of(code, Language::Json, TokenKind::Constant), ["true"]);
    }

    #[test]
    fn toml_and_yaml_keys_start_their_lines() {
        let toml = "[package]\nname = \"ui\" # the name\nversion.workspace = true\n";
        assert_eq!(
            of(toml, Language::Toml, TokenKind::Property),
            ["name", "version", "workspace"]
        );
        assert_eq!(of(toml, Language::Toml, TokenKind::Comment), ["# the name"]);
        assert_eq!(of(toml, Language::Toml, TokenKind::Constant), ["true"]);
        let yaml = "on:\n  push:\n    branches: [main]\n  - name: true\n";
        assert_eq!(
            of(yaml, Language::Yaml, TokenKind::Property),
            ["on", "push", "branches", "name"]
        );
        assert_eq!(of(yaml, Language::Yaml, TokenKind::Constant), ["true"]);
    }

    #[test]
    fn shell() {
        let code = "if [ -n \"$HOME\" ]; then\n  echo ${PATH} $# # done\nfi\n";
        assert_eq!(
            of(code, Language::Shell, TokenKind::Keyword),
            ["if", "then", "fi"]
        );
        assert_eq!(
            of(code, Language::Shell, TokenKind::Property),
            ["${PATH}", "$#"]
        );
        assert_eq!(of(code, Language::Shell, TokenKind::String), ["\"$HOME\""]);
        assert_eq!(of(code, Language::Shell, TokenKind::Comment), ["# done"]);
    }

    #[test]
    fn unclosed_strings_and_comments_end_safely() {
        for language in Language::ALL {
            for text in [
                "\"open",
                "/* open",
                "'",
                "r#\"",
                "@",
                "$",
                "é ü 漢字",
                "\"\\",
            ] {
                kinds(text, language);
            }
        }
    }
}
