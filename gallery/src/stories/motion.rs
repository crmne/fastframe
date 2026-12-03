use eframe::egui;
use fastframe_ui::{Button, Curve, Label, Speed, TextRole, Toggle, motion, tokens};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Motion",
    slug: "motion",
    description: "The look's motion tokens: three speeds and a set of curves the components animate with, all of them still when the app asks for reduced motion.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    moved: bool,
    still: bool,
}

const TRACK: f32 = 260.0;
const DOT: f32 = 14.0;

/// A track with a dot `t` of the way along it.
fn track(ui: &mut egui::Ui, t: f32) {
    let theme = tokens(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(egui::vec2(TRACK, DOT), egui::Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        egui::Stroke::new(1.0, theme.border),
    );
    let x = rect.left() + DOT / 2.0 + (TRACK - DOT) * t;
    ui.painter().circle_filled(
        egui::pos2(x, rect.center().y),
        DOT / 2.0,
        theme.primary.background,
    );
}

/// The curve drawn over its duration, from 0 at the bottom to 1 at the
/// top.
fn plot(ui: &mut egui::Ui, curve: Curve) {
    let theme = tokens(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(egui::vec2(96.0, 64.0), egui::Sense::hover());
    let inner = rect.shrink2(egui::vec2(0.0, 8.0));
    let painter = ui.painter();
    for y in [inner.top(), inner.bottom()] {
        painter.hline(inner.x_range(), y, egui::Stroke::new(1.0, theme.border));
    }
    let points: Vec<egui::Pos2> = (0..=48)
        .map(|i| {
            let t = i as f32 / 48.0;
            egui::pos2(
                inner.left() + inner.width() * t,
                inner.bottom() - inner.height() * curve.at(t),
            )
        })
        .collect();
    painter.add(egui::Shape::line(
        points,
        egui::Stroke::new(1.5, theme.foreground),
    ));
}

fn controls(ui: &mut egui::Ui, state: &mut State) {
    let label = if state.moved { "Back" } else { "Play" };
    if ui.add(Button::new(label)).clicked() {
        state.moved = !state.moved;
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.motion;
    let muted = tokens(ui.ctx()).muted_foreground;
    section(ui, "Speeds", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            controls(ui, state);
            for (speed, name) in [
                (Speed::Quick, "quick"),
                (Speed::Standard, "standard"),
                (Speed::Slow, "slow"),
            ] {
                ui.horizontal(|ui| {
                    let seconds = tokens(ui.ctx()).shape.motion.seconds(speed);
                    ui.add_sized(
                        [120.0, DOT],
                        Label::new(format!("{name}, {:.0} ms", seconds * 1000.0))
                            .font(TextRole::Caption)
                            .color(muted),
                    );
                    // docs:begin speed
                    let id = ui.scope_id().with(("speed", name));
                    let t = motion::animate_bool(ui, id, state.moved, speed, Curve::EaseOut);
                    // docs:end
                    track(ui, t);
                });
            }
        });
    });

    section(ui, "Curves", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            controls(ui, state);
            for (curve, name) in [
                (Curve::Linear, "linear"),
                (Curve::EaseOut, "ease out"),
                (Curve::EaseInOut, "ease in and out"),
                (Curve::Enter, "enter"),
                (Curve::Spring, "spring"),
            ] {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [120.0, 64.0],
                        Label::new(name).font(TextRole::Caption).color(muted),
                    );
                    plot(ui, curve);
                    ui.add_space(12.0);
                    let id = ui.scope_id().with(("curve", name));
                    let t = motion::animate_bool(ui, id, state.moved, Speed::Slow, curve);
                    track(ui, t);
                });
            }
        });
    });

    section(ui, "Reduced motion", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.horizontal(|ui| {
                controls(ui, state);
                ui.add(Toggle::new(&mut state.still, "Reduce motion"));
            });
            // docs:begin reduced
            // An app that asks for reduced motion sets egui's animation time
            // to zero: `ctx.all_styles_mut(|style| style.animation_time = 0.0)`.
            // Here only this area does.
            ui.scope(|ui| {
                if state.still {
                    ui.style_mut().animation_time = 0.0;
                }
                let id = ui.scope_id().with("reduced");
                let t = motion::animate_bool(ui, id, state.moved, Speed::Slow, Curve::EaseOut);
                track(ui, t);
            });
            // docs:end
        });
    });

    section(ui, "A value gliding to its target", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            controls(ui, state);
            // docs:begin value
            let target = if state.moved { 1.0 } else { 0.0 };
            let t = motion::animate(ui, ui.scope_id().with("value"), target, Speed::Standard);
            // docs:end
            track(ui, t);
        });
    });
}
