//! Unicode bidirectional text for egui galleys.
//!
//! egui lays the shaped runs of a line out left to right in the order they
//! come in the text, so a Hebrew or Arabic sentence, or a Hebrew name inside
//! an English one, reads in the wrong order. [`reorder`] resolves each row
//! with its paragraph's Unicode bidi levels and moves the shaped runs into
//! visual order. The glyph vector stays in logical order, so copying, links
//! and carets still use character indices; only the glyph positions change.
//!
//! Every component in this crate passes the galleys of its labels through
//! [`reorder`]. An app that lays text out itself can do the same, or use
//! [`layout_job`] and [`layout_field`], and [`label_text`] for an
//! `egui::Label`.
//!
//! # The apps' egui fork
//!
//! Reordering needs what only the apps' egui fork (crmne/egui `apps-0.38`)
//! gives a galley: each glyph's byte offset in the text (`Glyph::cluster`),
//! runs split where the bidi level changes and shaped in their own direction,
//! and hit-testing that follows the `Glyph::rtl` flag set here. Stock egui
//! 0.38 has none of these, and Cargo cannot tell a library which egui it is
//! built against. An app that patches egui to the fork turns reordering on in
//! its `.cargo/config.toml`:
//!
//! ```toml
//! [env]
//! FASTFRAME_EGUI_BIDI = "1"
//! ```
//!
//! Without it, [`REORDERS`] is `false` and [`reorder`] hands every galley
//! back unchanged, as egui laid it out. The direction helpers
//! ([`base_rtl`], [`message_rtl`], [`is_rtl`], [`has_rtl`]) and
//! [`char_bounds`] work either way.

use std::sync::Arc;

use egui::epaint::Rect;
use egui::epaint::text::{Galley, TextFormat};

#[cfg(egui_bidi)]
mod visual;

/// Whether this build reorders right-to-left runs: whether the app set
/// `FASTFRAME_EGUI_BIDI` for the apps' egui fork. See the [module](self).
pub const REORDERS: bool = cfg!(egui_bidi);

/// Puts each row of `galley` in visual order, when it holds right-to-left
/// text. This is the hook every component's labels go through.
///
/// The galley is copied only when it has to change, so text without a
/// right-to-left letter costs a scan of its characters. Reordering an already
/// reordered galley changes nothing. Without [`REORDERS`] the galley comes
/// back as it went in.
#[must_use]
pub fn reorder(galley: Arc<Galley>) -> Arc<Galley> {
    #[cfg(egui_bidi)]
    {
        let mut galley = galley;
        if visual::needs_reordering(&galley) {
            visual::reorder_rtl_runs(Arc::make_mut(&mut galley));
        }
        galley
    }
    #[cfg(not(egui_bidi))]
    galley
}

/// Lays out `job` and puts each row in visual order with [`reorder`].
pub fn layout_job(ui: &egui::Ui, job: egui::text::LayoutJob) -> Arc<Galley> {
    reorder(ui.painter().layout_job(job))
}

/// A single-line field's galley, for a `TextEdit` layouter. The logical
/// buffer is unchanged.
///
/// It never wraps: egui hands a single-line editor's layouter the field's
/// width, but expects one line that it clips and scrolls to the caret.
pub fn layout_field(ui: &egui::Ui, text: &str, format: &TextFormat) -> Arc<Galley> {
    let mut format = format.clone();
    let line_height = ui.fonts_mut(|fonts| fonts.row_height(&format.font_id));
    format.line_height = Some(line_height);
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.wrap.max_width = f32::INFINITY;
    job.break_on_newline = false;
    job.keep_trailing_whitespace = true;
    reorder(ui.fonts_mut(|fonts| fonts.layout_job(job)))
}

/// `text` for an `egui::Label`, laid out at the width left in `ui` and
/// reordered when it holds right-to-left letters and this build reorders,
/// and as it was otherwise, so egui's own label path is untouched for
/// everything else. For an app's own labels inside a component, such as a
/// [`Tooltip::show_with_body`](crate::Tooltip::show_with_body).
pub fn label_text(
    ui: &egui::Ui,
    text: impl Into<egui::WidgetText>,
    wrap: egui::TextWrapMode,
) -> egui::WidgetText {
    let text = text.into();
    if !REORDERS || !has_rtl(text.text()) {
        return text;
    }
    let galley = text.into_galley(
        ui,
        Some(wrap),
        ui.available_width(),
        egui::FontSelection::Default,
    );
    egui::WidgetText::Galley(reorder(galley))
}

/// Visual bounds of the glyphs covering the logical character range.
///
/// The start caret of a right-to-left cluster is to the right of the end
/// caret, so callers must not assume the first cursor is the left edge.
pub fn char_bounds(galley: &Galley, start: usize, end: usize) -> Option<Rect> {
    let mut rect: Option<Rect> = None;
    for (_, bounds) in char_bounds_by_row(galley, start, end) {
        rect = Some(rect.map_or(bounds, |rect| rect.union(bounds)));
    }
    rect
}

/// Visual bounds of a logical character range, kept separate for each row:
/// the row's index and the bounds on it.
pub fn char_bounds_by_row(galley: &Galley, start: usize, end: usize) -> Vec<(usize, Rect)> {
    let mut bounds = Vec::new();
    let mut index = 0usize;
    for (row_index, placed) in galley.rows.iter().enumerate() {
        let mut rect: Option<Rect> = None;
        for glyph in &placed.row.glyphs {
            if index >= start && index < end && glyph.advance_width > 0.01 {
                let glyph_rect = glyph.logical_rect().translate(placed.pos.to_vec2());
                rect = Some(match rect {
                    Some(rect) => rect.union(glyph_rect),
                    None => glyph_rect,
                });
            }
            index += 1;
        }
        if placed.ends_with_newline {
            index += 1;
        }
        if let Some(rect) = rect {
            bounds.push((row_index, rect));
        }
    }
    bounds
}

/// Whether the first paragraph's base direction is right to left: its first
/// strong character is Hebrew, Arabic or another right-to-left script.
///
/// It stops at the first strong character, so it costs a scan of the
/// text's first neutral characters and allocates nothing: every label
/// asks it every frame.
pub fn base_rtl(text: &str) -> bool {
    unicode_bidi::get_base_direction(text) == unicode_bidi::Direction::Rtl
}

/// Whether the first strong character, in any paragraph, is right to left.
///
/// This picks the side a multi-line message is aligned to.
pub fn message_rtl(text: &str) -> bool {
    unicode_bidi::get_base_direction_full(text) == unicode_bidi::Direction::Rtl
}

/// Whether `c` is a strong right-to-left character: Unicode bidi class R or
/// AL.
pub fn is_rtl(c: char) -> bool {
    // Nothing before Hebrew is: Latin, Greek and Cyrillic text, accents
    // and all, needs no lookup in the bidi table.
    if c < FIRST_RTL {
        return false;
    }
    matches!(
        unicode_bidi::bidi_class(c),
        unicode_bidi::BidiClass::R | unicode_bidi::BidiClass::AL
    )
}

/// Where the right-to-left scripts start, at the Hebrew block (U+0590):
/// no character before it is bidi class R or AL.
const FIRST_RTL: char = '\u{0590}';

/// Whether `text` holds a strong right-to-left letter anywhere ([`is_rtl`]),
/// so its runs need reordering even when it reads left to right. Text in
/// scripts before Hebrew, such as Latin, Greek and Cyrillic, is ruled out
/// from its bytes alone, without decoding a character: the check every
/// label in [`reorder`] goes through, which an app can use for its own
/// text instead of a scan of its own.
#[must_use]
pub fn has_rtl(text: &str) -> bool {
    // Every character before U+0590 is encoded in UTF-8 with bytes below
    // 0xD6 (U+0590 is 0xD6 0x90), so text without such a byte has none
    // from Hebrew on.
    text.bytes().any(|byte| byte >= 0xD6) && text.chars().any(is_rtl)
}

#[cfg(test)]
mod direction_tests {
    use super::*;
    use egui::{Color32, FontId, Pos2, vec2};

    #[test]
    fn first_strong_direction_uses_unicode_bidi_classes() {
        for text in [
            "Hello",
            "",
            "123",
            "world مرحبا",
            "Привет הכלב",
            "Καλημέρα הכלב",
            "你好 הכלב",
            "नमस्ते הכלב",
        ] {
            assert!(!base_rtl(text), "{text}");
        }
        for text in [
            "שלום",
            "مرحبا world",
            "123 שלום",
            "× הכלב הגדול",
            "١٢٣ הכלב הגדול",
            "َ הכלב הגדול",
        ] {
            assert!(base_rtl(text), "{text}");
        }
    }

    /// The first strong letter decides, as the full algorithm's first
    /// paragraph level does: letters inside an isolate do not count, and
    /// the first paragraph ends at its separator.
    #[test]
    fn base_direction_matches_the_first_paragraph_level() {
        for text in [
            "Hello",
            "שלום world",
            "\u{2067}abc\u{2069} שלום",
            "\u{2066}שלום\u{2069} abc",
            "\u{2068}שלום abc",
            "\u{2069}שלום",
            "   (12) – مرحبا",
            "123\nשלום",
            "\u{202B}abc",
            "",
        ] {
            let full = unicode_bidi::BidiInfo::new(text, None)
                .paragraphs
                .first()
                .is_some_and(|paragraph| paragraph.level.is_rtl());
            assert_eq!(base_rtl(text), full, "{text:?}");
        }
    }

    /// A message goes to the side of its first strong letter, wherever that
    /// is, while a paragraph's own direction is that of its first letter.
    #[test]
    fn a_message_takes_the_direction_of_its_first_letter_in_any_paragraph() {
        assert!(message_rtl("123\nשלום"));
        assert!(!base_rtl("123\nשלום"));
        assert!(!message_rtl("hello\nשלום"));
        assert!(!message_rtl("123"));
    }

    /// No character before U+0590 is right to left, and every character
    /// from it on has a byte of 0xD6 or more, so the shortcuts in `is_rtl`
    /// and `has_rtl` never miss one.
    #[test]
    fn nothing_before_hebrew_reads_right_to_left() {
        for c in '\0'..FIRST_RTL {
            assert!(
                !matches!(
                    unicode_bidi::bidi_class(c),
                    unicode_bidi::BidiClass::R | unicode_bidi::BidiClass::AL
                ),
                "{c:?}"
            );
        }
        let mut bytes = [0; 4];
        for c in FIRST_RTL..=char::MAX {
            assert!(
                c.encode_utf8(&mut bytes).bytes().any(|byte| byte >= 0xD6),
                "{c:?}"
            );
        }
        assert!(is_rtl('\u{05D0}'));
    }

    /// `has_rtl` finds a right-to-left letter anywhere, and nothing in
    /// text without one, whatever its script.
    #[test]
    fn text_has_right_to_left_letters_anywhere_in_it() {
        for text in [
            "שלום",
            "Hello שלום",
            "Beyoncé — مرحبا",
            "😀 \u{0710}",
            "a\u{10800}",
        ] {
            assert!(has_rtl(text), "{text}");
        }
        for text in [
            "",
            "Hello",
            "Beyoncé",
            "Καλημέρα Привет",
            "你好 नमस्ते 😀",
            "١٢٣",
            "\u{0590}\u{05AF}",
        ] {
            let naive = text.chars().any(is_rtl);
            assert_eq!(has_rtl(text), naive, "{text}");
        }
        assert!(!has_rtl("Beyoncé"));
    }

    #[test]
    fn right_to_left_letters_are_bidi_classes_r_and_al() {
        for c in ['ש', 'א', 'م', 'ب', '\u{0710}'] {
            assert!(is_rtl(c), "{c:?}");
        }
        // Arabic-Indic digits are AN and a combining mark is NSM: weak.
        for c in ['a', '1', '٤', ' ', '(', '\u{05B8}', '\u{064E}'] {
            assert!(!is_rtl(c), "{c:?}");
        }
    }

    fn galley(text: &str) -> Arc<Galley> {
        let ctx = egui::Context::default();
        let galley = std::cell::RefCell::new(None);
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(480.0, 160.0))),
                ..Default::default()
            },
            |ui| {
                let job = egui::text::LayoutJob::simple(
                    text.to_owned(),
                    FontId::proportional(14.0),
                    Color32::WHITE,
                    f32::INFINITY,
                );
                *galley.borrow_mut() = Some(ui.painter().layout_job(job));
            },
        );
        output.textures_delta.clear();
        galley.into_inner().expect("a galley")
    }

    /// Labels are laid out every frame from egui's shared galley cache, so
    /// one with nothing to reorder must not be copied.
    #[test]
    fn text_without_right_to_left_letters_is_not_copied() {
        for text in ["Inbox", "3 unread (12)", ""] {
            let laid = galley(text);
            assert!(Arc::ptr_eq(&reorder(laid.clone()), &laid), "{text:?}");
        }
    }

    /// Stock egui has no glyph clusters to reorder by, so a build without
    /// the fork leaves every galley as egui laid it out.
    #[cfg(not(egui_bidi))]
    #[test]
    fn without_the_fork_right_to_left_text_is_left_as_laid_out() {
        let laid = galley("שלום עולם");
        assert!(Arc::ptr_eq(&reorder(laid.clone()), &laid));
    }

    #[test]
    fn character_bounds_follow_rows_and_skip_newlines() {
        let laid = galley("ab\ncd");
        let rows = char_bounds_by_row(&laid, 1, 4);
        assert_eq!(rows.iter().map(|(row, _)| *row).collect::<Vec<_>>(), [0, 1]);
        let (_, first) = rows[0];
        let b = &laid.rows[0].row.glyphs[1];
        assert!((first.left() - b.pos.x).abs() < 0.01);
        let (_, second) = rows[1];
        // Index 3 is the `c`: the newline between the rows has no glyph.
        let c = &laid.rows[1].row.glyphs[0];
        assert!((second.right() - c.max_x()).abs() < 0.01);
        let both = char_bounds(&laid, 1, 4).expect("bounds");
        assert_eq!(both, first.union(second));
        assert_eq!(char_bounds(&laid, 2, 3), None, "the newline draws nothing");
    }
}
