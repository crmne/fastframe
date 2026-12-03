//! Drag and drop: a ghost beside the pointer, drop targets that light up,
//! and lists whose rows drag to a new place.

use eframe::egui;
use egui::{Frame, Sense, Stroke, StrokeKind, vec2};
use fastframe_ui::{
    DragGhost, DragStyle, DropConfiguration, DropState, List, ListState, ResponseExt, Tokens,
    UiExt, drag_styles, tokens,
};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Drag and drop",
    slug: "drag-and-drop",
    description: "Drag anything with a ghost of it beside the pointer, drop it on targets that light up, and drag a list's rows to a new place, the list scrolling at its edges.",
    show,
};

/// A tone dragged onto a slot.
struct Tone(&'static str);

const TONES: [&str; 3] = ["Glass Lead", "Amber Crunch", "Desert Fuzz"];

/// Slots: their name, and whether they are locked.
const SLOTS: [(&str, bool); 3] = [("01A", false), ("01B", false), ("02A Factory", true)];

const QUEUE: [&str; 14] = [
    "Lantern Season",
    "Paper Harbour",
    "Slow Engine",
    "Glass Lead",
    "Amber Crunch",
    "Desert Fuzz",
    "Late Night Wash",
    "Octave Bloom",
    "Paper Tiger",
    "Slow Swell",
    "Tin Roof",
    "Clean Room",
    "Fresh and Bright",
    "Sunday Garden",
];

pub(crate) struct State {
    slots: [Option<&'static str>; SLOTS.len()],
    styled: [Option<&'static str>; SLOTS.len()],
    own: [Option<&'static str>; SLOTS.len()],
    queue: Vec<&'static str>,
    list: ListState,
    short: Vec<&'static str>,
    short_list: ListState,
}

impl Default for State {
    fn default() -> Self {
        Self {
            slots: [None; SLOTS.len()],
            styled: [None; SLOTS.len()],
            own: [None; SLOTS.len()],
            queue: QUEUE.to_vec(),
            list: ListState::default(),
            short: QUEUE[..5].to_vec(),
            short_list: ListState::default(),
        }
    }
}

/// Tones to drag, and slots to drop them on; the locked slot refuses.
fn tones_and_slots(ui: &mut egui::Ui, slots: &mut [Option<&'static str>; 3]) {
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            for tone in TONES {
                let chip = Frame::new()
                    .stroke(Stroke::new(1.0, tokens(ui.ctx()).border))
                    .corner_radius(tokens(ui.ctx()).shape.radius)
                    .inner_margin(egui::Margin::symmetric(10, 4))
                    .show(ui, |ui| ui.label(tone))
                    .response
                    .interact(Sense::drag());
                let _ = chip.draggable(Tone(tone), |ui| {
                    ui.label(tone);
                });
            }
        });
        ui.add_space(8.0);
        for (index, (slot, locked)) in SLOTS.iter().enumerate() {
            let (rect, target) =
                ui.allocate_exact_size(vec2(ui.available_width().min(360.0), 32.0), Sense::hover());
            let shown = slots[index].unwrap_or("Empty");
            ui.painter().text(
                rect.left_center() + vec2(12.0, 0.0),
                egui::Align2::LEFT_CENTER,
                format!("{slot}   {shown}"),
                egui::FontId::proportional(14.0),
                tokens(ui.ctx()).foreground,
            );
            if let Some(tone) = target.drop_target_if::<Tone>(ui, |_| !locked) {
                slots[index] = Some(tone.0);
            }
        }
    });
}

/// A style of your own: a pill of a ghost in the primary colour, and a
/// ring round the slot under the pointer.
struct Ring;

impl DragStyle for Ring {
    fn ghost_frame(&self, theme: &Tokens) -> Frame {
        Frame::new()
            .fill(theme.primary.background)
            .corner_radius(theme.shape.radius_lg * 2.0)
            .inner_margin(egui::Margin::symmetric(12, 4))
    }

    fn paint_drop(&self, ui: &egui::Ui, target: &DropConfiguration) {
        let theme = tokens(ui.ctx());
        if target.state.hovered && !target.state.refused {
            target.painter().rect_stroke(
                target.rect,
                target.rect.height() / 2.0,
                Stroke::new(2.0, theme.primary.background),
                StrokeKind::Inside,
            );
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.drag_and_drop;

    section(ui, "Drag ghost", |ui| {
        // docs:begin ghost
        DragGhost::new().show(ui, |ui| {
            ui.label("Lantern Season");
        });
        DragGhost::new().show(ui, |ui| {
            ui.label("Paper Harbour + 2 more");
        });
        // docs:end
    });

    section(ui, "Drop targets", |ui| {
        let slots = &mut state.slots;
        // docs:begin targets
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                for tone in TONES {
                    let chip = Frame::new()
                        .stroke(Stroke::new(1.0, tokens(ui.ctx()).border))
                        .corner_radius(tokens(ui.ctx()).shape.radius)
                        .inner_margin(egui::Margin::symmetric(10, 4))
                        .show(ui, |ui| ui.label(tone))
                        .response
                        .interact(Sense::drag());
                    let _ = chip.draggable(Tone(tone), |ui| {
                        ui.label(tone);
                    });
                }
            });
            ui.add_space(8.0);
            for (index, (slot, locked)) in SLOTS.iter().enumerate() {
                let (rect, target) = ui.allocate_exact_size(
                    vec2(ui.available_width().min(360.0), 32.0),
                    Sense::hover(),
                );
                let shown = slots[index].unwrap_or("Empty");
                ui.painter().text(
                    rect.left_center() + vec2(12.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    format!("{slot}   {shown}"),
                    egui::FontId::proportional(14.0),
                    tokens(ui.ctx()).foreground,
                );
                if let Some(tone) = target.drop_target_if::<Tone>(ui, |_| !locked) {
                    slots[index] = Some(tone.0);
                }
            }
        });
        // docs:end
    });

    section(ui, "Reorder a list", |ui| {
        // docs:begin reorder
        ui.vertical(|ui| {
            ui.set_width(360.0);
            let queue = &state.queue;
            let response = List::new(&mut state.list, queue.len())
                .id_salt("queue")
                .reorderable(true)
                .max_height(260.0)
                .label(|index| queue[index.row].to_owned())
                .show(ui, |ui, row| {
                    ui.label(queue[row.index.row]);
                });
            if let Some(moved) = response.moved {
                moved.apply(&mut state.queue);
            }
        });
        // docs:end
    });

    section(ui, "Short list: drag, or Alt and an arrow", |ui| {
        ui.vertical(|ui| {
            ui.set_width(360.0);
            let rows = &state.short;
            let response = List::new(&mut state.short_list, rows.len())
                .id_salt("short")
                .reorderable(true)
                .max_height(160.0)
                .show(ui, |ui, row| {
                    ui.label(rows[row.index.row]);
                });
            if let Some(moved) = response.moved {
                moved.apply(&mut state.short);
            }
        });
    });

    section(ui, "Styles", |ui| {
        let rect = |ui: &mut egui::Ui| ui.allocate_exact_size(vec2(150.0, 36.0), Sense::hover()).0;
        let styles: [(&str, &dyn DragStyle); 3] = [
            ("Standard", &drag_styles::Standard),
            ("Outline", &drag_styles::Outline),
            ("Row", &drag_styles::Row),
        ];
        ui.vertical(|ui| {
            for (name, style) in styles {
                ui.horizontal(|ui| {
                    ui.add_sized([80.0, 36.0], egui::Label::new(name));
                    for hovered in [false, true] {
                        let at = rect(ui);
                        let target = DropConfiguration::new(
                            at,
                            DropState {
                                hovered,
                                refused: false,
                            },
                            ui.painter().clone(),
                        );
                        style.paint_drop(ui, &target);
                    }
                    DragGhost::new().style(style).show(ui, |ui| {
                        ui.label("Glass Lead");
                    });
                });
                ui.add_space(8.0);
            }
        });
    });

    section(ui, "Outline style, set for an area", |ui| {
        // docs:begin styles
        ui.drag_style(drag_styles::Outline, |ui| {
            tones_and_slots(ui, &mut state.styled);
        });
        // docs:end
    });

    section(ui, "Your own style", |ui| {
        // docs:begin your-own
        ui.drag_style(Ring, |ui| {
            tones_and_slots(ui, &mut state.own);
        });
        // docs:end
    });
}
