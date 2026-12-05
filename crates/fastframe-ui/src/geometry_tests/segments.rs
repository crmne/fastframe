//! Segmented controls (the segmented picker and the segmented tab bar):
//! in every look and size the chosen segment sits inside the track with
//! the track showing all round it, and a segment under the pointer only
//! brightens its label, painting nothing on the track.

use egui::epaint::{ClippedShape, RectShape};
use egui::{Color32, Context, Pos2, RawInput, Rect, Shape, Ui, Widget as _, vec2};

use super::{Failures, LOOKS, SIZES};
use crate::{Picker, Size, TabBar, picker_styles, tab_bar_styles};

/// The least gap between the track's edge and the chosen segment.
const INSET: f32 = 2.0;

/// A control with three segments of the same label, so each takes a third
/// of the bar, the first chosen.
type Control = fn(&mut Ui, Size) -> Rect;

const CONTROLS: [(&str, Control); 2] = [
    ("segmented picker", |ui, size| {
        let mut value = 0;
        Picker::new("segments", &mut value)
            .items([(0, "Aaa"), (1, "Aaa"), (2, "Aaa")])
            .style(&picker_styles::Segmented)
            .size(size)
            .ui(ui)
            .rect
    }),
    ("segmented tab bar", |ui, size| {
        let mut selected = 0;
        TabBar::new("segments", &mut selected)
            .tab("Aaa")
            .tab("Aaa")
            .tab("Aaa")
            .style(&tab_bar_styles::Segmented)
            .size(size)
            .show(ui)
            .response
            .rect
    }),
];

/// What one settled frame painted with the pointer at `pointer`, and the
/// control's rect.
fn paint(
    look: &crate::Look,
    size: Size,
    control: Control,
    pointer: Option<Pos2>,
) -> (Rect, Vec<Shape>) {
    let ctx = Context::default();
    crate::set_look(&ctx, look.clone());
    ctx.global_style_mut(|style| style.animation_time = 0.0);
    let mut rect = Rect::NOTHING;
    let mut shapes = Vec::new();
    for _ in 0..4 {
        let events = pointer.map(egui::Event::PointerMoved).into_iter().collect();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 400.0))),
            events,
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(Rect::from_min_size(
                        Pos2::new(40.0, 40.0),
                        vec2(600.0, 200.0),
                    ))
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            rect = control(&mut child, size);
        });
        output.textures_delta.clear();
        shapes = output.shapes;
    }
    let mut flat = Vec::new();
    for ClippedShape { shape, .. } in shapes {
        flatten(shape, &mut flat);
    }
    (rect, flat)
}

fn flatten(shape: Shape, into: &mut Vec<Shape>) {
    match shape {
        Shape::Vec(shapes) => shapes.into_iter().for_each(|shape| flatten(shape, into)),
        shape => into.push(shape),
    }
}

/// The filled rectangles inside `bar` shorter than it: what stands on the
/// track rather than being a slice of it.
fn surfaces(bar: Rect, shapes: &[Shape]) -> Vec<Rect> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(RectShape {
                rect,
                fill,
                blur_width,
                ..
            }) if *fill != Color32::TRANSPARENT && *blur_width == 0.0 => Some(*rect),
            _ => None,
        })
        .filter(|rect| bar.expand(0.5).contains_rect(*rect) && rect.height() < bar.height() - 1.0)
        .collect()
}

/// The colour each text in `third` of `bar` was painted in.
fn ink(bar: Rect, third: usize, shapes: &[Shape]) -> Vec<Color32> {
    let width = bar.width() / 3.0;
    let slot = Rect::from_min_max(
        bar.min + vec2(width * third as f32, 0.0),
        Pos2::new(bar.min.x + width * (third + 1) as f32, bar.max.y),
    );
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text(text) if slot.contains(text.pos + text.galley.rect.center().to_vec2()) => {
                Some(text.fallback_color)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_chosen_segment_sits_inside_the_track() {
    let mut failures = Failures::default();
    for (look_name, look) in LOOKS {
        let look = look();
        for size in SIZES {
            for (name, control) in CONTROLS {
                let (bar, shapes) = paint(&look, size, control, None);
                let first = Rect::from_min_max(
                    bar.min,
                    Pos2::new(bar.left() + bar.width() / 3.0, bar.bottom()),
                );
                let chosen: Vec<Rect> = surfaces(bar, &shapes)
                    .into_iter()
                    .filter(|rect| first.expand(0.5).contains(rect.center()))
                    .collect();
                failures.check(!chosen.is_empty(), || {
                    format!("{name}, {look_name}, {size:?}: no chosen segment drawn on the track {bar:?}")
                });
                for rect in chosen {
                    let gaps = [
                        rect.top() - bar.top(),
                        bar.bottom() - rect.bottom(),
                        rect.left() - bar.left(),
                    ];
                    failures.check(gaps.iter().all(|gap| *gap >= INSET - 1e-3), || {
                        format!(
                            "{name}, {look_name}, {size:?}: the chosen segment {rect:?} is {gaps:?} from the track {bar:?}, want at least {INSET}"
                        )
                    });
                }
            }
        }
    }
    failures.finish("segment inset");
}

#[test]
fn a_hovered_segment_only_brightens_its_label() {
    let mut failures = Failures::default();
    for (look_name, look) in LOOKS {
        let look = look();
        for (name, control) in CONTROLS {
            let size = Size::Medium;
            let (bar, still) = paint(&look, size, control, None);
            let last = Pos2::new(bar.right() - bar.width() / 6.0, bar.center().y);
            let (_, hovered) = paint(&look, size, control, Some(last));
            let third = Rect::from_min_max(
                Pos2::new(bar.right() - bar.width() / 3.0, bar.top()),
                bar.max,
            );
            let painted: Vec<Rect> = surfaces(bar, &hovered)
                .into_iter()
                .filter(|rect| third.contains(rect.center()))
                .collect();
            failures.check(painted.is_empty(), || {
                format!("{name}, {look_name}: hovering the last segment painted {painted:?} on the track")
            });
            failures.check(ink(bar, 2, &still) != ink(bar, 2, &hovered), || {
                format!("{name}, {look_name}: the hovered segment's label did not brighten")
            });
        }
    }
    failures.finish("segment hover");
}
