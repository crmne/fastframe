use eframe::egui;
use fastframe_ui::{
    Button, ButtonGroup, Size, Tint, Toggle, ToggleConfiguration, ToggleLayout, ToggleStyle, UiExt,
    button_styles, toggle_styles, tokens,
};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Toggle",
    slug: "toggle",
    description: "Turns something on or off. A toggle says what it turns on; a style, a switch, a checkbox, a button or your own, decides how it looks.",
    show,
};

pub(crate) struct State {
    updates: bool,
    alerts: bool,
    transcribe: bool,
    success: bool,
    danger: bool,
    switch_sizes: [bool; 3],
    product_updates: bool,
    remember: bool,
    unlabelled: bool,
    files: [bool; 3],
    automatic: bool,
    notify: bool,
    checkbox_sizes: [bool; 4],
    preview: bool,
    favourite: bool,
    ghost: [bool; 3],
    outline: [bool; 3],
    formatting: Vec<usize>,
    button_sizes: [bool; 4],
    styles: [bool; 3],
    compact: bool,
    sound: bool,
    dots: [bool; 3],
}

impl Default for State {
    fn default() -> Self {
        Self {
            updates: true,
            alerts: false,
            transcribe: true,
            success: true,
            danger: false,
            switch_sizes: [true; 3],
            product_updates: true,
            remember: false,
            unlabelled: true,
            files: [true, false, true],
            automatic: true,
            notify: false,
            checkbox_sizes: [true; 4],
            preview: true,
            favourite: false,
            ghost: [true, false, false],
            outline: [false, true, false],
            formatting: vec![0, 2],
            button_sizes: [true, false, true, false],
            styles: [true, true, true],
            compact: true,
            sound: false,
            dots: [true, false, true],
        }
    }
}

// docs:begin custom-style
/// A round dot that fills in while on, written in a few lines: the toggle
/// still lays out its label, clicks, focuses, animates and speaks to
/// screen readers as every other toggle does.
struct Dot;

impl ToggleStyle for Dot {
    fn paint(&self, ui: &egui::Ui, toggle: &ToggleConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let fill = toggle.fill(&theme);
        let centre = toggle.indicator.center();
        let radius = toggle.indicator.width() / 2.0;
        let painter = toggle.painter();
        painter.circle_stroke(
            centre,
            radius - 0.5,
            egui::Stroke::new(1.0, fill.background),
        );
        painter.circle_filled(centre, (radius - 3.0) * toggle.progress, fill.background);
        let label = if toggle.state.enabled {
            theme.foreground
        } else {
            theme.muted_foreground
        };
        toggle.paint_label(ui, label);
        toggle.paint_focus_ring(&theme, toggle.indicator, radius);
    }

    fn layout(&self, size: Size) -> ToggleLayout {
        ToggleLayout::Indicator {
            size: egui::Vec2::splat(if size == Size::XSmall { 14.0 } else { 18.0 }),
            line_height: None,
        }
    }
}
// docs:end

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.toggle;
    switch_sections(ui, state);
    checkbox_sections(ui, state);
    button_sections(ui, state);
    style_sections(ui, state);
}

/// The switch, the default style.
fn switch_sections(ui: &mut egui::Ui, state: &mut State) {
    let theme = tokens(ui.ctx());

    section(ui, "Default", |ui| {
        // docs:begin default
        ui.vertical(|ui| {
            ui.set_max_width(400.0);
            let settings = [
                (
                    "Product updates",
                    "New features and release notes.",
                    &mut state.updates,
                ),
                (
                    "Security alerts",
                    "Important activity on your account.",
                    &mut state.alerts,
                ),
            ];
            for (index, (title, detail, on)) in settings.into_iter().enumerate() {
                if index > 0 {
                    ui.separator();
                }
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(title);
                        ui.label(egui::RichText::new(detail).color(theme.muted_foreground));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(Toggle::without_label(on)).on_hover_text(title);
                    });
                });
            }
        });
        // docs:end
    });

    section(ui, "Long labels", |ui| {
        // docs:begin long-labels
        ui.vertical(|ui| {
            ui.set_max_width(320.0);
            ui.add(Toggle::new(
                &mut state.transcribe,
                "Automatically transcribe downloaded episodes",
            ));
            ui.add(Toggle::new(&mut true, "Automatically download new episodes").disabled(true));
        });
        // docs:end
    });

    section(ui, "Disabled", |ui| {
        // docs:begin disabled
        ui.add(Toggle::without_label(&mut false).disabled(true));
        ui.add(Toggle::new(&mut true, "Airplane mode").disabled(true));
        // docs:end
    });

    section(ui, "Tint", |ui| {
        // docs:begin tint
        ui.add(Toggle::new(&mut state.success, "Success").tint(Tint::Success));
        ui.add(Toggle::new(&mut state.danger, "Destructive").tint(Tint::Danger));
        ui.add(
            Toggle::new(&mut true, "Disabled")
                .tint(Tint::Success)
                .disabled(true),
        );
        // docs:end
    });

    section(ui, "Sizes and label side", |ui| {
        // docs:begin sizes
        let [small, medium, large] = &mut state.switch_sizes;
        ui.add(Toggle::new(small, "Small").size(Size::Small));
        ui.add(Toggle::new(medium, "Medium"));
        ui.add(
            Toggle::new(large, "Large, label first")
                .size(Size::Large)
                .label_first(),
        );
        // docs:end
    });
}

/// The checkbox style.
fn checkbox_sections(ui: &mut egui::Ui, state: &mut State) {
    let checkbox = &toggle_styles::Checkbox;

    section(ui, "Checkbox", |ui| {
        // docs:begin checkbox
        ui.add(Toggle::new(&mut state.product_updates, "Product updates").style(checkbox));
        ui.add(Toggle::new(&mut state.remember, "Remember this device").style(checkbox));
        // docs:end
    });

    section(ui, "Checkbox without label", |ui| {
        // docs:begin checkbox-without-label
        ui.add(Toggle::without_label(&mut state.unlabelled).style(checkbox))
            .on_hover_text("Select row");
        // docs:end
    });

    section(ui, "Mixed", |ui| {
        // docs:begin mixed
        ui.vertical(|ui| {
            let all = state.files.iter().all(|checked| *checked);
            let some = state.files.iter().any(|checked| *checked);
            let mut group = all;
            if ui
                .add(
                    Toggle::new(&mut group, "All files")
                        .mixed(some && !all)
                        .style(checkbox),
                )
                .changed()
            {
                state.files = [group; 3];
            }
            for (checked, name) in
                state
                    .files
                    .iter_mut()
                    .zip(["README.md", "Cargo.toml", "main.rs"])
            {
                ui.horizontal(|ui| {
                    ui.add_space(24.0);
                    ui.add(Toggle::new(checked, name).style(checkbox));
                });
            }
        });
        // docs:end
    });

    section(ui, "Disabled checkboxes", |ui| {
        // docs:begin checkbox-disabled
        ui.add(
            Toggle::new(&mut true, "Checked")
                .style(checkbox)
                .disabled(true),
        );
        ui.add_space(16.0);
        ui.add(
            Toggle::new(&mut false, "Unchecked")
                .style(checkbox)
                .disabled(true),
        );
        // docs:end
    });

    section(ui, "Checkbox labels", |ui| {
        // docs:begin checkbox-labels
        ui.vertical(|ui| {
            ui.set_max_width(320.0);
            ui.spacing_mut().item_spacing.y = 20.0;
            ui.add(
                Toggle::new(&mut state.automatic, "Automatic updates")
                    .description("Download updates when the application is idle.")
                    .style(checkbox),
            );
            ui.add(
                Toggle::new(
                    &mut state.notify,
                    "Notify me when a new device signs in to my account",
                )
                .style(checkbox),
            );
        });
        // docs:end
    });

    section(ui, "Checkbox sizes", |ui| {
        // docs:begin checkbox-sizes
        let sizes = [Size::XSmall, Size::Small, Size::Medium, Size::Large];
        let labels = ["Extra small", "Small", "Medium", "Large"];
        for ((checked, size), label) in state.checkbox_sizes.iter_mut().zip(sizes).zip(labels) {
            ui.add(Toggle::new(checked, label).style(checkbox).size(size));
        }
        // docs:end
    });
}

/// The button styles.
fn button_sections(ui: &mut egui::Ui, state: &mut State) {
    let button = &toggle_styles::Button;
    let outline = &toggle_styles::OutlineButton;

    section(ui, "Button", |ui| {
        // docs:begin button
        ui.add(Toggle::new(&mut state.preview, "Preview").style(button));
        ui.add(Toggle::new(&mut state.favourite, "★").style(button))
            .on_hover_text("Favourite");
        ui.add(
            Toggle::new(&mut true, "Disabled")
                .style(button)
                .disabled(true),
        );
        // docs:end
    });

    section(ui, "Button and outline button", |ui| {
        // docs:begin buttons
        ui.vertical(|ui| {
            for (name, style, row) in [
                ("Ghost", button as &dyn ToggleStyle, &mut state.ghost),
                ("Outline", outline, &mut state.outline),
            ] {
                if name == "Outline" {
                    ui.add_space(8.0);
                }
                ui.label(name);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                    for (on, label) in row.iter_mut().zip(["B", "I", "U"]) {
                        ui.add(Toggle::new(on, label).style(style));
                    }
                });
            }
        });
        // docs:end
    });

    section(ui, "Joined", |ui| {
        // docs:begin joined
        // Independent toggles joined into one bar are a button group that
        // lets several be selected.
        ui.add(
            ButtonGroup::new()
                .style(&button_styles::Outline)
                .button(Button::new("Bold"))
                .button(Button::new("Italic"))
                .button(Button::new("Code"))
                .selection(&mut state.formatting)
                .multiple(true),
        );
        // docs:end
    });

    section(ui, "Button sizes", |ui| {
        // docs:begin button-sizes
        let sizes = [Size::XSmall, Size::Small, Size::Medium, Size::Large];
        let labels = ["Extra small", "Small", "Medium", "Large"];
        for ((on, size), label) in state.button_sizes.iter_mut().zip(sizes).zip(labels) {
            ui.add(Toggle::new(on, label).style(outline).size(size));
        }
        // docs:end
    });
}

/// Choosing styles, and a style of your own.
fn style_sections(ui: &mut egui::Ui, state: &mut State) {
    section(ui, "Styles", |ui| {
        // docs:begin styles
        let styles: [(&str, &dyn ToggleStyle); 3] = [
            ("Switch", &toggle_styles::Switch),
            ("Checkbox", &toggle_styles::Checkbox),
            ("Button", &toggle_styles::OutlineButton),
        ];
        for ((name, style), on) in styles.into_iter().zip(&mut state.styles) {
            ui.add(Toggle::new(on, name).style(style));
        }
        // docs:end
    });

    section(ui, "Environment", |ui| {
        // docs:begin environment
        // Every toggle inside takes the style and size set around it.
        ui.toggle_style(toggle_styles::Checkbox, |ui| {
            ui.control_size(Size::Small, |ui| {
                ui.add(Toggle::new(&mut state.compact, "Compact rows"));
                ui.add(Toggle::new(&mut state.sound, "Play a sound"));
            });
        });
        // docs:end
    });

    section(ui, "Your own style", |ui| {
        // docs:begin your-own
        ui.toggle_style(Dot, |ui| {
            let [first, second, third] = &mut state.dots;
            ui.add(Toggle::new(first, "Wi-Fi"));
            ui.add(Toggle::new(second, "Bluetooth").tint(Tint::Info));
            ui.add(Toggle::new(third, "Offline").disabled(true));
        });
        // docs:end
    });
}
