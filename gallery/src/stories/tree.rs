//! Tree: expandable items with indent guides, icons and lazy children.
use eframe::egui;
use fastframe_ui::{Button, Switch, Tree, TreeItem, TreeState, theme};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Tree",
    slug: "tree",
    description: "Expandable items with chevrons, icons and indent guides, one selected, the arrows opening and closing folders.",
    show,
};

pub(crate) struct State {
    files: TreeState,
    items: Vec<TreeItem>,
    guides: bool,
    icons: bool,
    plain: TreeState,
    opened: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        let mut files = TreeState::default();
        files.expand("src");
        files.expand("src/ui");
        files.selected = Some("src/ui/list.rs".to_owned());
        let mut plain = TreeState::default();
        plain.expand("Fruit");
        Self {
            files,
            items: file_tree(),
            guides: true,
            icons: true,
            plain,
            opened: None,
        }
    }
}

fn file_tree() -> Vec<TreeItem> {
    vec![
        TreeItem::new("src", "src").children([
            TreeItem::new("src/ui", "ui").children([
                TreeItem::new("src/ui/list.rs", "list.rs"),
                TreeItem::new("src/ui/table.rs", "table.rs"),
                TreeItem::new("src/ui/tree.rs", "tree.rs"),
            ]),
            TreeItem::new("src/main.rs", "main.rs"),
            TreeItem::new("src/lib.rs", "lib.rs"),
        ]),
        // Loads its children the first time it opens.
        TreeItem::new("assets", "assets").lazy(),
        TreeItem::new("target", "target").lazy().disabled(true),
        TreeItem::new("Cargo.toml", "Cargo.toml"),
        TreeItem::new("README.md", "README.md"),
    ]
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.tree;

    section(ui, "File tree", |ui| {
        // docs:begin file-tree
        ui.vertical(|ui| {
            ui.set_width(360.0);
            ui.horizontal(|ui| {
                ui.add(Switch::new(&mut state.guides).label("Indent guides"));
                ui.add(Switch::new(&mut state.icons).label("Icons"));
                if ui.add(Button::new("Reveal tree.rs").small()).clicked() {
                    state.files.reveal(&state.items, "src/ui/tree.rs");
                }
            });
            let theme = theme(ui.ctx());
            let response = egui::Frame::new()
                .stroke(egui::Stroke::new(1.0, theme.border))
                .corner_radius(theme.radius)
                .inner_margin(4)
                .show(ui, |ui| {
                    Tree::new(&mut state.files, &state.items)
                        .id_salt("files")
                        .indent_guides(state.guides)
                        .icons(state.icons)
                        .max_height(320.0)
                        .accessible_label("Files")
                        .show(ui)
                })
                .inner;
            if let Some(id) = response.load_children {
                // Fetch the folder's children; here, at once.
                if let Some(folder) = state.items.iter_mut().find(|item| item.id == id) {
                    folder.children = vec![
                        TreeItem::new(format!("{id}/logo.svg"), "logo.svg"),
                        TreeItem::new(format!("{id}/icon.png"), "icon.png"),
                    ];
                }
            }
            if let Some(id) = response.confirmed {
                state.opened = Some(id);
            }
            ui.label(match (&state.opened, &state.files.selected) {
                (Some(opened), _) => format!("Opened {opened}"),
                (None, Some(selected)) => format!("Selected {selected}"),
                _ => "Nothing selected".to_owned(),
            });
        });
        // docs:end
    });

    section(ui, "Plain", |ui| {
        // docs:begin plain
        ui.vertical(|ui| {
            ui.set_width(280.0);
            let items = [
                TreeItem::new("Fruit", "Fruit").children([
                    TreeItem::new("Apple", "Apple"),
                    TreeItem::new("Banana", "Banana"),
                ]),
                TreeItem::new("Vegetables", "Vegetables").children([
                    TreeItem::new("Carrot", "Carrot"),
                    TreeItem::new("Leek", "Leek"),
                ]),
            ];
            Tree::new(&mut state.plain, &items)
                .id_salt("plain")
                .icons(false)
                .indent_guides(false)
                .show(ui);
        });
        // docs:end
    });
}
