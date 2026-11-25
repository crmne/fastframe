use eframe::egui;
use fastframe_ui::{
    Button, Input, InputConfiguration, InputGroup, InputStyle, Kbd, NumberInput, OtpInput, Size,
    Textarea, UiExt, input_styles, theme,
};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Input",
    slug: "input",
    description: "A text field in four sizes, with a placeholder, a prefix and a suffix, a clear button, a password toggle, and disabled, read-only, invalid and loading states. InputGroup joins text and buttons to it. An InputStyle draws the frame of every kind of field.",
    show,
};

pub(crate) struct State {
    name: String,
    email: String,
    disabled: String,
    readonly: String,
    password: String,
    search: String,
    centered: String,
    right: String,
    hebrew: String,
    prefixed: String,
    both: String,
    checking: String,
    email_check: String,
    clear_on_escape: String,
    inline_name: String,
    inline_place: String,
    sizes: [String; 4],
    site: String,
    amount: String,
    query: String,
    command: String,
    group_invalid: String,
    group_disabled: String,
    note: String,
    searches: u32,
    styled: [String; 3],
    area: [String; 2],
    area_number: f64,
    area_code: String,
    own: [String; 3],
}

impl Default for State {
    fn default() -> Self {
        Self {
            name: "Jason Lee".to_owned(),
            email: String::new(),
            disabled: "This is disabled input".to_owned(),
            readonly: "This is read-only".to_owned(),
            password: "hunter2".to_owned(),
            search: "Rust".to_owned(),
            centered: String::new(),
            right: String::new(),
            hebrew: "שלום עולם".to_owned(),
            prefixed: String::new(),
            both: String::new(),
            checking: "jason".to_owned(),
            email_check: "jason@".to_owned(),
            clear_on_escape: "Press Escape to clear".to_owned(),
            inline_name: "Untitled set".to_owned(),
            inline_place: String::new(),
            sizes: Default::default(),
            site: String::new(),
            amount: String::new(),
            query: String::new(),
            command: String::new(),
            group_invalid: "not a url".to_owned(),
            group_disabled: "locked".to_owned(),
            note: String::new(),
            searches: 0,
            styled: [
                "Bordered".to_owned(),
                "Inline".to_owned(),
                "Plain".to_owned(),
            ],
            area: [String::from("Glass Lead"), String::new()],
            area_number: 120.0,
            area_code: "42".to_owned(),
            own: [
                String::from("Ada Lovelace"),
                String::new(),
                "ada@".to_owned(),
            ],
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.input;

    section(ui, "Default", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            // docs:begin default
            ui.add(Input::new(&mut state.name).cleanable(true));
            ui.add(Input::new(&mut state.email).placeholder("Enter text here..."));
            // docs:end
        });
    });

    section(ui, "States", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            // docs:begin states
            ui.add(Input::new(&mut state.disabled).disabled(true));
            ui.add(Input::new(&mut state.readonly).readonly(true));
            ui.add(
                Input::new(&mut state.password)
                    .mask_toggle()
                    .cleanable(true)
                    .placeholder("Enter your password..."),
            );
            // docs:end
        });
    });

    section(ui, "Search", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            // docs:begin search
            ui.add(Input::search(&mut state.search).placeholder("Search tracks"));
            // docs:end
        });
    });

    section(ui, "Alignment", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            // docs:begin alignment
            ui.add(
                Input::new(&mut state.centered)
                    .align(egui::Align::Center)
                    .placeholder("Centred"),
            );
            ui.add(
                Input::new(&mut state.right)
                    .align(egui::Align::RIGHT)
                    .placeholder("Aligned to the end"),
            );
            // Right-to-left text aligns to the right on its own.
            ui.add(Input::new(&mut state.hebrew));
            // docs:end
        });
    });

    section(ui, "Prefix and suffix", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            // docs:begin prefix-suffix
            ui.add(
                Input::new(&mut state.prefixed)
                    .prefix_text("https://")
                    .placeholder("example.com")
                    .cleanable(true),
            );
            ui.add(
                Input::new(&mut state.both)
                    .prefix_text("$")
                    .suffix_text("USD")
                    .placeholder("0.00"),
            );
            ui.add(Input::new(&mut state.checking).loading(true));
            // docs:end
        });
    });

    section(ui, "Validation", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            // docs:begin validation
            let valid = state.email_check.contains('@') && state.email_check.contains('.');
            ui.add(Input::new(&mut state.email_check).invalid(!valid));
            // docs:end
        });
    });

    section(ui, "Clear on Escape", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            // docs:begin clear-on-escape
            ui.add(Input::new(&mut state.clear_on_escape).clear_on_escape(true));
            // docs:end
        });
    });

    section(ui, "Inline", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            // docs:begin inline
            // A value typed in place: a line shows under it on hover and focus.
            let inline = &input_styles::Inline;
            ui.add(Input::new(&mut state.inline_name).style(inline));
            ui.horizontal(|ui| {
                ui.label("Played at");
                ui.add(
                    Input::new(&mut state.inline_place)
                        .style(inline)
                        .fit_width()
                        .placeholder("venue"),
                );
            });
            // docs:end
        });
    });

    section(ui, "Sizes", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            // docs:begin sizes
            let [xsmall, small, medium, large] = &mut state.sizes;
            ui.add(Input::new(xsmall).xsmall().placeholder("Extra small"));
            ui.add(Input::new(small).small().placeholder("Small"));
            ui.add(Input::new(medium).placeholder("Medium"));
            ui.add(Input::new(large).large().placeholder("Large"));
            // docs:end
        });
    });

    section(ui, "Input group: text", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            // docs:begin group-text
            InputGroup::new()
                .start_text("https://")
                .end_text(".com")
                .show(ui, Input::new(&mut state.site).placeholder("example"));
            InputGroup::new()
                .start_text("$")
                .end_text("USD")
                .show(ui, Input::new(&mut state.amount).placeholder("0.00"));
            // docs:end
        });
    });

    section(ui, "Input group: buttons", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            // docs:begin group-buttons
            let searches = &mut state.searches;
            InputGroup::new()
                .end(|ui| {
                    if ui.add(Button::ghost("Search").xsmall()).clicked() {
                        *searches += 1;
                    }
                })
                .show(
                    ui,
                    Input::new(&mut state.query).placeholder("Type to search..."),
                );
            ui.label(format!("Searched {} times", state.searches));
            let searching = !state.command.is_empty();
            InputGroup::new()
                .end(|ui| {
                    ui.add(Kbd::new("⌘K"));
                })
                .show(
                    ui,
                    Input::new(&mut state.command)
                        .placeholder("Search commands")
                        .loading(searching),
                );
            // docs:end
        });
    });

    section(ui, "Input group: validation and disabled", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            // docs:begin group-states
            InputGroup::new()
                .start_text("https://")
                .invalid(true)
                .show(ui, Input::new(&mut state.group_invalid));
            InputGroup::new()
                .start_text("https://")
                .disabled(true)
                .show(ui, Input::new(&mut state.group_disabled));
            // docs:end
        });
    });

    section(ui, "Input group: text area toolbar", |ui| {
        ui.vertical(|ui| {
            ui.set_width(420.0);
            // docs:begin group-textarea
            let count = state.note.chars().count();
            InputGroup::new()
                .bottom(|ui| {
                    ui.add(Button::ghost("Attach").xsmall());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(Button::primary("Send").xsmall().disabled(count == 0));
                    });
                })
                .size(Size::Medium)
                .show_textarea(
                    ui,
                    Textarea::new(&mut state.note)
                        .auto_grow(2, 6)
                        .placeholder("Write a note..."),
                );
            // docs:end
        });
    });
    section(ui, "Styles", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            // docs:begin styles
            let [bordered, inline, plain] = &mut state.styled;
            ui.add(Input::new(bordered).style(&input_styles::Bordered));
            ui.add(Input::new(inline).style(&input_styles::Inline));
            ui.add(Input::new(plain).style(&input_styles::Plain));
            // docs:end
        });
    });

    section(ui, "A style for a whole area", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            // docs:begin environment
            // Every field inside draws its frame with the style and takes
            // the size, unless it picks its own: text fields, text areas,
            // number fields and one-time codes alike.
            let [name, notes] = &mut state.area;
            ui.control_size(Size::Small, |ui| {
                ui.input_style(input_styles::Inline, |ui| {
                    ui.add(Input::new(name).placeholder("Name"));
                    ui.add(Textarea::new(notes).rows(2).placeholder("Notes"));
                    ui.add(NumberInput::new(&mut state.area_number).suffix_text("BPM"));
                    ui.add(OtpInput::new(&mut state.area_code, 4));
                });
            });
            // docs:end
        });
    });

    section(ui, "Your own style", |ui| {
        ui.vertical(|ui| {
            ui.set_width(320.0);
            // docs:begin your-own
            let [name, empty, email] = &mut state.own;
            ui.input_style(Well, |ui| {
                ui.add(Input::new(name).cleanable(true));
                ui.add(Input::search(empty).placeholder("Search the library"));
                let valid = email.contains('@') && email.contains('.');
                ui.add(Input::new(email).invalid(!valid));
            });
            // docs:end
        });
    });
}

// docs:begin custom-style
/// A soft well, lit while it has the keyboard, with a line under it in the
/// ring colour, or the danger colour when the value is invalid.
struct Well;

impl InputStyle for Well {
    fn paint(&self, ui: &egui::Ui, field: &InputConfiguration<'_>) {
        let theme = theme(ui.ctx());
        let s = field.state;
        let fill = if s.focused { theme.accent } else { theme.muted };
        let rect = field.rect;
        field.paint_behind(egui::Shape::rect_filled(rect, field.corner_radius, fill));
        let line = if s.invalid {
            Some(theme.danger.background)
        } else if s.focused {
            Some(theme.ring)
        } else {
            None
        };
        if let Some(line) = line {
            let stroke = egui::Stroke::new(2.0, line);
            field
                .painter()
                .hline(rect.x_range().shrink(4.0), rect.bottom() - 1.0, stroke);
        }
    }
}
// docs:end
