use eframe::egui;
use fastframe_ui::{Button, Popover, PopoverPlacement, Separator, Toggle, toggle_styles, tokens};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Popover",
    slug: "popover",
    description: "A floating panel anchored to a trigger. It flips to stay in the window and closes on Escape or a click outside.",
    show,
};

pub(crate) struct State {
    form_open: bool,
    name: String,
    selected: usize,
    arrow: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            form_open: false,
            name: String::new(),
            selected: 0,
            arrow: true,
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.popover;

    section(ui, "Default", |ui| {
        // docs:begin default
        let trigger = ui.add(Button::new("Popover").style(&fastframe_ui::button_styles::Outline));
        Popover::new().show(&trigger, |ui| {
            ui.set_width(400.0);
            ui.label("Hello, this is a Popover.");
            ui.add(Separator::horizontal());
            ui.label("You can put any content here, including text, buttons, forms, and more.");
        });
        let trigger =
            ui.add(Button::new("Default open").style(&fastframe_ui::button_styles::Outline));
        Popover::new().default_open(true).show(&trigger, |ui| {
            ui.label("This popover is open by default when first rendered.");
        });
        // docs:end
    });

    section(ui, "Form", |ui| {
        // docs:begin form
        let trigger =
            ui.add(Button::new("Popup form").style(&fastframe_ui::button_styles::Outline));
        Popover::new()
            .open(&mut state.form_open)
            .show(&trigger, |ui| {
                ui.label("This is a form container.");
                ui.text_edit_singleline(&mut state.name);
                ui.label("Click submit to dismiss the popover.");
                if ui.add(Button::primary("Submit")).clicked() {
                    ui.close();
                }
            });
        // docs:end
    });

    section(ui, "List", |ui| {
        // docs:begin list
        let trigger =
            ui.add(Button::new("Popup list").style(&fastframe_ui::button_styles::Outline));
        Popover::new().show(&trigger, |ui| {
            ui.set_width(256.0);
            egui::ScrollArea::vertical()
                .max_height(200.0)
                .show(ui, |ui| {
                    for index in 0..20 {
                        let label = format!("Item {index}");
                        if ui
                            .selectable_label(state.selected == index, label)
                            .clicked()
                        {
                            state.selected = index;
                            ui.close();
                        }
                    }
                });
        });
        // docs:end
    });

    section(ui, "Right click", |ui| {
        // docs:begin right-click
        let trigger =
            ui.add(Button::new("Right click popover").style(&fastframe_ui::button_styles::Outline));
        Popover::new().secondary_click().show(&trigger, |ui| {
            ui.label("Hello, this is a popover opened with a right click.");
            ui.add(Separator::horizontal());
            if ui.add(Button::primary("Dismiss")).clicked() {
                ui.close();
            }
        });
        // docs:end
    });

    section(ui, "Custom style", |ui| {
        // docs:begin custom-style
        let theme = tokens(ui.ctx());
        let trigger =
            ui.add(Button::new("Style popover").style(&fastframe_ui::button_styles::Outline));
        Popover::new().plain().show(&trigger, |ui| {
            egui::Frame::new()
                .fill(theme.primary.background)
                .corner_radius(theme.shape.radius / 2.0)
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.colored_label(
                        theme.primary.foreground,
                        "A styled popover with its own background and text colour.",
                    );
                });
        });
        // docs:end
    });

    section(ui, "Placement", |ui| {
        ui.vertical(|ui| {
            ui.add(Toggle::new(&mut state.arrow, "Arrow").style(&toggle_styles::Checkbox));
            // docs:begin placement
            for row in [
                [
                    PopoverPlacement::TopStart,
                    PopoverPlacement::Top,
                    PopoverPlacement::TopEnd,
                ]
                .as_slice(),
                &[PopoverPlacement::Left, PopoverPlacement::Right],
                &[
                    PopoverPlacement::BottomStart,
                    PopoverPlacement::Bottom,
                    PopoverPlacement::BottomEnd,
                ],
            ] {
                ui.horizontal(|ui| {
                    for &placement in row {
                        let trigger = ui.add(
                            Button::new(format!("{placement:?}"))
                                .small()
                                .style(&fastframe_ui::button_styles::Outline),
                        );
                        Popover::new()
                            .placement(placement)
                            .arrow(state.arrow)
                            .show(&trigger, |ui| ui.label("Popover content"));
                    }
                });
            }
            // docs:end
        });
    });
}
