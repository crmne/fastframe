use eframe::egui;
use fastframe_ui::{Select, SelectItem, Size};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Select",
    slug: "select",
    description: "A trigger showing the chosen value and a popup list of options, with search, groups and keyboard control.",
    show,
};

pub(crate) struct State {
    fruit: Option<&'static str>,
    country: Option<&'static str>,
    language: Option<&'static str>,
    framework: &'static str,
    sizes: [usize; 4],
    ui: &'static str,
    empty: Option<&'static str>,
    /// Opens the first select once, so the page shows its popup.
    shown_open: bool,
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

/// Opens the select `salt` added next in `ui`, once, by focusing it and
/// pressing Down for it: the gallery's way to show a popup on load.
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

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.select;

    section(ui, "Default", |ui| {
        open_once(ui, "fruit", &mut state.shown_open);
        // docs:begin default
        ui.add(
            Select::new("fruit", &mut state.fruit)
                .placeholder("Select a fruit")
                .items(FRUITS.map(|(value, label)| (Some(value), label)))
                .width(200.0),
        );
        // docs:end
    });

    section(ui, "Groups and disabled options", |ui| {
        // docs:begin groups
        ui.add(
            Select::new("country", &mut state.country)
                .placeholder("Select a country")
                .group(
                    "Europe",
                    [
                        SelectItem::new(Some("de"), "Germany"),
                        SelectItem::new(Some("it"), "Italy"),
                        SelectItem::new(Some("ch"), "Switzerland").disabled(true),
                    ],
                )
                .group(
                    "Asia",
                    [
                        SelectItem::new(Some("jp"), "Japan"),
                        SelectItem::new(Some("kr"), "South Korea"),
                    ],
                )
                .width(200.0),
        );
        // docs:end
    });

    section(ui, "Search and clear", |ui| {
        // docs:begin search
        ui.add(
            Select::new("language", &mut state.language)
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
                .searchable()
                .search_placeholder("Search...")
                .highlight_matches()
                .cleanable()
                .width(200.0),
        );
        // docs:end
    });

    section(ui, "Sizes", |ui| {
        // docs:begin sizes
        let sizes = [Size::XSmall, Size::Small, Size::Medium, Size::Large];
        for (index, size) in sizes.into_iter().enumerate() {
            ui.add(
                Select::new(("size", index), &mut state.sizes[index])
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
            Select::new("ui", &mut state.ui)
                .items([("egui", "egui"), ("gpui", "GPUI"), ("iced", "iced")])
                .title_prefix("UI: "),
        );
        // docs:end
    });

    section(ui, "Menu width and height", |ui| {
        // docs:begin menu
        ui.add(
            Select::new("framework", &mut state.framework)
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
            Select::new("disabled", &mut value)
                .items(FRUITS)
                .disabled(true)
                .width(200.0),
        );
        // docs:end
    });

    section(ui, "Empty", |ui| {
        // docs:begin empty
        ui.add(
            Select::new("empty", &mut state.empty)
                .placeholder("No options yet")
                .searchable()
                .empty_text("Nothing to choose from.")
                .width(200.0),
        );
        // docs:end
    });
}
