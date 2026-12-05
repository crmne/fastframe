//! The smallest fastframe app: one eframe window drawn with fastframe-ui,
//! with fastframe-fonts' fonts and text rendered as the desktop renders it
//! (fastframe-text).
//!
//! `cargo run -p fastframe-hello` opens it. Copy this crate to start an app
//! of your own, and swap the path dependencies for a release tag. It is also
//! what the documentation measures when it says how small an app starts.

use fastframe_ui::{Badge, Button, GroupBox, Input, Label, Slider, TextRole, Toggle};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Hello, fastframe")
            .with_inner_size([420.0, 360.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Hello, fastframe",
        options,
        Box::new(|cc| {
            // Inter, and installed fonts for the scripts it lacks.
            let mut fonts = fastframe_fonts::FontSetup::default().definitions();
            // Hinting and antialiasing as the desktop has them.
            let rendering = fastframe_text::detect();
            rendering.apply_to(&mut fonts);
            cc.egui_ctx.set_fonts(fonts);
            cc.egui_ctx
                .all_styles_mut(|style| rendering.apply_to_visuals(&mut style.visuals));
            Ok(Box::<Hello>::default())
        }),
    )
}

/// The window's state.
#[derive(Default)]
struct Hello {
    name: String,
    notify: bool,
    volume: f32,
    saved: usize,
}

impl eframe::App for Hello {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add(Label::new("Hello, fastframe").font(TextRole::Title));
            ui.add_space(12.0);
            GroupBox::new().title("Settings").show(ui, |ui| {
                ui.add(Input::new(&mut self.name).placeholder("Your name"));
                ui.add(Toggle::new(&mut self.notify, "Notify me"));
                ui.add(Slider::new(&mut self.volume, 0.0..=1.0));
            });
            ui.add_space(12.0);
            // The badge counts the saves on the button's corner.
            let save = Badge::new()
                .count(self.saved)
                .show(ui, |ui| ui.add(Button::primary("Save")));
            if save.clicked() {
                self.saved += 1;
            }
        });
    }
}
