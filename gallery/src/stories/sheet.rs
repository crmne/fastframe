use eframe::egui;
use fastframe_ui::{Button, Sheet, SheetPlacement};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Sheet",
    slug: "sheet",
    description: "A modal panel that slides in from an edge of the window, with a title, a scrolling body and a footer. It closes on Escape or a click outside, and gives focus back to the button that opened it.",
    show,
};

pub(crate) struct State {
    open: Option<SheetPlacement>,
    name: String,
    overlay: bool,
    overlay_closable: bool,
    scrollable: bool,
    confirmed: u32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            // Open at first, so the story shows a sheet straight away.
            open: Some(SheetPlacement::Right),
            name: String::new(),
            overlay: true,
            overlay_closable: true,
            scrollable: false,
            confirmed: 0,
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.sheet;
    let ctx = ui.ctx().clone();

    section(ui, "Placement", |ui| {
        // docs:begin placement
        for (label, placement) in [
            ("Left Sheet...", SheetPlacement::Left),
            ("Top Sheet...", SheetPlacement::Top),
            ("Right Sheet...", SheetPlacement::Right),
            ("Bottom Sheet...", SheetPlacement::Bottom),
        ] {
            if ui.add(Button::new(label)).clicked() {
                state.open = Some(placement);
            }
        }
        let placement = state.open.unwrap_or_default();
        let mut open = state.open.is_some();
        let size = match placement {
            SheetPlacement::Left | SheetPlacement::Right => 350.0,
            SheetPlacement::Top | SheetPlacement::Bottom => 280.0,
        };
        let confirmed = &mut state.confirmed;
        Sheet::new("placement")
            .title("Sheet Title")
            .placement(placement)
            .size(size)
            .overlay(state.overlay)
            .overlay_closable(state.overlay_closable)
            .footer(|ui| {
                if ui.add(Button::primary("Confirm")).clicked() {
                    *confirmed += 1;
                    ui.close();
                }
                if ui.add(Button::new("Cancel")).clicked() {
                    ui.close();
                }
            })
            .show(&ctx, &mut open, |ui| {
                ui.label("Your name");
                ui.add(egui::TextEdit::singleline(&mut state.name).desired_width(f32::INFINITY));
                ui.label("Escape, a click outside or the close button closes the sheet.");
            });
        if !open {
            state.open = None;
        }
        // docs:end
        ui.label(format!("Confirmed {} times", state.confirmed));
    });

    section(ui, "Overlay", |ui| {
        ui.checkbox(&mut state.overlay, "Dim the window");
        ui.checkbox(&mut state.overlay_closable, "A click outside closes it");
    });

    section(ui, "Scrollable Sheet", |ui| {
        // docs:begin scrollable
        if ui.add(Button::new("Scrollable Sheet...")).clicked() {
            state.scrollable = true;
        }
        Sheet::new("scrollable")
            .title("Scrollable Sheet")
            .size(400.0)
            .show(&ctx, &mut state.scrollable, |ui| {
                for line in 1..=80 {
                    ui.label(format!("Line {line}: the body scrolls under the title."));
                }
            });
        // docs:end
    });
}
