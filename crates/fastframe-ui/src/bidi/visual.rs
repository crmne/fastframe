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

use egui::epaint::text::{Galley, Glyph};
use egui::epaint::{Mesh, Rect, Vec2};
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
    let text = galley.job.text.clone();
    let overflow = galley.job.wrap.overflow_character;
    let decorated: Vec<Range<usize>> = galley
        .job
        .sections
        .iter()
        .filter(|section| {
            let format = &section.format;
            !format.underline.is_empty()
                || !format.strikethrough.is_empty()
                || format.background != egui::Color32::TRANSPARENT
        })
        .map(|section| section.byte_range.start.0..section.byte_range.end.0)
        .collect();
    let mut paragraph = None;
    for placed in &mut galley.rows {
        let row = Arc::make_mut(&mut placed.row);
        reorder_row(row, &text, &decorated, &mut paragraph, overflow);
    }
    // A job aligned to the centre or the right already had each row placed
    // by egui, which reordering keeps. Only a left-aligned job, egui's
    // default, is moved to the side of its first strong letter.
    if galley.job.halign == egui::Align::LEFT && message_rtl(&text) {
        align_right(galley);
    }
    refresh_bounds(galley);
}

/// The bidi paragraph last used, keyed by its byte offset in the galley text.
type ParagraphCache<'a> = Option<(usize, BidiInfo<'a>)>;

/// `decorated` holds the byte ranges of sections that draw an underline,
/// strikethrough, or background, which has to move with its glyphs.
fn reorder_row<'a>(
    row: &mut egui::epaint::text::Row,
    text: &'a str,
    decorated: &[Range<usize>],
    paragraph: &mut ParagraphCache<'a>,
    overflow: Option<char>,
) {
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
    let atoms = split_atoms(&row.glyphs, &visual_keys, &replacement);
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
            let min_x = glyphs
                .iter()
                .map(|glyph| glyph.pos.x)
                .fold(f32::INFINITY, f32::min);
            let max_x = glyphs
                .iter()
                .map(Glyph::max_x)
                .fold(f32::NEG_INFINITY, f32::max);
            (min_x.is_finite() && max_x.is_finite()).then_some(AtomPlace {
                glyphs: atom,
                key,
                min_x,
                width: (max_x - min_x).max(0.0),
            })
        })
        .collect();
    placed.sort_by(|a, b| a.key.cmp(&b.key).then(a.glyphs.start.cmp(&b.glyphs.start)));

    let glyph_vertices = row.visuals.glyph_vertex_range.clone();
    let mut cursor = 0.0f32;
    let mut deco: Vec<Moved> = Vec::new();
    for atom in &placed {
        let delta = cursor - atom.min_x;
        if delta.abs() > 0.01 {
            for glyph in &mut row.glyphs[atom.glyphs.clone()] {
                glyph.pos.x += delta;
                shift_glyph_mesh(&mut row.visuals.mesh, glyph, egui::vec2(delta, 0.0));
            }
        }
        deco.push(Moved {
            min: atom.min_x,
            max: atom.min_x + atom.width,
            delta,
            decorated: row.glyphs[atom.glyphs.clone()].iter().any(|glyph| {
                decorated
                    .iter()
                    .any(|range| range.contains(&(glyph.cluster as usize)))
            }),
        });
        cursor += atom.width;
    }
    if base_rtl && !replacement.is_empty() {
        let extra: f32 = replacement
            .iter()
            .map(|&index| row.glyphs[index].advance_width)
            .sum();
        if extra > 0.01 {
            for item in &mut deco {
                item.delta += extra;
            }
            for (index, glyph) in row.glyphs.iter_mut().enumerate() {
                if replacement.contains(&index) {
                    continue;
                }
                glyph.pos.x += extra;
                shift_glyph_mesh(&mut row.visuals.mesh, glyph, egui::vec2(extra, 0.0));
            }
            let mut pen = 0.0f32;
            for index in replacement {
                let glyph = &mut row.glyphs[index];
                let delta = pen - glyph.pos.x;
                glyph.pos.x = pen;
                shift_glyph_mesh(&mut row.visuals.mesh, glyph, egui::vec2(delta, 0.0));
                pen += glyph.advance_width;
            }
            cursor += extra;
        }
    }
    shift_decorations(&mut row.visuals.mesh, &glyph_vertices, &deco);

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
    row.glyphs = order.into_iter().map(|index| glyphs[index]).collect();
    repack_glyph_vertices(row);
    let content_right = row.glyphs.iter().map(Glyph::max_x).fold(0.0_f32, f32::max);
    row.size.x = row.size.x.max(content_right).max(cursor);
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
    min_x: f32,
    width: f32,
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
fn split_atoms(glyphs: &[Glyph], visual_keys: &[usize], skip: &[usize]) -> Vec<Range<usize>> {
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
        let mut previous = visual_keys.get(index).copied().unwrap_or(usize::MAX);
        index += 1;
        while index < glyphs.len()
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
fn align_right(galley: &mut Galley) {
    // Align the ink, not `row.size.x`. Shaping can leave the row box a fraction
    // of a pixel wider than the last glyph, and that slack depends on the font.
    let width = galley
        .rows
        .iter()
        .map(|placed| content_right(&placed.row.glyphs))
        .fold(0.0_f32, f32::max);
    if width <= 0.0 {
        return;
    }
    for placed in &mut galley.rows {
        let row = Arc::make_mut(&mut placed.row);
        let delta = width - content_right(&row.glyphs);
        if delta > 0.01 {
            shift_all(row, delta);
            row.size.x = (row.size.x + delta).max(width);
        }
    }
}

fn content_right(glyphs: &[Glyph]) -> f32 {
    glyphs.iter().map(Glyph::max_x).fold(0.0_f32, f32::max)
}

fn shift_all(row: &mut egui::epaint::text::Row, delta: f32) {
    for glyph in &mut row.glyphs {
        glyph.pos.x += delta;
        shift_glyph_mesh(&mut row.visuals.mesh, glyph, egui::vec2(delta, 0.0));
    }
    let glyphs = row.visuals.glyph_vertex_range.clone();
    for (index, vertex) in row.visuals.mesh.vertices.iter_mut().enumerate() {
        if !glyphs.contains(&index) {
            vertex.pos.x += delta;
        }
    }
}

fn refresh_bounds(galley: &mut Galley) {
    let mut rect: Option<Rect> = None;
    let mut mesh_bounds: Option<Rect> = None;
    for placed in &mut galley.rows {
        let row = Arc::make_mut(&mut placed.row);
        row.visuals.mesh_bounds = row.visuals.mesh.calc_bounds();
        let row_rect = Rect::from_min_size(placed.pos, row.size);
        rect = Some(match rect {
            Some(rect) => rect.union(row_rect),
            None => row_rect,
        });
        let moved = row.visuals.mesh_bounds.translate(placed.pos.to_vec2());
        mesh_bounds = Some(match mesh_bounds {
            Some(bounds) => bounds.union(moved),
            None => moved,
        });
    }
    if let Some(rect) = rect {
        galley.rect = rect;
    }
    if let Some(bounds) = mesh_bounds {
        galley.mesh_bounds = bounds;
    }
}

fn shift_glyph_mesh(mesh: &mut Mesh, glyph: &Glyph, delta: Vec2) {
    if glyph.uv_rect.is_nothing() || delta == Vec2::ZERO {
        return;
    }
    let start = glyph.first_vertex as usize;
    let end = (start + 4).min(mesh.vertices.len());
    for vertex in &mut mesh.vertices[start..end] {
        vertex.pos += delta;
    }
}

/// Where an atom sat before reordering and how far it moved.
struct Moved {
    min: f32,
    max: f32,
    delta: f32,
    /// Whether its glyphs belong to a section that draws decorations.
    decorated: bool,
}

/// Moves underline, strikethrough, and background vertices with their atom.
///
/// A decoration's end vertex sits on the boundary it shares with the next
/// atom. An atom whose section draws decorations claims it before a plain one,
/// so a link's underline does not stretch under the space beside it.
fn shift_decorations(mesh: &mut Mesh, glyph_vertices: &Range<usize>, moved: &[Moved]) {
    if moved.iter().all(|atom| atom.delta.abs() <= 0.01) {
        return;
    }
    let pad = 1.5;
    for (index, vertex) in mesh.vertices.iter_mut().enumerate() {
        if glyph_vertices.contains(&index) {
            continue;
        }
        let mut best: Option<(bool, f32, f32)> = None;
        for atom in moved {
            if vertex.pos.x >= atom.min - pad && vertex.pos.x <= atom.max + pad {
                let distance = (vertex.pos.x - (atom.min + atom.max) * 0.5).abs();
                let better = best.is_none_or(|(decorated, best_distance, _)| {
                    (atom.decorated && !decorated)
                        || (atom.decorated == decorated && distance < best_distance)
                });
                if better {
                    best = Some((atom.decorated, distance, atom.delta));
                }
            }
        }
        if let Some((_, _, delta)) = best {
            vertex.pos.x += delta;
        }
    }
}

/// Pack glyph quads into logical order so selection vertex ranges stay contiguous.
fn repack_glyph_vertices(row: &mut egui::epaint::text::Row) {
    let range = row.visuals.glyph_vertex_range.clone();
    if range.start > range.end || range.end > row.visuals.mesh.vertices.len() {
        return;
    }
    let mut packed = Vec::new();
    let mut remap = vec![u32::MAX; row.visuals.mesh.vertices.len()];
    for (index, slot) in remap.iter_mut().enumerate().take(range.start) {
        *slot = index as u32;
    }
    for glyph in &mut row.glyphs {
        let source = glyph.first_vertex as usize;
        let count = if glyph.uv_rect.is_nothing() { 0 } else { 4 };
        glyph.first_vertex = (range.start + packed.len()) as u32;
        if count == 0 || source.saturating_add(count) > row.visuals.mesh.vertices.len() {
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
    let glyph_len = row
        .glyphs
        .iter()
        .map(|glyph| usize::from(!glyph.uv_rect.is_nothing()) * 4)
        .sum::<usize>();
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
                let alpha = f32::from(atlas.pixels[y as usize * atlas.size[0] + x as usize].a());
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
