use eframe::egui;
use fastframe_ui::{Combobox, PickerOption, Size};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Combobox",
    slug: "combobox",
    description: "A text field that filters a list as you type, choosing one value or several shown as tags.",
    show,
};

pub(crate) struct State {
    framework: Option<String>,
    frameworks: Vec<String>,
    grouped: Option<&'static str>,
    disabled_items: Option<&'static str>,
    tags: Vec<String>,
    known_tags: Vec<String>,
    limited: Vec<&'static str>,
    playlists: Vec<&'static str>,
    partly: Vec<&'static str>,
    sizes: [Option<&'static str>; 4],
    /// Opens the first combobox once, so the page shows its list.
    shown_open: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            framework: None,
            frameworks: vec!["SvelteKit".to_owned(), "Astro".to_owned()],
            grouped: None,
            disabled_items: None,
            tags: vec!["rust".to_owned()],
            known_tags: ["rust", "egui", "iced", "wasm"].map(str::to_owned).to_vec(),
            limited: vec!["next"],
            playlists: vec!["focus"],
            partly: vec!["road"],
            sizes: [None; 4],
            shown_open: false,
        }
    }
}

const FRAMEWORKS: [&str; 6] = [
    "Next.js",
    "SvelteKit",
    "Nuxt.js",
    "Remix",
    "Astro",
    "SolidStart",
];

/// Opens the combobox `salt` added next in `ui`, once, by focusing its
/// field and pressing Down: the gallery's way to show a list on load.
fn open_once(ui: &mut egui::Ui, salt: &str, done: &mut bool) {
    if *done {
        return;
    }
    *done = true;
    let field = ui.make_persistent_id(egui::IdSalt::new(salt)).with("field");
    ui.memory_mut(|memory| memory.request_focus(field));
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
    let state = &mut state.combobox;

    section(ui, "Default", |ui| {
        open_once(ui, "framework", &mut state.shown_open);
        // docs:begin default
        ui.add(
            Combobox::new("framework", &mut state.framework)
                .placeholder("Select framework...")
                .items(FRAMEWORKS.map(|name| (name.to_owned(), name)))
                .highlight_matches(true),
        );
        // docs:end
    });

    section(ui, "Multiple", |ui| {
        // docs:begin multiple
        ui.add(
            Combobox::multiple("frameworks", &mut state.frameworks)
                .placeholder("Select frameworks...")
                .items(FRAMEWORKS.map(|name| (name.to_owned(), name)))
                .cleanable(true)
                .width(280.0),
        );
        // docs:end
    });

    section(ui, "Groups", |ui| {
        // docs:begin groups
        ui.add(
            Combobox::new("grouped", &mut state.grouped)
                .placeholder("Select item...")
                .group(
                    "Fruits",
                    [
                        PickerOption::new("apple", "Apple"),
                        PickerOption::new("banana", "Banana"),
                    ],
                )
                .group(
                    "Vegetables",
                    [
                        PickerOption::new("carrot", "Carrot"),
                        PickerOption::new("leek", "Leek"),
                    ],
                ),
        );
        // docs:end
    });

    section(ui, "Disabled items and icons", |ui| {
        // docs:begin disabled-items
        let ctx = ui.ctx().clone();
        ui.add(
            Combobox::new("disabled-items", &mut state.disabled_items)
                .placeholder("Select a folder...")
                .entry(
                    PickerOption::new("docs", "Documents")
                        .icon(super::empty::glyph(&ctx, "folder")),
                )
                .entry(PickerOption::new("inbox", "Inbox").icon(super::empty::glyph(&ctx, "inbox")))
                .entry(
                    PickerOption::new("drive", "External drive")
                        .icon(super::empty::glyph(&ctx, "hard-drive"))
                        .disabled(true),
                ),
        );
        // docs:end
    });

    section(ui, "Create new values", |ui| {
        // docs:begin create
        let known = &mut state.known_tags;
        let options: Vec<(String, String)> =
            known.iter().map(|tag| (tag.clone(), tag.clone())).collect();
        ui.add(
            Combobox::multiple("tags", &mut state.tags)
                .placeholder("Add tags...")
                .items(options)
                .create(|text| {
                    known.push(text.to_owned());
                    text.to_owned()
                })
                .width(280.0),
        );
        // docs:end
    });

    section(ui, "Maximum selections", |ui| {
        // docs:begin max
        ui.add(
            Combobox::multiple("limited", &mut state.limited)
                .placeholder("Select up to 2 frameworks")
                .items([
                    ("next", "Next.js"),
                    ("svelte", "SvelteKit"),
                    ("nuxt", "Nuxt.js"),
                    ("remix", "Remix"),
                ])
                .max_selected(2)
                .width(280.0),
        );
        // docs:end
    });

    section(ui, "Mixed values", |ui| {
        // docs:begin mixed
        // Adding three songs to playlists: "Road trip" holds some of them.
        ui.add(
            Combobox::multiple("playlists", &mut state.playlists)
                .placeholder("Add to playlists...")
                .items([
                    ("focus", "Focus"),
                    ("road", "Road trip"),
                    ("party", "Party mix"),
                ])
                .mixed(&mut state.partly)
                .width(280.0),
        );
        // docs:end
    });

    section(ui, "Sizes", |ui| {
        // docs:begin sizes
        let sizes = [Size::XSmall, Size::Small, Size::Medium, Size::Large];
        for (index, size) in sizes.into_iter().enumerate() {
            ui.add(
                Combobox::new(("size", index), &mut state.sizes[index])
                    .placeholder("Fruit")
                    .items([("apple", "Apple"), ("pear", "Pear")])
                    .size(size)
                    .width(140.0),
            );
        }
        // docs:end
    });

    section(ui, "Disabled", |ui| {
        // docs:begin disabled
        let mut value = Some("apple");
        ui.add(
            Combobox::new("disabled", &mut value)
                .items([("apple", "Apple")])
                .disabled(true),
        );
        // docs:end
    });
}
