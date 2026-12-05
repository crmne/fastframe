use eframe::egui;
use fastframe_ui::{
    Picker, PickerConfiguration, PickerLayout, PickerOption, PickerPicture, PickerStyle, Size,
    UiExt, picker_styles, tokens,
};

use super::specimens::solco::choices::{WAVEFORM_LOOKS, families, halves, waveform_preview};
use super::specimens::solco::palette::Pal;
use super::specimens::spotifast::media::{SKINS, Thumb, paint_skin_picture};
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Picker",
    slug: "picker",
    description: "Chooses one value from a set. A style decides how: a menu with search, groups and keyboard control, radio buttons, a segmented bar, picture tiles, cards, or your own.",
    show,
};

#[derive(Clone, Copy, PartialEq)]
enum Delivery {
    Standard,
    Express,
    Pickup,
}

#[derive(Clone, Copy, PartialEq)]
enum Billing {
    Monthly,
    Yearly,
    Lifetime,
}

pub(crate) struct State {
    fruit: Option<&'static str>,
    country: Option<&'static str>,
    language: Option<&'static str>,
    framework: &'static str,
    sizes: [usize; 4],
    ui: &'static str,
    empty: Option<&'static str>,
    /// Opens the first menu once, so the page shows its list.
    shown_open: bool,
    delivery: Delivery,
    billing: Billing,
    radio_size: usize,
    period: usize,
    appearance: usize,
    family: usize,
    waveform: usize,
    families: Option<Vec<(String, [Pal; 2])>>,
    scope: usize,
    sync: usize,
    skin: usize,
    every: [usize; 3],
    density: usize,
}

impl Default for State {
    fn default() -> Self {
        Self {
            fruit: Some("banana"),
            country: None,
            language: Some("rust"),
            framework: "svelte",
            sizes: [0, 1, 2, 3],
            ui: "egui",
            empty: None,
            shown_open: false,
            delivery: Delivery::Standard,
            billing: Billing::Yearly,
            radio_size: 2,
            period: 1,
            appearance: 0,
            family: 0,
            waveform: 0,
            families: None,
            scope: 0,
            sync: 1,
            skin: 1,
            every: [0, 1, 2],
            density: 0,
        }
    }
}

const FRUITS: [(&str, &str); 6] = [
    ("apple", "Apple"),
    ("banana", "Banana"),
    ("blueberry", "Blueberry"),
    ("grapes", "Grapes"),
    ("pineapple", "Pineapple"),
    ("strawberry", "Strawberry"),
];

/// Opens the menu `salt` added next in `ui`, once, by focusing it and
/// pressing Down for it: the gallery's way to show a list on load.
fn open_once(ui: &mut egui::Ui, salt: &str, done: &mut bool) {
    if *done {
        return;
    }
    *done = true;
    let id = ui.make_persistent_id(egui::IdSalt::new(salt));
    ui.memory_mut(|memory| memory.request_focus(id));
    ui.input_mut(|input| {
        input.events.push(egui::Event::Key {
            key: egui::Key::ArrowDown,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
    });
}

// docs:begin custom-style
/// Words in a row that wash with the accent when chosen or hovered, written
/// in a few lines: the picker still lays them out, clicks, focuses, moves
/// with the arrow keys and speaks to screen readers as every picker does.
struct Chips;

impl PickerStyle for Chips {
    fn layout(&self, _horizontal: bool) -> PickerLayout {
        PickerLayout::Row {
            spacing: 8.0,
            wrap: true,
        }
    }

    fn size(&self, ui: &egui::Ui, option: &PickerConfiguration<'_>) -> egui::Vec2 {
        let text = option.label_galley(ui, egui::FontId::proportional(14.0));
        egui::vec2((text.size().x + 16.0).max(32.0), 32.0)
    }

    fn paint(&self, ui: &egui::Ui, option: &PickerConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let lit = option.state.selected || option.state.hovered;
        let (fill, text) = if lit {
            (theme.accent, theme.accent_foreground)
        } else {
            (egui::Color32::TRANSPARENT, theme.foreground)
        };
        ui.painter()
            .rect_filled(option.rect, theme.shape.radius, fill);
        option.paint_label(ui, egui::FontId::proportional(14.0), text);
        option.paint_focus_ring(ui, theme.shape.radius);
    }
}
// docs:end

#[expect(
    clippy::too_many_lines,
    reason = "one section after another, as every story"
)]
fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.picker;

    section(ui, "Default", |ui| {
        open_once(ui, "fruit", &mut state.shown_open);
        // docs:begin default
        ui.add(
            Picker::new("fruit", &mut state.fruit)
                .placeholder("Select a fruit")
                .items(FRUITS.map(|(value, label)| (Some(value), label)))
                .width(200.0),
        );
        // docs:end
    });

    section(ui, "Groups and disabled options", |ui| {
        // docs:begin groups
        ui.add(
            Picker::new("country", &mut state.country)
                .placeholder("Select a country")
                .group(
                    "Europe",
                    [
                        PickerOption::new(Some("de"), "Germany"),
                        PickerOption::new(Some("it"), "Italy"),
                        PickerOption::new(Some("ch"), "Switzerland").disabled(true),
                    ],
                )
                .group(
                    "Asia",
                    [
                        PickerOption::new(Some("jp"), "Japan"),
                        PickerOption::new(Some("kr"), "South Korea"),
                    ],
                )
                .width(200.0),
        );
        // docs:end
    });

    section(ui, "Search and clear", |ui| {
        // docs:begin search
        ui.add(
            Picker::new("language", &mut state.language)
                .placeholder("Language")
                .items([
                    (Some("rust"), "Rust"),
                    (Some("go"), "Go"),
                    (Some("zig"), "Zig"),
                    (Some("swift"), "Swift"),
                    (Some("kotlin"), "Kotlin"),
                    (Some("ruby"), "Ruby"),
                    (Some("elixir"), "Elixir"),
                ])
                .searchable(true)
                .search_placeholder("Search...")
                .highlight_matches(true)
                .cleanable(true)
                .width(200.0),
        );
        // docs:end
    });

    section(ui, "Sizes", |ui| {
        // docs:begin sizes
        let sizes = [Size::XSmall, Size::Small, Size::Medium, Size::Large];
        for (index, size) in sizes.into_iter().enumerate() {
            ui.add(
                Picker::new(("size", index), &mut state.sizes[index])
                    .items([
                        (0, "Extra small"),
                        (1, "Small"),
                        (2, "Medium"),
                        (3, "Large"),
                    ])
                    .size(size),
            );
        }
        // docs:end
    });

    section(ui, "Title prefix", |ui| {
        // docs:begin prefix
        ui.add(
            Picker::new("ui", &mut state.ui)
                .items([("egui", "egui"), ("slint", "Slint"), ("iced", "iced")])
                .title_prefix("UI: "),
        );
        // docs:end
    });

    section(ui, "Menu width and height", |ui| {
        // docs:begin menu
        ui.add(
            Picker::new("framework", &mut state.framework)
                .items([
                    ("next", "Next.js"),
                    ("svelte", "SvelteKit"),
                    ("nuxt", "Nuxt.js"),
                    ("remix", "Remix"),
                    ("astro", "Astro"),
                    ("solid", "SolidStart"),
                    ("qwik", "Qwik City"),
                    ("fresh", "Fresh"),
                ])
                .icon(super::empty::glyph(ui.ctx(), "search"))
                .width(160.0)
                .menu_width(280.0)
                .menu_max_height(160.0),
        );
        // docs:end
    });

    section(ui, "Disabled", |ui| {
        // docs:begin disabled
        let mut value = "banana";
        ui.add(
            Picker::new("disabled", &mut value)
                .items(FRUITS)
                .disabled(true)
                .width(200.0),
        );
        // docs:end
    });

    section(ui, "Empty", |ui| {
        // docs:begin empty
        ui.add(
            Picker::new("empty", &mut state.empty)
                .placeholder("No options yet")
                .searchable(true)
                .empty_text("Nothing to choose from.")
                .width(200.0),
        );
        // docs:end
    });

    section(ui, "Radio: delivery", |ui| {
        // docs:begin radio
        ui.vertical(|ui| {
            ui.set_max_width(320.0);
            ui.add(
                Picker::new("delivery", &mut state.delivery)
                    .style(&picker_styles::Radio)
                    .entry(
                        PickerOption::new(Delivery::Standard, "Standard delivery")
                            .description("Arrives in 3 to 5 business days."),
                    )
                    .entry(
                        PickerOption::new(Delivery::Express, "Express delivery")
                            .description("Arrives the next business day."),
                    )
                    .entry(
                        PickerOption::new(Delivery::Pickup, "Store pickup")
                            .description("Unavailable for this order.")
                            .disabled(true),
                    ),
            );
        });
        // docs:end
    });

    section(ui, "Radio: billing cycle", |ui| {
        // docs:begin radio-horizontal
        ui.add(
            Picker::new("billing", &mut state.billing)
                .style(&picker_styles::Radio)
                .horizontal()
                .items([
                    (Billing::Monthly, "Monthly"),
                    (Billing::Yearly, "Yearly"),
                    (Billing::Lifetime, "Lifetime"),
                ]),
        );
        // docs:end
    });

    section(ui, "Radio: sizes", |ui| {
        // docs:begin radio-sizes
        let sizes = [Size::XSmall, Size::Small, Size::Medium, Size::Large];
        let labels = ["Extra small", "Small", "Medium", "Large"];
        for (index, (size, label)) in sizes.into_iter().zip(labels).enumerate() {
            ui.add(
                Picker::new(("radio-size", index), &mut state.radio_size)
                    .style(&picker_styles::Radio)
                    .item(index, label)
                    .size(size),
            );
        }
        // docs:end
    });

    section(ui, "Segmented", |ui| {
        // docs:begin segmented
        ui.add(
            Picker::new("period", &mut state.period)
                .style(&picker_styles::Segmented)
                .items([(0, "Day"), (1, "Week"), (2, "Month")]),
        );
        // docs:end
    });

    let families = state.families.get_or_insert_with(families);
    let family = state.family.min(families.len().saturating_sub(1));
    section(ui, "Tiles: Match system is half dark, half light", |ui| {
        let Some((_, looks)) = families.get(family) else {
            return;
        };
        // docs:begin tiles
        ui.add(
            Picker::new("appearance", &mut state.appearance)
                .style(&picker_styles::Tiles)
                .items([(0, "Match system"), (1, "Dark"), (2, "Light")])
                .pictures(&|ui, index, preview| {
                    match index {
                        0 => halves(ui, preview, looks, false),
                        1 => halves(ui, preview, &[looks[0], looks[0]], true),
                        _ => halves(ui, preview, &[looks[1], looks[1]], true),
                    }
                    PickerPicture::Shown
                }),
        );
        // docs:end
    });
    section(
        ui,
        "Tiles: each theme half its dark, half its light",
        |ui| {
            ui.add(
                Picker::new("theme", &mut state.family)
                    .style(&picker_styles::Tiles)
                    .items(
                        families
                            .iter()
                            .enumerate()
                            .map(|(index, (name, _))| (index, name.as_str())),
                    )
                    .pictures(&|ui, index, preview| {
                        halves(ui, preview, &families[index].1, false);
                        PickerPicture::Shown
                    }),
            );
        },
    );
    section(ui, "Tiles: waveform looks", |ui| {
        ui.add(
            Picker::new("waveform", &mut state.waveform)
                .style(&picker_styles::Tiles)
                .items(WAVEFORM_LOOKS.into_iter().enumerate())
                .picture_size(egui::vec2(92.0, 44.0))
                .pictures(&|ui, look, preview| {
                    waveform_preview(ui, look, preview);
                    PickerPicture::Shown
                }),
        );
    });

    section(ui, "Cards: a pair shares the taller card's height", |ui| {
        let width = ui.available_width().min(620.0);
        ui.allocate_ui(egui::vec2(width, 0.0), |ui| {
            ui.set_width(width);
            // docs:begin cards
            ui.add(
                Picker::new("scope", &mut state.scope)
                    .style(&picker_styles::Cards)
                    .entry(
                        PickerOption::new(0, "Everything")
                            .description("All 48 playlists, and the 2,316 tracks in them."),
                    )
                    .entry(
                        PickerOption::new(1, "Chosen playlists")
                            .description("Only the playlists you tick, and the tracks in them."),
                    ),
            );
            // docs:end
        });
    });
    section(ui, "Cards: narrow, stacked", |ui| {
        ui.allocate_ui(egui::vec2(320.0, 0.0), |ui| {
            ui.set_width(320.0);
            ui.add(
                Picker::new("sync", &mut state.sync)
                    .style(&picker_styles::Cards)
                    .entry(PickerOption::new(0, "Copy new tracks").description(
                        "Tracks added since the last sync are copied; nothing on the drive is removed.",
                    ))
                    .entry(PickerOption::new(1, "Mirror the library").description(
                        "The drive ends up matching the library, removed tracks included.",
                    )),
            );
        });
    });

    let surface = |ui: &mut egui::Ui, width: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
        let theme = tokens(ui.ctx());
        egui::Frame::new()
            .fill(theme.secondary.background)
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(16.0)
            .show(ui, |ui| {
                ui.set_width(width);
                add(ui);
            });
    };
    // docs:begin picture-cards
    let skin_pictures = |ui: &egui::Ui, index: usize, picture: egui::Rect| match SKINS[index].1 {
        Thumb::Picture => {
            paint_skin_picture(ui, picture, index);
            PickerPicture::Shown
        }
        Thumb::Placeholder => PickerPicture::Loading,
        Thumb::Failed => PickerPicture::Missing,
    };
    // docs:end
    section(
        ui,
        "Picture cards: a picture, a placeholder, a failed picture",
        |ui| {
            let width = ui.available_width() - 32.0;
            surface(ui, width, &mut |ui| {
                // docs:begin picture-cards-grid
                ui.add(
                    Picker::new("skin", &mut state.skin)
                        .style(&picker_styles::PictureCards)
                        .items(
                            SKINS
                                .iter()
                                .enumerate()
                                .map(|(index, (name, _))| (index, *name)),
                        )
                        .pictures(&skin_pictures),
                );
                // docs:end
            });
        },
    );
    section(ui, "Picture cards: narrow, fewer columns", |ui| {
        ui.allocate_ui(egui::vec2(340.0, 600.0), |ui| {
            surface(ui, 308.0, &mut |ui| {
                ui.add(
                    Picker::new("skin-narrow", &mut state.skin)
                        .style(&picker_styles::PictureCards)
                        .items(
                            SKINS
                                .iter()
                                .enumerate()
                                .map(|(index, (name, _))| (index, *name)),
                        )
                        .pictures(&skin_pictures),
                );
            });
        });
    });

    section(ui, "Styles", |ui| {
        // docs:begin styles
        let styles: [&dyn PickerStyle; 3] = [
            &picker_styles::Menu,
            &picker_styles::Segmented,
            &picker_styles::Radio,
        ];
        for (index, style) in styles.into_iter().enumerate() {
            ui.add(
                Picker::new(("style", index), &mut state.every[index])
                    .items([(0, "Day"), (1, "Week"), (2, "Month")])
                    .horizontal()
                    .style(style),
            );
        }
        // docs:end
    });

    section(ui, "Environment", |ui| {
        // docs:begin environment
        ui.control_size(Size::Small, |ui| {
            ui.picker_style(picker_styles::Segmented, |ui| {
                ui.add(Picker::new("env-period", &mut state.period).items([
                    (0, "Day"),
                    (1, "Week"),
                    (2, "Month"),
                ]));
                ui.add(
                    Picker::new("env-billing", &mut state.billing)
                        .items([(Billing::Monthly, "Monthly"), (Billing::Yearly, "Yearly")]),
                );
            });
        });
        // docs:end
    });

    section(ui, "Your own style", |ui| {
        // docs:begin your-own
        ui.add(
            Picker::new("density", &mut state.density)
                .style(&Chips)
                .items([(0, "Compact"), (1, "Comfortable"), (2, "Spacious")]),
        );
        // docs:end
    });
}
