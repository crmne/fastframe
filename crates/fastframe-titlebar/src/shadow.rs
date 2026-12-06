//! The pictures of the window's shadow, as KWin takes them: eight tiles
//! around the window, with Breeze's shadow and outline in premultiplied
//! colour.
//!
//! Only KDE Plasma uses them (`kwin_shadow`), but drawing them is plain
//! arithmetic, tested on every platform.

#![cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]

use crate::breeze::Frame;

/// How much of its strength the shadow keeps while the window is inactive,
/// as Breeze's does.
pub(crate) const INACTIVE: f32 = 0.5;

/// How far the tiles reach past each side of the window, and in under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Extent {
    pub(crate) spread: u32,
    /// Past the top and the bottom: the layers sit lower.
    pub(crate) top: u32,
    pub(crate) bottom: u32,
    /// In under the window, so that along each side the corners fade into
    /// the edges' full strength, and the rounded corners fit.
    inset: u32,
}

impl Extent {
    /// Room for `frame`'s wider layer: 56 pixels past the sides for
    /// Breeze's Large shadow, as Breeze's own reaches.
    pub(crate) fn of(frame: &Frame) -> Self {
        let layer = frame.layers[0];
        let spread = ((layer.sigma * 7.0 / 3.0).ceil() as u32).max(2);
        let drop = (layer.drop.round() as u32).min(spread - 1);
        let inset = ((layer.sigma * 3.0).ceil() as u32).max(frame.radius.ceil() as u32 + 1);
        Self {
            spread,
            top: spread - drop,
            bottom: spread + drop,
            inset,
        }
    }
}

/// A tile KWin draws beside the window: its size, and each pixel row by
/// row, red, green, blue and alpha, premultiplied.
#[derive(Debug, PartialEq)]
pub(crate) struct Tile {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Vec<[u8; 4]>,
}

/// Where a pixel lies across one side: how deep inside the window's edge
/// (negative outside), and where the tile ends outside.
#[derive(Clone, Copy)]
struct Across {
    depth: f32,
    end: f32,
}

/// `frame`'s eight tiles for an active or an inactive window, in the
/// protocol's order: left, top left, top, top right, right, bottom right,
/// bottom, bottom left.
pub(crate) fn tiles(frame: &Frame, active: bool) -> [Tile; 8] {
    let Extent {
        spread,
        top,
        bottom,
        inset,
    } = Extent::of(frame);
    let paint = Paint {
        frame,
        strength: if active { 1.0 } else { INACTIVE },
        outline: frame.outline.map(
            |[active_color, inactive_color]| if active { active_color } else { inactive_color },
        ),
    };
    // Each side's depth at pixel `i` of `extent + inset`, from outside in
    // (`inward`) or from inside out.
    let side = |extent: u32, i: u32, inward: bool| {
        let at = i as f32 + 0.5;
        let depth = if inward {
            at - extent as f32
        } else {
            inset as f32 - at
        };
        Across {
            depth,
            end: -(extent as f32),
        }
    };
    let full = Across {
        depth: f32::INFINITY,
        end: f32::NEG_INFINITY,
    };
    // `y` also says which way the layers' drop moves that side.
    let tile =
        |width: u32, height: u32, x: &dyn Fn(u32) -> Across, y: &dyn Fn(u32) -> (Across, f32)| {
            let mut pixels = Vec::with_capacity((width * height) as usize);
            for row in 0..height {
                let (across_y, drop_sign) = y(row);
                for column in 0..width {
                    pixels.push(paint.at(x(column), across_y, drop_sign));
                }
            }
            Tile {
                width,
                height,
                pixels,
            }
        };
    let (wide, tall_top, tall_bottom) = (spread + inset, top + inset, bottom + inset);
    let left = |i: u32| side(spread, i, true);
    let right = |i: u32| side(spread, i, false);
    let top = |i: u32| (side(top, i, true), -1.0);
    let bottom = |i: u32| (side(bottom, i, false), 1.0);
    let middle_x = |_: u32| full;
    let middle_y = |_: u32| (full, 0.0);
    [
        tile(wide, 1, &left, &middle_y),
        tile(wide, tall_top, &left, &top),
        tile(1, tall_top, &middle_x, &top),
        tile(wide, tall_top, &right, &top),
        tile(wide, 1, &right, &middle_y),
        tile(wide, tall_bottom, &right, &bottom),
        tile(1, tall_bottom, &middle_x, &bottom),
        tile(wide, tall_bottom, &left, &bottom),
    ]
}

/// What one set of tiles draws.
struct Paint<'a> {
    frame: &'a Frame,
    strength: f32,
    outline: Option<[u8; 3]>,
}

impl Paint<'_> {
    /// A pixel: every layer's blurred rectangle, covering the pixel across
    /// both sides and faded to nothing where the tile ends, kept outside the
    /// rounded window, with the outline over it. `drop_sign` moves the
    /// vertical side by the layer's drop: down from the top (-1), down past
    /// the bottom (+1), or not at all.
    fn at(&self, x: Across, y: Across, drop_sign: f32) -> [u8; 4] {
        let shadow: f32 = self
            .frame
            .layers
            .iter()
            .map(|layer| {
                let shift = drop_sign * layer.drop;
                let y = Across {
                    depth: y.depth + shift,
                    end: y.end + shift,
                };
                layer.opacity * cover(x, layer.sigma) * cover(y, layer.sigma)
            })
            .sum();
        let distance = outside(x.depth, y.depth, self.frame.radius);
        let shadow = (shadow * self.strength * (distance + 0.5).clamp(0.0, 1.0)).clamp(0.0, 1.0);
        // The outline is the pixel-wide ring just outside the window.
        let (line, line_color) = match self.outline {
            Some(color) => (
                (distance + 0.5).clamp(0.0, 1.0) - (distance - 0.5).clamp(0.0, 1.0),
                color,
            ),
            None => (0.0, [0; 3]),
        };
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let channel = |i: usize| {
            let line_part = f32::from(line_color[i]) / 255.0 * line;
            let shadow_part = f32::from(self.frame.color[i]) / 255.0 * shadow * (1.0 - line);
            byte(line_part + shadow_part)
        };
        [
            channel(0),
            channel(1),
            channel(2),
            byte(line + shadow * (1.0 - line)),
        ]
    }
}

/// How far a pixel `x` and `y` deep inside the window's edges lies outside
/// its rounded rectangle (negative inside).
fn outside(x: f32, y: f32, radius: f32) -> f32 {
    let (from_x, from_y) = (radius - x, radius - y);
    from_x.max(0.0).hypot(from_y.max(0.0)) + from_x.max(from_y).min(0.0) - radius
}

/// How much of a blurred edge covers a pixel `depth` inside it, rescaled to
/// reach zero at the tile's end.
fn cover(across: Across, sigma: f32) -> f32 {
    let at = |depth: f32| normal_cdf(depth / sigma);
    let floor = if across.end.is_finite() {
        at(across.end)
    } else {
        0.0
    };
    ((at(across.depth) - floor) / (1.0 - floor)).max(0.0)
}

/// The standard normal distribution up to `z`, through Abramowitz and
/// Stegun's erf (7.1.26), within about 1e-7.
fn normal_cdf(z: f32) -> f32 {
    if z.is_infinite() {
        return if z > 0.0 { 1.0 } else { 0.0 };
    }
    let x = z.abs() / std::f32::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * x);
    let poly = t
        * (0.254_829_6
            + t * (-0.284_496_7 + t * (1.421_413_7 + t * (-1.453_152 + t * 1.061_405_4))));
    let erf = 1.0 - poly * (-x * x).exp();
    0.5 * (1.0 + erf.copysign(z))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(tile: &Tile, column: u32, row: u32) -> u8 {
        tile.pixels[(row * tile.width + column) as usize][3]
    }

    /// Breeze's default shadow, without the outline.
    fn shadow_only() -> Frame {
        Frame {
            outline: None,
            ..Frame::default()
        }
    }

    #[test]
    fn breezes_large_shadow_reaches_as_far_as_breezes() {
        let extent = Extent::of(&Frame::default());
        assert_eq!((extent.spread, extent.top, extent.bottom), (56, 44, 68));
    }

    #[test]
    fn each_tile_has_its_size() {
        let Extent {
            spread,
            top,
            bottom,
            inset,
        } = Extent::of(&Frame::default());
        let (wide, top, bottom) = (spread + inset, top + inset, bottom + inset);
        let tiles = tiles(&Frame::default(), true);
        let sizes: Vec<_> = tiles.iter().map(|tile| (tile.width, tile.height)).collect();
        assert_eq!(
            sizes,
            [
                (wide, 1),
                (wide, top),
                (1, top),
                (wide, top),
                (wide, 1),
                (wide, bottom),
                (1, bottom),
                (wide, bottom)
            ]
        );
        for tile in tiles {
            assert_eq!(tile.pixels.len(), (tile.width * tile.height) as usize);
        }
    }

    #[test]
    fn the_shadow_fades_out_to_nothing_where_the_tiles_end() {
        let spread = Extent::of(&Frame::default()).spread;
        let [left, top_left, top, _, right, _, bottom, _] = tiles(&Frame::default(), true);
        assert_eq!(alpha(&left, 0, 0), 0);
        assert_eq!(alpha(&right, right.width - 1, 0), 0);
        assert_eq!(alpha(&top, 0, 0), 0);
        assert_eq!(alpha(&bottom, 0, bottom.height - 1), 0);
        assert_eq!(alpha(&top_left, 0, 0), 0);
        // Darker towards the window, all the way out.
        let row: Vec<_> = (0..spread).map(|column| alpha(&left, column, 0)).collect();
        assert!(row.windows(2).all(|pair| pair[0] <= pair[1]), "{row:?}");
    }

    #[test]
    fn the_shadow_falls_below_the_window() {
        let Extent { top, inset, .. } = Extent::of(&Frame::default());
        let [_, _, top_tile, _, _, _, bottom, _] = tiles(&shadow_only(), true);
        // Just outside the window's edge, the top is lighter than the bottom.
        let top_edge = alpha(&top_tile, 0, top - 1);
        let bottom_edge = alpha(&bottom, 0, inset);
        assert!(top_edge < bottom_edge, "{top_edge} < {bottom_edge}");
    }

    #[test]
    fn the_corners_meet_the_sides() {
        let [left, top_left, ..] = tiles(&Frame::default(), true);
        // The top-left tile's bottom row, deep under the window, matches
        // the left side's tile.
        for column in 0..left.width {
            let corner = i16::from(alpha(&top_left, column, top_left.height - 1));
            let side = i16::from(alpha(&left, column, 0));
            assert!(
                (corner - side).abs() <= 2,
                "column {column}: {corner} against {side}"
            );
        }
    }

    #[test]
    fn the_shadow_stays_outside_the_rounded_window() {
        let Extent { spread, top, .. } = Extent::of(&Frame::default());
        let [left, top_left, ..] = tiles(&Frame::default(), true);
        // Under the window: nothing, so a transparent corner shows the desktop.
        assert_eq!(alpha(&left, spread, 0), 0);
        assert_eq!(alpha(&top_left, spread + 2, top + 2), 0);
        // In the corner the window's arc leaves out, the shadow goes on.
        assert!(alpha(&top_left, spread, top) > 0);
    }

    #[test]
    fn the_outline_rings_the_window() {
        let frame = Frame {
            outline: Some([[200, 100, 50], [10, 20, 30]]),
            ..Frame::default()
        };
        let Extent { spread, top, .. } = Extent::of(&frame);
        let [active, active_corner, ..] = tiles(&frame, true);
        let [inactive, ..] = tiles(&frame, false);
        let pixel =
            |tile: &Tile, column: u32, row: u32| tile.pixels[(row * tile.width + column) as usize];
        // The pixel just outside the window's edge is the outline, opaque.
        assert_eq!(pixel(&active, spread - 1, 0), [200, 100, 50, 255]);
        assert_eq!(pixel(&inactive, spread - 1, 0), [10, 20, 30, 255]);
        // Further out, only the shadow.
        assert!(alpha(&active, spread - 2, 0) < 255);
        // It follows the arc: where the corner leaves out a pixel, the
        // outline shows there, more than the shadow alone would.
        let shadow = tiles(&shadow_only(), true);
        let corner = (spread + 1, top);
        assert!(
            alpha(&active_corner, corner.0, corner.1) > alpha(&shadow[1], corner.0, corner.1),
            "the corner's outline"
        );
    }

    #[test]
    fn the_shadow_takes_its_colour() {
        let frame = Frame {
            color: [255, 0, 0],
            outline: None,
            ..Frame::default()
        };
        let [left, ..] = tiles(&frame, true);
        let spread = Extent::of(&frame).spread;
        let [red, green, blue, alpha] = left.pixels[(spread - 3) as usize];
        assert!(alpha > 0);
        assert_eq!((red, green, blue), (alpha, 0, 0), "premultiplied");
    }

    #[test]
    fn an_inactive_window_has_a_lighter_shadow() {
        let frame = shadow_only();
        let [active, ..] = tiles(&frame, true);
        let [inactive, ..] = tiles(&frame, false);
        let edge = Extent::of(&frame).spread - 1;
        let (active, inactive) = (alpha(&active, edge, 0), alpha(&inactive, edge, 0));
        assert!(
            (i16::from(active) / 2 - i16::from(inactive)).abs() <= 1,
            "{active} against {inactive}"
        );
    }

    #[test]
    fn the_normal_distribution_is_close() {
        assert!((normal_cdf(0.0) - 0.5).abs() < 1e-6);
        assert!((normal_cdf(1.0) - 0.841_344_7).abs() < 1e-5);
        assert!((normal_cdf(-2.0) - 0.022_750_1).abs() < 1e-5);
    }
}
