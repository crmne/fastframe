use eframe::egui;
use fastframe_ui::{
    Button, GroupBoxVariant, SettingItem, Settings, Slider, Toggle, theme, toggle_styles,
};

use super::empty::glyph;
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Settings",
    slug: "settings",
    description: "A settings view: searchable pages in a sidebar, titled groups of rows, each with a title, a description and a control on the right that moves under the text when there is no room.",
    show,
};

pub(crate) struct State {
    dark: bool,
    follow_system: bool,
    font_size: f32,
    line_height: f32,
    locked: bool,
    name: String,
    outline: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            dark: false,
            follow_system: true,
            font_size: 14.0,
            line_height: 1.5,
            locked: false,
            name: "Jason Lee".to_owned(),
            outline: true,
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.settings;
    if ui
        .add(
            Button::new("Outlined groups")
                .small()
                .selected(state.outline),
        )
        .clicked()
    {
        state.outline = !state.outline;
    }

    section(ui, "Settings", |ui| {
        let border = theme(ui.ctx()).border;
        egui::Frame::new()
            .stroke(egui::Stroke::new(1.0, border))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.allocate_ui(egui::vec2(ui.available_width(), 520.0), |ui| {
                    settings(ui, state);
                });
            });
    });
}

fn settings(ui: &mut egui::Ui, state: &mut State) {
    let variant = if state.outline {
        GroupBoxVariant::Outline
    } else {
        GroupBoxVariant::Normal
    };
    let general = glyph(ui.ctx(), "sun");
    let about = glyph(ui.ctx(), "building");
    // docs:begin settings
    Settings::new("story-settings")
        .group_variant(variant)
        .show(ui, |settings| {
            settings.page("General", |page| {
                page.icon(general.clone());
                page.description("How the gallery looks and reads.");
                page.group("Appearance", |group| {
                    group.item(
                        SettingItem::new("Dark mode")
                            .description("Switch between light and dark themes.")
                            .keywords(["theme"]),
                        |ui| {
                            ui.add(Toggle::without_label(&mut state.dark));
                        },
                    );
                    group.item(
                        SettingItem::new("Follow the system")
                            .description("Switch theme with the system's setting."),
                        |ui| {
                            ui.add(
                                Toggle::new(&mut state.follow_system, "")
                                    .style(&toggle_styles::Checkbox),
                            );
                        },
                    );
                });
                page.group("Font", |group| {
                    group.item(
                        SettingItem::new("Font size")
                            .description("The size of text everywhere, in points.")
                            .keywords(["zoom"]),
                        |ui| {
                            ui.add(Slider::new(&mut state.font_size, 10.0..=24.0));
                        },
                    );
                    group.item(
                        SettingItem::new("Line height")
                            .description("The space between lines, as a multiple of the size."),
                        |ui| {
                            ui.add(Slider::new(&mut state.line_height, 1.0..=2.0));
                        },
                    );
                });
                page.group("Other", |group| {
                    group.item(
                        SettingItem::new("Lock settings")
                            .description("Keep the settings below from changing."),
                        |ui| {
                            ui.add(Toggle::without_label(&mut state.locked));
                        },
                    );
                    group.item(
                        SettingItem::new("Display name")
                            .description("The name others see.")
                            .disabled(state.locked)
                            .stacked(),
                        |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut state.name).desired_width(240.0),
                            );
                        },
                    );
                });
            });
            settings.page("About", |page| {
                page.icon(about.clone());
                page.group("", |group| {
                    group.note(
                        SettingItem::new("fastframe gallery")
                            .description("Every component in every state, in the browser."),
                    );
                    group.item(
                        SettingItem::new("Licence").description("MIT and Apache-2.0"),
                        |ui| {
                            ui.add(Button::new("View").small());
                        },
                    );
                });
            });
        });
    // docs:end
}
