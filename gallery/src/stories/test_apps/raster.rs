//! A small software rasteriser for egui's meshes, so the contact sheets
//! need no window, GPU or display: each triangle is filled with its
//! vertex colours times its texture, blended premultiplied over what is
//! below, as egui's own painters do. egui feathers edges in the mesh
//! itself, so no further anti-aliasing is needed.

use eframe::egui;
use egui::epaint::{Mesh, Primitive};

use super::harness::Drawn;

/// An RGBA image, premultiplied, in sRGB, row by row.
pub(crate) struct Canvas {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) pixels: Vec<[f32; 4]>,
}

impl Canvas {
    /// The pixels as 8-bit RGBA, opaque.
    pub(crate) fn rgba(&self) -> Vec<u8> {
        self.pixels
            .iter()
            .flat_map(|[r, g, b, _]| {
                [*r, *g, *b, 1.0].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
            })
            .collect()
    }
}

/// Paints everything `drawn` holds into a canvas `size` points large.
pub(crate) fn paint(drawn: &Drawn, size: egui::Vec2) -> Canvas {
    let ppp = drawn.ppp();
    let width = (size.x * ppp).round() as usize;
    let height = (size.y * ppp).round() as usize;
    let mut canvas = Canvas {
        width,
        height,
        pixels: vec![[0.0, 0.0, 0.0, 1.0]; width * height],
    };
    let primitives = drawn.ctx.tessellate(drawn.shapes.clone(), ppp);
    for primitive in primitives {
        let Primitive::Mesh(mesh) = primitive.primitive else {
            continue;
        };
        let clip = primitive.clip_rect;
        let clip = [
            (clip.min.x * ppp).round().max(0.0) as i64,
            (clip.min.y * ppp).round().max(0.0) as i64,
            ((clip.max.x * ppp).round() as i64).min(width as i64),
            ((clip.max.y * ppp).round() as i64).min(height as i64),
        ];
        let texture = drawn.textures.get(&mesh.texture_id);
        triangles(&mut canvas, &mesh, texture, ppp, clip);
    }
    canvas
}

/// Subpixel steps per pixel: vertices snap to this grid, so the edge tests
/// below are exact integer arithmetic.
const SUBPIXEL: f64 = 256.0;

fn triangles(
    canvas: &mut Canvas,
    mesh: &Mesh,
    texture: Option<&egui::ColorImage>,
    ppp: f32,
    clip: [i64; 4],
) {
    for triangle in mesh.indices.as_chunks::<3>().0 {
        let mut v = [
            &mesh.vertices[triangle[0] as usize],
            &mesh.vertices[triangle[1] as usize],
            &mesh.vertices[triangle[2] as usize],
        ];
        let snap = |value: f32| (f64::from(value * ppp) * SUBPIXEL).round() as i64;
        let mut p = v.map(|vertex| (snap(vertex.pos.x), snap(vertex.pos.y)));
        let mut area = edge(p[0], p[1], p[2]);
        if area == 0 {
            continue;
        }
        // One winding, so every edge's inside is on the same side.
        if area < 0 {
            v.swap(1, 2);
            p.swap(1, 2);
            area = -area;
        }
        let pixel = |value: i64, floor: bool| {
            let pixels = value as f64 / SUBPIXEL;
            (if floor { pixels.floor() } else { pixels.ceil() }) as i64
        };
        let min_x = pixel(p.iter().map(|p| p.0).min().unwrap_or(0), true).max(clip[0]);
        let max_x = pixel(p.iter().map(|p| p.0).max().unwrap_or(0), false).min(clip[2]);
        let min_y = pixel(p.iter().map(|p| p.1).min().unwrap_or(0), true).max(clip[1]);
        let max_y = pixel(p.iter().map(|p| p.1).max().unwrap_or(0), false).min(clip[3]);
        let colours = v.map(|vertex| vertex.color.to_array().map(|c| f32::from(c) / 255.0));
        // A pixel centre exactly on an edge two triangles share belongs to
        // one of them (the top-left rule), so a mesh's triangles cover
        // each pixel once: no seams, no doubled feathering.
        let owns = |a: (i64, i64), b: (i64, i64)| {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            dy < 0 || (dy == 0 && dx > 0)
        };
        let bias = [
            i64::from(!owns(p[1], p[2])),
            i64::from(!owns(p[2], p[0])),
            i64::from(!owns(p[0], p[1])),
        ];
        let half = (SUBPIXEL / 2.0) as i64;
        let step = SUBPIXEL as i64;
        for y in min_y..max_y {
            for x in min_x..max_x {
                let centre = (x * step + half, y * step + half);
                let e = [
                    edge(p[1], p[2], centre),
                    edge(p[2], p[0], centre),
                    edge(p[0], p[1], centre),
                ];
                if (0..3).any(|i| e[i] - bias[i] < 0) {
                    continue;
                }
                let w = e.map(|e| (e as f64 / area as f64) as f32);
                let mut colour = [0.0; 4];
                for (channel, value) in colour.iter_mut().enumerate() {
                    *value = w[0] * colours[0][channel]
                        + w[1] * colours[1][channel]
                        + w[2] * colours[2][channel];
                }
                if let Some(texture) = texture {
                    let u = w[0] * v[0].uv.x + w[1] * v[1].uv.x + w[2] * v[2].uv.x;
                    let t = w[0] * v[0].uv.y + w[1] * v[1].uv.y + w[2] * v[2].uv.y;
                    let texel = sample(texture, u, t);
                    for channel in 0..4 {
                        colour[channel] *= texel[channel];
                    }
                }
                let alpha = colour[3];
                if alpha <= 0.0 && colour[..3].iter().all(|c| *c <= 0.0) {
                    continue;
                }
                let pixel = &mut canvas.pixels[y as usize * canvas.width + x as usize];
                for channel in 0..4 {
                    pixel[channel] = colour[channel] + pixel[channel] * (1.0 - alpha);
                }
            }
        }
    }
}

fn edge(a: (i64, i64), b: (i64, i64), c: (i64, i64)) -> i64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// The texture's premultiplied colour at `u`, `v`, bilinearly.
fn sample(texture: &egui::ColorImage, u: f32, v: f32) -> [f32; 4] {
    let [w, h] = texture.resolution();
    let x = (u * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
    let y = (v * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let texel = |x: usize, y: usize| texture[(x, y)].to_array().map(|c| f32::from(c) / 255.0);
    let (a, b, c, d) = (texel(x0, y0), texel(x1, y0), texel(x0, y1), texel(x1, y1));
    let mut out = [0.0; 4];
    for channel in 0..4 {
        let top = a[channel] + (b[channel] - a[channel]) * fx;
        let bottom = c[channel] + (d[channel] - c[channel]) * fx;
        out[channel] = top + (bottom - top) * fy;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A half-transparent quad split along a diagonal that runs through
    /// pixel centres: each pixel is painted once, so none is lighter (a
    /// seam) or darker (painted twice) than the rest.
    #[test]
    fn triangles_sharing_an_edge_cover_each_pixel_once() {
        let mut mesh = Mesh::default();
        let colour = egui::Color32::from_black_alpha(128);
        for pos in [(0.0, 0.0), (7.0, 0.0), (7.0, 7.0), (0.0, 7.0)] {
            mesh.colored_vertex(egui::pos2(pos.0, pos.1), colour);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        let mut canvas = Canvas {
            width: 14,
            height: 14,
            pixels: vec![[1.0, 1.0, 1.0, 1.0]; 14 * 14],
        };
        // At 2x the diagonal crosses pixel centres exactly.
        triangles(&mut canvas, &mesh, None, 2.0, [0, 0, 14, 14]);
        let first = canvas.pixels[0];
        assert!(first[0] < 0.6 && first[0] > 0.4, "{first:?}");
        for (index, pixel) in canvas.pixels.iter().enumerate() {
            assert!(
                (pixel[0] - first[0]).abs() < 1e-4,
                "pixel {index}: {pixel:?} against {first:?}"
            );
        }
    }
}
