//! Pixels: at 1x and 2x every control lands on whole pixels, and so do
//! the icons and images inside it, so no edge is drawn half a pixel wide
//! and blurred.

use egui::{Pos2, Shape};

use super::controls::{controls, with_icons};
use super::{Failures, LOOKS, SIZES, draw};

/// Whether `value` points is a whole number of pixels at `ppp`.
fn on_grid(value: f32, ppp: f32) -> bool {
    let pixels = value * ppp;
    (pixels - pixels.round()).abs() < 0.01
}

fn pos_on_grid(pos: Pos2, ppp: f32) -> bool {
    on_grid(pos.x, ppp) && on_grid(pos.y, ppp)
}

#[test]
fn controls_and_their_icons_sit_on_whole_pixels() {
    let mut failures = Failures::default();
    let mut checks = 0;
    for (look_name, look) in LOOKS {
        let look = look();
        for ppp in [1.0, 2.0] {
            for size in SIZES {
                let shown = controls()
                    .into_iter()
                    .map(|control| (control.name, control.show))
                    .chain(
                        with_icons()
                            .into_iter()
                            .map(|control| (control.name, control.show)),
                    );
                for (name, show) in shown {
                    let (rect, frame) = draw(&look, ppp, |ui| show(ui, size));
                    let what = || format!("{name} in {look_name} at {size:?}, {ppp}x");
                    checks += 1;
                    failures.check(
                        pos_on_grid(rect.min, ppp) && pos_on_grid(rect.max, ppp),
                        || format!("{}: at {rect:?}, off the pixel grid", what()),
                    );
                    for shape in &frame.shapes {
                        // An image: a rectangle with a texture, which egui
                        // does not round.
                        if let Shape::Rect(image) = shape
                            && image.brush.is_some()
                        {
                            checks += 1;
                            failures.check(
                                pos_on_grid(image.rect.min, ppp)
                                    && pos_on_grid(image.rect.max, ppp),
                                || {
                                    format!(
                                        "{}: an icon at {:?}, off the pixel grid",
                                        what(),
                                        image.rect
                                    )
                                },
                            );
                        }
                    }
                }
            }
        }
    }
    eprintln!("pixels: {checks} checks");
    failures.finish("pixel");
}
