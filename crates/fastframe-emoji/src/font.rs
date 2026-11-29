//! Colour emoji fonts drawn in Rust: Noto Color Emoji and the like (CBDT),
//! Apple Color Emoji (sbix), and vector colour fonts (COLR v0 and v1, such
//! as Noto-COLRv1, Segoe UI Emoji and Fluent Emoji).
//!
//! harfrust joins a cluster into glyphs the way the font asks (GSUB
//! ligatures for Noto, the AAT `morx` table for Apple). skrifa reads each
//! glyph's bitmap; a COLR glyph's paint graph is drawn by vello_cpu
//! (`colr.rs`). The glyphs are drawn into the font's own cell, one advance
//! wide and ascent plus descent tall, so every font's emoji sit on the text
//! the way that font means them to.

use std::sync::Arc;

use skrifa::bitmap::{BitmapData, BitmapGlyph, BitmapStrikes, Origin};
use skrifa::instance::{LocationRef, Size};
use skrifa::raw::TableProvider as _;
use skrifa::{FontRef, GlyphId, MetadataProvider as _};
use vello_cpu::peniko::{Blob, FontData};

use crate::colr;
use crate::raster::{self, Picture};

/// A font file's bytes: compiled in, or mapped from disk.
pub(crate) enum Bytes {
    Static(&'static [u8]),
    #[cfg_attr(
        windows,
        allow(
            dead_code,
            reason = "Windows draws its own emoji font through DirectWrite"
        )
    )]
    Mapped(memmap2::Mmap),
}

impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        match self {
            Self::Static(bytes) => bytes,
            Self::Mapped(map) => map,
        }
    }
}

/// How far below its data CoreText draws an `sbix` picture, in ems.
///
/// Every Apple Color Emoji glyph's bitmap starts at the baseline and rises
/// one em, and CoreText draws each an eighth of an em lower: measured on
/// macOS 27, every sequence at the 160 ppem strike sits 20 pixels below the
/// position its data give, with the same horizontal position and size. The
/// Apple font is the `sbix` font this path exists for, so its pictures are
/// placed as macOS places them.
const SBIX_DROP: f32 = 0.125;

/// How a font draws its emoji.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// Colour bitmap strikes (CBDT or sbix), drawn `drop` ems below where
    /// their data put them.
    Bitmap { drop: f32 },
    /// COLR paint graphs: layers of outlines filled with colours and
    /// gradients.
    Colr,
}

/// A colour emoji font, ready to shape and draw.
pub(crate) struct EmojiFont {
    /// The file and face, shared with vello_cpu for COLR glyphs.
    data: FontData,
    /// The same file, as harfrust reads it to shape.
    shaping: harfrust::Font,
    kind: Kind,
    /// For the log.
    pub(crate) name: String,
}

impl EmojiFont {
    /// Opens a face that draws U+1F600 in colour, or says why not. A face
    /// with colour bitmaps is drawn from them, else from its COLR table.
    pub(crate) fn new(bytes: Bytes, index: u32, name: String) -> Result<Self, &'static str> {
        let bytes: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(bytes);
        let blob = Blob::new(bytes.clone());
        let font = FontRef::from_index(blob.data(), index).map_err(|_| "not a font")?;
        let grinning = font.charmap().map('\u{1F600}').ok_or("no emoji")?;
        let bitmaps = BitmapStrikes::new(&font)
            .glyph_for_size(Size::new(64.0), grinning)
            .is_some_and(|glyph| !matches!(glyph.data, BitmapData::Mask(_)));
        let kind = if bitmaps {
            let drop = if font.sbix().is_ok() { SBIX_DROP } else { 0.0 };
            Kind::Bitmap { drop }
        } else if font.color_glyphs().get(grinning).is_some() {
            Kind::Colr
        } else {
            return Err("no colour glyphs");
        };
        let shaping =
            harfrust::Font::new(harfrust::font::Blob::from(bytes), index).ok_or("not a font")?;
        Ok(Self {
            data: FontData::new(blob, index),
            shaping,
            kind,
            name,
        })
    }

    /// Whether the font draws from colour bitmaps rather than COLR.
    #[cfg_attr(
        any(target_os = "macos", windows),
        allow(dead_code, reason = "only the Linux scan weighs the two kinds")
    )]
    pub(crate) fn is_bitmap(&self) -> bool {
        matches!(self.kind, Kind::Bitmap { .. })
    }

    fn font(&self) -> Option<FontRef<'_>> {
        FontRef::from_index(self.data.data.data(), self.data.index).ok()
    }

    /// The glyphs `cluster` shapes to, with their pen positions and offsets
    /// in font units, when they form one picture: every glyph known, and
    /// exactly one that advances. Glyphs that do not advance are layers
    /// drawn with it (Apple draws a couple as a layer under a glyph).
    fn shape(&self, cluster: &str) -> Option<Vec<Placed>> {
        let shaper = harfrust::ShaperFont::new(&self.shaping);
        let mut shaped = harfrust::Buffer::new();
        shaped.push_str(cluster);
        shaped.guess_segment_properties();
        harfrust::shape(&shaper, &mut shaped, harfrust::ShapeOptions::new()).ok()?;
        let mut placed = Vec::new();
        let mut pen = 0i32;
        let mut advancing = 0;
        for (info, position) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
            if info.glyph_id == 0 {
                return None;
            }
            placed.push(Placed {
                glyph: GlyphId::new(info.glyph_id),
                x: pen + position.x_offset,
                y: position.y_offset,
                advance: position.x_advance,
            });
            if position.x_advance != 0 {
                advancing += 1;
            }
            pen += position.x_advance;
        }
        (advancing == 1).then_some(placed)
    }

    /// Draws `cluster` as one picture `height` pixels tall, or `None` when
    /// the font does not join it into one.
    pub(crate) fn render(&self, cluster: &str, height: u32) -> Option<Picture> {
        let font = self.font()?;
        let placed = self.shape(cluster)?;
        let metrics = font.metrics(Size::unscaled(), LocationRef::default());
        let units = f32::from(metrics.units_per_em);
        let (ascent, descent) = (metrics.ascent / units, metrics.descent / units);
        if units <= 0.0 || ascent - descent <= 0.0 {
            return None;
        }
        let advance: i32 = placed.iter().map(|glyph| glyph.advance).sum();
        // Pixels per em that make the cell `height` tall.
        let scale = height as f32 / (ascent - descent);
        let cell = Cell {
            units,
            ascent,
            scale,
            width: ((advance as f32 / units) * scale).round().max(1.0) as usize,
            height: height as usize,
        };
        let canvas = match self.kind {
            Kind::Bitmap { drop } => draw_bitmaps(&font, &placed, &cell, drop)?,
            Kind::Colr => self.draw_colr(&font, &placed, &cell)?,
        };
        (canvas.coverage() > 0.0).then_some(canvas)
    }

    /// Draws COLR glyphs into the cell. A glyph with no colour glyph is
    /// refused when it advances (the font has that emoji in outline only,
    /// if at all) and left out when it is a layer.
    fn draw_colr(&self, font: &FontRef<'_>, placed: &[Placed], cell: &Cell) -> Option<Picture> {
        let colour = font.color_glyphs();
        let mut glyphs = Vec::with_capacity(placed.len());
        for glyph in placed {
            if colour.get(glyph.glyph).is_none() {
                if glyph.advance != 0 {
                    return None;
                }
                continue;
            }
            glyphs.push(colr::Glyph {
                id: glyph.glyph.to_u32(),
                x: glyph.x as f32 / cell.units * cell.scale,
                y: (cell.ascent - glyph.y as f32 / cell.units) * cell.scale,
            });
        }
        colr::draw(&self.data, &glyphs, cell.scale, [cell.width, cell.height])
    }
}

/// The picture a cluster is drawn into, and the font's measures for it.
#[derive(Clone, Copy)]
struct Cell {
    /// Font units per em.
    units: f32,
    /// The font's ascent, in ems.
    ascent: f32,
    /// Pixels per em.
    scale: f32,
    /// The picture's width in pixels.
    width: usize,
    /// The picture's height in pixels.
    height: usize,
}

/// Composites the glyphs' bitmaps into the cell, or `None` when the glyph
/// that advances has none.
fn draw_bitmaps(font: &FontRef<'_>, placed: &[Placed], cell: &Cell, drop: f32) -> Option<Picture> {
    let Cell {
        units,
        ascent,
        scale,
        width,
        height,
    } = *cell;
    let mut canvas = Picture::empty(width, height);
    let strikes = BitmapStrikes::new(font);
    let mut drawn = false;
    for glyph in placed {
        let Some((bitmap, mirrored)) = bitmap(font, &strikes, glyph.glyph, scale) else {
            if glyph.advance != 0 {
                return None;
            }
            continue;
        };
        let mut picture = match bitmap.data {
            BitmapData::Png(data) => raster::decode_png(data)?,
            BitmapData::Bgra(data) => {
                raster::from_bgra(data, bitmap.width as usize, bitmap.height as usize)?
            }
            BitmapData::Mask(_) => return None,
        };
        let ppem = bitmap.ppem_y.max(1.0);
        // Where the bitmap sits, in ems, x rightwards from the cell's left
        // edge and y upwards from the baseline.
        let pen = glyph.x as f32 / units;
        let lift = glyph.y as f32 / units - drop;
        let (mut left, top) = match bitmap.placement_origin {
            Origin::TopLeft => (
                pen + bitmap.inner_bearing_x / ppem,
                lift + bitmap.inner_bearing_y / ppem,
            ),
            Origin::BottomLeft => (
                pen + bitmap.bearing_x / units + bitmap.inner_bearing_x / ppem,
                lift + bitmap.bearing_y / units
                    + bitmap.inner_bearing_y / ppem
                    + picture.size[1] as f32 / ppem,
            ),
        };
        if mirrored {
            // Mirrored within the glyph's own advance.
            let right = left + picture.size[0] as f32 / ppem;
            left = 2.0 * pen + glyph.advance as f32 / units - right;
            picture = picture.mirrored();
        }
        let size = [
            (picture.size[0] as f32 / ppem * scale).round().max(1.0) as usize,
            (picture.size[1] as f32 / ppem * scale).round().max(1.0) as usize,
        ];
        let x = (left * scale).round() as i64;
        let y = ((ascent - top) * scale).round() as i64;
        canvas.draw(&picture, x, y, size[0], size[1]);
        drawn = true;
    }
    drawn.then_some(canvas)
}

/// A glyph's bitmap for `scale` pixels per em, and whether to mirror it.
///
/// skrifa reads `png ` data only. Apple Color Emoji draws 108 glyphs, the
/// people who face right (U+27A1 sequences) among them, as `flip` data: the
/// bitmap of the glyph it names, mirrored. `dupe` names a glyph to draw as
/// it is.
fn bitmap<'a>(
    font: &FontRef<'a>,
    strikes: &BitmapStrikes<'a>,
    glyph: GlyphId,
    scale: f32,
) -> Option<(BitmapGlyph<'a>, bool)> {
    if let Some(bitmap) = strikes.glyph_for_size(Size::new(scale), glyph) {
        return Some((bitmap, false));
    }
    let sbix = font.sbix().ok()?;
    let (source, mirrored) = sbix.strikes().iter().flatten().find_map(|strike| {
        let data = strike.glyph_data(glyph).ok()??;
        reference(data.graphic_type().to_be_bytes(), data.data())
    })?;
    let bitmap = strikes.glyph_for_size(Size::new(scale), source)?;
    Some((bitmap, mirrored))
}

/// The glyph an `sbix` `flip` or `dupe` record draws, and whether mirrored.
fn reference(graphic_type: [u8; 4], data: &[u8]) -> Option<(GlyphId, bool)> {
    let mirrored = match &graphic_type {
        b"flip" => true,
        b"dupe" => false,
        _ => return None,
    };
    let id = u16::from_be_bytes([*data.first()?, *data.get(1)?]);
    Some((GlyphId::new(id.into()), mirrored))
}

/// A shaped glyph, in font units.
struct Placed {
    glyph: GlyphId,
    x: i32,
    y: i32,
    advance: i32,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A subset of Noto Color Emoji 2.051 (SIL Open Font License 1.1):
    /// 😀, 👍🏽, 👨‍👩‍👧, 🇩🇪, #️⃣ and ❤️ with their parts.
    pub(crate) const NOTO_SUBSET: &[u8] =
        include_bytes!("../tests/fixtures/NotoColorEmoji-subset.ttf");

    /// The same characters cut from Noto-COLRv1 2.051, the COLR v1 build of
    /// Noto Color Emoji that Fedora installs (SIL Open Font License 1.1).
    pub(crate) const NOTO_COLR_SUBSET: &[u8] =
        include_bytes!("../tests/fixtures/Noto-COLRv1-subset.ttf");

    /// Squares in known colours: U+1F600 as COLR v0 layers, U+1F7E0 as a
    /// COLR v1 sweep gradient, and `A` as a plain outline. Built by
    /// `tests/fixtures/colr-test.py`.
    pub(crate) const COLR_TEST: &[u8] = include_bytes!("../tests/fixtures/colr-test.ttf");

    pub(crate) fn noto() -> EmojiFont {
        EmojiFont::new(Bytes::Static(NOTO_SUBSET), 0, "test".into()).expect("the subset loads")
    }

    fn noto_colr() -> EmojiFont {
        EmojiFont::new(Bytes::Static(NOTO_COLR_SUBSET), 0, "test".into())
            .expect("the COLR subset loads")
    }

    fn colr_test() -> EmojiFont {
        EmojiFont::new(Bytes::Static(COLR_TEST), 0, "test".into()).expect("the test font loads")
    }

    /// The straight (not premultiplied) colour at `x`, `y`.
    fn pixel(picture: &Picture, x: usize, y: usize) -> [u8; 4] {
        let at = (y * picture.size[0] + x) * 4;
        let [red, green, blue, alpha] = [0, 1, 2, 3].map(|channel| picture.rgba[at + channel]);
        let unmultiply = |value: u8| {
            if alpha == 0 {
                0
            } else {
                (u32::from(value) * 255 / u32::from(alpha)).min(255) as u8
            }
        };
        [unmultiply(red), unmultiply(green), unmultiply(blue), alpha]
    }

    #[test]
    fn a_single_emoji_is_drawn_in_colour_at_the_height_asked() {
        let picture = noto().render("😀", 72).expect("grinning face");
        assert_eq!(picture.size[1], 72);
        // Noto's cell is 1.245 em wide and 1.17 em tall.
        assert!((75..=78).contains(&picture.size[0]), "{:?}", picture.size);
        assert!(picture.has_colour());
        assert!(picture.coverage() > 0.4, "{}", picture.coverage());
    }

    #[test]
    fn sequences_are_joined_into_one_picture() {
        let font = noto();
        let face = font.render("😀", 72).expect("face");
        for sequence in ["👍🏽", "👨‍👩‍👧", "🇩🇪", "#️⃣", "❤️"] {
            let picture = font
                .render(sequence, 72)
                .unwrap_or_else(|| panic!("{sequence} is one picture"));
            assert_eq!(picture.size, face.size, "{sequence} keeps the cell");
            assert!(picture.coverage() > 0.2, "{sequence}");
            // Noto draws families as grey silhouettes, so compare with the
            // first part rather than look for colour.
            // ❤️ is the heart itself, asked for as a picture.
            let first: String = sequence.chars().take(1).collect();
            if sequence != "❤️" {
                assert_ne!(Some(picture), font.render(&first, 72), "{sequence}");
            }
        }
        let thumb = font.render("👍", 72);
        let toned = font.render("👍🏽", 72);
        assert!(thumb.is_some());
        assert_ne!(thumb, toned, "the skin tone is drawn");
    }

    #[test]
    fn a_sequence_the_font_cannot_join_is_refused() {
        let font = noto();
        assert!(font.render("😀\u{200D}😀", 72).is_none());
        assert!(font.render("😀😀", 72).is_none(), "two pictures");
        assert!(font.render("a", 72).is_none(), "not in the font");
        // A flag the subset lacks is two letters, not one picture.
        assert!(font.render("🇮🇹", 72).is_none());
    }

    #[test]
    fn fonts_without_colour_glyphs_are_refused() {
        let reason = EmojiFont::new(Bytes::Static(b"nope"), 0, String::new()).err();
        assert_eq!(reason, Some("not a font"));
    }

    #[test]
    fn flip_and_dupe_records_name_another_glyph() {
        assert_eq!(
            reference(*b"flip", &[3, 68]),
            Some((GlyphId::new(836), true))
        );
        assert_eq!(
            reference(*b"dupe", &[0, 7, 9]),
            Some((GlyphId::new(7), false))
        );
        assert_eq!(reference(*b"flip", &[3]), None, "too short");
        assert_eq!(reference(*b"png ", &[0, 7]), None);
        assert_eq!(
            noto().kind,
            Kind::Bitmap { drop: 0.0 },
            "CBDT pictures sit where their data put them"
        );
    }

    #[test]
    fn pictures_scale_with_the_height() {
        let font = noto();
        let small = font.render("😀", 24).expect("small");
        let large = font
            .render("😀", 160)
            .expect("large, drawn up from the strike");
        assert_eq!(small.size[1], 24);
        assert_eq!(large.size[1], 160);
        assert!(small.coverage() > 0.4 && large.coverage() > 0.4);
    }

    #[test]
    fn a_colr_font_is_drawn_from_its_paint_graphs() {
        let font = noto_colr();
        assert_eq!(font.kind, Kind::Colr);
        assert!(!font.is_bitmap());
        let face = font.render("😀", 72).expect("grinning face");
        assert_eq!(face.size[1], 72);
        // Noto-COLRv1 keeps the bitmap build's cell: 1.245 em by 1.17 em.
        assert!((75..=78).contains(&face.size[0]), "{:?}", face.size);
        assert!(face.has_colour());
        assert!(face.coverage() > 0.4, "{}", face.coverage());
        // The face is yellow: on average its opaque pixels are much more
        // red and green than blue.
        let opaque: Vec<[u8; 4]> = (0..face.size[1])
            .flat_map(|y| (0..face.size[0]).map(move |x| (x, y)))
            .map(|(x, y)| pixel(&face, x, y))
            .filter(|pixel| pixel[3] == 255)
            .collect();
        let mean = |channel: usize| {
            opaque
                .iter()
                .map(|pixel| u32::from(pixel[channel]))
                .sum::<u32>()
                / opaque.len() as u32
        };
        assert!(opaque.len() > face.size[0] * face.size[1] / 3);
        assert!(
            mean(0) > 180 && mean(1) > 120 && mean(2) < 100,
            "{:?}",
            [mean(0), mean(1), mean(2)]
        );
    }

    #[test]
    fn a_colr_font_joins_sequences_like_a_bitmap_one() {
        let font = noto_colr();
        let face = font.render("😀", 72).expect("face");
        for sequence in ["👍🏽", "👨‍👩‍👧", "🇩🇪", "#️⃣", "❤️"] {
            let picture = font
                .render(sequence, 72)
                .unwrap_or_else(|| panic!("{sequence} is one picture"));
            assert_eq!(picture.size, face.size, "{sequence} keeps the cell");
            assert!(picture.coverage() > 0.15, "{sequence}");
            let first: String = sequence.chars().take(1).collect();
            if sequence != "❤️" {
                assert_ne!(Some(picture), font.render(&first, 72), "{sequence}");
            }
        }
        assert_ne!(font.render("👍", 72), font.render("👍🏽", 72));
        assert!(font.render("😀😀", 72).is_none(), "two pictures");
        assert!(font.render("🇮🇹", 72).is_none(), "not in the subset");
    }

    #[test]
    fn colr_v0_layers_are_painted_in_order_in_their_palette_colours() {
        // 1.2 em tall: 100 pixels per em at 120. The red square spans
        // x 10..90 and rises from the baseline (y 95) to y 15; the blue one
        // spans x 30..70 and y 35..75.
        let picture = colr_test().render("😀", 120).expect("layers");
        assert_eq!(picture.size, [100, 120]);
        assert_eq!(pixel(&picture, 15, 20), [255, 0, 0, 255], "red layer");
        assert_eq!(pixel(&picture, 50, 55), [0, 0, 255, 255], "blue on top");
        assert_eq!(pixel(&picture, 5, 55)[3], 0, "left of the squares");
        assert_eq!(pixel(&picture, 50, 100)[3], 0, "below the baseline");
        assert_eq!(pixel(&picture, 50, 10)[3], 0, "above the square");
    }

    #[test]
    fn colr_v1_sweep_gradients_turn_around_their_centre() {
        // The sweep is centred at (50, 55) in pixels, red at 0°, green at
        // 120° and blue at 240°, counterclockwise in font space (y up).
        let picture = colr_test().render("🟠", 120).expect("sweep");
        let right = pixel(&picture, 85, 54);
        let upper_left = pixel(&picture, 30, 25);
        let lower_left = pixel(&picture, 30, 85);
        assert!(
            right[0] > 200 && right[1] < 60 && right[2] < 60,
            "{right:?}"
        );
        assert!(upper_left[1] > upper_left[0] && upper_left[1] > upper_left[2]);
        assert!(lower_left[2] > lower_left[0] && lower_left[2] > lower_left[1]);
    }

    #[test]
    fn a_colr_font_refuses_what_it_has_only_in_outline() {
        assert!(colr_test().render("A", 120).is_none());
    }
}
