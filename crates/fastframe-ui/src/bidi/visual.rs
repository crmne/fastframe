//! Moving shaped runs into visual order, from ZapFast's `src/bidi.rs`.
//!
//! The apps' egui fork splits font runs where the Unicode bidi level changes
//! and shapes each in its resolved direction, so brackets in right-to-left
//! runs are mirrored. It still places the shaped runs in logical order, left
//! to right.
//!
//! After line breaking, this resolves each row with its paragraph's bidi
//! levels, moves shaped runs into visual order, and keeps the glyph vector in
//! logical order so copy, links, and carets use character indices. Glyph
//! positions are the visual ones. The fork's hit-testing reads the `rtl` flag
//! set here.

use std::ops::Range;
use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::epaint::tessellator::{Path, path::rounded_rectangle};
use egui::epaint::text::{Galley, Glyph, LayoutJob, TextFormat};
use egui::epaint::{CornerRadius, MarginF32, Mesh, PathStroke, Rect, RoundedRect, Stroke};
use unicode_bidi::BidiInfo;

use super::{is_rtl as is_strong_rtl, message_rtl};

/// Whether `galley` holds right-to-left text that is not in visual order yet.
///
/// A later paint can widen the galley for selection. Running alignment and
/// bound refresh again would change that rect without moving any glyphs, so
/// a galley already reordered is left alone.
pub(super) fn needs_reordering(galley: &Galley) -> bool {
    galley.text().chars().any(is_strong_rtl)
        && !galley
            .rows
            .iter()
            .all(|placed| placed.row.glyphs.is_empty() || already_visual(&placed.row.glyphs))
}

/// Places each line in visual order and records logical caret direction.
pub(super) fn reorder_rtl_runs(galley: &mut Galley) {
    if !needs_reordering(galley) {
        return;
    }
    let job = Arc::clone(&galley.job);
    let pixels_per_point = galley.pixels_per_point;
    let mut paragraph = None;
    for placed in &mut galley.rows {
        let row = Arc::make_mut(&mut placed.row);
        reorder_row(row, &job, pixels_per_point, &mut paragraph);
    }
    // A job aligned to the centre or the right already had each row placed
    // by egui, which reordering keeps. Only a left-aligned job, egui's
    // default, is moved to the side of its first strong letter.
    if galley.job.halign == egui::Align::LEFT && message_rtl(&job.text) {
        align_right(galley);
    }
    refresh_bounds(galley);
}

/// The bidi paragraph last used, keyed by its byte offset in the galley text.
type ParagraphCache<'a> = Option<(usize, BidiInfo<'a>)>;

/// Underlines, strikethroughs, and backgrounds are painted again from the
/// glyphs' new places when anything moved.
fn reorder_row<'a>(
    row: &mut egui::epaint::text::Row,
    job: &'a LayoutJob,
    pixels_per_point: f32,
    paragraph: &mut ParagraphCache<'a>,
) {
    let text = job.text.as_str();
    let overflow = job.wrap.overflow_character;
    if row.glyphs.is_empty() || already_visual(&row.glyphs) {
        return;
    }
    let Some((start, end)) = line_span(&row.glyphs, text) else {
        return;
    };
    let (levels, base_rtl, end) = line_levels(paragraph, text, start, end);
    let line = &text[start..end];
    let visual_of_logical = visual_indices(&levels);
    let char_at_byte = char_starts(line);

    let visual_keys: Vec<usize> = row
        .glyphs
        .iter()
        .map(|glyph| {
            if is_overflow_replacement(glyph, text, overflow) {
                return usize::MAX;
            }
            let byte = glyph.cluster as usize;
            byte.checked_sub(start)
                .and_then(|offset| char_at_byte.get(offset).copied())
                .map(|logical| visual_of_logical.get(logical).copied().unwrap_or(logical))
                .unwrap_or(usize::MAX)
        })
        .collect();
    let replacement: Vec<usize> = row
        .glyphs
        .iter()
        .enumerate()
        .filter(|(_, glyph)| is_overflow_replacement(glyph, text, overflow))
        .map(|(index, _)| index)
        .collect();
    let sections: Vec<u32> = row
        .glyphs
        .iter()
        .map(|glyph| section_of(job, glyph))
        .collect();
    let atoms = split_atoms(&row.glyphs, &visual_keys, &sections, &replacement);
    let mut placed: Vec<AtomPlace> = atoms
        .into_iter()
        .filter_map(|atom| {
            let glyphs = &row.glyphs[atom.clone()];
            let key = glyphs
                .iter()
                .filter_map(|glyph| {
                    let byte = glyph.cluster as usize;
                    if byte < start {
                        return None;
                    }
                    char_at_byte.get(byte - start).copied()
                })
                .map(|logical| visual_of_logical.get(logical).copied().unwrap_or(logical))
                .min()?;
            // A ligature's zero-width continuations can sit past its
            // advance, where the next cluster starts: they take no room.
            let min_x = glyphs
                .iter()
                .filter(|glyph| !is_continuation(glyph))
                .map(|glyph| glyph.pos.x)
                .fold(f32::INFINITY, f32::min);
            let max_x = glyphs
                .iter()
                .filter(|glyph| !is_continuation(glyph))
                .map(Glyph::max_x)
                .fold(f32::NEG_INFINITY, f32::max);
            let section = sections[atom.start];
            (min_x.is_finite() && max_x.is_finite()).then_some(AtomPlace {
                section,
                width: advance(glyphs, section_spacing(job, section).2),
                glyphs: atom,
                key,
                order: 0,
                min_x,
                pen: 0.0,
            })
        })
        .collect();
    for (order, atom) in placed.iter_mut().enumerate() {
        atom.order = order;
    }
    // Where each atom's pen stood in egui's layout: its glyphs start there,
    // floored to epaint's subpixel bins, whose fraction the glyph images
    // carry. Measured from the first atom as epaint measures it, by the
    // atoms' advances and the gaps between them, so moving an atom by the
    // difference to its new pen puts it where epaint would have.
    let mut pen = placed.first().map_or(0.0, |first| first.min_x);
    for index in 0..placed.len() {
        placed[index].pen = pen;
        pen += placed[index].width;
        if let Some(next) = placed.get(index + 1) {
            pen += gap_between(&placed[index], next, job);
        }
    }
    // Whatever egui left before the row's logical start (a leading space, or
    // the left margin of a background) stays; a margin moves to the atom that
    // now comes first.
    let lead = placed.first().map_or(0.0, |first| {
        (first.min_x - section_spacing(job, first.section).0).max(0.0)
    });
    placed.sort_by(|a, b| a.key.cmp(&b.key).then(a.glyphs.start.cmp(&b.glyphs.start)));

    // A glyph's quads run up to the next glyph's first vertex: a cluster
    // shaped into more glyphs than it has characters paints them all with
    // its one glyph.
    let mut vertex_counts = glyph_vertex_counts(row);
    let elided_rtl = base_rtl && !replacement.is_empty();
    let mut cursor = if elided_rtl {
        // The overflow character comes first, then the runs, which end
        // where epaint ended the row.
        let gaps: f32 = placed
            .windows(2)
            .map(|pair| gap_between(&pair[0], &pair[1], job))
            .sum();
        let runs: f32 = placed.iter().map(|atom| atom.width).sum();
        row.size.x - runs - gaps
    } else {
        // The first atom starts where the row's first glyph started, its
        // pen's fraction past it carried on, so it lands exactly there.
        placed.first().map_or(0.0, |first| {
            if first.order == 0 {
                first.pen
            } else {
                lead + section_spacing(job, first.section).0 + first.pen - first.min_x
            }
        })
    };
    let mut moved = false;
    for (index, atom) in placed.iter().enumerate() {
        if let Some(previous) = index.checked_sub(1).map(|at| &placed[at]) {
            cursor += gap_between(previous, atom, job);
        }
        // From its pen to the cursor, both exact, in whole physical pixels:
        // its quads stay as sharp as the ones it did not move, an atom that
        // keeps its place does not move, and each atom's rounding is its own,
        // so it never adds up along the row: the ink ends within half a pixel
        // of where the advances end.
        let delta = snap(cursor - atom.pen, pixels_per_point);
        if delta.abs() > 0.01 {
            moved = true;
            for at in atom.glyphs.clone() {
                let glyph = &mut row.glyphs[at];
                glyph.pos.x += delta;
                shift_glyph_mesh(&mut row.visuals.mesh, glyph, vertex_counts[at], delta);
            }
        }
        cursor += atom.width;
    }
    if elided_rtl {
        let mut pen = 0.0f32;
        for index in replacement {
            let glyph = &mut row.glyphs[index];
            let delta = snap(pen, pixels_per_point) - glyph.pos.x;
            if delta.abs() > 0.01 {
                moved = true;
                glyph.pos.x += delta;
                shift_glyph_mesh(&mut row.visuals.mesh, glyph, vertex_counts[index], delta);
            }
            pen += glyph.advance_width;
        }
    }
    // An atom keeps epaint's rounding of its own glyphs, which can leave its
    // ink up to half a pixel past its advance. Moved to the row's end, that
    // and its own rounding could run past the row by up to a pixel more than
    // the half epaint allows, so such an atom steps back one physical pixel,
    // the most those two roundings can add. An atom that fits (every one in
    // a row that did not move) stays.
    let limit = row.size.x + 0.5 / pixels_per_point;
    for atom in &placed {
        let ink = content_right(&row.glyphs[atom.glyphs.clone()]);
        if ink > limit + 0.001 {
            let delta = -1.0 / pixels_per_point;
            moved = true;
            for at in atom.glyphs.clone() {
                let glyph = &mut row.glyphs[at];
                glyph.pos.x += delta;
                shift_glyph_mesh(&mut row.visuals.mesh, glyph, vertex_counts[at], delta);
            }
        }
    }

    for glyph in &mut row.glyphs {
        let byte = glyph.cluster as usize;
        let logical = byte
            .checked_sub(start)
            .and_then(|offset| char_at_byte.get(offset).copied());
        glyph.rtl = logical
            .and_then(|index| levels.get(index))
            .is_some_and(|level| level.is_rtl());
    }

    let mut order: Vec<usize> = (0..row.glyphs.len()).collect();
    order.sort_by(|&left, &right| {
        row.glyphs[left]
            .cluster
            .cmp(&row.glyphs[right].cluster)
            .then(left.cmp(&right))
    });
    let glyphs = std::mem::take(&mut row.glyphs);
    row.glyphs = order.iter().map(|&index| glyphs[index]).collect();
    vertex_counts = order.iter().map(|&index| vertex_counts[index]).collect();
    repack_glyph_vertices(row, &vertex_counts);
    if moved {
        repaint_decorations(row, job, pixels_per_point);
    }
    // Reordering moves the row's runs, it never adds to them: the row keeps
    // the width epaint shaped, so a reordered label is as wide as the same
    // text unreordered, its ink ending within half a pixel of it.
}

/// `delta` rounded to whole physical pixels. epaint starts every glyph on
/// one, and rounds each quad's corner the same way, so a glyph moved by a
/// whole number of pixels is drawn as sharp as one it did not move.
fn snap(delta: f32, pixels_per_point: f32) -> f32 {
    (delta * pixels_per_point).round() / pixels_per_point
}

/// How far `glyphs` (one atom, in egui's order) move the pen, exactly, as
/// epaint lays them out: their advances, and `spacing` between two clusters.
/// A ligature's zero-width continuations take no room.
fn advance(glyphs: &[Glyph], spacing: f32) -> f32 {
    let mut pen = 0.0_f32;
    for (index, glyph) in glyphs.iter().enumerate() {
        if index > 0 && !is_continuation(glyph) && glyph.cluster != glyphs[index - 1].cluster {
            pen += spacing;
        }
        pen += glyph.advance_width;
    }
    pen
}

/// A section's left and right background margins, which take up layout
/// space beside its text, and its extra letter spacing.
fn section_spacing(job: &LayoutJob, section: u32) -> (f32, f32, f32) {
    job.sections
        .get(section as usize)
        .map_or((0.0, 0.0, 0.0), |section| {
            let format = &section.format;
            (
                f32::from(format.background_margin.left),
                f32::from(format.background_margin.right),
                format.extra_letter_spacing,
            )
        })
}

/// The space to leave between two atoms that now sit side by side, `left`
/// before `right`.
///
/// Two clusters of one section get its letter spacing; atoms of two
/// sections get the background margins between them, each on the side of
/// the text it pads. Whatever else egui left between two neighbours is in
/// the first one's width, so it moves with it.
fn gap_between(left: &AtomPlace, right: &AtomPlace, job: &LayoutJob) -> f32 {
    let (_, left_margin_right, _) = section_spacing(job, left.section);
    let (right_margin_left, _, spacing) = section_spacing(job, right.section);
    if left.section == right.section {
        spacing
    } else {
        left_margin_right + right_margin_left
    }
}

/// The index of the section of `job` that `glyph`'s character belongs to.
/// epaint keeps it on the glyph, but private.
fn section_of(job: &LayoutJob, glyph: &Glyph) -> u32 {
    let byte = glyph.cluster as usize;
    let index = job
        .sections
        .partition_point(|section| section.byte_range.end.0 <= byte);
    index.min(job.sections.len().saturating_sub(1)) as u32
}

/// How many mesh vertices each glyph of a row paints, from the first vertex
/// of each glyph to the next one's.
fn glyph_vertex_counts(row: &egui::epaint::text::Row) -> Vec<usize> {
    let end = row.visuals.glyph_vertex_range.end;
    (0..row.glyphs.len())
        .map(|index| {
            let start = row.glyphs[index].first_vertex as usize;
            let next = row
                .glyphs
                .get(index + 1)
                .map_or(end, |glyph| glyph.first_vertex as usize);
            next.saturating_sub(start)
        })
        .collect()
}

/// The overflow glyph epaint appends when a line is cut short.
///
/// Its cluster still belongs to a removed character, so it must not follow that
/// character's bidi position. A typed ellipsis keeps its own cluster and stays.
fn is_overflow_replacement(glyph: &Glyph, text: &str, overflow: Option<char>) -> bool {
    let Some(mark) = overflow else {
        return false;
    };
    if glyph.chr != mark {
        return false;
    }
    let byte = glyph.cluster as usize;
    text.get(byte..).and_then(|rest| rest.chars().next()) != Some(mark)
}

struct AtomPlace {
    glyphs: Range<usize>,
    key: usize,
    /// Its place in the row as egui laid it out.
    order: usize,
    /// The section its glyphs belong to.
    section: u32,
    min_x: f32,
    /// How far its glyphs advance, without rounding ([`advance`]).
    width: f32,
    /// Its pen in egui's layout, without rounding.
    pen: f32,
}

/// True when a previous pass already stored logical order and bidi levels.
fn already_visual(glyphs: &[Glyph]) -> bool {
    glyphs.iter().any(|glyph| glyph.rtl)
        && glyphs
            .windows(2)
            .all(|pair| pair[0].cluster <= pair[1].cluster)
}

fn line_span(glyphs: &[Glyph], text: &str) -> Option<(usize, usize)> {
    let start = glyphs.iter().map(|glyph| glyph.cluster as usize).min()?;
    if start > text.len() {
        return None;
    }
    let mut end = start;
    for glyph in glyphs {
        let byte = glyph.cluster as usize;
        let next = text.get(byte..)?.chars().next()?.len_utf8();
        end = end.max(byte + next);
    }
    if end > text.len() {
        return None;
    }
    Some((start, end))
}

/// Levels of the characters in `text[start..end]`, whether their paragraph is
/// right to left, and the end clipped to that paragraph.
///
/// Levels come from the whole paragraph, so a wrapped row keeps the
/// paragraph's base direction instead of guessing one from its own first word.
fn line_levels<'a>(
    cache: &mut ParagraphCache<'a>,
    text: &'a str,
    start: usize,
    end: usize,
) -> (Vec<unicode_bidi::Level>, bool, usize) {
    let paragraph_start = text[..start].rfind('\n').map_or(0, |at| at + 1);
    let paragraph_end = text[start..].find('\n').map_or(text.len(), |at| start + at);
    let end = end.min(paragraph_end);
    if cache.as_ref().is_none_or(|(at, _)| *at != paragraph_start) {
        let info = BidiInfo::new(&text[paragraph_start..paragraph_end], None);
        *cache = Some((paragraph_start, info));
    }
    let Some((_, info)) = cache.as_ref() else {
        return (Vec::new(), false, end);
    };
    let line = start - paragraph_start..end - paragraph_start;
    let mut by_byte = vec![unicode_bidi::Level::ltr(); line.len()];
    let mut base_rtl = false;
    for paragraph in &info.paragraphs {
        let overlap = paragraph.range.start.max(line.start)..paragraph.range.end.min(line.end);
        if overlap.is_empty() {
            continue;
        }
        if paragraph.range.contains(&line.start) {
            base_rtl = paragraph.level.is_rtl();
        }
        let levels = info.reordered_levels(paragraph, overlap.clone());
        by_byte[overlap.start - line.start..overlap.end - line.start]
            .copy_from_slice(&levels[overlap]);
    }
    let levels = text[start..end]
        .char_indices()
        .map(|(byte, _)| by_byte[byte])
        .collect();
    (levels, base_rtl, end)
}

fn char_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0; text.len() + 1];
    for (index, (byte, _)) in text.char_indices().enumerate() {
        starts[byte] = index;
    }
    starts
}

fn visual_indices(levels: &[unicode_bidi::Level]) -> Vec<usize> {
    let map = BidiInfo::reorder_visual(levels);
    let mut logical_to_visual = vec![0; map.len()];
    for (visual, &logical) in map.iter().enumerate() {
        if logical < logical_to_visual.len() {
            logical_to_visual[logical] = visual;
        }
    }
    logical_to_visual
}

/// Shaped runs to move as a block.
///
/// A descending cluster sequence is one font run that harfrust already shaped
/// right to left. Splitting it would reverse Arabic letters a second time.
/// A single Hebrew letter has no descent, so it stays its own run and can
/// still move relative to the neighbouring space.
fn split_atoms(
    glyphs: &[Glyph],
    visual_keys: &[usize],
    sections: &[u32],
    skip: &[usize],
) -> Vec<Range<usize>> {
    let mut atoms = Vec::new();
    let mut index = 0;
    while index < glyphs.len() {
        if skip.contains(&index) {
            index += 1;
            continue;
        }
        if let Some(end) = rtl_run_end(glyphs, visual_keys, index) {
            atoms.push(index..end);
            index = end;
            continue;
        }
        if is_strong_rtl(glyphs[index].chr) {
            let end = same_cluster_end(glyphs, index);
            atoms.push(index..end);
            index = end;
            continue;
        }
        // Keep a left-to-right run together only while its visual order matches
        // the buffer. A space before a number is earlier in the buffer and later
        // on screen, so it has to move on its own. So does the space a row wraps
        // after, which ends the row however far the word before it sits.
        let start = index;
        // A section change ends it too, so each atom carries its own
        // section's background margins.
        let mut previous = visual_keys.get(index).copied().unwrap_or(usize::MAX);
        index += 1;
        // An overflow character ends it as well: it is placed on its own
        // after the runs, so its width must not count in the run before it.
        while index < glyphs.len()
            && !skip.contains(&index)
            && sections[index] == sections[start]
            && rtl_run_end(glyphs, visual_keys, index).is_none()
            && !is_strong_rtl(glyphs[index].chr)
        {
            let key = visual_keys.get(index).copied().unwrap_or(usize::MAX);
            let adjacent = key == previous || previous.checked_add(1) == Some(key);
            if key != usize::MAX && !adjacent {
                break;
            }
            previous = key;
            index += 1;
        }
        atoms.push(start..index);
    }
    atoms
}

/// End of the shaped cluster starting at `start`.
///
/// A ligature such as لا or لى is one glyph followed by zero-width continuation
/// glyphs for the letters it absorbed. Those carry their own letters' byte
/// offsets, which are higher than the ligature's, so they belong to the
/// cluster before them rather than breaking a descending right-to-left run.
fn same_cluster_end(glyphs: &[Glyph], start: usize) -> usize {
    let mut end = start + 1;
    while end < glyphs.len()
        && (glyphs[end].cluster == glyphs[start].cluster || is_continuation(&glyphs[end]))
    {
        end += 1;
    }
    end
}

/// A zero-width stand-in epaint emits for a character its shaped cluster covers.
fn is_continuation(glyph: &Glyph) -> bool {
    glyph.advance_width == 0.0 && glyph.uv_rect.is_nothing()
}

/// End of the run the shaper laid right to left from `start`: clusters that
/// descend in the buffer while they advance on screen.
///
/// The space a row wraps after is shaped with the word before it, but ends the
/// row at the paragraph's own level. In a left-to-right paragraph that puts it
/// at the far side of the word, so it is not part of the word's run.
fn rtl_run_end(glyphs: &[Glyph], visual_keys: &[usize], start: usize) -> Option<usize> {
    let follows = |previous: usize, next: usize| {
        glyphs[next].cluster < glyphs[previous].cluster && visual_keys[next] > visual_keys[previous]
    };
    let mut previous = start;
    let mut end = same_cluster_end(glyphs, start);
    if end >= glyphs.len() || !follows(previous, end) {
        return None;
    }
    while end < glyphs.len() && follows(previous, end) {
        previous = end;
        end = same_cluster_end(glyphs, end);
    }
    Some(end)
}

/// Right-aligns every row, including left-to-right paragraphs.
///
/// Official WhatsApp aligns a message to the side of its first strong
/// character while each paragraph keeps its own base direction, so an English
/// line inside a Hebrew message still reads left to right, flush right.
///
/// egui indents the rows a paragraph wraps onto ([`LayoutSection::wrap_indent`](egui::text::LayoutSection::wrap_indent))
/// by placing them further right. A right-to-left paragraph reads from the
/// right, so its wrapped rows are indented from the right edge instead.
///
/// Every move is by whole physical pixels ([`snap`]), so the ink can end up
/// to half a pixel either side of the shared edge.
fn align_right(galley: &mut Galley) {
    let text = galley.job.text.clone();
    let pixels_per_point = galley.pixels_per_point;
    let mut indents = vec![0.0_f32; galley.rows.len()];
    for index in 1..galley.rows.len() {
        if galley.rows[index - 1].ends_with_newline {
            continue;
        }
        let placed = &mut galley.rows[index];
        let indent = placed.pos.x;
        if indent <= 0.0 || !paragraph_rtl(&text, &placed.row.glyphs) {
            continue;
        }
        let row = Arc::make_mut(&mut placed.row);
        let moved = snap(indent, pixels_per_point);
        shift_all(row, moved);
        row.size.x += moved;
        placed.pos.x = indent - moved;
        indents[index] = indent;
    }
    // Align the ink, not `row.size.x`. Shaping can leave the row box a fraction
    // of a pixel wider than the last glyph, and that slack depends on the font.
    let right_of =
        |placed: &egui::epaint::text::PlacedRow| placed.pos.x + content_right(&placed.row.glyphs);
    let edge = galley
        .rows
        .iter()
        .filter(|placed| !placed.row.glyphs.is_empty())
        .map(right_of)
        .fold(0.0_f32, f32::max);
    if edge <= 0.0 {
        return;
    }
    // The galley's right edge as shaped. A row moved to the shared ink edge
    // ends its box there, never past it: ink snapped to whole pixels can sit
    // a fraction past its box, and the galley stays as wide as it was shaped.
    let box_edge = galley
        .rows
        .iter()
        .map(|placed| placed.pos.x + placed.row.size.x)
        .fold(0.0_f32, f32::max);
    for (placed, indent) in galley.rows.iter_mut().zip(indents) {
        if placed.row.glyphs.is_empty() {
            continue;
        }
        let delta = snap(edge - indent - right_of(placed), pixels_per_point);
        if delta.abs() > 0.01 {
            let row = Arc::make_mut(&mut placed.row);
            shift_all(row, delta);
            row.size.x = (row.size.x + delta)
                .max(content_right(&row.glyphs))
                .min(box_edge - placed.pos.x);
        }
    }
}

/// Whether the paragraph `glyphs` belong to starts with a right-to-left
/// letter.
fn paragraph_rtl(text: &str, glyphs: &[Glyph]) -> bool {
    let Some(start) = glyphs.iter().map(|glyph| glyph.cluster as usize).min() else {
        return false;
    };
    let Some(before) = text.get(..start) else {
        return false;
    };
    let paragraph_start = before.rfind('\n').map_or(0, |at| at + 1);
    let paragraph_end = text[start..].find('\n').map_or(text.len(), |at| start + at);
    super::base_rtl(&text[paragraph_start..paragraph_end])
}

/// The right edge of a row's glyphs, leaving out zero-width continuations,
/// which can sit past their ligature's advance.
fn content_right(glyphs: &[Glyph]) -> f32 {
    glyphs
        .iter()
        .filter(|glyph| !is_continuation(glyph))
        .map(Glyph::max_x)
        .fold(0.0_f32, f32::max)
}

/// Moves a whole row, its glyphs and everything its mesh paints.
fn shift_all(row: &mut egui::epaint::text::Row, delta: f32) {
    for glyph in &mut row.glyphs {
        glyph.pos.x += delta;
    }
    for vertex in &mut row.visuals.mesh.vertices {
        vertex.pos.x += delta;
    }
}

/// Measures the moved meshes again.
///
/// The galley's rect stays as epaint laid it out: reordering keeps every row
/// inside it, and epaint can leave it narrower than a row (an elided row's
/// overflow character runs a fraction past the wrap width, which the rect is
/// held to), so measuring it from the rows would widen the label.
fn refresh_bounds(galley: &mut Galley) {
    let mut mesh_bounds: Option<Rect> = None;
    for placed in &mut galley.rows {
        let row = Arc::make_mut(&mut placed.row);
        row.visuals.mesh_bounds = row.visuals.mesh.calc_bounds();
        let moved = row.visuals.mesh_bounds.translate(placed.pos.to_vec2());
        mesh_bounds = Some(match mesh_bounds {
            Some(bounds) => bounds.union(moved),
            None => moved,
        });
    }
    if let Some(bounds) = mesh_bounds {
        galley.mesh_bounds = bounds;
    }
}

/// Moves the `count` vertices `glyph` paints, its own quad and those of any
/// extra glyphs its cluster was shaped into.
fn shift_glyph_mesh(mesh: &mut Mesh, glyph: &Glyph, count: usize, delta: f32) {
    if delta == 0.0 {
        return;
    }
    let start = (glyph.first_vertex as usize).min(mesh.vertices.len());
    let end = (start + count).min(mesh.vertices.len());
    for vertex in &mut mesh.vertices[start..end] {
        vertex.pos.x += delta;
    }
}

/// Paints the row's backgrounds, underlines, and strikethroughs again from
/// where its glyphs now sit, as epaint paints them, around its glyph quads.
///
/// Moving the old decoration vertices with the glyphs cannot work: a
/// background or line spans every glyph of its section in egui's order, so
/// its two ends belong to atoms that reordering moves apart, and a
/// background's margin and rounding put vertices well past the glyphs.
fn repaint_decorations(row: &mut egui::epaint::text::Row, job: &LayoutJob, pixels_per_point: f32) {
    let range = row.visuals.glyph_vertex_range.clone();
    if range.start > range.end || range.end > row.visuals.mesh.vertices.len() {
        return;
    }
    let mut visual: Vec<usize> = (0..row.glyphs.len()).collect();
    visual.sort_by(|&a, &b| {
        row.glyphs[a]
            .pos
            .x
            .total_cmp(&row.glyphs[b].pos.x)
            .then(a.cmp(&b))
    });
    let visual: Vec<&Glyph> = visual.into_iter().map(|index| &row.glyphs[index]).collect();
    let format_of = |glyph: &Glyph| {
        job.sections
            .get(section_of(job, glyph) as usize)
            .map(|section| &section.format)
    };

    let old = &row.visuals.mesh;
    let mut mesh = Mesh {
        texture_id: old.texture_id,
        ..Mesh::default()
    };
    add_backgrounds(&mut mesh, &visual, &format_of, pixels_per_point);
    let glyph_index_start = mesh.indices.len();
    let offset = mesh.vertices.len();
    mesh.vertices
        .extend_from_slice(&old.vertices[range.clone()]);
    for triangle in old.indices.as_chunks::<3>().0 {
        if triangle
            .iter()
            .all(|&index| range.contains(&(index as usize)))
        {
            mesh.indices.extend(
                triangle
                    .iter()
                    .map(|&index| (index as usize - range.start + offset) as u32),
            );
        }
    }
    let glyph_vertex_range = offset..mesh.vertices.len();
    add_lines(&mut mesh, &visual, pixels_per_point, |glyph| {
        format_of(glyph).map(|format| (format.underline, glyph.font_rect().bottom()))
    });
    add_lines(&mut mesh, &visual, pixels_per_point, |glyph| {
        format_of(glyph).map(|format| (format.strikethrough, glyph.font_rect().center().y))
    });

    for glyph in &mut row.glyphs {
        glyph.first_vertex = (glyph.first_vertex as usize - range.start + offset) as u32;
    }
    row.visuals.mesh = mesh;
    row.visuals.glyph_index_start = glyph_index_start;
    row.visuals.glyph_vertex_range = glyph_vertex_range;
}

/// Whether `format` paints anything behind its glyphs.
fn has_background(format: &TextFormat) -> bool {
    format.background != egui::Color32::TRANSPARENT || !format.background_stroke.is_empty()
}

/// Backgrounds for runs of glyphs, left to right, that share one, as epaint
/// joins them.
fn add_backgrounds<'a>(
    mesh: &mut Mesh,
    visual: &[&Glyph],
    format_of: &dyn Fn(&Glyph) -> Option<&'a TextFormat>,
    pixels_per_point: f32,
) {
    let mut run: Option<(&TextFormat, Rect)> = None;
    for glyph in visual {
        let Some(format) = format_of(glyph).filter(|format| has_background(format)) else {
            if let Some((format, rect)) = run.take() {
                paint_background(mesh, format, rect, pixels_per_point);
            }
            continue;
        };
        let rect = glyph.font_rect();
        match &mut run {
            Some((current, span))
                if current.background == format.background
                    && current.background_stroke == format.background_stroke
                    && current.expand_bg == format.expand_bg
                    && current.background_margin == format.background_margin
                    && current.background_corner_radius == format.background_corner_radius
                    && span.top() == rect.top()
                    && span.bottom() == rect.bottom() =>
            {
                span.min.x = span.min.x.min(rect.left());
                span.max.x = span.max.x.max(rect.right());
            }
            _ => {
                if let Some((format, rect)) = run.take() {
                    paint_background(mesh, format, rect, pixels_per_point);
                }
                run = Some((format, rect));
            }
        }
    }
    if let Some((format, rect)) = run {
        paint_background(mesh, format, rect, pixels_per_point);
    }
}

/// One background, with its margin, rounding, and stroke, as epaint paints it.
fn paint_background(mesh: &mut Mesh, format: &TextFormat, rect: Rect, pixels_per_point: f32) {
    let rect = (rect + MarginF32::from(format.background_margin))
        .expand(format.expand_bg)
        .round_to_pixels(pixels_per_point);
    let stroke = format.background_stroke;
    let radius = format.background_corner_radius;
    if radius == CornerRadius::ZERO && stroke.is_empty() {
        mesh.add_colored_rect(rect, format.background);
        return;
    }
    let feathering = 1.0 / pixels_per_point;
    let mut points = Vec::new();
    let mut path = Path::default();
    if format.background != egui::Color32::TRANSPARENT {
        rounded_rectangle(&mut points, RoundedRect::new(rect, radius));
        path.add_line_loop(&points);
        path.fill(feathering, format.background, mesh);
    }
    if !stroke.is_empty() {
        // Inside the background, so it never reaches past it.
        let half_width = 0.5 * stroke.width;
        rounded_rectangle(
            &mut points,
            RoundedRect::new(rect.shrink(half_width), radius - half_width as u8),
        );
        path.clear();
        path.add_line_loop(&points);
        path.stroke_closed(feathering, &PathStroke::from(stroke), mesh);
    }
}

/// Horizontal lines under runs of glyphs, left to right, that share a stroke
/// and height, from the left of the first glyph to the right of the last.
fn add_lines(
    mesh: &mut Mesh,
    visual: &[&Glyph],
    pixels_per_point: f32,
    stroke_and_y: impl Fn(&Glyph) -> Option<(Stroke, f32)>,
) {
    let feathering = 1.0 / pixels_per_point;
    let mut path = Path::default();
    let mut paint = |run: Option<(Stroke, f32, f32, f32)>, mesh: &mut Mesh| {
        if let Some((stroke, y, left, right)) = run {
            path.clear();
            path.add_line_segment([egui::pos2(left, y), egui::pos2(right, y)]);
            path.stroke_open(feathering, &PathStroke::from(stroke), mesh);
        }
    };
    let mut run: Option<(Stroke, f32, f32, f32)> = None;
    for glyph in visual {
        let Some((stroke, mut y)) = stroke_and_y(glyph).filter(|(stroke, _)| !stroke.is_empty())
        else {
            paint(run.take(), mesh);
            continue;
        };
        stroke.round_center_to_pixel(pixels_per_point, &mut y);
        match &mut run {
            Some((current, line_y, left, right)) if *current == stroke && *line_y == y => {
                *left = left.min(glyph.pos.x);
                *right = right.max(glyph.max_x());
            }
            _ => {
                paint(run.take(), mesh);
                run = Some((stroke, y, glyph.pos.x, glyph.max_x()));
            }
        }
    }
    paint(run, mesh);
}

/// Pack glyph quads into logical order so selection vertex ranges stay
/// contiguous. `counts` holds how many vertices each glyph paints.
fn repack_glyph_vertices(row: &mut egui::epaint::text::Row, counts: &[usize]) {
    let range = row.visuals.glyph_vertex_range.clone();
    if range.start > range.end || range.end > row.visuals.mesh.vertices.len() {
        return;
    }
    let mut packed = Vec::new();
    let mut remap = vec![u32::MAX; row.visuals.mesh.vertices.len()];
    for (index, slot) in remap.iter_mut().enumerate().take(range.start) {
        *slot = index as u32;
    }
    for (glyph, &count) in row.glyphs.iter_mut().zip(counts) {
        let source = glyph.first_vertex as usize;
        glyph.first_vertex = (range.start + packed.len()) as u32;
        if count == 0 || source.saturating_add(count) > range.end {
            continue;
        }
        for offset in 0..count {
            remap[source + offset] = (range.start + packed.len()) as u32;
            packed.push(row.visuals.mesh.vertices[source + offset]);
        }
    }
    let old_len = range.end - range.start;
    let shift = packed.len() as i32 - old_len as i32;
    for (index, slot) in remap.iter_mut().enumerate().skip(range.end) {
        *slot = (index as i32 + shift) as u32;
    }
    let glyph_len = packed.len();
    let mut vertices =
        Vec::with_capacity(range.start + packed.len() + remap.len().saturating_sub(range.end));
    vertices.extend_from_slice(&row.visuals.mesh.vertices[..range.start]);
    vertices.extend(packed);
    vertices.extend_from_slice(&row.visuals.mesh.vertices[range.end..]);
    row.visuals.mesh.vertices = vertices;
    for index in &mut row.visuals.mesh.indices {
        if let Some(mapped) = remap.get(*index as usize)
            && *mapped != u32::MAX
        {
            *index = *mapped;
        }
    }
    row.visuals.glyph_vertex_range = range.start..range.start + glyph_len;
}

/// Checks every row against `unicode-bidi`'s reordered line for its paragraph.
///
/// The drawn glyphs, left to right, must spell the reordered line, less the
/// characters that draw nothing of their own. ASCII paired
/// brackets must also face their resolved direction: the glyph's ink in the font
/// atlas leans the way a mirrored or unmirrored bracket would.
#[cfg(test)]
pub(super) fn assert_rows_follow_uba(galley: &Galley, atlas: &egui::ColorImage) {
    use unicode_bidi::BidiDataSource as _;
    let text = galley.text();
    for (index, placed) in galley.rows.iter().enumerate() {
        let glyphs = &placed.row.glyphs;
        if glyphs.is_empty() {
            continue;
        }
        // Each glyph names the byte of the character it draws. A font may
        // shape a character into several glyphs, or a ligature into fewer,
        // so the row's text comes from those offsets, not from glyph counts.
        let cluster = |glyph: &Glyph| glyph.cluster as usize;
        let start = glyphs.iter().map(cluster).min().expect("row starts");
        let last = glyphs.iter().map(cluster).max().expect("row ends");
        let end = last + text[last..].chars().next().map_or(0, char::len_utf8);
        let paragraph_start = text[..start].rfind('\n').map_or(0, |at| at + 1);
        let paragraph_end = text[start..].find('\n').map_or(text.len(), |at| start + at);
        let paragraph = &text[paragraph_start..paragraph_end];
        let info = BidiInfo::new(paragraph, None);
        let line = start - paragraph_start..end.min(paragraph_end) - paragraph_start;
        let resolved = info
            .paragraphs
            .iter()
            .find(|candidate| candidate.range.contains(&line.start))
            .expect("bidi paragraph for the row");
        let levels = info.reordered_levels(resolved, line);
        let level_of = |glyph: &Glyph| levels[cluster(glyph) - paragraph_start];
        let row_text: Vec<(usize, char)> = text[start..end]
            .char_indices()
            .map(|(offset, chr)| (start + offset, chr))
            .collect();
        let row_levels: Vec<unicode_bidi::Level> = row_text
            .iter()
            .map(|&(byte, _)| levels[byte - paragraph_start])
            .collect();
        // Marks, joiners, and the letters a ligature absorbs draw no glyph of
        // their own, so only characters with an advancing glyph are compared.
        let advances = |glyph: &&Glyph| glyph.advance_width > 0.01;
        let expected: String = BidiInfo::reorder_visual(&row_levels)
            .into_iter()
            .map(|offset| row_text[offset])
            .filter(|&(byte, _)| {
                glyphs
                    .iter()
                    .filter(advances)
                    .any(|glyph| cluster(glyph) == byte)
            })
            .map(|(_, chr)| chr)
            .collect();
        let mut drawn: Vec<&Glyph> = glyphs.iter().filter(advances).collect();
        drawn.sort_by(|a, b| a.pos.x.total_cmp(&b.pos.x));
        // A character shaped into several advancing glyphs appears once.
        drawn.dedup_by_key(|glyph| glyph.cluster);
        let visual: String = drawn
            .iter()
            .map(|glyph| text[cluster(glyph)..].chars().next().unwrap_or(glyph.chr))
            .collect();
        assert_eq!(visual, expected, "row {index} of {paragraph:?}");
        for glyph in glyphs {
            let Some(bracket) =
                unicode_bidi::HardcodedBidiData.bidi_matched_opening_bracket(glyph.chr)
            else {
                continue;
            };
            if !glyph.chr.is_ascii() || glyph.uv_rect.is_nothing() {
                continue;
            }
            let rtl = level_of(glyph).is_rtl();
            // An opening bracket's ink sits left of centre; mirrored, it sits right.
            assert_eq!(
                ink_leans_right(atlas, glyph),
                bracket.is_open == rtl,
                "{:?} faces the wrong way in row {index} of {paragraph:?}",
                glyph.chr
            );
        }
    }
}

/// Whether the glyph's middle bulges right of its tips, as `)`, `]`, and `}` do.
#[cfg(test)]
fn ink_leans_right(atlas: &egui::ColorImage, glyph: &Glyph) -> bool {
    let [left, top] = glyph.uv_rect.min;
    let [right, bottom] = glyph.uv_rect.max;
    let height = bottom - top;
    assert!(height >= 4, "{:?} is too small to inspect", glyph.chr);
    let centre_of = |rows: &mut dyn Iterator<Item = u16>| {
        let mut mass = 0.0f32;
        let mut moment = 0.0f32;
        for y in rows {
            for x in left..right {
                let alpha = f32::from(atlas.pixels()[y as usize * atlas.width() + x as usize].a());
                mass += alpha;
                moment += alpha * f32::from(x);
            }
        }
        assert!(mass > 0.0, "{:?} has no ink in the atlas", glyph.chr);
        moment / mass
    };
    let quarter = height / 4;
    let tips = centre_of(&mut (top..top + quarter).chain(bottom - quarter..bottom));
    let middle = centre_of(&mut (top + quarter..bottom - quarter));
    middle > tips
}

/// Every row's ink ends at the same right edge.
#[cfg(test)]
pub(super) fn assert_right_aligned(galley: &Galley) {
    let edges: Vec<f32> = galley
        .rows
        .iter()
        .filter(|placed| !placed.row.glyphs.is_empty())
        .map(|placed| content_right(&placed.row.glyphs))
        .collect();
    let widest = edges.iter().copied().fold(0.0_f32, f32::max);
    for (index, edge) in edges.iter().enumerate() {
        assert!(
            (widest - edge).abs() < 1.0,
            "row {index} ends at {edge}, not the right edge {widest}"
        );
    }
}

#[cfg(test)]
mod tests;
