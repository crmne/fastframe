//! Infrastructure the controls share: the focus ring, reduced motion,
//! repaint pacing and wheel notches.

use std::time::Duration;

use eframe::egui;
use egui::{CornerRadius, Rect, Sense, Ui, pos2, vec2};
use fastframe_ui::{Icon, Toggle};

use super::kit::{self, Palette, RADIUS, regular, semibold};
use crate::stories::{Story, section};

pub(crate) struct State {
    focused_once: bool,
    reduced: bool,
    parted: bool,
    rate: Option<u32>,
    /// When the last frames were drawn, newest last, for a frame rate.
    frames: [f64; 64],
    frame: usize,
    volume: f32,
    notches: i32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            focused_once: false,
            reduced: false,
            parted: false,
            rate: Some(30),
            frames: [f64::NEG_INFINITY; 64],
            frame: 0,
            volume: 0.6,
            notches: 0,
        }
    }
}

fn state(state: &mut crate::stories::State) -> &mut State {
    &mut state.specimens.spotifast.infra
}

// Focus ring -------------------------------------------------------------

pub(super) const FOCUS_RING: Story = Story {
    name: "Focus ring",
    slug: "spotifast-focus-ring",
    description: "A two-point ring outside a focused control that never moves the layout and scrolls the control into view when it gains focus, drawn by every custom control. From Spotifast, theme.rs:559.",
    show: show_focus_ring,
};

fn show_focus_ring(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    section(ui, "Press Tab to move between them", |ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        let chip = kit::soft_button(ui, &palette, Some(Icon::Heart), "Liked songs", false);
        if !state.focused_once {
            chip.request_focus();
            state.focused_once = true;
        }
        kit::soft_button(ui, &palette, None, "Albums", true);
        kit::icon_button(
            ui,
            Icon::Heart,
            20.0,
            palette.secondary,
            palette.text,
            "Like",
        );
        kit::icon_button(
            ui,
            Icon::Ellipsis,
            20.0,
            palette.secondary,
            palette.text,
            "More",
        );
        kit::circle_button(ui, &palette, Icon::Play, 48.0, "Play");
        let (rect, row) = ui.allocate_exact_size(vec2(240.0, 48.0), Sense::click());
        if ui.rect_contains_pointer(rect) || row.has_focus() {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(6),
                palette
                    .surface_hover
                    .gamma_multiply(if palette.dark { 0.7 } else { 1.0 }),
            );
        }
        kit::paint_song(ui, &palette, rect, 2);
        kit::focus_ring(ui, &row);
    });
}

// Reduced motion ---------------------------------------------------------

pub(super) const REDUCED_MOTION: Story = Story {
    name: "Reduced motion",
    slug: "spotifast-reduced-motion",
    description: "Follows the desktop's animation setting: egui's easing and scrolling turn off and every animation of the app's own shows where it ends at once. From Spotifast, motion.rs:58.",
    show: show_reduced_motion,
};

/// egui's easing time for hover, expansion and similar changes.
const ANIMATION_TIME: f32 = 0.12;

fn show_reduced_motion(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    section(ui, "Reduce motion", |ui| {
        ui.add(Toggle::without_label(&mut state.reduced));
        kit::text(
            ui,
            "Stands in for the desktop's setting, for the examples below.",
            regular(13.0),
            palette.secondary,
        );
    });
    section(ui, "Rows parting, the tint and egui's own easing", |ui| {
        ui.vertical(|ui| {
            ui.scope(|ui| {
                // The app's `motion::apply`, here for one part of the page.
                ui.style_mut().animation_time = if state.reduced { 0.0 } else { ANIMATION_TIME };
                ui.style_mut().scroll_animation = if state.reduced {
                    egui::style::ScrollAnimation::none()
                } else {
                    egui::style::ScrollAnimation::default()
                };
                let label = if state.parted {
                    "Close the gap"
                } else {
                    "Part the rows"
                };
                if kit::soft_button(ui, &palette, None, label, false).clicked() {
                    state.parted = !state.parted;
                }
                ui.add_space(8.0);
                ui.set_max_width(420.0);
                let seconds = |seconds: f32| if state.reduced { 0.0 } else { seconds };
                for index in 0..4 {
                    let shift = ui.ctx().animate_value_with_time(
                        ui.scope_id().with(("reduced-shift", index)),
                        match (state.parted, index < 2) {
                            (false, _) => 0.0,
                            (true, true) => -4.0,
                            (true, false) => 4.0,
                        },
                        seconds(0.12),
                    );
                    kit::song_row(
                        ui,
                        &palette,
                        ui.scope_id().with(("reduced-row", index)),
                        index + 4,
                        48.0,
                        shift,
                        Sense::hover(),
                    );
                }
                ui.add_space(10.0);
                let tint = ui.ctx().animate_value_with_time(
                    ui.scope_id().with("reduced-tint"),
                    if state.parted { 1.0 } else { 0.0 },
                    seconds(0.45),
                );
                let (rect, _) = ui.allocate_exact_size(vec2(420.0, 40.0), Sense::hover());
                let fill = palette
                    .surface
                    .lerp_to_gamma(kit::blend(palette.surface, kit::art_color(0), 0.5), tint);
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(RADIUS), fill);
                ui.add_space(10.0);
                egui::CollapsingHeader::new("egui's own easing: a collapsing header")
                    .id_salt("spotifast-reduced-collapsing")
                    .show(ui, |ui| {
                        kit::text(
                            ui,
                            "Opens at once under reduced motion.",
                            regular(13.0),
                            palette.secondary,
                        );
                    });
            });
        });
    });
}

// Repaint pacing ---------------------------------------------------------

pub(super) const REPAINT_PACING: Story = Story {
    name: "Repaint pacing",
    slug: "spotifast-repaint-pacing",
    description: "Animations asked for on a fixed beat at a chosen rate, correcting the one predicted frame egui takes off every delayed repaint, and asking for nothing when hidden. From Spotifast, theme.rs:873.",
    show: show_repaint_pacing,
};

fn repaint_after(ctx: &egui::Context, interval: Duration) {
    let predicted = ctx.input(|input| input.predicted_dt);
    ctx.request_repaint_after(interval + Duration::from_secs_f32(predicted));
}

fn next_beat(due: f64, now: f64, interval: f64) -> f64 {
    if now + 0.001 < due {
        due
    } else if now - due > interval {
        now + interval
    } else {
        due + interval
    }
}

fn visualiser_frame(ctx: &egui::Context, rate: Option<u32>) {
    let Some(rate) = rate else {
        return;
    };
    if rate == 0 {
        ctx.request_repaint();
        return;
    }
    let interval = 1.0 / f64::from(rate);
    let id = egui::Id::unique("spotifast-specimen-frame-due");
    let now = ctx.input(|input| input.time);
    let pass = ctx.cumulative_pass_nr();
    let (mut due, seen) = ctx
        .data(|data| data.get_temp::<(f64, u64)>(id))
        .unwrap_or((now, u64::MAX));
    if seen != pass {
        due = next_beat(due, now, interval);
    }
    ctx.data_mut(|data| data.insert_temp(id, (due, pass)));
    let wait = due - now;
    if wait <= 0.0 {
        ctx.request_repaint();
    } else {
        repaint_after(ctx, Duration::from_secs_f64(wait));
    }
}

fn show_repaint_pacing(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    let now = ui.input(|input| input.time);
    state.frames[state.frame % state.frames.len()] = now;
    state.frame += 1;
    let drawn = state
        .frames
        .iter()
        .filter(|&&time| now - time < 1.0)
        .count();
    section(ui, "Rate", |ui| {
        for (label, rate) in [
            ("Display rate", Some(0)),
            ("30 fps", Some(30)),
            ("15 fps", Some(15)),
            ("Hidden", None),
        ] {
            if kit::soft_button(ui, &palette, None, label, state.rate == rate).clicked() {
                state.rate = rate;
            }
        }
    });
    section(ui, "A moving visualiser on that beat", |ui| {
        ui.vertical(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(420.0, 64.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(RADIUS), palette.panel);
            let t = now as f32;
            let bars = 24;
            let width = (rect.width() - 16.0) / bars as f32;
            for bar in 0..bars {
                let level = 0.5
                    + 0.45
                        * (bar as f32 * 0.7 + t * 6.0).sin()
                        * (t * 1.7 + bar as f32 * 0.3).cos();
                let left = rect.left() + 8.0 + bar as f32 * width;
                let top = rect.bottom() - 6.0 - level * (rect.height() - 12.0);
                ui.painter().rect_filled(
                    Rect::from_min_max(
                        pos2(left, top),
                        pos2(left + width - 3.0, rect.bottom() - 6.0),
                    ),
                    2.0,
                    palette.accent,
                );
            }
            ui.add_space(6.0);
            let shown = drawn.min(state.frames.len());
            let mut line = String::with_capacity(48);
            use std::fmt::Write as _;
            let _ = write!(line, "{shown} frames drawn in the last second");
            if shown == state.frames.len() {
                line.push_str(" or more");
            }
            kit::text(ui, line, semibold(13.0), palette.text);
            kit::text(
                ui,
                "Moving the pointer draws extra frames, as it does in the app.",
                regular(12.5),
                palette.secondary,
            );
        });
    });
    visualiser_frame(ui.ctx(), state.rate);
}

// Wheel notches ----------------------------------------------------------

pub(super) const WHEEL_NOTCHES: Story = Story {
    name: "Wheel notches",
    slug: "spotifast-wheel-notches",
    description: "Wheel turns counted as whole notches, one per mouse detent however many lines the system makes of it, with trackpad points adding up to the same steps. From Spotifast, ui/widgets.rs:3255.",
    show: show_wheel_notches,
};

fn wheel_notches(ui: &Ui, response: &egui::Response) -> i32 {
    const NOTCH: f32 = 50.0;
    if !response.hovered() {
        return 0;
    }
    let (lines, points) = ui.input(|input| {
        let mut lines = 0.0f32;
        let mut points = 0.0f32;
        for event in &input.events {
            if let egui::Event::MouseWheel { unit, delta, .. } = event {
                match unit {
                    egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => {
                        lines += if delta.y.abs() >= 1.0 {
                            delta.y.signum()
                        } else {
                            delta.y
                        };
                    }
                    egui::MouseWheelUnit::Point => points += delta.y,
                }
            }
        }
        (lines, points)
    });
    let id = response.id.with("wheel");
    let total = ui.data(|data| data.get_temp::<f32>(id)).unwrap_or(0.0) + points + lines * NOTCH;
    let notches = (total / NOTCH).trunc();
    ui.data_mut(|data| data.insert_temp(id, total - notches * NOTCH));
    notches as i32
}

fn show_wheel_notches(ui: &mut Ui, all: &mut crate::stories::State) {
    let palette = Palette::of(ui);
    let state = state(all);
    section(ui, "Turn the wheel over the volume", |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let icon = if state.volume == 0.0 {
                    Icon::VolumeOff
                } else {
                    Icon::Volume
                };
                ui.add(icon.size(20.0).color(palette.secondary));
                let (rect, response) = ui.allocate_exact_size(vec2(240.0, 24.0), Sense::hover());
                let notches = wheel_notches(ui, &response);
                if notches != 0 {
                    state.notches += notches;
                    state.volume = (state.volume + notches as f32 * 0.05).clamp(0.0, 1.0);
                }
                let track = Rect::from_center_size(rect.center(), vec2(rect.width(), 4.0));
                ui.painter().rect_filled(track, 2.0, palette.surface_active);
                let filled = Rect::from_min_max(
                    track.min,
                    pos2(track.left() + track.width() * state.volume, track.bottom()),
                );
                let fill = if response.hovered() {
                    palette.accent
                } else {
                    palette.text
                };
                ui.painter().rect_filled(filled, 2.0, fill);
                if response.hovered() {
                    ui.painter().circle_filled(
                        pos2(filled.right(), track.center().y),
                        6.0,
                        palette.text,
                    );
                }
            });
            ui.add_space(6.0);
            kit::text(
                ui,
                format!(
                    "{} notches turned, volume {:.0}%",
                    state.notches,
                    state.volume * 100.0
                ),
                regular(13.0),
                palette.secondary,
            );
        });
    });
}
