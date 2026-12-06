//! Drawing COLR glyphs (v0 layers and v1 paint graphs) into a picture.
//!
//! vello_cpu walks the glyph's paint graph with skrifa's `ColorPainter` and
//! fills it, gradients included (sweep gradients too), the way epaint 0.38
//! draws COLR glyphs for its own text.

use vello_cpu::color::{OpaqueColor, Srgb};
use vello_cpu::peniko::FontData;
use vello_cpu::{Pixmap, RenderContext, Resources};

use crate::raster::Picture;

/// A glyph to draw, with its origin in pixels: x from the picture's left
/// edge, y the baseline, down from its top edge.
pub(crate) type Glyph = vello_cpu::Glyph;

/// Draws `glyphs` from `font` at `scale` pixels per em into a transparent
/// picture `size` pixels wide and tall, or `None` when the picture is too
/// large for the rasteriser. `font` must be one skrifa reads (vello_cpu
/// panics on one it cannot), as an `EmojiFont`'s is.
///
/// A layer the font paints in the text's own colour (palette index
/// 0xFFFF) is drawn black: a picture has no text colour, and emoji fonts
/// barely use it.
pub(crate) fn draw(
    font: &FontData,
    glyphs: &[Glyph],
    scale: f32,
    size: [usize; 2],
) -> Option<Picture> {
    let width = u16::try_from(size[0]).ok().filter(|width| *width > 0)?;
    let height = u16::try_from(size[1]).ok().filter(|height| *height > 0)?;
    let mut context = RenderContext::new(width, height);
    let mut resources = Resources::new();
    context.set_paint(OpaqueColor::<Srgb>::BLACK);
    // A glyph vello_cpu cannot draw is left blank and the rest are drawn,
    // so a picture that comes out empty is refused by its coverage.
    if let Err(error) = context
        .glyph_run(&mut resources, font)
        .font_size(scale)
        .hint(false)
        .fill_glyphs(glyphs.iter().copied())
    {
        log::debug!("COLR glyphs left out: {error}");
    }
    let mut pixmap = Pixmap::new(width, height);
    context.render(&mut pixmap, &mut resources);
    // vello_cpu's pixmap holds premultiplied RGBA8, rows top to bottom, as
    // a picture does.
    Some(Picture {
        size,
        rgba: pixmap.data_as_u8_slice().to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_too_large_or_empty_is_refused() {
        let font = FontData::new(
            vello_cpu::peniko::Blob::new(std::sync::Arc::new(crate::font::tests::COLR_TEST)),
            0,
        );
        assert!(draw(&font, &[], 10.0, [70_000, 10]).is_none());
        assert!(draw(&font, &[], 10.0, [0, 10]).is_none());
        let blank = draw(&font, &[], 10.0, [3, 2]).expect("a blank picture");
        assert_eq!(blank.size, [3, 2]);
        assert_eq!(blank.coverage(), 0.0);
    }
}
