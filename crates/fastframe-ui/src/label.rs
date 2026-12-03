//! Text with secondary text, a required marker and highlighted matches, in
//! the shadcn look.

use std::borrow::Cow;
use std::ops::Range;

use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, FontId, Response, Role, Sense, Ui, WidgetInfo};

use crate::bidi::base_rtl;
use crate::typography::{line_height, text_role};
use crate::{TextRole, Tokens, tokens};

/// The character a masked label shows for each of its own.
const MASK: char = '•';

/// The byte ranges of `text` where `query` matches, ignoring case, without
/// overlapping: gpui-kit's `match_ranges`. Case folding may change a
/// character's length, so matches compare lowercased characters one by one
/// and the ranges stay on `text`'s own boundaries.
pub(crate) fn match_ranges(text: &str, query: &str) -> Vec<Range<usize>> {
    let query: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    let mut ranges = Vec::new();
    if query.is_empty() {
        return ranges;
    }
    let mut next_start = 0;
    for (start, _) in text.char_indices() {
        if start < next_start {
            continue;
        }
        if let Some(len) = match_len(&text[start..], &query) {
            ranges.push(start..start + len);
            next_start = start + len;
        }
    }
    ranges
}

fn match_len(text: &str, query: &[char]) -> Option<usize> {
    let mut rest = query;
    for (offset, c) in text.char_indices() {
        for lower in c.to_lowercase() {
            let (first, tail) = rest.split_first()?;
            if *first != lower {
                return None;
            }
            rest = tail;
        }
        if rest.is_empty() {
            return Some(offset + c.len_utf8());
        }
    }
    None
}

/// What a stretch of a label's text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// The label itself.
    Primary,
    /// The secondary text after it.
    Secondary,
    /// A highlighted match.
    Highlight,
}

/// Splits a text `total` bytes long, whose first `primary` bytes are the
/// label, into stretches: highlights where `highlights` say, and the label
/// or its secondary text elsewhere.
pub(crate) fn parts(
    primary: usize,
    total: usize,
    highlights: &[Range<usize>],
) -> Vec<(Range<usize>, Part)> {
    let mut cuts = vec![0, primary.min(total), total];
    for range in highlights {
        cuts.push(range.start.min(total));
        cuts.push(range.end.min(total));
    }
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .filter(|pair| pair[0] < pair[1])
        .map(|pair| {
            let range = pair[0]..pair[1];
            let part = if highlights
                .iter()
                .any(|h| h.start <= range.start && range.end <= h.end)
            {
                Part::Highlight
            } else if range.start < primary {
                Part::Primary
            } else {
                Part::Secondary
            };
            (range, part)
        })
        .collect()
}

/// The colour of a stretch of a label.
pub(crate) fn part_color(theme: &Tokens, part: Part) -> Color32 {
    match part {
        Part::Primary => theme.foreground,
        Part::Secondary => theme.muted_foreground,
        Part::Highlight => theme.hues.blue,
    }
}

/// Text with optional muted secondary text after it, a red required
/// marker, and highlighted search matches: gpui-kit's `Label`. It wraps
/// at the available width and aligns to the side its text is read from.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::Label;
///
/// ui.add(Label::new("Email").required(true));
/// ui.add(Label::new("Company").secondary("(optional)"));
/// ui.add(Label::new("Hello World").highlights("world"));
/// ui.add(Label::new("sk-12345").masked(true));
/// # }
/// ```
#[must_use = "add it with `ui.add(label)`"]
#[derive(Debug)]
pub struct Label<'a> {
    text: Cow<'a, str>,
    secondary: Option<Cow<'a, str>>,
    required: bool,
    masked: bool,
    highlights: Option<(Cow<'a, str>, bool)>,
    text_size: Option<f32>,
    role: Option<TextRole>,
    align: Option<Align>,
    color: Option<Color32>,
    max_lines: Option<usize>,
}

impl<'a> Label<'a> {
    /// A label showing `text`.
    pub fn new(text: impl Into<Cow<'a, str>>) -> Self {
        Self {
            text: text.into(),
            secondary: None,
            required: false,
            masked: false,
            highlights: None,
            text_size: None,
            role: None,
            align: None,
            color: None,
            max_lines: None,
        }
    }

    /// Muted text after the label, such as "(optional)".
    pub fn secondary(mut self, secondary: impl Into<Cow<'a, str>>) -> Self {
        self.secondary = Some(secondary.into());
        self
    }

    /// Adds a red asterisk after the label, for a field that must be
    /// filled in.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Shows a dot for each character instead of the text, and hides it
    /// from screen readers.
    pub fn masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }

    /// Highlights every place `query` appears, ignoring case.
    pub fn highlights(mut self, query: impl Into<Cow<'a, str>>) -> Self {
        self.highlights = Some((query.into(), false));
        self
    }

    /// Highlights `query` only where the text starts with it.
    pub fn highlights_prefix(mut self, query: impl Into<Cow<'a, str>>) -> Self {
        self.highlights = Some((query.into(), true));
        self
    }

    /// The text size, in points, in regular weight, instead of a role's.
    pub fn text_size(mut self, size: f32) -> Self {
        self.text_size = Some(size);
        self
    }

    /// Draws the text in `role`'s size, weight and line height, like
    /// SwiftUI's `.font(.caption)`. Without it, a label takes the role set
    /// around it with [`UiExt::text_style`](crate::UiExt::text_style), or
    /// the font and colour of the bar it sits in (a status bar's caption,
    /// a toolbar's text), or [`TextRole::Body`].
    pub fn font(mut self, role: TextRole) -> Self {
        self.role = Some(role);
        self
    }

    /// Aligns the text. Without it, the text aligns to the side it is read
    /// from: right for Hebrew or Arabic, left otherwise.
    pub fn align(mut self, align: Align) -> Self {
        self.align = Some(align);
        self
    }

    /// Draws the label itself in this colour instead of the foreground.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// Wraps onto at most this many lines, ending the last in an ellipsis
    /// when the text runs on: for a preview in a list row, which should
    /// not leave one word alone on a line of its own.
    pub fn max_lines(mut self, lines: usize) -> Self {
        self.max_lines = Some(lines.max(1));
        self
    }

    /// The text shown: the label and its secondary text, or dots when
    /// masked. Takes the label's own text, which is not needed again.
    fn shown(&mut self) -> (String, usize) {
        let mut full = std::mem::take(&mut self.text).into_owned();
        if let Some(secondary) = &self.secondary {
            full.push(' ');
            full.push_str(secondary);
        }
        let primary = full.len()
            - self
                .secondary
                .as_ref()
                .map_or(0, |secondary| secondary.len() + 1);
        if self.masked {
            let primary = full[..primary].chars().count() * MASK.len_utf8();
            let masked: String = std::iter::repeat_n(MASK, full.chars().count()).collect();
            (masked, primary)
        } else {
            (full, primary)
        }
    }

    fn highlight_ranges(&self, full: &str) -> Vec<Range<usize>> {
        if self.masked {
            return Vec::new();
        }
        let Some((query, prefix)) = &self.highlights else {
            return Vec::new();
        };
        let mut ranges = match_ranges(full, query);
        if *prefix {
            ranges.retain(|range| range.start == 0);
            ranges.truncate(1);
        }
        ranges
    }
}

impl egui::Widget for Label<'_> {
    fn ui(mut self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        // A role or size of its own, else the role set around it, else the
        // font the surrounding bar gives its text (a status bar's caption),
        // else body text.
        let inherited = ui.style().override_font_id.clone();
        let (font, line_height) = match (self.text_size, self.role.or_else(|| text_role(ui.ctx())))
        {
            (Some(size), _) => (FontId::proportional(size), line_height(size)),
            (None, Some(role)) => {
                let style = theme.shape.type_scale.get(role);
                (style.font_id(ui.ctx()), style.line_height)
            }
            (None, None) => match inherited {
                Some(font) => {
                    let height = line_height(font.size);
                    (font, height)
                }
                None => {
                    let style = theme.shape.type_scale.get(TextRole::Body);
                    (style.font_id(ui.ctx()), style.line_height)
                }
            },
        };
        let inherited_color = ui.visuals().override_text_color;
        let (full, primary) = self.shown();
        let highlights = self.highlight_ranges(&full);
        let align = self.align.unwrap_or(if base_rtl(&full) {
            Align::RIGHT
        } else {
            Align::LEFT
        });

        let shown_len = full.len();
        let line_height = Some(line_height);
        let format = |part: Part| TextFormat {
            font_id: font.clone(),
            color: match (part, self.color.or(inherited_color)) {
                (Part::Primary, Some(color)) => color,
                (part, _) => part_color(&theme, part),
            },
            line_height,
            ..TextFormat::default()
        };
        let mut job = if highlights.is_empty() && primary == shown_len && shown_len > 0 {
            // The common label, one stretch of text: the shown text moves
            // into the job (whose galley keeps it) rather than being copied.
            LayoutJob::single_section(full, format(Part::Primary))
        } else {
            let mut job = LayoutJob::default();
            for (range, part) in parts(primary, shown_len, &highlights) {
                job.append(&full[range], 0.0, format(part));
            }
            job
        };
        if self.required {
            job.append(
                "*",
                4.0,
                TextFormat {
                    font_id: font.clone(),
                    color: theme.danger.background,
                    line_height,
                    ..TextFormat::default()
                },
            );
        }
        let available = ui.available_width();
        job.wrap.max_width = available;
        if let Some(lines) = self.max_lines {
            job.wrap.max_rows = lines;
            job.wrap.overflow_character = Some('…');
        }
        job.halign = align;
        let galley = crate::bidi::reorder(ui.fonts_mut(|fonts| fonts.layout_job(job)));
        // A label aligned other than to the left spans the width, so the
        // alignment shows.
        let width = if align == Align::LEFT {
            galley.size().x
        } else {
            available
        };
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, galley.size().y), Sense::hover());
        // What a screen reader reads: the text without the required marker,
        // and nothing when masked.
        let accessible = if self.masked { 0 } else { shown_len };
        response.widget_info(|| {
            WidgetInfo::labeled(Role::Label, ui.is_enabled(), &galley.text()[..accessible])
        });
        if ui.is_rect_visible(rect) {
            let x = match align {
                Align::Min => rect.left(),
                Align::Center => rect.center().x,
                Align::Max => rect.right(),
            };
            let pos = egui::emath::GuiRounding::round_to_pixels(
                egui::pos2(x, rect.top()),
                ui.pixels_per_point(),
            );
            ui.painter().galley(pos, galley, theme.foreground);
        }
        response
    }
}

#[cfg(test)]
#[allow(
    clippy::single_range_in_vec_init,
    reason = "expected match lists that hold one range"
)]
mod tests {
    use super::*;

    #[test]
    fn matches_are_found_ignoring_case_without_overlapping() {
        assert_eq!(match_ranges("Rust", "ru"), vec![0..2]);
        assert_eq!(match_ranges("Banana", "AN"), vec![1..3, 3..5]);
        assert_eq!(match_ranges("aaaa", "aa"), vec![0..2, 2..4]);
        assert_eq!(match_ranges("Rust", "go"), Vec::<Range<usize>>::new());
        assert_eq!(match_ranges("Rust", ""), Vec::<Range<usize>>::new());
        assert_eq!(match_ranges("Café Crème", "CRÈ"), vec![6..10]);
        assert_eq!(match_ranges("İstanbul", "i̇s"), vec![0..3]);
        assert_eq!(match_ranges("İstanbul", "i"), Vec::<Range<usize>>::new());
    }

    /// In a status bar a label takes the bar's caption font and muted
    /// colour, as plain egui labels there do; a role of its own wins.
    #[test]
    fn a_label_takes_the_font_of_the_bar_it_sits_in() {
        let mut fonts = Vec::new();
        crate::test_ui(|ui| {
            fonts.clear();
            crate::StatusBar::new().show(ui, |bar| {
                bar.left(|ui| {
                    let plain = ui.add(Label::new("2 warnings"));
                    let titled = ui.add(Label::new("Title").font(TextRole::Title3));
                    fonts.push((plain.rect.height(), titled.rect.height()));
                });
            });
        });
        let theme = crate::Tokens::light();
        let caption = theme.shape.type_scale.caption;
        let (plain, titled) = fonts[0];
        assert!(
            (plain - line_height(caption.size)).abs() < 0.5,
            "{plain} for a {}-point caption",
            caption.size
        );
        assert!(titled > plain);
    }

    #[test]
    fn a_label_stops_at_its_lines() {
        let mut heights = (0.0, 0.0);
        crate::test_ui(|ui| {
            ui.set_width(120.0);
            let long = "We meet at the station at nine. Bring water and a map.";
            heights.0 = ui.add(Label::new(long)).rect.height();
            heights.1 = ui.add(Label::new(long).max_lines(1)).rect.height();
        });
        assert!(heights.0 > heights.1 * 1.5, "{heights:?}");
    }

    #[test]
    fn a_label_splits_into_its_parts() {
        // "Hello World", with "Hello" the label.
        assert_eq!(
            parts(5, 11, &[]),
            vec![(0..5, Part::Primary), (5..11, Part::Secondary)]
        );
        assert_eq!(
            parts(5, 11, &[3..8]),
            vec![
                (0..3, Part::Primary),
                (3..5, Part::Highlight),
                (5..8, Part::Highlight),
                (8..11, Part::Secondary),
            ]
        );
        assert_eq!(parts(4, 4, &[]), vec![(0..4, Part::Primary)]);
    }

    #[test]
    fn a_prefix_highlight_matches_only_at_the_start() {
        let label = Label::new("Hello hello").highlights_prefix("hello");
        assert_eq!(label.highlight_ranges("Hello hello"), vec![0..5]);
        let label = Label::new("Say hello").highlights_prefix("hello");
        assert!(label.highlight_ranges("Say hello").is_empty());
    }

    #[test]
    fn a_masked_label_hides_everything_and_highlights_nothing() {
        let label = Label::new("é🙂").secondary("世界").highlights("🙂");
        let mut label = label.masked(true);
        let (shown, primary) = label.shown();
        assert_eq!(shown, "•••••");
        assert_eq!(primary, 2 * MASK.len_utf8());
        assert!(label.highlight_ranges(&shown).is_empty());
    }

    #[test]
    fn highlights_take_the_blue_hue_and_secondary_text_is_muted() {
        let theme = Tokens::light();
        assert_eq!(part_color(&theme, Part::Highlight), theme.hues.blue);
        assert_eq!(part_color(&theme, Part::Secondary), theme.muted_foreground);
    }

    #[test]
    fn a_long_label_wraps_at_the_available_width() {
        let mut size = egui::Vec2::ZERO;
        crate::test_ui(|ui| {
            ui.set_width(120.0);
            size = ui
                .add(Label::new("A label long enough to wrap onto a few lines"))
                .rect
                .size();
        });
        assert!(size.x <= 120.0);
        assert!(size.y > 30.0);
    }
}
