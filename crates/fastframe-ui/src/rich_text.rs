//! A caller's [`WidgetText`] laid out as a component's own text.
//!
//! Components paint their text in their own fonts, colours and line
//! heights, from the look. [`job`] turns the text an app gave them into the
//! [`LayoutJob`] the component wants, starting from the component's
//! [`TextFormat`]:
//!
//! - plain text (`&str`, `String`) gets exactly that format, in one
//!   section, so it lays out and paints as a `String` did;
//! - a [`RichText`](egui::RichText) keeps what the caller set (its colour,
//!   size, family and so weight, italics, underline, background) and takes
//!   the rest from the format: the font where it named none, the colour
//!   where it set none, the line height and tracking where it changed
//!   neither the size nor them;
//! - a [`LayoutJob`] or [`Galley`](egui::Galley) keeps its sections as
//!   they are, and only its unset colours take the format's.
//!
//! A component that paints in a colour of the moment (a row's under the
//! pointer) lays out in [`Color32::PLACEHOLDER`] and paints with [`paint`]:
//! plain text in that colour as before, rich text with the caller's own
//! colours kept and the moment's colour where it set none.

use egui::epaint::text::{ByteIndex, ByteRange};
use egui::text::LayoutJob;
use egui::{Color32, FontId, FontSelection, Style, TextFormat, Ui, WidgetText};

/// `text` laid out in the component's `format`: see the [module](self).
///
/// The job has `format`'s single section for plain text; the wrapping,
/// alignment and line breaking are [`LayoutJob`]'s defaults, for the
/// component to set.
pub(crate) fn job(style: &Style, text: WidgetText, format: TextFormat) -> LayoutJob {
    match text {
        WidgetText::Text(text) => LayoutJob::single_section(text, format),
        WidgetText::RichText(rich) => {
            let valign = format.valign;
            // A `Ui` that sets a font for all its text would give it to rich
            // text too, and plain text never takes it: lay rich text out
            // against the component's font alone.
            let cleared;
            let style = if style.override_font_id.is_some() || style.override_text_style.is_some() {
                let mut owned = style.clone();
                owned.override_font_id = None;
                owned.override_text_style = None;
                cleared = owned;
                &cleared
            } else {
                style
            };
            let rich = WidgetText::RichText(rich).into_layout_job(
                style,
                FontSelection::FontId(format.font_id.clone()),
                valign,
            );
            let mut job = std::sync::Arc::unwrap_or_clone(rich);
            for section in &mut job.sections {
                let own = &mut section.format;
                let same_size = own.font_id.size == format.font_id.size;
                if own.color == Color32::PLACEHOLDER {
                    own.color = format.color;
                }
                if own.line_height.is_none() && same_size {
                    own.line_height = format.line_height;
                }
                if own.extra_letter_spacing == 0.0 && same_size {
                    own.extra_letter_spacing = format.extra_letter_spacing;
                }
            }
            job
        }
        WidgetText::LayoutJob(job) => fill_color(std::sync::Arc::unwrap_or_clone(job), &format),
        WidgetText::Galley(galley) => fill_color((*galley.job).clone(), &format),
    }
}

fn fill_color(mut job: LayoutJob, format: &TextFormat) -> LayoutJob {
    for section in &mut job.sections {
        if section.format.color == Color32::PLACEHOLDER {
            section.format.color = format.color;
        }
    }
    job
}

/// `text` on one line in `font` and `color`, as
/// [`Painter::layout_no_wrap`](egui::Painter::layout_no_wrap) lays a
/// `String` out.
pub(crate) fn no_wrap_job(
    style: &Style,
    text: WidgetText,
    font: FontId,
    color: Color32,
) -> LayoutJob {
    let mut job = job(style, text, TextFormat::simple(font, color));
    job.break_on_newline = false;
    job
}

/// [`no_wrap_job`] laid out, without reordering.
pub(crate) fn no_wrap(
    ui: &Ui,
    text: WidgetText,
    font: FontId,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    ui.painter()
        .layout_job(no_wrap_job(ui.style(), text, font, color))
}

/// Paints `text` on one line in `font` and `color`, anchored at `pos`, as
/// [`Painter::text`](egui::Painter::text) paints a `String`. Returns where
/// it went.
pub(crate) fn text(
    ui: &Ui,
    pos: egui::Pos2,
    anchor: egui::Align2,
    text: &WidgetText,
    font: FontId,
    color: Color32,
) -> egui::Rect {
    let galley = no_wrap(ui, text.clone(), font, color);
    let rect = anchor.anchor_size(pos, galley.size());
    if !galley.is_empty() {
        ui.painter().galley(rect.min, galley, color);
    }
    rect
}

/// `text` wrapped at `width` in `font` and `color`, as
/// [`Painter::layout`](egui::Painter::layout) lays a `String` out, without
/// reordering.
pub(crate) fn wrapped(
    ui: &Ui,
    text: WidgetText,
    font: FontId,
    color: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = job(ui.style(), text, TextFormat::simple(font, color));
    job.wrap.max_width = width;
    ui.painter().layout_job(job)
}

/// `text` on one line in a look's type `style` and `color`, in capitals and
/// tracked when the style says so, as
/// [`TypeStyle::layout`](crate::TypeStyle::layout) lays a `&str` out.
pub(crate) fn in_type_style(
    ui: &Ui,
    text: &WidgetText,
    style: crate::TypeStyle,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    if let WidgetText::Text(text) = text {
        return style.layout(ui.ctx(), text, color);
    }
    let format = TextFormat {
        font_id: style.font_id(ui.ctx()),
        color,
        extra_letter_spacing: style.tracking,
        ..TextFormat::default()
    };
    let mut job = job(ui.style(), text.clone(), format);
    if style.uppercase {
        uppercase(&mut job);
    }
    job.wrap.max_width = f32::INFINITY;
    crate::bidi::reorder(ui.painter().layout_job(job))
}

/// `text` for an egui widget to draw (a text field's hint, a label), in
/// `font` and `color` where the caller set none. Plain text is the
/// `RichText` the components always gave egui.
pub(crate) fn widget_text(ui: &Ui, text: WidgetText, font: FontId, color: Color32) -> WidgetText {
    match text {
        WidgetText::Text(text) => egui::RichText::new(text).color(color).font(font).into(),
        text => {
            let format = TextFormat {
                valign: ui.text_valign(),
                ..TextFormat::simple(font, color)
            };
            WidgetText::LayoutJob(std::sync::Arc::new(job(ui.style(), text, format)))
        }
    }
}

/// Paints `galley`, laid out from `text`, in `color`: plain text wholly in
/// it, as the components always painted their labels, and rich text with
/// the colours the caller set kept.
pub(crate) fn paint(
    painter: &egui::Painter,
    pos: egui::Pos2,
    galley: std::sync::Arc<egui::Galley>,
    color: Color32,
    text: &WidgetText,
) {
    if matches!(text, WidgetText::Text(_)) {
        painter.galley_with_override_text_color(pos, galley, color);
    } else {
        painter.galley(pos, galley, color);
    }
}

/// Byte offsets as a section's range.
fn bytes(range: std::ops::Range<usize>) -> ByteRange {
    ByteIndex(range.start)..ByteIndex(range.end)
}

/// A section's range as byte offsets.
fn offsets(range: &ByteRange) -> std::ops::Range<usize> {
    range.start.0..range.end.0
}

/// Puts `job`'s text in capitals, as a look's section captions are, with
/// each section's format kept.
pub(crate) fn uppercase(job: &mut LayoutJob) {
    let mut text = String::with_capacity(job.text.len());
    for section in &mut job.sections {
        let start = text.len();
        text.push_str(&job.text[offsets(&section.byte_range)].to_uppercase());
        section.byte_range = bytes(start..text.len());
    }
    job.text = text;
}

/// Paints the byte ranges `matches` of `job`'s text in `color`, splitting
/// sections where a range starts or ends inside one. Empty ranges, ranges
/// overlapping an earlier one and ranges past the end are skipped.
pub(crate) fn highlight(job: &mut LayoutJob, matches: &[std::ops::Range<usize>], color: Color32) {
    let mut ranges = Vec::with_capacity(matches.len());
    let mut at = 0;
    for range in matches {
        if range.start < at || range.end > job.text.len() || range.is_empty() {
            continue;
        }
        ranges.push(range.clone());
        at = range.end;
    }
    if ranges.is_empty() {
        return;
    }
    let mut sections = Vec::with_capacity(job.sections.len() + 2 * ranges.len());
    for section in std::mem::take(&mut job.sections) {
        let whole = offsets(&section.byte_range);
        let (mut start, end) = (whole.start, whole.end);
        let mut leading_space = section.leading_space;
        let mut piece = |from: usize, to: usize, lit: bool| {
            let mut piece = section.clone();
            piece.byte_range = bytes(from..to);
            piece.leading_space = std::mem::take(&mut leading_space);
            if lit {
                piece.format.color = color;
            }
            piece
        };
        for range in &ranges {
            if range.end <= start || range.start >= end {
                continue;
            }
            let (lit_start, lit_end) = (range.start.max(start), range.end.min(end));
            if lit_start > start {
                sections.push(piece(start, lit_start, false));
            }
            sections.push(piece(lit_start, lit_end, true));
            start = lit_end;
        }
        if start < end || whole.is_empty() {
            sections.push(piece(start, end, false));
        }
    }
    job.sections = sections;
}

/// `prefix` then `text`, as one text: a picker's title prefix before the
/// chosen option. Plain text stays plain.
pub(crate) fn concat(style: &Style, prefix: &WidgetText, text: &WidgetText) -> WidgetText {
    if let (WidgetText::Text(prefix), WidgetText::Text(text)) = (prefix, text) {
        return WidgetText::Text(format!("{prefix}{text}"));
    }
    let format = TextFormat::simple(FontId::default(), Color32::PLACEHOLDER);
    let mut whole = job(style, prefix.clone(), format.clone());
    let rest = job(style, text.clone(), format);
    let offset = whole.text.len();
    whole.text.push_str(&rest.text);
    for mut section in rest.sections {
        let range = offsets(&section.byte_range);
        section.byte_range = bytes(range.start + offset..range.end + offset);
        whole.sections.push(section);
    }
    WidgetText::LayoutJob(std::sync::Arc::new(whole))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{FontFamily, RichText};

    fn format() -> TextFormat {
        TextFormat {
            font_id: FontId::proportional(13.0),
            color: Color32::RED,
            line_height: Some(20.0),
            extra_letter_spacing: 0.5,
            ..TextFormat::default()
        }
    }

    #[test]
    fn plain_text_gets_the_components_format_alone() {
        let style = Style::default();
        let job = job(&style, "Inbox".into(), format());
        assert_eq!(job, LayoutJob::single_section("Inbox".to_owned(), format()));
    }

    #[test]
    fn rich_text_keeps_what_the_caller_set() {
        let style = Style::default();
        let family = FontFamily::Name("inter-semibold".into());
        let rich = RichText::new("Inbox")
            .color(Color32::GREEN)
            .family(family.clone());
        let job = job(&style, rich.into(), format());
        let own = &job.sections[0].format;
        assert_eq!(own.color, Color32::GREEN);
        assert_eq!(own.font_id, FontId::new(13.0, family));
        assert_eq!(own.line_height, Some(20.0));
        assert_eq!(own.extra_letter_spacing, 0.5);
    }

    #[test]
    fn rich_text_takes_the_colour_and_font_it_did_not_set() {
        let style = Style {
            override_font_id: Some(FontId::monospace(30.0)),
            ..Style::default()
        };
        let job = job(&style, RichText::new("Inbox").italics().into(), format());
        let own = &job.sections[0].format;
        assert_eq!(own.color, Color32::RED);
        assert_eq!(own.font_id, FontId::proportional(13.0));
        assert!(own.italics);
    }

    #[test]
    fn a_new_size_keeps_its_own_line_height() {
        let job = job(
            &Style::default(),
            RichText::new("Big").size(24.0).into(),
            format(),
        );
        let own = &job.sections[0].format;
        assert_eq!(own.font_id.size, 24.0);
        assert_eq!(own.line_height, None);
        assert_eq!(own.extra_letter_spacing, 0.0);
    }

    #[test]
    fn a_layout_job_only_takes_the_colour() {
        let mut given = LayoutJob::default();
        given.append(
            "a",
            0.0,
            TextFormat::simple(FontId::monospace(9.0), Color32::PLACEHOLDER),
        );
        given.append(
            "b",
            0.0,
            TextFormat::simple(FontId::monospace(9.0), Color32::BLUE),
        );
        let job = job(&Style::default(), given.into(), format());
        assert_eq!(job.sections[0].format.color, Color32::RED);
        assert_eq!(job.sections[1].format.color, Color32::BLUE);
        assert_eq!(job.sections[0].format.font_id, FontId::monospace(9.0));
    }

    #[test]
    fn highlighting_splits_sections_as_appending_pieces_did() {
        let font = FontId::proportional(13.0);
        let mut job = LayoutJob::single_section(
            "Banana".to_owned(),
            TextFormat::simple(font.clone(), Color32::RED),
        );
        highlight(&mut job, &[1..2, 3..4, 2..3], Color32::BLUE);
        let mut expected = LayoutJob::default();
        for (text, color) in [
            ("B", Color32::RED),
            ("a", Color32::BLUE),
            ("n", Color32::RED),
            ("a", Color32::BLUE),
            ("na", Color32::RED),
        ] {
            expected.append(text, 0.0, TextFormat::simple(font.clone(), color));
        }
        assert_eq!(job, expected);
    }

    #[test]
    fn highlighting_empty_text_keeps_its_section() {
        let mut job = LayoutJob::single_section(String::new(), TextFormat::default());
        let empty = std::iter::once(0..0).collect::<Vec<_>>();
        highlight(&mut job, &empty, Color32::BLUE);
        assert_eq!(job.sections.len(), 1);
    }

    #[test]
    fn capitals_keep_each_sections_format() {
        let mut job = LayoutJob::default();
        job.append(
            "straße ",
            0.0,
            TextFormat::simple(FontId::default(), Color32::RED),
        );
        job.append(
            "b",
            0.0,
            TextFormat::simple(FontId::default(), Color32::BLUE),
        );
        uppercase(&mut job);
        assert_eq!(job.text, "STRASSE B");
        assert_eq!(&job.text[offsets(&job.sections[1].byte_range)], "B");
    }

    #[test]
    fn plain_text_concatenates_into_plain_text() {
        let style = Style::default();
        let text = concat(&style, &"Sort: ".into(), &"Name".into());
        assert!(matches!(text, WidgetText::Text(ref text) if text == "Sort: Name"));
        let rich = concat(
            &style,
            &"Sort: ".into(),
            &RichText::new("Name").strong().into(),
        );
        assert_eq!(rich.text(), "Sort: Name");
    }
}
