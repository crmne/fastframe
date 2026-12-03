use std::f32::consts::FRAC_PI_2;

use eframe::egui;
use fastframe_ui::{
    Button, Disclosure, DisclosureConfiguration, DisclosureGroup, DisclosureHeader,
    DisclosureStyle, GroupBox, Size, UiExt, disclosure_styles, tokens,
};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Disclosure",
    slug: "disclosure",
    description: "A header that stays visible and content that slides open below it, alone or stacked into an accordion; a style decides how the header looks.",
    show,
};

pub(crate) struct State {
    open: Vec<usize>,
    multiple: bool,
    bordered: bool,
    disabled: bool,
    checked: bool,
    order: bool,
    faq: bool,
    settings: bool,
    notifications: [bool; 3],
    styled: [bool; 2],
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: vec![0],
            multiple: false,
            bordered: true,
            disabled: false,
            checked: false,
            order: false,
            faq: false,
            settings: true,
            notifications: [true, false, false],
            styled: [true, false],
        }
    }
}

// docs:begin custom-style
/// The title in the primary colour, with a chevron after it that turns as
/// it opens, written in a few lines: the disclosure still lays out,
/// clicks, focuses, slides and speaks to screen readers as every other
/// disclosure does.
struct Trailing;

impl DisclosureStyle for Trailing {
    fn paint(&self, ui: &egui::Ui, disclosure: &DisclosureConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let rect = disclosure.rect;
        disclosure.paint_title(ui, theme.primary.background);
        let chevron = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 8.0, rect.center().y),
            egui::Vec2::splat(12.0),
        );
        let angle = (disclosure.openness - 1.0) * FRAC_PI_2;
        disclosure.paint_chevron(chevron, theme.primary.background, angle);
        disclosure.paint_focus_ring(&theme, rect, theme.shape.radius);
    }

    fn header(&self, ctx: &egui::Context, size: Size) -> DisclosureHeader {
        DisclosureHeader {
            padding: egui::vec2(0.0, 6.0),
            trailing: 20.0,
            ..DisclosureHeader::new(egui::FontId::proportional(
                tokens(ctx).shape.controls.text_sizes[size],
            ))
        }
    }
}
// docs:end

/// Lays an example out top to bottom, 360 points wide.
fn column(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.set_width(360.0_f32.min(ui.available_width()));
        add(ui);
    });
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.disclosure;
    accordion_sections(ui, state);
    single_sections(ui, state);
    style_sections(ui, state);
}

/// Disclosures stacked into an accordion.
fn accordion_sections(ui: &mut egui::Ui, state: &mut State) {
    section(ui, "Accordion", |ui| {
        ui.vertical(|ui| {
            ui.set_width(480.0_f32.min(ui.available_width()));
            ui.horizontal(|ui| {
                ui.checkbox(&mut state.multiple, "Multiple");
                ui.checkbox(&mut state.bordered, "Bordered");
                ui.checkbox(&mut state.disabled, "Disabled");
            });
            ui.add_space(8.0);
            // docs:begin accordion
            DisclosureGroup::new("faq")
                .open(&mut state.open)
                .multiple(state.multiple)
                .bordered(state.bordered)
                .disabled(state.disabled)
                .show(ui, |group| {
                    group.add("Is it accessible?", |ui| {
                        ui.label(
                            "Yes. Each header is a button that reports whether it is expanded, \
                             and every header can be reached with the keyboard.",
                        );
                    });
                    group.add("Can it hold any content?", |ui| {
                        ui.label("An item takes any widgets as its content, not just text.");
                        ui.horizontal(|ui| {
                            let _ = ui.button("A button");
                            ui.checkbox(&mut state.checked, "Or a checkbox");
                        });
                    });
                    group.add("Is it animated?", |ui| {
                        ui.label(
                            "Yes. Opening and closing slides the content, and the chevron turns to follow. \
                             Items below move along with it.",
                        );
                    });
                    group.add(Disclosure::new("Disabled item").disabled(true), |ui| {
                        ui.label("This item cannot be opened.");
                    });
                });
            // docs:end
        });
    });

    section(ui, "Accordion sizes", |ui| {
        ui.vertical(|ui| {
            ui.set_width(480.0_f32.min(ui.available_width()));
            ui.spacing_mut().item_spacing.y = 16.0;
            // docs:begin accordion-sizes
            for (name, size) in [
                ("Extra small", Size::XSmall),
                ("Small", Size::Small),
                ("Large", Size::Large),
            ] {
                DisclosureGroup::new(name).size(size).show(ui, |group| {
                    group.add(format!("{name} item"), |ui| {
                        ui.label("Padding and text size follow the size.");
                    });
                    group.add("Another item", |ui| {
                        ui.label("Closed by default.");
                    });
                });
            }
            // docs:end
        });
    });
}

/// One disclosure at a time.
fn single_sections(ui: &mut egui::Ui, state: &mut State) {
    let muted = tokens(ui.ctx()).muted_foreground;

    section(ui, "Header of your own", |ui| {
        column(ui, |ui| {
            // docs:begin own-header
            Disclosure::new("Order #4189")
                .open(&mut state.order)
                .gap(8.0)
                .show_with_header(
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

    section(ui, "Default", |ui| {
        column(ui, |ui| {
            // docs:begin default
            GroupBox::new().outline().show(ui, |ui| {
                Disclosure::new("How do I reset my password?")
                    .open(&mut state.faq)
                    .gap(8.0)
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(
                                "Click the Forgot Password link on the sign in page, and we will send \
                                 you an email with instructions to create a new one.",
                            )
                            .color(muted),
                        )
                    });
            });
            // docs:end
        });
    });

    section(ui, "Settings", |ui| {
        column(ui, |ui| {
            // docs:begin settings
            Disclosure::new("Notification settings")
                .open(&mut state.settings)
                .gap(8.0)
                .show_with_header(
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
            Disclosure::new("components")
                .default_open(true)
                .show(ui, |ui| {
                    ui.indent("components-children", |ui| {
                        Disclosure::new("ui").show(ui, |ui| {
                            ui.indent("ui-children", |ui| {
                                for file in ["button.rs", "card.rs", "dialog.rs"] {
                                    ui.label(file);
                                }
                            });
                        });
                        ui.label("login_form.rs");
                    });
                });
            ui.label("main.rs");
            // docs:end
        });
    });
}

/// Choosing styles, and a style of your own.
fn style_sections(ui: &mut egui::Ui, state: &mut State) {
    section(ui, "Styles", |ui| {
        column(ui, |ui| {
            // docs:begin styles
            let [row, accordion] = &mut state.styled;
            Disclosure::new("Row, the default")
                .open(row)
                .show(ui, |ui| ui.label("A chevron before the title."));
            Disclosure::new("Accordion")
                .open(accordion)
                .style(&disclosure_styles::Accordion)
                .show(ui, |ui| ui.label("The chevron at the end, turning."));
            // docs:end
        });
    });

    section(ui, "Environment", |ui| {
        column(ui, |ui| {
            // docs:begin environment
            // A group of rows: the style set around it reaches its items.
            ui.disclosure_style(disclosure_styles::Row, |ui| {
                DisclosureGroup::new("rows")
                    .bordered(false)
                    .default_open([1])
                    .show(ui, |group| {
                        group.add("Recent", |ui| ui.label("Nothing yet."));
                        group.add("Pinned", |ui| ui.label("Three chats."));
                    });
            });
            // docs:end
        });
    });

    section(ui, "Your own style", |ui| {
        column(ui, |ui| {
            // docs:begin your-own
            ui.disclosure_style(Trailing, |ui| {
                Disclosure::new("Advanced")
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.label("Shown under a header of your own design.")
                    });
                Disclosure::new("Experimental").show(ui, |ui| ui.label("Closed by default."));
            });
            // docs:end
        });
    });
}
