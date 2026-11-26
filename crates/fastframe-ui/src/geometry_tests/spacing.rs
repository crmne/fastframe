//! Spacing: every look's spacing scale climbs in whole points, and the
//! gaps components leave between items are steps of it.

use super::{Failures, LOOKS};

#[test]
fn every_looks_spacing_climbs_in_whole_points() {
    let mut failures = Failures::default();
    for (look_name, look) in LOOKS {
        let look = look();
        for shape in [&look.light, &look.dark] {
            let scale = shape.spacing.scale();
            failures.check(scale.windows(2).all(|pair| pair[0] < pair[1]), || {
                format!("{look_name}'s spacing {scale:?} does not climb")
            });
            failures.check(scale.iter().all(|step| step.fract() == 0.0), || {
                format!("{look_name}'s spacing {scale:?} has a step off the pixel grid")
            });
            let controls = shape.controls;
            for size in super::SIZES {
                failures.check(
                    controls.gap(size).fract() == 0.0 && controls.padding(size).fract() == 0.0,
                    || {
                        format!(
                            "{look_name}'s control gap or padding at {size:?} is not whole points"
                        )
                    },
                );
            }
        }
    }
    failures.finish("spacing");
}

#[test]
fn a_dialogs_items_are_a_step_of_the_scale_apart() {
    use crate::{Button, Dialog};
    let mut failures = Failures::default();
    for (look_name, look) in LOOKS {
        let look = look();
        let scale = look.light.spacing.scale();
        let (_, frame) = super::draw(&look, 1.0, |ui| {
            let mut open = true;
            Dialog::new("spaced")
                .title("Title")
                .description("Description")
                .show(&ui.ctx().clone(), &mut open, |ui| {
                    ui.add(Button::new("One"));
                    ui.add(Button::new("Two"));
                });
        });
        let (Some(one), Some(two)) = (frame.text("One"), frame.text("Two")) else {
            failures.check(false, || {
                format!("Dialog in {look_name}: its buttons were not drawn")
            });
            continue;
        };
        let height = look.light.controls.height(crate::Size::Medium);
        let gap = frame.text_rect(two).top() - frame.text_rect(one).top() - height;
        failures.check(scale.iter().any(|step| super::near(*step, gap)), || {
            format!("Dialog in {look_name}: {gap} between its items, not a step of {scale:?}")
        });
    }
    failures.finish("dialog spacing");
}
