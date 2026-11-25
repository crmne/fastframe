use eframe::egui;
use fastframe_ui::{Button, Collapsible, CollapsibleTrigger, GroupBox, theme};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Collapsible",
    slug: "collapsible",
    description: "A header that stays visible and content that slides open below it.",
    show,
};

pub(crate) struct State {
    order: bool,
    faq: bool,
    settings: bool,
    notifications: [bool; 3],
}

impl Default for State {
    fn default() -> Self {
        Self {
            order: false,
            faq: false,
            settings: true,
            notifications: [true, false, false],
        }
    }
}

/// Lays an example out top to bottom, 360 points wide.
fn column(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.set_width(360.0_f32.min(ui.available_width()));
        add(ui);
    });
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.collapsible;
    let muted = theme(ui.ctx()).muted_foreground;

    section(ui, "Basic", |ui| {
        column(ui, |ui| {
            // docs:begin basic
            Collapsible::new("order")
                .open(&mut state.order)
                .gap(8.0)
                .show(
                    ui,
                    |ui, open| {
                        ui.horizontal(|ui| {
                            ui.strong("Order #4189");
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let label = if *open {
                                        "Hide details"
                                    } else {
                                        "Show details"
                                    };
                                    if ui.add(Button::ghost(label).xsmall()).clicked() {
                                        *open = !*open;
                                    }
                                },
                            );
                        });
                    },
                    |ui| {
                        for (title, value) in [
                            ("Shipping address", "100 Market St, San Francisco, CA"),
                            ("Items", "2x Studio Headphones"),
                        ] {
                            ui.label(title);
                            ui.label(egui::RichText::new(value).color(muted));
                        }
                    },
                );
            // docs:end
        });
    });

    section(ui, "Row trigger", |ui| {
        column(ui, |ui| {
            // docs:begin row-trigger
            GroupBox::new().outline().show(ui, |ui| {
                Collapsible::new("faq").open(&mut state.faq).gap(8.0).show(
                    ui,
                    |ui, open| ui.add(CollapsibleTrigger::new(open, "How do I reset my password?")),
                    |ui| {
                        ui.label(
                            egui::RichText::new(
                                "Click the Forgot Password link on the sign in page, and we will send \
                                 you an email with instructions to create a new one.",
                            )
                            .color(muted),
                        )
                    },
                );
            });
            // docs:end
        });
    });

    section(ui, "Settings", |ui| {
        column(ui, |ui| {
            // docs:begin settings
            Collapsible::new("settings")
                .open(&mut state.settings)
                .gap(8.0)
                .show(
                    ui,
                    |ui, open| {
                        let button = Button::new("Notification settings")
                            .style(&fastframe_ui::button_styles::Outline)
                            .min_width(ui.available_width());
                        if ui.add(button).clicked() {
                            *open = !*open;
                        }
                    },
                    |ui| {
                        GroupBox::new().outline().show(ui, |ui| {
                            let labels = ["Push notifications", "Email digests", "Weekly summary"];
                            for (checked, label) in state.notifications.iter_mut().zip(labels) {
                                ui.checkbox(checked, label);
                            }
                        });
                    },
                );
            // docs:end
        });
    });

    section(ui, "Nested", |ui| {
        column(ui, |ui| {
            // docs:begin nested
            Collapsible::new("components").default_open(true).show(
                ui,
                |ui, open| ui.add(CollapsibleTrigger::new(open, "components")),
                |ui| {
                    ui.indent("components-children", |ui| {
                        Collapsible::new("ui").show(
                            ui,
                            |ui, open| ui.add(CollapsibleTrigger::new(open, "ui")),
                            |ui| {
                                ui.indent("ui-children", |ui| {
                                    for file in ["button.rs", "card.rs", "dialog.rs"] {
                                        ui.label(file);
                                    }
                                });
                            },
                        );
                        ui.label("login_form.rs");
                    });
                },
            );
            ui.label("main.rs");
            // docs:end
        });
    });
}
