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

#[test]
fn a_dialogs_header_stands_a_section_apart_from_its_body() {
    use crate::{Dialog, Field, Form, Input};
    let mut failures = Failures::default();
    for (look_name, look) in LOOKS {
        let look = look();
        let spacing = look.light.spacing;
        let (_, frame) = super::draw(&look, 1.0, |ui| {
            let mut open = true;
            let mut text = String::new();
            Dialog::new("spaced")
                .title("New issue")
                .description("Describe what happened.")
                .show(&ui.ctx().clone(), &mut open, |ui| {
                    Form::vertical().show(ui, |form| {
                        form.field(Field::new().label("Summary"), |ui| {
                            ui.add(Input::new(&mut text));
                        });
                    });
                });
        });
        let (Some(description), Some(label)) =
            (frame.text("Describe what happened."), frame.text("Summary"))
        else {
            failures.check(false, || {
                format!("Dialog in {look_name}: its text was not drawn")
            });
            continue;
        };
        let gap = frame.text_rect(label).top() - frame.text_rect(description).bottom();
        // shadcn's `gap-4` between its header and its content, scaled to
        // the look as the gap between a surface's sections.
        failures.check(super::near(gap, spacing.xlarge), || {
            format!(
                "Dialog in {look_name}: {gap} from the description to the body, not {}",
                spacing.xlarge
            )
        });
        let row_gap = look.light.metrics.form_row_gaps[crate::Size::Medium as usize];
        failures.check(gap >= row_gap + spacing.xsmall, || {
            format!(
                "Dialog in {look_name}: {gap} under the header, too close to a form row's {row_gap}"
            )
        });
    }
    failures.finish("dialog header gap");
}

/// How far below an alert's description its OK button's text starts,
/// with `add_body` between them.
fn description_to_ok(look: &crate::Look, add_body: fn(&mut egui::Ui)) -> Option<f32> {
    let (_, frame) = super::draw(look, 1.0, |ui| {
        let mut open = true;
        crate::AlertDialog::new("spaced")
            .title("Title")
            .description("Description")
            .show_with_body(&ui.ctx().clone(), &mut open, add_body);
    });
    let description = frame.text_rect(frame.text("Description")?);
    let ok = frame.text_rect(frame.text("OK")?);
    Some(ok.top() - description.bottom())
}

#[test]
fn an_empty_dialog_body_takes_no_header_gap() {
    let mut failures = Failures::default();
    for (look_name, look) in LOOKS {
        let look = look();
        let spacing = look.light.spacing;
        let empty = description_to_ok(&look, |_| {});
        let body = description_to_ok(&look, |ui| {
            ui.allocate_exact_size(egui::vec2(10.0, 20.0), egui::Sense::hover());
        });
        let (Some(empty), Some(body)) = (empty, body) else {
            failures.check(false, || {
                format!("Alert in {look_name}: its text was not drawn")
            });
            continue;
        };
        // A body brings itself and the header's gap (the group gap, as
        // it is no form); no body brings neither, so an alert's buttons
        // stay under its text.
        let expected = 20.0 + spacing.large - spacing.small;
        failures.check(super::near(body - empty, expected), || {
            format!(
                "Alert in {look_name}: a 20-point body moved the buttons {}, not {expected}",
                body - empty
            )
        });
    }
    failures.finish("empty dialog body");
}

/// How far below a dialog's description `first` starts, drawn with
/// `add_body`.
fn description_to(
    look: &crate::Look,
    first: &str,
    add_body: impl Fn(&mut egui::Ui),
) -> Option<f32> {
    let (_, frame) = super::draw(look, 1.0, |ui| {
        let mut open = true;
        crate::Dialog::new("text body")
            .title("Delete order?")
            .description("It cannot be undone.")
            .show(&ui.ctx().clone(), &mut open, &add_body);
    });
    let description = frame.text_rect(frame.text("It cannot be undone.")?);
    Some(frame.text_rect(frame.text(first)?).top() - description.bottom())
}

#[test]
fn text_under_a_dialogs_header_stands_a_group_apart() {
    use crate::{Field, Form, Input, Label};
    let mut failures = Failures::default();
    for (look_name, look) in LOOKS {
        let look = look();
        let spacing = look.light.spacing;
        // A confirmation's sentences read on from the description:
        // shadcn's `gap-4` under the header, the look's group gap.
        let text = description_to(&look, "The order is removed.", |ui| {
            ui.add(Label::new("The order is removed."));
        });
        failures.check(
            text.is_some_and(|gap| super::near(gap, spacing.large)),
            || {
                format!(
                    "Dialog in {look_name}: {text:?} from the description to its text, not {}",
                    spacing.large
                )
            },
        );
        // Text before a form keeps the group gap: the form is not what
        // starts the body.
        let mixed = description_to(&look, "Check the email first.", |ui| {
            ui.add(Label::new("Check the email first."));
            let mut text = String::new();
            Form::vertical().show(ui, |form| {
                form.field(Field::new().label("Email"), |ui| {
                    ui.add(Input::new(&mut text));
                });
            });
        });
        failures.check(mixed.is_some_and(|gap| super::near(gap, spacing.large)), || {
            format!(
                "Dialog in {look_name}: {mixed:?} from the description to text before a form, not {}",
                spacing.large
            )
        });
    }
    failures.finish("dialog text body gap");
}
