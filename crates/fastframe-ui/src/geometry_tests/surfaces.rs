//! Surfaces: a popover's, a dialog's, a sheet's, a notification's, a
//! group box's, an alert's and a settings card's content sits as far in
//! from opposite edges, by the padding its metrics name.

use egui::{Color32, Rect, Shape, Ui, Vec2, vec2};

use super::{Failures, Frame, LOOKS, draw, near};
use crate::{
    Alert, Dialog, GroupBox, Look, Notification, Notifications, Popover, SettingItem, Settings,
    Sheet, Toggle, group_box_styles,
};

/// The colour of the content the tests put on a surface, to find it.
const MARK: Color32 = Color32::from_rgb(1, 2, 3);

/// A block of content as wide as the surface allows, 20 points tall.
fn mark(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, MARK);
}

/// What a surface's padding must be.
#[derive(Clone, Copy)]
enum Padding {
    /// Exactly this, across then down.
    Exactly(Vec2),
    /// Equal on opposite sides, whatever it is.
    Even,
}

/// What is checked down a surface.
#[derive(Clone, Copy)]
#[allow(dead_code, reason = "the reasons are for whoever reads the table")]
enum Down {
    /// As much padding above the content as below.
    Even,
    /// Only the padding above, for the reason given.
    TopOnly(&'static str),
    /// Nothing, for the reason given.
    Unchecked(&'static str),
}

/// One surface: how to draw it with [`mark`] inside, and its padding.
struct Surface {
    name: &'static str,
    show: fn(&mut Ui),
    padding: fn(&Look) -> Padding,
    down: Down,
}

fn surfaces() -> Vec<Surface> {
    vec![
        Surface {
            name: "Popover",
            show: |ui| {
                let trigger = ui.button("Open");
                let mut open = true;
                Popover::new().open(&mut open).show(&trigger, |ui| {
                    ui.set_width(200.0);
                    mark(ui);
                });
            },
            padding: |look| Padding::Exactly(look.light.metrics.popover.padding),
            down: Down::Even,
        },
        Surface {
            name: "Dialog",
            show: |ui| {
                let mut open = true;
                Dialog::new("dialog").show(&ui.ctx().clone(), &mut open, mark);
            },
            padding: |look| Padding::Exactly(look.light.metrics.dialog.padding),
            down: Down::TopOnly(
                "a dialog is at least 96 points tall: short content leaves room below",
            ),
        },
        Surface {
            name: "Sheet",
            show: |ui| {
                let mut open = true;
                Sheet::new("sheet").show(&ui.ctx().clone(), &mut open, mark);
            },
            padding: |look| Padding::Exactly(look.light.metrics.sheet.padding),
            down: Down::Unchecked("a sheet runs the window's height, its header above the body"),
        },
        Surface {
            name: "GroupBox fill",
            show: |ui| {
                GroupBox::new()
                    .style(&group_box_styles::Fill)
                    .show(ui, mark);
            },
            padding: |_| Padding::Even,
            down: Down::Even,
        },
        Surface {
            name: "GroupBox outline",
            show: |ui| {
                GroupBox::new()
                    .style(&group_box_styles::Outline)
                    .show(ui, mark);
            },
            padding: |_| Padding::Even,
            down: Down::Even,
        },
    ]
}

/// The smallest filled or outlined rectangle around `inner` that is not
/// `inner` itself: the surface.
fn surface_around(frame: &Frame, inner: Rect) -> Option<Rect> {
    bordered_surface_around(frame, inner).map(|(rect, _)| rect)
}

/// [`surface_around`], with the width of its border: padding is measured
/// inside it, as CSS's is.
fn bordered_surface_around(frame: &Frame, inner: Rect) -> Option<(Rect, f32)> {
    frame
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            // Not a shadow: those are blurred, and offset downwards.
            Shape::Rect(rect)
                if rect.fill != MARK
                    && rect.blur_width == 0.0
                    && (rect.fill.a() > 0 || rect.stroke.width > 0.0) =>
            {
                Some((rect.rect, rect.stroke.width))
            }
            _ => None,
        })
        .filter(|(rect, _)| rect.contains_rect(inner) && *rect != inner)
        .min_by(|(a, _), (b, _)| a.area().total_cmp(&b.area()))
}

fn marked(frame: &Frame) -> Option<Rect> {
    frame.shapes.iter().find_map(|shape| match shape {
        Shape::Rect(rect) if rect.fill == MARK => Some(rect.rect),
        _ => None,
    })
}

#[test]
fn surfaces_pad_their_content_evenly() {
    let mut failures = Failures::default();
    let mut checks = 0;
    for (look_name, look) in LOOKS {
        let look = look();
        for surface in surfaces() {
            let ((), frame) = draw(&look, 1.0, surface.show);
            let what = || format!("{} in {look_name}", surface.name);
            let Some(content) = marked(&frame) else {
                failures.check(false, || format!("{}: its content was not drawn", what()));
                continue;
            };
            let Some((outer, border)) = bordered_surface_around(&frame, content) else {
                failures.check(false, || {
                    format!("{}: no surface around its content", what())
                });
                continue;
            };
            let outer = outer.shrink(border);
            let left = content.left() - outer.left();
            let right = outer.right() - content.right();
            let top = content.top() - outer.top();
            let bottom = outer.bottom() - content.bottom();
            checks += 1;
            failures.check(near(left, right), || {
                format!(
                    "{}: {left} of padding on the left, {right} on the right",
                    what()
                )
            });
            if let Down::Even = surface.down {
                checks += 1;
                failures.check(near(top, bottom), || {
                    format!("{}: {top} of padding above, {bottom} below", what())
                });
            }
            let top = if let Down::Unchecked(_) = surface.down {
                padding_down(&surface, &look)
            } else {
                top
            };
            if let Padding::Exactly(padding) = (surface.padding)(&look) {
                checks += 1;
                failures.check(near(left, padding.x) && near(top, padding.y), || {
                    format!(
                        "{}: padded {left} across and {top} down, its metrics say {} and {}",
                        what(),
                        padding.x,
                        padding.y
                    )
                });
            }
        }
    }
    eprintln!("surfaces: {checks} checks");
    failures.finish("surface");
}

/// The padding down a surface whose top is not checked: its metrics'.
fn padding_down(surface: &Surface, look: &Look) -> f32 {
    match (surface.padding)(look) {
        Padding::Exactly(padding) => padding.y,
        Padding::Even => 0.0,
    }
}

#[test]
fn notifications_and_alerts_pad_their_text_evenly() {
    let mut failures = Failures::default();
    for (look_name, look) in LOOKS {
        let look = look();
        let padding = look.light.metrics.notification.padding;
        let mut pushed = false;
        let (_, frame) = draw(&look, 1.0, |ui| {
            if !pushed {
                pushed = true;
                Notifications::push(
                    ui.ctx(),
                    Notification::new().message("Saved").autohide(false),
                );
            }
            Notifications::show(ui.ctx());
        });
        if let Some(text) = frame.text("Saved") {
            let label = frame.text_rect(text);
            if let Some(outer) = surface_around(&frame, label) {
                let left = label.left() - outer.left();
                failures.check(near(left, padding.x), || {
                    format!(
                        "Notification in {look_name}: text {left} in, its metrics say {}",
                        padding.x
                    )
                });
            } else {
                failures.check(false, || format!("Notification in {look_name}: no surface"));
            }
        } else {
            failures.check(false, || format!("Notification in {look_name}: not shown"));
        }

        let (_, frame) = draw(&look, 1.0, |ui| {
            Alert::new("Saved").show(ui);
        });
        if let Some(text) = frame.text("Saved") {
            let label = frame.text_rect(text);
            if let Some(outer) = surface_around(&frame, label) {
                // An egui label: its text box is centred, as egui centres
                // one.
                let centre = label.center().y;
                failures.check(near(centre, outer.center().y), || {
                    format!(
                        "Alert in {look_name}: one line of text centred at {centre:.2}, its box at {:.2}",
                        outer.center().y
                    )
                });
            } else {
                failures.check(false, || format!("Alert in {look_name}: no surface"));
            }
        }
    }
    failures.finish("notification and alert");
}

#[test]
fn a_settings_row_lines_its_title_up_with_its_control() {
    let mut failures = Failures::default();
    for (look_name, look) in LOOKS {
        let look = look();
        let (control, frame) = draw(&look, 1.0, |ui| {
            let mut control = Rect::NOTHING;
            let mut on = false;
            Settings::new("settings").show(ui, |settings| {
                settings.page("General", |page| {
                    page.group("Appearance", |group| {
                        group.item(SettingItem::new("Dark mode"), |ui| {
                            control = ui.add(Toggle::without_label(&mut on)).rect;
                        });
                    });
                });
            });
            control
        });
        let what = || format!("Settings row in {look_name}");
        let Some(text) = frame.text("Dark mode") else {
            failures.check(false, || format!("{}: no title", what()));
            continue;
        };
        let title = frame.text_rect(text);
        // An egui label: its text box is centred, as egui centres one.
        let centre = title.center().y;
        failures.check(near(centre, control.center().y), || {
            format!(
                "{}: title centred at {centre:.2}, its control at {:.2}",
                what(),
                control.center().y
            )
        });
        // A look whose group boxes are plain draws no card.
        if let Some(card) = surface_around(&frame, title.union(control)) {
            let (left, right) = (title.left() - card.left(), card.right() - control.right());
            failures.check(near(left, right), || {
                format!(
                    "{}: {left} before the title, {right} after the control",
                    what()
                )
            });
        }
    }
    failures.finish("settings row");
}
