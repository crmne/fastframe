use eframe::egui;
use fastframe_ui::{Button, Field, Form, Input, Size, Textarea, Toggle, toggle_styles};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Form",
    slug: "form",
    description: "Labelled fields with descriptions and errors, with labels above or in a column beside them, in one or more columns.",
    show,
};

pub(crate) struct State {
    horizontal: bool,
    two_columns: bool,
    name: String,
    email: String,
    bio: String,
    subscribe: bool,
    remember: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            horizontal: false,
            two_columns: false,
            name: "Jonah Lee".to_owned(),
            email: "jason@".to_owned(),
            bio: "Hello 世界, this is fastframe.".to_owned(),
            subscribe: false,
            remember: true,
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.form;

    section(ui, "Options", |ui| {
        ui.add(Toggle::new(&mut state.horizontal, "Horizontal"));
        ui.add(Toggle::new(&mut state.two_columns, "Two columns"));
    });

    section(ui, "Form", |ui| {
        ui.vertical(|ui| {
            ui.set_width(640.0);
            // docs:begin form
            let form = if state.horizontal {
                Form::horizontal()
            } else {
                Form::vertical()
            };
            let columns = if state.two_columns { 2 } else { 1 };
            let valid = state.email.contains('@') && state.email.contains('.');
            form.columns(columns)
                .label_width(if columns > 1 { 100.0 } else { 140.0 })
                .show(ui, |form| {
                    form.field(Field::new().label("Name"), |ui| {
                        ui.add(Input::new(&mut state.name));
                    });
                    let email = Field::new().label("Email").required(true);
                    let email = if valid {
                        email.description("We never share it.")
                    } else {
                        email.error("Enter a whole email address.")
                    };
                    form.field(email, |ui| {
                        ui.add(Input::new(&mut state.email).invalid(!valid));
                    });
                    form.field(
                        Field::new()
                            .label("Bio")
                            .description("Use at most 100 words to describe yourself.")
                            .col_span(2),
                        |ui| {
                            ui.add(Textarea::new(&mut state.bio).auto_grow(3, 8));
                        },
                    );
                    form.field(Field::new().label_indent(false).col_span(2), |ui| {
                        ui.label("This is a full width form field.");
                    });
                    form.field(Field::new(), |ui| {
                        ui.add(Toggle::new(
                            &mut state.subscribe,
                            "Subscribe to our newsletter",
                        ));
                    });
                    form.field(Field::new(), |ui| {
                        ui.add(
                            Toggle::new(&mut state.remember, "Remember me")
                                .style(&toggle_styles::Checkbox),
                        );
                    });
                    form.footer(|ui| {
                        ui.add(Button::primary("Save"));
                        ui.add(Button::new("Cancel"));
                    });
                });
            // docs:end
        });
    });

    section(ui, "Sizes", |ui| {
        ui.vertical(|ui| {
            ui.set_width(420.0);
            // docs:begin sizes
            Form::horizontal()
                .size(Size::Small)
                .label_width(80.0)
                .show(ui, |form| {
                    form.field(Field::new().label("Name"), |ui| {
                        ui.add(Input::new(&mut state.name).small());
                    });
                    form.field(Field::new().label("Email"), |ui| {
                        ui.add(Input::new(&mut state.email).small());
                    });
                });
            // docs:end
        });
    });
}
