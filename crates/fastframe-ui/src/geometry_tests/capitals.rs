//! Capitals: a settings row's title and an alert's one line of text sit
//! with their capitals on the middle of what they line up with (the row's
//! control, the alert's box), in every look at 1x and 2x, as the
//! controls' labels do.

use egui::{Rect, Shape, Ui};

use super::{Failures, Frame, LOOKS, draw, near};
use crate::{Alert, Button, SettingItem, Settings, Toggle, alert_styles};

/// One case of the table: a component reading `label`, whose capitals
/// must sit on the middle of the rect `show` returns, or of the smallest
/// filled box round the label when it returns none.
struct Case {
    name: &'static str,
    show: fn(&mut Ui) -> Option<Rect>,
    label: &'static str,
}

/// A settings row titled "Dark mode" beside `control`, returning the
/// control's rect.
fn settings_row(ui: &mut Ui, control: fn(&mut Ui) -> Rect) -> Option<Rect> {
    let mut rect = None;
    Settings::new("settings").show(ui, |settings| {
        settings.page("General", |page| {
            page.group("Appearance", |group| {
                group.item(SettingItem::new("Dark mode"), |ui| {
                    rect = Some(control(ui));
                });
            });
        });
    });
    rect
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "Settings row beside a switch",
            show: |ui| {
                settings_row(ui, |ui| {
                    let mut on = false;
                    ui.add(Toggle::without_label(&mut on)).rect
                })
            },
            label: "Dark mode",
        },
        Case {
            name: "Settings row beside a button",
            show: |ui| settings_row(ui, |ui| ui.add(Button::new("Edit")).rect),
            label: "Dark mode",
        },
        Case {
            name: "Alert",
            show: |ui| {
                Alert::new("Saved").show(ui);
                None
            },
            label: "Saved",
        },
        Case {
            name: "Closable alert",
            show: |ui| {
                Alert::new("Saved").closable().show(ui);
                None
            },
            label: "Saved",
        },
        Case {
            name: "Banner",
            show: |ui| {
                Alert::new("Saved").style(&alert_styles::Banner).show(ui);
                None
            },
            label: "Saved",
        },
        Case {
            name: "Callout",
            show: |ui| {
                Alert::new("Saved").style(&alert_styles::Callout).show(ui);
                None
            },
            label: "Saved",
        },
    ]
}

/// The smallest box round `inner` that is filled or outlined, not a
/// shadow: an alert's.
fn box_around(frame: &Frame, inner: Rect) -> Option<Rect> {
    frame
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(rect)
                if rect.blur_width == 0.0 && (rect.fill.a() > 0 || rect.stroke.width > 0.0) =>
            {
                Some(rect.rect)
            }
            _ => None,
        })
        .filter(|rect| rect.contains_rect(inner) && *rect != inner)
        .min_by(|a, b| a.area().total_cmp(&b.area()))
}

#[test]
fn rows_and_alerts_centre_their_text_on_its_capitals() {
    let mut failures = Failures::default();
    let mut checks = 0;
    for (look_name, look) in LOOKS {
        let look = look();
        for case in cases() {
            for ppp in [1.0, 2.0] {
                let (target, frame) = draw(&look, ppp, case.show);
                let what = || format!("{} in {look_name}, {ppp}x", case.name);
                let Some(text) = frame.text(case.label) else {
                    failures.check(false, || format!("{}: no text {:?}", what(), case.label));
                    continue;
                };
                let label = frame.text_rect(text);
                let Some(target) = target.or_else(|| box_around(&frame, label)) else {
                    failures.check(false, || format!("{}: nothing round its text", what()));
                    continue;
                };
                let centre = frame.cap_centre(text);
                checks += 1;
                failures.check(near(centre, target.center().y), || {
                    format!(
                        "{}: capitals centred at {centre:.2}, the middle is {:.2} ({:+.2})",
                        what(),
                        target.center().y,
                        centre - target.center().y
                    )
                });
            }
        }
    }
    eprintln!("capitals: {checks} checks");
    failures.finish("capitals");
}
