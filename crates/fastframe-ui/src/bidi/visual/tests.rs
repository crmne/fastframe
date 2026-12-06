use super::*;
use crate::bidi::{layout_job, message_rtl};
use egui::epaint::text::TextFormat;
use egui::text::{CCursor, FontData, FontDefinitions, FontFamily, LayoutJob};
use egui::{Color32, FontId, Pos2, vec2};
use std::path::PathBuf;

fn assert_visual(text: &str) {
    let galley = layout_fixed(text);
    let visual = visual_chars(&galley);
    let expected = drawn_in_order(&galley, text);
    assert_eq!(visual, expected, "logical {text:?}");
    assert_eq!(
        galley.rows[0].glyphs.len(),
        text.chars().count(),
        "glyph count must match the logical buffer for {text:?}"
    );
    assert_eq!(galley.text(), text);
    let again = {
        let mut clone = galley.clone();
        reorder_rtl_runs(&mut clone);
        visual_chars(&clone)
    };
    assert_eq!(again, visual, "reorder must be idempotent for {text:?}");
}

/// The algorithm's visual order, kept to the characters the layout drew.
///
/// A font without a glyph for a character gets a zero-width, inkless
/// stand-in from the shaper, which `visual_chars` skips because it has no
/// ink to place. The character has to leave the expected order with it, or
/// a gap in the font reads as a fault in the ordering: Arial and Times New
/// Roman have no glyph for `آ`, so the whole suite failed on a machine that
/// falls back to either, and on the runners that do the same. The order of
/// everything the font can draw still has to match the algorithm.
fn drawn_in_order(galley: &Galley, text: &str) -> String {
    let mut drawn: Vec<char> = galley.rows[0]
        .glyphs
        .iter()
        .filter(|glyph| glyph.advance_width > 0.01)
        .map(|glyph| glyph.chr)
        .collect();
    let mut out = String::new();
    for character in uba_visual(text).chars() {
        if let Some(at) = drawn.iter().position(|&drawn| drawn == character) {
            drawn.remove(at);
            out.push(character);
        }
    }
    out
}

fn uba_visual(text: &str) -> String {
    let info = BidiInfo::new(text, None);
    let paragraph = &info.paragraphs[0];
    info.reorder_line(paragraph, 0..text.len()).into_owned()
}

fn visual_chars(galley: &Galley) -> String {
    let mut glyphs: Vec<&Glyph> = galley.rows[0]
        .glyphs
        .iter()
        .filter(|glyph| glyph.advance_width > 0.01)
        .collect();
    glyphs.sort_by(|a, b| a.pos.x.total_cmp(&b.pos.x));
    glyphs.into_iter().map(|glyph| glyph.chr).collect()
}

fn cursor_at(galley: &Galley, x: f32) -> usize {
    let y = galley.rows[0].rect().center().y;
    galley.cursor_from_pos(vec2(x, y)).index.0
}

/// A one-line label, laid out without wrapping as buttons, tags and rows lay
/// theirs out, reads right to left through the same hook.
#[test]
fn a_single_line_label_reads_right_to_left() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    for text in ["שלום", "مرحبا"] {
        let galley = std::cell::RefCell::new(None);
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(480.0, 160.0))),
                ..Default::default()
            },
            |ui| {
                let font = FontId::proportional(13.0);
                let label = crate::bidi::reorder(ui.painter().layout_no_wrap(
                    text.to_owned(),
                    font,
                    Color32::WHITE,
                ));
                *galley.borrow_mut() = Some(label);
            },
        );
        output.textures_delta.clear();
        let galley = galley.into_inner().expect("a label");
        assert_eq!(visual_chars(&galley), drawn_in_order(&galley, text));
    }
}

#[test]
fn confirmed_mixed_text_matches_the_bidi_algorithm() {
    for text in [
        "שלום!",
        "שלום 123",
        "שלום (עולם)",
        "Hello שלום עולם end",
        "אב גד בא",
        "הכלב הגדול קפץ",
        "OK הכלב end",
        "הכלב OK",
        "123 הכלב הגדול",
        "مرحبا بالعالم",
        "שלום https://example.com עולם",
        "שלום עולם",
        "שלום + עולם = ❤",
        "مرحبا بالعالم (123)",
    ] {
        assert_visual(text);
    }
}

/// Numbers (bidi classes EN and AN) keep their left-to-right order in every
/// context, including a message of Arabic-Indic digits alone (#184).
#[test]
fn numbers_read_left_to_right_in_any_paragraph() {
    for text in [
        "٤٥",
        "١٢:٣٠",
        "45",
        "3.14",
        "لدي ٤٥ رسالة",
        "عندي 45 رسالة",
        "الساعة ١٢:٣٠ الآن",
        "القيمة 3.14 تقريبا",
        "اتصل على +00 (00) 00000-0000 الآن",
        "יש לי 45 הודעות",
        "המחיר 3.14 ש״ח",
        "Order ٤٥ today",
        "٤٥ messages",
    ] {
        assert_visual(text);
    }
}

#[test]
fn clicking_the_visual_ends_uses_logical_offsets() {
    let text = "שלום עולם";
    let galley = layout_fixed(text);
    let right = galley.rows[0]
        .glyphs
        .iter()
        .map(Glyph::max_x)
        .fold(0.0_f32, f32::max);
    assert_eq!(
        cursor_at(&galley, right + 4.0),
        0,
        "visual right is the logical start"
    );
    assert_eq!(
        cursor_at(&galley, -4.0),
        text.chars().count(),
        "visual left is the logical end"
    );
    let at_start = egui::text::CCursor::new(0);
    let moved = galley.cursor_left_one_character(&at_start);
    assert!(
        moved.index.0 > at_start.index.0,
        "left arrow from the visual right walks into the text"
    );
}

#[test]
fn a_url_inside_hebrew_keeps_its_logical_range() {
    let text = "שלום https://example.com עולם";
    let url = "https://example.com";
    let start = text.find(url).unwrap();
    let start_chars = text[..start].chars().count();
    let end_chars = start_chars + url.chars().count();
    let galley = layout_fixed(text);
    let mut left = f32::INFINITY;
    let mut right = f32::NEG_INFINITY;
    for (index, glyph) in galley.rows[0].glyphs.iter().enumerate() {
        if index >= start_chars && index < end_chars && glyph.advance_width > 0.01 {
            left = left.min(glyph.pos.x);
            right = right.max(glyph.max_x());
        }
    }
    let hit = cursor_at(&galley, (left + right) * 0.5);
    assert!(
        (start_chars..end_chars).contains(&hit),
        "hit {hit} outside {start_chars}..{end_chars}"
    );
}

#[test]
fn rtl_lines_share_a_right_edge() {
    let galley = layout_fixed("הכלב הגדול קפץ\nקפץ");
    assert!(galley.rows.len() >= 2);
    let right = |row: usize| {
        galley.rows[row]
            .glyphs
            .iter()
            .map(Glyph::max_x)
            .fold(0.0_f32, f32::max)
    };
    assert!(
        (right(0) - right(1)).abs() < 1.0,
        "short line {} should meet the long line {}",
        right(1),
        right(0)
    );
}

#[test]
fn hebrew_niqqud_stays_with_its_letter() {
    let galley = layout_fixed("שָׁלוֹם");
    let glyphs = &galley.rows[0].glyphs;
    assert_eq!(glyphs.len(), "שָׁלוֹם".chars().count());
    for glyph in glyphs {
        if glyph.advance_width > 0.01 {
            continue;
        }
        // A mark the font merges into its letter's glyph becomes a
        // continuation at epaint's pen, which is rounded to whole pixels
        // while the letter keeps its fractional advance.
        let on_letter = glyphs.iter().any(|base| {
            base.advance_width > 0.01
                && glyph.pos.x >= base.pos.x - 1.0
                && glyph.pos.x <= base.max_x() + 1.0
        });
        assert!(on_letter, "mark {:?} sits at {}", glyph.chr, glyph.pos.x);
    }
}

#[test]
fn narrow_hebrew_ellipsis_sits_on_the_visual_left() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let galley = std::cell::RefCell::new(None);
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(200.0, 80.0))),
            ..Default::default()
        },
        |ui| {
            let mut job = LayoutJob::default();
            job.wrap.max_width = 36.0;
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.wrap.overflow_character = Some('…');
            job.append(
                "הכלב הגדול קפץ מעל החתול",
                0.0,
                TextFormat::simple(FontId::proportional(14.0), Color32::WHITE),
            );
            *galley.borrow_mut() = Some(ui.painter().layout_job(job));
        },
    );
    output.textures_delta.clear();
    let mut galley =
        Arc::try_unwrap(galley.into_inner().expect("galley")).unwrap_or_else(|arc| (*arc).clone());
    reorder_rtl_runs(&mut galley);
    let glyphs = &galley.rows[0].glyphs;
    let ellipsis = glyphs
        .iter()
        .find(|glyph| glyph.chr == '…')
        .expect("overflow ellipsis");
    let leftmost = glyphs
        .iter()
        .filter(|glyph| glyph.advance_width > 0.01)
        .map(|glyph| glyph.pos.x)
        .fold(f32::INFINITY, f32::min);
    assert!(
        (ellipsis.pos.x - leftmost).abs() < 1.0,
        "ellipsis at {} should be the left edge {leftmost}",
        ellipsis.pos.x
    );
}

/// Distributions put the same fonts in different folders (Fedora uses
/// `dejavu-sans-fonts/`, `liberation-sans/`, `gnu-free/`), so look for
/// the known file names under the usual font roots.
fn find_rtl_font() -> Option<PathBuf> {
    const NAMES: &[&str] = &[
        "DejaVuSans.ttf",
        "LiberationSans-Regular.ttf",
        "FreeSans.ttf",
        "FreeSans.otf",
    ];
    let mut roots = vec![
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("/usr/local/share/fonts"),
    ];
    if let Some(data) = std::env::var_os("XDG_DATA_DIRS") {
        roots.extend(std::env::split_paths(&data).map(|dir| dir.join("fonts")));
    }
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(&home).join(".local/share/fonts"));
        roots.push(PathBuf::from(home).join(".fonts"));
    }
    fn search(dir: &std::path::Path, depth: usize, names: &[&str]) -> Option<PathBuf> {
        let mut subdirs = Vec::new();
        for entry in std::fs::read_dir(dir).ok()?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                subdirs.push(path);
            } else if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| names.contains(&name))
            {
                return Some(path);
            }
        }
        if depth == 0 {
            return None;
        }
        subdirs.sort();
        subdirs
            .iter()
            .find_map(|subdir| search(subdir, depth - 1, names))
    }
    // Prefer the first name in the list across all roots.
    NAMES.iter().find_map(|name| {
        roots
            .iter()
            .find_map(|root| search(root, 3, std::slice::from_ref(name)))
    })
}

#[test]
fn struck_underline_mesh_moves_with_the_word() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let galley = std::cell::RefCell::new(None);
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(400.0, 120.0))),
            ..Default::default()
        },
        |ui| {
            let mut job = LayoutJob::default();
            let mut struck = TextFormat::simple(FontId::proportional(14.0), Color32::WHITE);
            struck.strikethrough = egui::Stroke::new(1.0, Color32::RED);
            struck.underline = egui::Stroke::new(1.0, Color32::GREEN);
            struck.background = Color32::from_gray(40);
            let plain = TextFormat::simple(FontId::proportional(14.0), Color32::WHITE);
            job.append("הכלב", 0.0, struck);
            job.append(" הגדול", 0.0, plain);
            *galley.borrow_mut() = Some(ui.painter().layout_job(job));
        },
    );
    output.textures_delta.clear();
    let mut galley =
        Arc::try_unwrap(galley.into_inner().expect("galley")).unwrap_or_else(|arc| (*arc).clone());
    reorder_rtl_runs(&mut galley);
    let glyph_range = galley.rows[0].visuals.glyph_vertex_range.clone();
    let deco: Vec<f32> = galley.rows[0]
        .visuals
        .mesh
        .vertices
        .iter()
        .enumerate()
        .filter(|(index, _)| !glyph_range.contains(index))
        .map(|(_, vertex)| vertex.pos.x)
        .collect();
    assert!(!deco.is_empty(), "expected underline vertices");
    let dog_right = galley.rows[0]
        .glyphs
        .iter()
        .take(4)
        .map(Glyph::max_x)
        .fold(0.0_f32, f32::max);
    let deco_mid = deco.iter().copied().sum::<f32>() / deco.len() as f32;
    assert!(
        (deco_mid - dog_right).abs() < 40.0,
        "decorations should sit on the struck word, deco {deco_mid} word {dog_right}"
    );
}

#[test]
fn arabic_lam_ligatures_keep_their_place() {
    let (galley, atlas) = bubble("إلى السطر التالي", 2000.0);
    assert_rows_follow_uba(&galley, &atlas);
}

#[test]
fn ligatures_inside_right_to_left_words_keep_their_place() {
    for text in [
        "لا بأس",
        "سلام عليكم",
        "الاسم والعلامة",
        "إلى التالي\nفي الليل",
        "שלום עולם אב גד",
    ] {
        let (galley, atlas) = bubble(text, 2000.0);
        assert_rows_follow_uba(&galley, &atlas);
    }
    let (galley, atlas) = bubble("إلى السطر التالي إلى السطر التالي", 90.0);
    assert!(galley.rows.len() > 1, "the sample wraps");
    assert_rows_follow_uba(&galley, &atlas);
}

#[test]
fn wrapped_right_to_left_paragraphs_keep_logical_row_order() {
    for text in [
        "הכלב הגדול קפץ מעל החתול והמשיך לרוץ לאורך הרחוב עד שהגיע אל הגינה השקטה",
        "هذا نص عربي طويل يختبر ترتيب الأسطر عندما تلتف الكلمات داخل فقاعة رسالة ضيقة",
    ] {
        let (galley, atlas) = bubble(text, 110.0);
        assert!(galley.rows.len() >= 3, "{text:?} should wrap narrowly");
        assert_rows_follow_uba(&galley, &atlas);

        assert_logical_row_order(&galley);
    }
}

/// Lays `text` out as a message body, wrapped at `width`.
fn bubble(text: &str, width: f32) -> (Arc<Galley>, egui::ColorImage) {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let galley = std::cell::RefCell::new(None);
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            ..Default::default()
        },
        |ui| *galley.borrow_mut() = Some(message_body(ui, text, width)),
    );
    output.textures_delta.clear();
    let atlas = ctx.fonts(|fonts| fonts.image());
    (galley.into_inner().expect("galley"), atlas)
}

/// A message body as a chat bubble lays it out: wrapped at `width`.
fn message_body(ui: &egui::Ui, text: &str, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    job.append(
        text,
        0.0,
        TextFormat::simple(FontId::proportional(14.5), Color32::WHITE),
    );
    layout_job(ui, job)
}

/// ZapFast's right-to-left demo chat: mixed text, numbers, brackets, emoji
/// and long wrapping paragraphs, one message each.
const RTL_SELF_CHAT: [&str; 4] = [
    "בדיקת RTL בלבד\nסער + מירון = ❤️\nשלום ❤️ עולם\nשלום (test 123) עולם!\nשלום 12:34, מחיר 50₪.\nHello שלום עולם world ❤️\nمرحبا بالعالم ❤️ (123)\nשלום 👨‍👩‍👧‍👦 עולם",
    "שלום!\nשלום 123\nHello שלום עולם end\nאב גד בא\nשלום (עולם)\nשלום *עולם* !\nשלום https://example.com עולם",
    "إلى السطر التالي\nالله أكبر، لا بأس 🌙\nهذا نص عربي طويل يختبر ترتيب الأسطر عندما تلتف الكلمات داخل فقاعة رسالة ضيقة إلى السطر التالي",
    "הכלב הגדול קפץ מעל החתול והמשיך לרוץ לאורך כל הרחוב עד שהגיע אל הגינה השקטה שליד הבית, ושם נשכב לנוח בצל העץ\nקבענו ב-18:30 ליד ה-Central Park, אל תשכח להביא את ה-laptop ואת המטען כי הפגישה תהיה ארוכה",
];

#[test]
fn message_bubbles_follow_the_bidi_algorithm_on_every_row() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let galleys = std::cell::RefCell::new(Vec::new());
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            ..Default::default()
        },
        |ui| {
            for text in RTL_SELF_CHAT {
                galleys.borrow_mut().push(message_body(ui, text, 400.0));
            }
        },
    );
    output.textures_delta.clear();
    let atlas = ctx.fonts(|fonts| fonts.image());
    for galley in galleys.into_inner() {
        assert!(galley.rows.len() > 1, "each sample is a multi-line message");
        assert_rows_follow_uba(&galley, &atlas);
        assert_right_aligned(&galley);
    }
}

#[test]
fn a_link_underline_stays_under_the_link() {
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let galley = std::cell::RefCell::new(None);
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(480.0, 160.0))),
            ..Default::default()
        },
        |ui| {
            let plain = TextFormat::simple(FontId::proportional(14.0), Color32::WHITE);
            let mut link = plain.clone();
            link.underline = egui::Stroke::new(1.0, Color32::LIGHT_BLUE);
            let mut job = LayoutJob::default();
            job.append("שלום ", 0.0, plain.clone());
            job.append("https://example.com", 0.0, link);
            job.append(" עולם", 0.0, plain);
            *galley.borrow_mut() = Some(ui.painter().layout_job(job));
        },
    );
    output.textures_delta.clear();
    let mut galley =
        Arc::try_unwrap(galley.into_inner().expect("galley")).unwrap_or_else(|arc| (*arc).clone());
    reorder_rtl_runs(&mut galley);
    let row = &galley.rows[0].row;
    let url = "שלום ".chars().count().."שלום https://example.com".chars().count();
    let left = row.glyphs[url.clone()]
        .iter()
        .map(|glyph| glyph.pos.x)
        .fold(f32::INFINITY, f32::min);
    let right = row.glyphs[url]
        .iter()
        .map(Glyph::max_x)
        .fold(f32::NEG_INFINITY, f32::max);
    let glyph_range = row.visuals.glyph_vertex_range.clone();
    let underline: Vec<f32> = row
        .visuals
        .mesh
        .vertices
        .iter()
        .enumerate()
        .filter(|(index, _)| !glyph_range.contains(index))
        .map(|(_, vertex)| vertex.pos.x)
        .collect();
    assert!(!underline.is_empty(), "expected underline vertices");
    // Feathering puts stroke vertices up to a pixel past the glyphs; the
    // neighbouring space is about four.
    for x in underline {
        assert!(
            (left - 1.5..=right + 1.5).contains(&x),
            "underline vertex at {x} outside the link {left}..{right}"
        );
    }
}

#[test]
fn brackets_face_their_paragraph_direction() {
    for text in [
        "שלום (עולם)\n(Hello) [x] עולם",
        "Hello (שלום) end\nמחיר [50] ₪",
        "مرحبا (123)\n{שלום}",
    ] {
        let (galley, atlas) = layout_with_atlas(text);
        assert_rows_follow_uba(&galley, &atlas);
    }
}

/// A face that draws both the letters and the spaces has a whole sentence
/// shaped as one right-to-left run, as with a system font such as
/// Liberation Sans or Arial. Inter has no Hebrew, so behind it every word
/// is a run of its own and a sentence wraps between runs.
#[test]
fn a_sentence_in_one_face_wraps_in_logical_order() {
    for text in [
        "הכלב הגדול קפץ מעל החתול והמשיך לרוץ לאורך הרחוב עד שהגיע אל הגינה השקטה",
        "Hello הכלב הגדול קפץ מעל החתול והמשיך לרוץ world and more english here",
        "שלום this is English בתוך משפט עברי ארוך שממשיך עוד ועוד",
        "המחיר 1,250.50 ש״ח (כולל מע״מ) ואפשר לשלם עד 31/12/2026 בטלפון 03-1234567",
    ] {
        for width in [90.0, 150.0, 230.0] {
            let (galley, atlas) = wrapped_in_one_face(text, width);
            assert!(galley.rows.len() >= 2, "{text:?} should wrap at {width}");
            assert_rows_follow_uba(&galley, &atlas);
            assert_logical_row_order(&galley);
        }
    }
}

/// Lays `text` out with a face that has Hebrew ahead of Inter.
fn wrapped_in_one_face(text: &str, width: f32) -> (Galley, egui::ColorImage) {
    wrapped(text, width, true)
}

/// Lays `text` out within `width`, behind Inter or in one face with Hebrew.
fn wrapped(text: &str, width: f32, one_face: bool) -> (Galley, egui::ColorImage) {
    let wrap = egui::text::TextWrapping {
        max_width: width,
        ..Default::default()
    };
    laid_out(text, wrap, one_face)
}

/// Lays `text` out with `wrap`, reorders it, and returns it with the font
/// atlas, behind Inter or in one face with Hebrew.
fn laid_out(
    text: &str,
    wrap: egui::text::TextWrapping,
    one_face: bool,
) -> (Galley, egui::ColorImage) {
    let ctx = egui::Context::default();
    install_fonts_with(&ctx, one_face);
    let galley = std::cell::RefCell::new(None);
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(480.0, 160.0))),
            ..Default::default()
        },
        |ui| {
            let mut job = LayoutJob {
                wrap,
                ..Default::default()
            };
            job.append(
                text,
                0.0,
                TextFormat::simple(FontId::proportional(14.0), Color32::WHITE),
            );
            *galley.borrow_mut() = Some(layout_job(ui, job));
        },
    );
    output.textures_delta.clear();
    let galley = galley.into_inner().expect("galley");
    let galley = Arc::try_unwrap(galley).unwrap_or_else(|arc| (*arc).clone());
    (galley, ctx.fonts(|fonts| fonts.image()))
}

/// A text cut short loses its end. The ellipsis used to replace the first
/// letters of the last word left on the row, or of the whole row when one
/// face had shaped it as a single run.
#[test]
fn an_elided_text_keeps_its_start() {
    let text = "הכלב הגדול קפץ מעל החתול והמשיך לרוץ לאורך הרחוב עד שהגיע אל הגינה";
    for one_face in [false, true] {
        for (width, max_rows, break_anywhere) in [
            (100.0, 2, false),
            (133.0, 3, false),
            (150.0, 1, false),
            (70.0, 1, true),
            (97.0, 2, true),
        ] {
            let wrap = egui::text::TextWrapping {
                max_width: width,
                max_rows,
                break_anywhere,
                overflow_character: Some('…'),
            };
            let (galley, _) = laid_out(text, wrap, one_face);
            assert!(
                galley.elided,
                "{text:?} does not fit {max_rows} rows of {width}"
            );
            assert_logical_row_order(&galley);
            let mut kept: Vec<usize> = galley
                .rows
                .iter()
                .flat_map(|placed| &placed.row.glyphs)
                .filter(|glyph| !is_overflow_replacement(glyph, text, Some('…')))
                .map(|glyph| glyph.cluster as usize)
                .collect();
            kept.sort_unstable();
            kept.dedup();
            let start: Vec<usize> = text
                .char_indices()
                .map(|(byte, _)| byte)
                .take(kept.len())
                .collect();
            assert_eq!(
                kept, start,
                "one_face={one_face} width={width} rows={max_rows}: not the start of {text:?}"
            );
        }
    }
}

/// Where the caret before the character at `index` is drawn.
fn caret_x(galley: &Galley, index: usize) -> f32 {
    galley.pos_from_cursor(CCursor::new(index)).center().x
}

/// Left and right edge of the glyph that draws the character at `index`
/// of a one-row galley.
fn edges(galley: &Galley, index: usize) -> (f32, f32) {
    let glyph = &galley.rows[0].glyphs[index];
    (glyph.pos.x, glyph.max_x())
}

/// English or a number typed after Hebrew sits to the left of it. The
/// caret belongs at the right of its last character, where the next one
/// will land, and not at the right end of the row, where the line starts.
#[test]
fn the_caret_stays_beside_what_was_just_typed() {
    for one_face in [false, true] {
        for text in ["שלום abc", "המחיר 50", "שלום עולם abc 123", "abc שלום def"]
        {
            let (galley, _) = wrapped(text, f32::INFINITY, one_face);
            let last = text.chars().count() - 1;
            let (caret, right) = (caret_x(&galley, last + 1), edges(&galley, last).1);
            assert!(
                (caret - right).abs() < 0.5,
                "caret at {caret} after {text:?}, whose last character ends at {right}"
            );
        }
        for text in ["שלום", "hello שלום", "שלום abc עולם", "abc 123 עולם"] {
            let (galley, _) = wrapped(text, f32::INFINITY, one_face);
            let last = text.chars().count() - 1;
            let (caret, left) = (caret_x(&galley, last + 1), edges(&galley, last).0);
            assert!(
                (caret - left).abs() < 0.5,
                "caret at {caret} after {text:?}, whose last character ends at {left}"
            );
        }
        // In the middle of a line too: after the `c`, before the space.
        let (galley, _) = wrapped("שלום abc עולם", f32::INFINITY, one_face);
        let (caret, right) = (caret_x(&galley, 8), edges(&galley, 7).1);
        assert!(
            (caret - right).abs() < 0.5,
            "caret at {caret}, c ends at {right}"
        );
        // And an empty line starts where its glyphs will.
        assert!((caret_x(&galley, 0) - edges(&galley, 0).1).abs() < 0.5);
    }
}

/// Niqqud and the second half of an emoji are not places for a caret: a
/// letter typed there would take the mark, or split the emoji.
#[test]
fn the_caret_does_not_stop_inside_a_cluster() {
    for one_face in [false, true] {
        let text = "שָׁלוֹם 👍🏽 עולם";
        let (galley, _) = wrapped(text, f32::INFINITY, one_face);
        let starts: Vec<usize> = {
            use unicode_segmentation::UnicodeSegmentation as _;
            let mut at = 0;
            let mut starts = vec![0];
            for grapheme in text.graphemes(true) {
                at += grapheme.chars().count();
                starts.push(at);
            }
            starts
        };
        let mut cursor = galley.cursor_from_pos(vec2(10_000.0, 2.0));
        assert_eq!(cursor.index.0, 0, "the line starts at its right end");
        let mut visited = vec![cursor.index.0];
        loop {
            let next = galley.cursor_left_one_character(&cursor);
            if next == cursor {
                break;
            }
            cursor = next;
            visited.push(cursor.index.0);
        }
        assert_eq!(visited, starts, "{text:?} one_face={one_face}");
        let width = galley.rows[0].size.x;
        for step in 0..=200 {
            let x = width * step as f32 / 200.0;
            let hit = galley.cursor_from_pos(vec2(x, 2.0)).index.0;
            assert!(
                starts.contains(&hit),
                "a click at {x} lands inside a cluster: {hit}"
            );
        }
    }
}

/// Left moves the caret left and Right moves it right, and neither wraps
/// round at the end of a row. The arrow that points the way a line is
/// read walks the whole text, onto each next row, and the other one walks
/// it back.
#[test]
fn arrow_keys_move_the_caret_the_way_they_point() {
    for one_face in [false, true] {
        for (text, width) in [
            ("שלום עולם", f32::INFINITY),
            ("שלום abc עולם", f32::INFINITY),
            ("hello שלום world", f32::INFINITY),
            ("המחיר 1,250 ש״ח", f32::INFINITY),
            ("שלום\n\nabc\nעולם\n123", f32::INFINITY),
            ("hello\n\nשלום\nworld", f32::INFINITY),
            (
                "הכלב הגדול קפץ מעל החתול והמשיך לרוץ לאורך הרחוב עד שהגיע אל הגינה",
                120.0,
            ),
            (
                "שלום this is English בתוך משפט עברי ארוך שממשיך עוד ועוד and more",
                120.0,
            ),
            (
                "Hello הכלב הגדול קפץ מעל החתול והמשיך לרוץ world and more english",
                120.0,
            ),
        ] {
            let (galley, _) = wrapped(text, width, one_face);
            // Whether each row's paragraph is read right to left. A line
            // with no letters goes the way of the message.
            let mut paragraphs = text.split('\n');
            let mut paragraph = paragraphs.next().unwrap_or_default();
            let rtl: Vec<bool> = galley
                .rows
                .iter()
                .map(|row| {
                    let rtl = match unicode_bidi::get_base_direction(paragraph) {
                        unicode_bidi::Direction::Ltr => false,
                        unicode_bidi::Direction::Rtl => true,
                        unicode_bidi::Direction::Mixed => message_rtl(text),
                    };
                    if row.ends_with_newline {
                        paragraph = paragraphs.next().unwrap_or_default();
                    }
                    rtl
                })
                .collect();
            let place = |cursor: &CCursor| {
                let row = galley.layout_from_cursor(*cursor).row;
                (row, galley.pos_from_cursor(*cursor).center().x)
            };
            let step = |cursor: &CCursor, left: bool| {
                if left {
                    galley.cursor_left_one_character(cursor)
                } else {
                    galley.cursor_right_one_character(cursor)
                }
            };
            for onward in [true, false] {
                let mut cursor = if onward { galley.begin() } else { galley.end() };
                let mut visited = vec![cursor.index.0];
                loop {
                    let from = place(&cursor);
                    let left = rtl[from.0] == onward;
                    let next = step(&cursor, left);
                    if next == cursor {
                        break;
                    }
                    let to = place(&next);
                    let followed = if to.0 == from.0 {
                        if left { to.1 < from.1 } else { to.1 > from.1 }
                    } else if onward {
                        to.0 == from.0 + 1
                    } else {
                        to.0 + 1 == from.0
                    };
                    assert!(
                        followed,
                        "{text:?} one_face={one_face}: {from:?} to {to:?} with left={left}"
                    );
                    cursor = next;
                    visited.push(cursor.index.0);
                    assert!(visited.len() < 1000, "the caret never arrives in {text:?}");
                }
                let last = if onward { galley.rows.len() - 1 } else { 0 };
                assert_eq!(
                    place(&cursor).0,
                    last,
                    "{text:?} one_face={one_face} onward={onward}: stopped at {cursor:?}"
                );
                if galley
                    .rows
                    .iter()
                    .all(|row| row.glyphs.iter().all(|glyph| glyph.rtl))
                {
                    let count = text.chars().count();
                    let mut all: Vec<usize> = (0..=count).collect();
                    if !onward {
                        all.reverse();
                    }
                    assert_eq!(visited, all, "every place in {text:?} is a stop");
                }
            }
        }
    }
}

/// The highlight covers the selected glyphs and no others, wherever the
/// bidi algorithm put them on their rows.
#[test]
fn a_selection_is_highlighted_under_its_own_glyphs() {
    use egui::text_selection::{CCursorRange, visuals::paint_text_selection};
    for one_face in [false, true] {
        for (text, width, range) in [
            ("שלום abc עולם", f32::INFINITY, 2..7),
            ("שלום abc עולם", f32::INFINITY, 6..11),
            ("hello שלום world", f32::INFINITY, 3..9),
            (
                "הכלב הגדול קפץ מעל החתול והמשיך לרוץ לאורך הרחוב עד שהגיע אל הגינה",
                120.0,
                7..40,
            ),
            (
                "שלום this is English בתוך משפט עברי ארוך שממשיך עוד ועוד and more",
                120.0,
                3..45,
            ),
        ] {
            let (galley, _) = wrapped(text, width, one_face);
            let mut galley = Arc::new(galley);
            let mut painted = Vec::new();
            paint_text_selection(
                &mut galley,
                &egui::Visuals::dark(),
                &CCursorRange::two(CCursor::new(range.start), CCursor::new(range.end)),
                Some(&mut painted),
            );
            let mut index = 0;
            for (row_index, placed) in galley.rows.iter().enumerate() {
                let spans: Vec<(f32, f32)> = painted
                    .iter()
                    .filter(|rect| rect.row == row_index)
                    .map(|rect| {
                        let xs = rect
                            .vertex_indices
                            .map(|vertex| placed.row.visuals.mesh.vertices[vertex as usize].pos.x);
                        (
                            xs.iter().copied().fold(f32::INFINITY, f32::min),
                            xs.iter().copied().fold(f32::NEG_INFINITY, f32::max),
                        )
                    })
                    .collect();
                for glyph in &placed.row.glyphs {
                    if glyph.advance_width > 0.01 {
                        let middle = glyph.pos.x + glyph.advance_width / 2.0;
                        let lit = spans
                            .iter()
                            .any(|(left, right)| (left..=right).contains(&&middle));
                        assert_eq!(
                            lit,
                            range.contains(&index),
                            "{:?} at {index} in row {row_index} of {text:?}, one_face={one_face}",
                            glyph.chr
                        );
                    }
                    index += 1;
                }
                index += usize::from(placed.ends_with_newline);
            }
        }
    }
}

/// Every row starts after the one above it ends, from the start of the text.
fn assert_logical_row_order(galley: &Galley) {
    let text = galley.text();
    let spans: Vec<(u32, u32)> = galley
        .rows
        .iter()
        .filter(|placed| !placed.row.glyphs.is_empty())
        .map(|placed| {
            let clusters = placed.row.glyphs.iter().map(|glyph| glyph.cluster);
            (
                clusters.clone().min().expect("row starts"),
                clusters.max().expect("row ends"),
            )
        })
        .collect();
    assert_eq!(
        spans[0].0, 0,
        "the first visual row must contain the logical start of {text:?}: {spans:?}"
    );
    for rows in spans.windows(2) {
        assert!(
            rows[0].1 < rows[1].0,
            "wrapped rows must stay in logical order for {text:?}: {spans:?}"
        );
    }
}

fn layout_fixed(text: &str) -> Galley {
    layout_with_atlas(text).0
}

fn layout_with_atlas(text: &str) -> (Galley, egui::ColorImage) {
    let ctx = egui::Context::default();
    let mut galley = layout_raw(&ctx, text);
    reorder_rtl_runs(&mut galley);
    (galley, ctx.fonts(|fonts| fonts.image()))
}

fn layout_raw(ctx: &egui::Context, text: &str) -> Galley {
    install_fonts(ctx);
    let galley = std::cell::RefCell::new(None);
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(480.0, 160.0))),
            ..Default::default()
        },
        |ui| {
            let mut job = LayoutJob::default();
            job.append(
                text,
                0.0,
                TextFormat::simple(FontId::proportional(14.0), Color32::WHITE),
            );
            *galley.borrow_mut() = Some(ui.painter().layout_job(job));
        },
    );
    output.textures_delta.clear();
    let galley = galley.into_inner().expect("galley");
    Arc::try_unwrap(galley).unwrap_or_else(|arc| (*arc).clone())
}

/// Inter with a face that has Hebrew and Arabic behind it, as in the apps.
fn install_fonts(ctx: &egui::Context) {
    install_fonts_with(ctx, false);
}

/// The same two faces. With `primary_rtl` the one with Hebrew comes first,
/// as a system font that draws Hebrew itself does.
fn install_fonts_with(ctx: &egui::Context, primary_rtl: bool) {
    // DejaVu, Liberation, and Arial stay ahead of the extra fallbacks so the
    // font that already satisfies these tests is unchanged when it is installed.
    // `FASTFRAME_TEST_RTL_FONT` overrides the search.
    const CANDIDATES: &[&str] = &[
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansHebrew-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
        "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
        "/usr/share/fonts/gnu-free/FreeSans.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/Library/Fonts/Arial Unicode.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\tahoma.ttf",
    ];
    let path = std::env::var_os("FASTFRAME_TEST_RTL_FONT")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_file())
        .or_else(|| {
            CANDIDATES
                .iter()
                .map(std::path::PathBuf::from)
                .find(|path| path.is_file())
        })
        .or_else(find_rtl_font)
        .expect(
            "set FASTFRAME_TEST_RTL_FONT or install a Hebrew/Arabic-capable sans \
             (DejaVu, Liberation, FreeSans, Arial) for RTL layout tests",
        );
    let path = path.to_str().expect("utf-8 font path");
    let mut fonts = FontDefinitions::default();
    let inter = fastframe_fonts::INTER;
    fonts
        .font_data
        .insert("inter".into(), Arc::new(FontData::from_static(inter)));
    let face = std::fs::read(path).unwrap_or_else(|error| panic!("read {path}: {error}"));
    fonts
        .font_data
        .insert("rtl-fallback".into(), Arc::new(FontData::from_owned(face)));
    if (path.contains("DejaVu") || path.contains("Liberation"))
        && let Ok(arabic) =
            std::fs::read("/usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf")
    {
        fonts
            .font_data
            .insert("arabic".into(), Arc::new(FontData::from_owned(arabic)));
        fonts.families.insert(
            FontFamily::Proportional,
            if primary_rtl {
                vec!["rtl-fallback".into(), "inter".into(), "arabic".into()]
            } else {
                vec!["inter".into(), "rtl-fallback".into(), "arabic".into()]
            },
        );
        ctx.set_fonts(fonts);
        return;
    }
    fonts.families.insert(
        FontFamily::Proportional,
        if primary_rtl {
            vec!["rtl-fallback".into(), "inter".into()]
        } else {
            vec!["inter".into(), "rtl-fallback".into()]
        },
    );
    fonts
        .families
        .insert(FontFamily::Monospace, vec!["inter".into()]);
    ctx.set_fonts(fonts);
}

/// A component to try, by name.
type Component<'a> = (&'a str, &'a dyn Fn(&mut egui::Ui));

/// The galleys of the text `add` painted, after a frame to settle sizes.
fn painted_galleys(add: &dyn Fn(&mut egui::Ui)) -> Vec<Arc<Galley>> {
    fn collect(shape: &egui::Shape, into: &mut Vec<Arc<Galley>>) {
        match shape {
            egui::Shape::Text(text) => into.push(text.galley.clone()),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect(shape, into);
                }
            }
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    let mut galleys = Vec::new();
    for _ in 0..2 {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(480.0, 320.0))),
                ..Default::default()
            },
            |ui| add(ui),
        );
        output.textures_delta.clear();
        galleys.clear();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut galleys);
        }
    }
    galleys
}

/// Each kind of component reads mixed text in the bidi algorithm's order:
/// those that lay their text out themselves (Label, Button, Tag, Separator)
/// and those that hand it to an `egui::Label` (a settings row, a table
/// cell's label, a group box's title and footer).
#[test]
fn components_draw_their_labels_in_reading_order() {
    const TEXT: &str = "Hello שלום עולם";
    let components: [Component<'_>; 7] = [
        ("Label", &|ui| {
            ui.add(crate::Label::new(TEXT));
        }),
        ("Button", &|ui| {
            ui.add(crate::Button::new(TEXT));
        }),
        ("Tag", &|ui| {
            ui.add(crate::Tag::new(TEXT));
        }),
        ("Separator", &|ui| {
            ui.add(crate::Separator::horizontal().label(TEXT));
        }),
        ("SettingItem", &|ui| {
            crate::SettingItem::new(TEXT).show(ui, |_| {});
        }),
        ("TableCell", &|ui| {
            // Wide enough that the label is not cut short.
            let columns = [crate::Column::new("name", "Name").width(400.0)];
            let mut state = crate::TableState::default();
            crate::Table::new(&mut state, &columns).show_cells(ui, 1, |ui, cell| {
                cell.label(ui, TEXT);
            });
        }),
        ("GroupBox", &|ui| {
            crate::GroupBox::new()
                .title(TEXT)
                .footer(TEXT)
                .show(ui, |ui| ui.add_space(8.0));
        }),
    ];
    for (name, add) in components {
        let galleys = painted_galleys(add);
        let drawn: Vec<&Arc<Galley>> = galleys
            .iter()
            .filter(|galley| galley.text() == TEXT)
            .collect();
        assert!(!drawn.is_empty(), "{name} paints {TEXT:?}");
        for galley in drawn {
            assert_eq!(
                visual_chars(galley),
                drawn_in_order(galley, TEXT),
                "{name} draws {TEXT:?} out of order"
            );
        }
    }
}

/// A right-aligned label keeps every row inside its own box: egui placed
/// the rows, and reordering must not move them a second time.
#[test]
fn a_right_aligned_label_stays_where_egui_aligned_it() {
    let text = "הכלב הגדול קפץ מעל החתול והמשיך לרוץ\nקפץ";
    for halign in [egui::Align::RIGHT, egui::Align::Center] {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let galley = std::cell::RefCell::new(None);
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(480.0, 160.0))),
                ..Default::default()
            },
            |ui| {
                let mut job = LayoutJob::simple(
                    text.to_owned(),
                    FontId::proportional(14.0),
                    Color32::WHITE,
                    400.0,
                );
                job.halign = halign;
                let laid = ui.painter().layout_job(job);
                let before: Vec<(f32, f32)> = laid
                    .rows
                    .iter()
                    .map(|placed| (placed.pos.x, placed.row.size.x))
                    .collect();
                let reordered = layout_job(ui, (*laid.job).clone());
                *galley.borrow_mut() = Some((before, reordered));
            },
        );
        output.textures_delta.clear();
        let (before, galley) = galley.into_inner().expect("galley");
        for ((left, width), placed) in before.iter().zip(&galley.rows) {
            let ink_left = placed.pos.x
                + placed
                    .row
                    .glyphs
                    .iter()
                    .map(|glyph| glyph.pos.x)
                    .fold(f32::INFINITY, f32::min);
            let ink_right = placed.pos.x + content_right(&placed.row.glyphs);
            assert!(
                // Reordered runs land on whole pixels, up to half a point
                // from their exact place.
                ink_left >= left - 1.5 && ink_right <= left + width + 1.5,
                "{halign:?}: ink {ink_left}..{ink_right} outside {left}..{}",
                left + width
            );
        }
    }
}

/// Lays `job` out as egui does, before reordering, with the font atlas.
fn laid_out_job(job: &LayoutJob) -> (Galley, egui::ColorImage) {
    laid_out_job_at(job, 1.0)
}

/// [`laid_out_job`] at `pixels_per_point`.
fn laid_out_job_at(job: &LayoutJob, pixels_per_point: f32) -> (Galley, egui::ColorImage) {
    let ctx = egui::Context::default();
    ctx.set_zoom_factor(pixels_per_point);
    install_fonts(&ctx);
    let galley = std::cell::RefCell::new(None);
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 400.0))),
            ..Default::default()
        },
        |ui| *galley.borrow_mut() = Some(ui.painter().layout_job(job.clone())),
    );
    output.textures_delta.clear();
    let galley = galley.into_inner().expect("galley");
    let galley = Arc::try_unwrap(galley).unwrap_or_else(|arc| (*arc).clone());
    (galley, ctx.fonts(|fonts| fonts.image()))
}

/// `job` laid out and reordered, with the font atlas.
fn reordered_job(job: &LayoutJob) -> (Galley, egui::ColorImage) {
    let (mut galley, atlas) = laid_out_job(job);
    reorder_rtl_runs(&mut galley);
    (galley, atlas)
}

/// A job of `parts`, each its own section, unwrapped.
fn job_of(parts: &[(&str, &TextFormat)]) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (text, format) in parts {
        job.append(text, 0.0, (*format).clone());
    }
    job
}

fn plain() -> TextFormat {
    TextFormat::simple(FontId::proportional(14.0), Color32::WHITE)
}

/// Left and right of the ink of `section`'s glyphs in `row`.
fn section_span(job: &LayoutJob, row: &egui::epaint::text::Row, section: u32) -> (f32, f32) {
    row.glyphs
        .iter()
        .filter(|glyph| section_of(job, glyph) == section && glyph.advance_width > 0.01)
        .fold(
            (f32::INFINITY, f32::NEG_INFINITY),
            |(left, right), glyph| (left.min(glyph.pos.x), right.max(glyph.max_x())),
        )
}

/// The decoration vertices painted in `color`.
fn painted_in(row: &egui::epaint::text::Row, color: Color32) -> Vec<Pos2> {
    let glyphs = row.visuals.glyph_vertex_range.clone();
    row.visuals
        .mesh
        .vertices
        .iter()
        .enumerate()
        .filter(|(index, vertex)| !glyphs.contains(index) && vertex.color == color)
        .map(|(_, vertex)| vertex.pos)
        .collect()
}

/// Left and right of the decoration vertices painted in `color`.
fn painted_span(row: &egui::epaint::text::Row, color: Color32) -> (f32, f32) {
    let span = painted_in(row, color)
        .into_iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(left, right), pos| {
            (left.min(pos.x), right.max(pos.x))
        });
    assert!(span.0.is_finite(), "nothing painted in {color:?}");
    span
}

/// Inline code: a background with margins that take layout space, rounded
/// corners, and a stroke. Reordering used to pack the runs edge to edge, so
/// the margins were lost and the background covered the words beside it,
/// and it moved only the vertices within 1.5 points of a glyph, so the
/// margins and rounding stayed behind.
#[test]
fn an_inline_code_background_keeps_its_margins() {
    let fill = Color32::from_rgb(40, 40, 60);
    let edge = Color32::from_rgb(200, 30, 30);
    let mut code = plain();
    code.background = fill;
    code.background_margin = egui::Margin::symmetric(6, 0);
    code.background_corner_radius = egui::CornerRadius::same(3);
    code.background_stroke = egui::Stroke::new(1.0, edge);
    let plain = plain();
    for parts in [
        [("שלום ", &plain), ("x = 1", &code), (" עולם", &plain)],
        [("שלום ", &plain), ("הכלב הגדול", &code), (" עולם", &plain)],
        [
            ("Hello ", &plain),
            ("הכלב הגדול", &code),
            (" world", &plain),
        ],
        [("שלום ", &plain), ("abc", &code), (" def", &plain)],
    ] {
        let (galley, atlas) = reordered_job(&job_of(&parts));
        assert_rows_follow_uba(&galley, &atlas);
        let row = &galley.rows[0].row;
        let (left, right) = section_span(&galley.job, row, 1);
        let margin = 6.0;
        for glyph in row
            .glyphs
            .iter()
            .filter(|glyph| section_of(&galley.job, glyph) != 1)
        {
            if glyph.advance_width <= 0.01 {
                continue;
            }
            // epaint starts each glyph on a whole pixel, so a margin measured
            // from the fractional end of the glyph before can be up to a
            // point short, in egui's own layout too; reordering puts each run
            // on a whole pixel too, up to half a point from its exact place.
            assert!(
                glyph.max_x() <= left - margin + 1.5 || glyph.pos.x >= right + margin - 1.5,
                "{:?} at {}..{} sits in the margin of the code at {left}..{right} in {parts:?}",
                glyph.chr,
                glyph.pos.x,
                glyph.max_x()
            );
        }
        // `expand_bg` adds a point on each side, and pixel rounding and
        // feathering up to another.
        let (outer_left, outer_right) = (left - margin - 1.0, right + margin + 1.0);
        for color in [fill, edge] {
            let (painted_left, painted_right) = painted_span(row, color);
            assert!(
                (painted_left - outer_left).abs() <= 1.5
                    && (painted_right - outer_right).abs() <= 1.5,
                "{color:?} painted {painted_left}..{painted_right}, not around the code at \
                 {outer_left}..{outer_right} in {parts:?}"
            );
        }
    }
}

/// An underline and a strikethrough over several words: each line spanned
/// the section in egui's order, so its two ends moved apart with the words
/// they belonged to.
#[test]
fn underline_and_strikethrough_span_their_words() {
    let under = Color32::from_rgb(30, 200, 30);
    let strike = Color32::from_rgb(200, 30, 200);
    let mut marked = plain();
    marked.underline = egui::Stroke::new(1.0, under);
    marked.strikethrough = egui::Stroke::new(1.0, strike);
    let plain = plain();
    for parts in [
        [
            ("שלום ", &plain),
            ("הכלב הגדול", &marked),
            (" עולם", &plain),
        ],
        [
            ("Hello ", &plain),
            ("הכלב הגדול", &marked),
            (" world", &plain),
        ],
        [("שלום ", &plain), ("big dog", &marked), (" עולם", &plain)],
        [("שלום ", &plain), ("123 456", &marked), (" עולם", &plain)],
    ] {
        let (galley, atlas) = reordered_job(&job_of(&parts));
        assert_rows_follow_uba(&galley, &atlas);
        let row = &galley.rows[0].row;
        let (left, right) = section_span(&galley.job, row, 1);
        for color in [under, strike] {
            let (painted_left, painted_right) = painted_span(row, color);
            assert!(
                (painted_left - left).abs() <= 1.5 && (painted_right - right).abs() <= 1.5,
                "{color:?} painted {painted_left}..{painted_right}, not under the words at \
                 {left}..{right} in {parts:?}"
            );
        }
        let mean_y = |color| {
            let painted = painted_in(row, color);
            painted.iter().map(|pos| pos.y).sum::<f32>() / painted.len() as f32
        };
        assert!(
            mean_y(strike) < mean_y(under),
            "the strikethrough must cross the words above the underline in {parts:?}"
        );
    }
}

/// egui indents the rows a paragraph wraps onto by `wrap_indent`, in the
/// row's position. A right-to-left paragraph, aligned right, is indented
/// from the right instead, and every row still ends inside the wrap width.
#[test]
fn wrapped_rows_keep_their_indent() {
    let text = "הכלב הגדול קפץ מעל החתול והמשיך לרוץ לאורך הרחוב עד שהגיע אל הגינה השקטה";
    let indent = 24.0;
    let width = 160.0;
    let mut job = job_of(&[(text, &plain())]);
    job.wrap.max_width = width;
    job.sections[0].wrap_indent = indent;
    let (galley, atlas) = reordered_job(&job);
    assert!(galley.rows.len() >= 3, "the sample wraps");
    assert_rows_follow_uba(&galley, &atlas);
    let right_of =
        |placed: &egui::epaint::text::PlacedRow| placed.pos.x + content_right(&placed.row.glyphs);
    let edge = right_of(&galley.rows[0]);
    for (index, placed) in galley.rows.iter().enumerate() {
        let right = right_of(placed);
        assert!(
            right <= width + 0.5,
            "row {index} ends at {right}, past {width}"
        );
        let left = placed.pos.x
            + placed
                .row
                .glyphs
                .iter()
                .map(|glyph| glyph.pos.x)
                .fold(f32::INFINITY, f32::min);
        assert!(left >= -0.5, "row {index} starts at {left}");
        if index > 0 {
            assert!(
                (right - (edge - indent)).abs() < 1.0,
                "row {index} ends at {right}, not {indent} inside the first row's {edge}"
            );
        }
    }

    // In a left-to-right message, egui's indent stays on the left, and each
    // row's runs still start at the row's own left edge.
    let mut job = job_of(&[(&format!("Hi\n{text}"), &plain())]);
    job.wrap.max_width = width;
    job.sections[0].wrap_indent = indent;
    let (raw, _) = laid_out_job(&job);
    let (galley, atlas) = reordered_job(&job);
    assert_rows_follow_uba(&galley, &atlas);
    let start = |placed: &egui::epaint::text::PlacedRow| {
        placed
            .row
            .glyphs
            .iter()
            .map(|glyph| glyph.pos.x)
            .fold(f32::INFINITY, f32::min)
    };
    for (index, (before, after)) in raw.rows.iter().zip(&galley.rows).enumerate() {
        assert_eq!(before.pos, after.pos, "row {index} moved");
        assert!(
            (start(before) - start(after)).abs() < 0.01,
            "row {index} starts at {}, not where egui started it, {}",
            start(after),
            start(before)
        );
    }
}

/// A left-to-right row with decorations, in a galley with right-to-left
/// text elsewhere, stays exactly as egui painted it.
#[test]
fn left_to_right_rows_are_untouched() {
    let mut code = plain();
    code.background = Color32::from_gray(50);
    code.background_margin = egui::Margin::symmetric(6, 0);
    code.background_corner_radius = egui::CornerRadius::same(3);
    code.underline = egui::Stroke::new(1.0, Color32::GREEN);
    let plain = plain();
    let job = job_of(&[
        ("Hello ", &plain),
        ("code", &code),
        (" world\n", &plain),
        ("שלום עולם", &plain),
    ]);
    let (raw, _) = laid_out_job(&job);
    let (galley, _) = reordered_job(&job);
    let (before, after) = (&raw.rows[0], &galley.rows[0]);
    assert_eq!(before.pos, after.pos);
    assert_eq!(
        before.row.visuals.mesh.vertices,
        after.row.visuals.mesh.vertices
    );
    assert_eq!(
        before.row.visuals.mesh.indices,
        after.row.visuals.mesh.indices
    );
    for (a, b) in before.row.glyphs.iter().zip(&after.row.glyphs) {
        assert_eq!(a.pos, b.pos);
    }
}

/// epaint paints the extra glyphs a cluster was shaped into right after its
/// one glyph, so a glyph's quads run up to the next glyph's first vertex.
/// Reordering moved and repacked four vertices per glyph, which left the
/// extra quads behind. The test fonts shape no character into more glyphs,
/// so this adds an extra quad to a laid-out row the way epaint paints one.
#[test]
fn extra_glyph_quads_move_with_their_glyph() {
    let text = "שלום abc עולם";
    let (mut galley, _) = laid_out_job(&job_of(&[(text, &plain())]));
    let owner = text.chars().position(|chr| chr == 'b').expect("b");
    let marker = Color32::from_rgb(1, 2, 3);
    let offset_before;
    {
        let row = Arc::make_mut(&mut galley.rows[0].row);
        let first = row.glyphs[owner].first_vertex as usize;
        let at = row.glyphs[owner + 1].first_vertex as usize;
        let mut extra: Vec<egui::epaint::Vertex> =
            row.visuals.mesh.vertices[first..first + 4].to_vec();
        for vertex in &mut extra {
            vertex.pos.x += 3.0;
            vertex.color = marker;
        }
        offset_before = extra[0].pos.x - row.glyphs[owner].pos.x;
        // The owner's triangles end where the next glyph's begin.
        let triangle_at = row
            .visuals
            .mesh
            .indices
            .iter()
            .position(|&index| index as usize >= at)
            .unwrap_or(row.visuals.mesh.indices.len())
            / 3
            * 3;
        for index in &mut row.visuals.mesh.indices {
            if *index as usize >= at {
                *index += 4;
            }
        }
        let new = at as u32;
        row.visuals.mesh.indices.splice(
            triangle_at..triangle_at,
            [new, new + 1, new + 2, new + 2, new + 1, new + 3],
        );
        row.visuals.mesh.vertices.splice(at..at, extra);
        for glyph in &mut row.glyphs[owner + 1..] {
            glyph.first_vertex += 4;
        }
        row.visuals.glyph_vertex_range.end += 4;
    }
    reorder_rtl_runs(&mut galley);
    let row = &galley.rows[0].row;
    let glyph = &row.glyphs[owner];
    let first = glyph.first_vertex as usize;
    let end = row.glyphs[owner + 1].first_vertex as usize;
    let painted: Vec<&egui::epaint::Vertex> = row.visuals.mesh.vertices[first..end]
        .iter()
        .filter(|vertex| vertex.color == marker)
        .collect();
    assert_eq!(painted.len(), 4, "the extra quad is painted with its glyph");
    let offset_after = painted[0].pos.x - glyph.pos.x;
    assert!(
        (offset_after - offset_before).abs() < 0.01,
        "the extra quad sits {offset_after} from its glyph, not {offset_before}"
    );
}

/// Each glyph's start and the start of its first quad (`None` for a glyph
/// that paints nothing), in physical pixels from the galley's left, row by
/// row in the order reordering keeps glyphs: by cluster, ties as egui had
/// them.
fn pixel_starts(galley: &Galley) -> Vec<Vec<(f32, Option<f32>)>> {
    let pixels = |x: f32| x * galley.pixels_per_point;
    galley
        .rows
        .iter()
        .map(|placed| {
            let row = &placed.row;
            let mut order: Vec<usize> = (0..row.glyphs.len()).collect();
            order.sort_by_key(|&index| row.glyphs[index].cluster);
            order
                .into_iter()
                .map(|index| {
                    let glyph = &row.glyphs[index];
                    let first = glyph.first_vertex as usize;
                    let next = row
                        .glyphs
                        .get(index + 1)
                        .map_or(row.visuals.glyph_vertex_range.end, |glyph| {
                            glyph.first_vertex as usize
                        });
                    let quad = (first < next)
                        .then(|| pixels(placed.pos.x + row.visuals.mesh.vertices[first].pos.x));
                    (pixels(placed.pos.x + glyph.pos.x), quad)
                })
                .collect()
        })
        .collect()
}

/// epaint starts every glyph on a whole physical pixel and rounds each
/// quad's corner to one. Reordering moved runs by fractions of a pixel, so
/// moved text was drawn blurred next to sharp text it did not move.
#[test]
fn moved_glyphs_keep_the_pixel_phase_epaint_gave_them() {
    let mut code = plain();
    code.background = Color32::from_gray(50);
    code.background_margin = egui::Margin::symmetric(5, 0);
    let plain = plain();
    let mut indented = job_of(&[(
        "הכלב הגדול קפץ מעל החתול והמשיך לרוץ לאורך הרחוב עד שהגיע אל הגינה",
        &plain,
    )]);
    indented.wrap.max_width = 170.0;
    indented.sections[0].wrap_indent = 13.3;
    let jobs = [
        job_of(&[("שלום עולם (123) abc", &plain)]),
        job_of(&[("Hello שלום עולם world", &plain)]),
        job_of(&[("שלום ", &plain), ("x = 1", &code), (" עולם", &plain)]),
        indented,
    ];
    let phase = |pixels: f32| pixels - pixels.floor();
    for pixels_per_point in [1.0, 1.25, 1.5, 2.0] {
        for job in &jobs {
            let (raw, _) = laid_out_job_at(job, pixels_per_point);
            assert_eq!(raw.pixels_per_point, pixels_per_point);
            let mut galley = raw.clone();
            reorder_rtl_runs(&mut galley);
            let (before, after) = (pixel_starts(&raw), pixel_starts(&galley));
            assert_eq!(before.len(), after.len());
            let mut moved = 0;
            let on_phase = |before: f32, after: f32| {
                let gap = (phase(before) - phase(after)).abs();
                gap.min(1.0 - gap) < 0.001
            };
            for (row, (before, after)) in before.iter().zip(&after).enumerate() {
                for (index, (&(was, quad_was), &(is, quad_is))) in
                    before.iter().zip(after).enumerate()
                {
                    if (was - is).abs() > 0.01 {
                        moved += 1;
                    }
                    assert!(
                        on_phase(was, is),
                        "glyph {index} of row {row} at {pixels_per_point} pixels per point \
                         starts at {is} px, off the phase of {was} px in {:?}",
                        job.text
                    );
                    assert_eq!(quad_was.is_some(), quad_is.is_some());
                    if let (Some(was), Some(is)) = (quad_was, quad_is) {
                        assert!(
                            on_phase(was, is),
                            "the quad of glyph {index} of row {row} at {pixels_per_point} \
                             pixels per point starts at {is} px, off the phase of {was} px \
                             in {:?}",
                            job.text
                        );
                    }
                }
            }
            assert!(moved > 0, "nothing moved in {:?}", job.text);
        }
    }
}

/// `text` laid out at `size` points on a `pixels_per_point` screen within
/// `wrap`, before reordering, behind Inter or in one face with Hebrew.
///
/// A `⬛` stands in for an emoji: it is laid out a third larger, about as
/// wide as the emoji ZapFast draws in its place (19 points at 14.5), so a
/// row ends in one wide glyph whatever emoji font the machine has.
fn shaped_at(
    text: &str,
    size: f32,
    pixels_per_point: f32,
    wrap: egui::text::TextWrapping,
    one_face: bool,
) -> Galley {
    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(pixels_per_point);
    install_fonts_with(&ctx, one_face);
    let galley = std::cell::RefCell::new(None);
    for _ in 0..2 {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                ..Default::default()
            },
            |ui| {
                let mut job = LayoutJob {
                    wrap,
                    ..Default::default()
                };
                for (index, part) in text.split('\u{2b1b}').enumerate() {
                    if index > 0 {
                        job.append(
                            "\u{2b1b}",
                            0.0,
                            TextFormat::simple(FontId::proportional(size * 1.3), Color32::WHITE),
                        );
                    }
                    job.append(
                        part,
                        0.0,
                        TextFormat::simple(FontId::proportional(size), Color32::WHITE),
                    );
                }
                *galley.borrow_mut() = Some(ui.painter().layout_job(job));
            },
        );
        output.textures_delta.clear();
    }
    let galley = galley.into_inner().expect("galley");
    Arc::try_unwrap(galley).unwrap_or_else(|arc| (*arc).clone())
}

/// Reordering moves runs, never widens them: each row of a label, and the
/// galley, is as wide after as epaint shaped it, in labels, elided menu rows and
/// wrapped messages, at the sizes and densities the apps draw them
/// (Spotifast's Arabic rows at 18 points ran past their column).
///
/// Nor does placing runs on whole pixels add up along a row: a row's ink
/// ends within half a pixel of its box, as epaint's own does (ZapFast's
/// mixed row, five runs ending in an emoji, ran 1.4 pixels past it).
#[test]
fn reordering_keeps_each_row_as_wide_as_it_was_shaped() {
    let samples = [
        "لا بأس",
        "الاسم والعلامة",
        "إلى السطر التالي",
        "سلام عليكم ورحمة الله",
        "مرحبا بالعالم (123)",
        "Hello مرحبا world",
        "שלום עולם אב גד",
        "Hello שלום עולם world",
        "שלום (test 123) עולם!",
        "قائمة التشغيل: الأغاني المفضلة لا تنسى",
        "Hello שלום עולם world \u{2b1b}",
    ];
    let single = egui::text::TextWrapping::default();
    let elided = egui::text::TextWrapping {
        max_width: 90.0,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('\u{2026}'),
    };
    let wrapped = egui::text::TextWrapping {
        max_width: 110.0,
        ..Default::default()
    };
    // ZapFast's message column.
    let column = egui::text::TextWrapping {
        max_width: 780.0,
        ..Default::default()
    };
    let mut widened = Vec::new();
    for text in samples {
        for size in [13.0, 14.5, 18.0] {
            for pixels_per_point in [1.0, 1.5, 2.0] {
                for (name, wrap) in [
                    ("single", single),
                    ("elided", elided),
                    ("wrapped", wrapped),
                    ("column", column),
                ] {
                    for one_face in [false, true] {
                        let shaped = shaped_at(text, size, pixels_per_point, wrap, one_face);
                        let mut reordered = shaped.clone();
                        reorder_rtl_runs(&mut reordered);
                        // Wrapped right-to-left rows move to the widest
                        // one's edge, so only the galley is compared.
                        let rows = if name == "wrapped" {
                            0
                        } else {
                            shaped.rows.len()
                        };
                        for (before, after) in shaped.rows.iter().zip(&reordered.rows).take(rows) {
                            let grew = after.row.size.x - before.row.size.x;
                            if grew > 0.001 {
                                widened.push(format!(
                                    "{text:?} {name} {size}pt @{pixels_per_point}x one_face={one_face}: \
                                     a row grew {grew}"
                                ));
                            }
                            let past = content_right(&after.row.glyphs) - after.row.size.x;
                            if past > 0.5 / pixels_per_point + 0.001 {
                                widened.push(format!(
                                    "{text:?} {name} {size}pt @{pixels_per_point}x one_face={one_face}: \
                                     the ink ran {past} past its row"
                                ));
                            }
                        }
                        let grew = reordered.rect.width() - shaped.rect.width();
                        if grew > 0.001 {
                            widened.push(format!(
                                "{text:?} {name} {size}pt @{pixels_per_point}x one_face={one_face}: \
                                 the galley grew {grew}"
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(widened.is_empty(), "{}", widened.join("\n"));
}
