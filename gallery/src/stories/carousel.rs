use std::time::Duration;

use eframe::egui;
use fastframe_ui::{Button, Carousel, CarouselIndicators};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Carousel",
    slug: "carousel",
    description: "Slides one or a few at a time, with buttons, indicators, the arrow keys, looping and autoplay.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    basic: usize,
    multiple: usize,
    vertical: usize,
    looped: usize,
    autoplay: usize,
    controlled: usize,
}

/// A slide as the default story draws one: a bordered card with a large
/// number in the middle.
fn slide(ui: &mut egui::Ui, index: usize, text_size: f32) {
    let rect = ui.max_rect();
    let theme = fastframe_ui::tokens(ui.ctx());
    ui.painter().rect(
        rect,
        12.0,
        theme.background,
        egui::Stroke::new(1.0, theme.border),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        (index + 1).to_string(),
        egui::FontId::proportional(text_size),
        theme.foreground,
    );
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.carousel;

    section(ui, "Basic", |ui| {
        ui.vertical(|ui| {
            // docs:begin basic
            Carousel::new(&mut state.basic, 3)
                .width(320.0)
                .indicators(CarouselIndicators::Numbers)
                .label("Basic")
                .show(ui, |ui, index| slide(ui, index, 36.0));
            // docs:end
        });
    });

    section(ui, "Multiple items", |ui| {
        ui.vertical(|ui| {
            // docs:begin multiple
            Carousel::new(&mut state.multiple, 5)
                .per_view(3.0)
                .spacing(4.0)
                .width(480.0)
                .label("Multiple items")
                .show(ui, |ui, index| slide(ui, index, 24.0));
            // docs:end
        });
    });

    section(ui, "Vertical", |ui| {
        ui.vertical(|ui| {
            // docs:begin vertical
            Carousel::new(&mut state.vertical, 3)
                .vertical(true)
                .per_view(2.0)
                .width(320.0)
                .height(240.0)
                .indicators(CarouselIndicators::None)
                .label("Vertical")
                .show(ui, |ui, index| slide(ui, index, 30.0));
            // docs:end
        });
    });

    section(ui, "Looping", |ui| {
        ui.vertical(|ui| {
            // docs:begin looping
            Carousel::new(&mut state.looped, 4)
                .looping(true)
                .width(320.0)
                .height(160.0)
                .label("Looping")
                .show(ui, |ui, index| slide(ui, index, 30.0));
            // docs:end
        });
    });

    section(ui, "Autoplay", |ui| {
        ui.vertical(|ui| {
            // docs:begin autoplay
            Carousel::new(&mut state.autoplay, 4)
                .autoplay(Duration::from_secs(3))
                .width(320.0)
                .height(160.0)
                .label("Autoplay")
                .show(ui, |ui, index| slide(ui, index, 30.0));
            ui.weak("Moves on every three seconds; hover or focus it to pause.");
            // docs:end
        });
    });

    section(ui, "Controlled", |ui| {
        ui.vertical(|ui| {
            // docs:begin controlled
            Carousel::new(&mut state.controlled, 3)
                .width(320.0)
                .height(160.0)
                .indicators(CarouselIndicators::None)
                .label("Controlled")
                .show(ui, |ui, index| slide(ui, index, 30.0));
            ui.horizontal(|ui| {
                ui.label(format!("Selected slide: {}", state.controlled + 1));
                if ui.add(Button::new("Go to first")).clicked() {
                    state.controlled = 0;
                }
                if ui.add(Button::new("Go to last")).clicked() {
                    state.controlled = 2;
                }
            });
            // docs:end
        });
    });
}
