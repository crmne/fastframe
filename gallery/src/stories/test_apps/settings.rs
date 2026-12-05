//! A settings window: pages in a searchable sidebar, rows of switches,
//! pickers and sliders, a profile form, and a group box of actions.

use eframe::egui;
use fastframe_ui::{
    Button, Field, Form, GroupBox, Input, Label, Picker, SettingItem, Settings, Slider, TextRole,
    TitleBar, Toggle, picker_styles, toggle_styles, tokens,
};

use super::super::Story;
use super::super::empty::glyph;
use super::{Probe, TestApp};

pub(crate) const APP: TestApp = TestApp {
    name: "Settings",
    slug: "test-settings",
    click: None,
    draw,
};

/// The settings window on its Account page, with the profile form, for
/// the checks and contact sheets.
pub(crate) const ACCOUNT: TestApp = TestApp {
    name: "Settings, account",
    slug: "test-settings-account",
    click: Some("Account"),
    draw,
};

pub(crate) const STORY: Story = Story {
    name: "Settings",
    slug: "test-settings",
    description: "A settings window: pages in a sidebar, rows of switches, pickers and sliders, a profile form and a group box.",
    show: |ui, state| super::window(ui, state, &APP),
};

pub(crate) struct State {
    launch: bool,
    updates: bool,
    sounds: bool,
    language: Option<&'static str>,
    appearance: Option<&'static str>,
    density: Option<&'static str>,
    text_size: f32,
    name: String,
    email: String,
    handle: String,
    public: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            launch: true,
            updates: true,
            sounds: false,
            language: Some("en-gb"),
            appearance: Some("system"),
            density: Some("comfortable"),
            text_size: 14.0,
            name: "Fern Post".to_owned(),
            email: "fern@example.org".to_owned(),
            handle: "fern".to_owned(),
            public: true,
        }
    }
}

fn draw(ui: &mut egui::Ui, state: &mut super::State, probe: &mut Probe) {
    let state = &mut state.settings;
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let title = TitleBar::new().title("Settings").show(ui, |bar| {
        bar.right(|ui| {
            let help = ui.add(Button::ghost("Help").small());
            let done = ui.add(Button::primary("Done").small());
            probe.bar("title bar actions", [&help, &done]);
            done
        })
    });
    probe.trailing_edge("title bar", title.response.rect, [&title.inner]);
    let spacing = tokens(ui.ctx()).shape.spacing;
    let ctx = ui.ctx().clone();
    Settings::new("test-settings")
        .sidebar_width(220.0)
        .show(ui, |settings| {
            settings.page("General", |page| {
                page.icon(glyph(&ctx, "sun"));
                page.description("How the app starts, updates and sounds.");
                page.group("Startup", |group| {
                    group.item(
                        SettingItem::new("Open at login")
                            .description("Start the app when you log in, in the background."),
                        |ui| {
                            let toggle = ui.add(Toggle::without_label(&mut state.launch));
                            probe.right_edge("general controls", &toggle);
                        },
                    );
                    group.item(
                        SettingItem::new("Check for updates")
                            .description("Look for a new version once a day."),
                        |ui| {
                            let toggle = ui.add(Toggle::without_label(&mut state.updates));
                            probe.right_edge("general controls", &toggle);
                        },
                    );
                    group.item(
                        SettingItem::new("Play sounds")
                            .description("A short sound when a task finishes."),
                        |ui| {
                            let checkbox = ui.add(
                                Toggle::without_label(&mut state.sounds)
                                    .style(&toggle_styles::Checkbox),
                            );
                            probe.right_edge("general controls", &checkbox);
                        },
                    );
                });
                page.group("Language and region", |group| {
                    group.item(
                        SettingItem::new("Language")
                            .description("The language menus and messages are written in."),
                        |ui| {
                            let picker = ui.add(
                                Picker::new("language", &mut state.language)
                                    .items([
                                        (Some("en-gb"), "English (UK)"),
                                        (Some("it"), "Italiano"),
                                        (Some("de"), "Deutsch"),
                                    ])
                                    .width(180.0),
                            );
                            let reset = ui.add(Button::new("Reset"));
                            probe.controls("language row", [&picker, &reset]);
                            probe.right_edge("general controls", &picker);
                        },
                    );
                    group.item(
                        SettingItem::new("Text size")
                            .description("The size of text in lists and pages, in points."),
                        |ui| {
                            // The row's controls run right to left: the
                            // slider ends at the edge the switches and
                            // pickers above end at, its value before it.
                            ui.spacing_mut().item_spacing.x = spacing.small;
                            let track = tokens(ui.ctx()).shape.metrics.slider.track;
                            let slider = ui.add_sized(
                                [160.0, track],
                                Slider::new(&mut state.text_size, 11.0..=18.0).step(1.0),
                            );
                            let value = ui.add(Label::new(format!("{:.0} pt", state.text_size)));
                            probe.centred("text size row", [&value, &slider]);
                            probe.right_edge("general controls", &slider);
                        },
                    );
                });
            });
            settings.page("Appearance", |page| {
                page.icon(glyph(&ctx, "star"));
                page.group("Theme", |group| {
                    group.item(
                        SettingItem::new("Appearance").description("Light, dark or the system's."),
                        |ui| {
                            ui.add(
                                Picker::new("appearance", &mut state.appearance)
                                    .items([
                                        (Some("light"), "Light"),
                                        (Some("dark"), "Dark"),
                                        (Some("system"), "System"),
                                    ])
                                    .style(&picker_styles::Segmented),
                            );
                        },
                    );
                    group.item(
                        SettingItem::new("Density").description("How much fits in a list."),
                        |ui| {
                            ui.add(
                                Picker::new("density", &mut state.density)
                                    .items([
                                        (Some("compact"), "Compact"),
                                        (Some("comfortable"), "Comfortable"),
                                    ])
                                    .style(&picker_styles::Radio)
                                    .horizontal(),
                            );
                        },
                    );
                });
            });
            settings.page("Account", |page| {
                page.icon(glyph(&ctx, "folder"));
                page.description("Your profile, as others see it.");
                page.group("Profile", |group| {
                    group.item(
                        SettingItem::new("Public profile")
                            .description("Let anyone with the link see your name."),
                        |ui| {
                            ui.add(Toggle::without_label(&mut state.public));
                        },
                    );
                    group.item(SettingItem::new("Details").stacked(), |ui| {
                        Form::horizontal().label_width(100.0).show(ui, |form| {
                            form.field(Field::new().label("Name"), |ui| {
                                ui.add(Input::new(&mut state.name));
                            });
                            form.field(
                                Field::new()
                                    .label("Email")
                                    .description("Only used to sign in."),
                                |ui| {
                                    ui.add(Input::new(&mut state.email));
                                },
                            );
                            form.field(Field::new().label("Handle"), |ui| {
                                ui.add(Input::new(&mut state.handle).start_text("@"));
                            });
                            form.footer(|ui| {
                                let save = ui.add(Button::primary("Save"));
                                let cancel = ui.add(Button::new("Cancel"));
                                probe.controls("form footer", [&save, &cancel]);
                            });
                        });
                    });
                });
                page.group("Danger zone", |group| {
                    group.item(SettingItem::new("Sign out everywhere").stacked(), |ui| {
                        GroupBox::new().outline().show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = spacing.small;
                            ui.add(
                                Label::new("Signs out every device but this one.")
                                    .font(TextRole::Subheadline),
                            );
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = spacing.small;
                                let out = ui.add(Button::destructive("Sign out"));
                                let export = ui.add(Button::new("Export data"));
                                probe.controls("danger buttons", [&out, &export]);
                            });
                        });
                    });
                });
            });
        });
}
