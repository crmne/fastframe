//! A notes app, as Bear or Obsidian: folders in a sidebar that folds to a
//! rail, a searchable list of notes, open notes in a dock split three
//! ways, collaborators' avatars, and a status bar with the word count and
//! the sync; a popover to share the note.

use eframe::egui;
use fastframe_ui::{
    Avatar, AvatarGroup, Badge, Button, Input, Kbd, Label, List, ListIndex, ListState, Popover,
    Separator, SidebarHeader, SidebarMenuItem, SidebarToggleButton, Size, StatusBar, Tab, TabBar,
    Tag, TagColor, TextRole, TitleBar, Toggle, Toolbar, Tree, TreeItem, TreeState, button_styles,
    tab_bar_styles, tokens,
};
use fastframe_ui_dock::{Dock, DockState, NodeIndex, TabViewer};

use super::super::Story;
use super::super::empty::glyph;
use super::{Probe, TestApp, centred_row, centred_stack, padded};

pub(crate) const APP: TestApp = TestApp {
    name: "Notes",
    slug: "test-notes",
    click: None,
    draw,
};

/// The notes with the sidebar folded to its rail.
pub(crate) const RAIL: TestApp = TestApp {
    name: "Notes, sidebar folded",
    slug: "test-notes-rail",
    click: None,
    draw: |ui, state, probe| {
        state.notes.rail = true;
        draw(ui, state, probe);
    },
};

/// The notes with the share popover open.
pub(crate) const SHARE: TestApp = TestApp {
    name: "Notes, sharing",
    slug: "test-notes-share",
    click: None,
    draw: |ui, state, probe| {
        state.notes.share = true;
        draw(ui, state, probe);
    },
};

pub(crate) const STORY: Story = Story {
    name: "Notes",
    slug: "test-notes",
    description: "A notes app: folders with counts, a list of notes, a dock of open notes, collaborators and a status bar.",
    show: |ui, state| super::window(ui, state, &APP),
};

/// A sidebar row: its name, icon, an unread badge and a muted count.
struct Folder {
    name: &'static str,
    icon: &'static str,
    badge: usize,
    count: Option<&'static str>,
}

const LIBRARY: [Folder; 4] = [
    Folder {
        name: "All notes",
        icon: "inbox",
        badge: 0,
        count: Some("486"),
    },
    Folder {
        name: "Shared with me",
        icon: "download",
        badge: 12,
        count: None,
    },
    Folder {
        name: "Starred",
        icon: "star",
        badge: 0,
        count: Some("9"),
    },
    Folder {
        name: "Trash",
        icon: "hard-drive",
        badge: 0,
        count: Some("38"),
    },
];

const FOLDERS: [Folder; 4] = [
    Folder {
        name: "Hiking club",
        icon: "folder",
        badge: 7,
        count: None,
    },
    Folder {
        name: "Team wiki",
        icon: "building",
        badge: 128,
        count: None,
    },
    Folder {
        name: "Journal",
        icon: "sun",
        badge: 0,
        count: Some("312"),
    },
    Folder {
        name: "Recipes",
        icon: "folder",
        badge: 0,
        count: Some("57"),
    },
];

/// A made-up note in the list.
struct Note {
    title: &'static str,
    preview: &'static str,
    date: &'static str,
}

const NOTES: [Note; 7] = [
    Note {
        title: "Ridge walk",
        preview: "Meet at the station at nine. Ridge first, down by the river, lunch at the hut.",
        date: "09:41",
    },
    Note {
        title: "Packing list",
        preview: "Two thermoses, the paper map, compasses from Dev, rain covers.",
        date: "08:12",
    },
    Note {
        title: "Hut menu",
        preview: "Soup of the day, bread, cheese. Cash only, no cards.",
        date: "Yesterday",
    },
    Note {
        title: "Train times",
        preview: "The 08:20 is the last one that makes the bus connection.",
        date: "Yesterday",
    },
    Note {
        title: "Ideas for May",
        preview: "The lake loop, the gorge if the bridge is open, a night walk.",
        date: "Tue",
    },
    Note {
        title: "Club fees",
        preview: "Due by the end of the month, same as last year.",
        date: "Mon",
    },
    Note {
        title: "Photos from March",
        preview: "Forty-two pictures, most of them of the same waterfall.",
        date: "Sun",
    },
];

/// The people the note is shared with: name, email, role, and whether
/// they have a picture.
const PEOPLE: [(&str, &str, &str, bool); 5] = [
    ("Fern Post", "fern@example.org", "Owner", true),
    ("Mara Quint", "mara@example.org", "Can edit", false),
    ("Ben Ito", "ben@example.org", "Can edit", true),
    ("Cleo Marsh", "cleo@example.org", "Can view", false),
    ("Dev Patel", "dev@example.org", "Can view", true),
];

/// Everyone with access, past those the share list shows.
const SHARED_WITH: usize = 9;

/// What a dock tab shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pane {
    Note(usize),
    Outline,
    Backlinks,
    Tasks,
}

impl Pane {
    fn title(self) -> &'static str {
        match self {
            Self::Note(index) => NOTES[index].title,
            Self::Outline => "Outline",
            Self::Backlinks => "Backlinks",
            Self::Tasks => "Tasks",
        }
    }
}

pub(crate) struct State {
    rail: bool,
    share: bool,
    share_tab: usize,
    folder: usize,
    list: ListState,
    search: String,
    dock: DockState<Pane>,
    outline: TreeState,
    headings: Vec<TreeItem>,
    tasks: [bool; 4],
}

impl Default for State {
    fn default() -> Self {
        // Every note open in the editor, more than its tab bar holds.
        let mut dock = DockState::new((0..NOTES.len()).map(Pane::Note).collect());
        let surface = dock.main_surface_mut();
        let [editor, _side] = surface.split_right(
            NodeIndex::root(),
            0.72,
            vec![Pane::Outline, Pane::Backlinks],
        );
        surface.split_below(editor, 0.7, vec![Pane::Tasks]);
        let mut list = ListState::default();
        list.selected = Some(ListIndex::new(0, 0));
        let headings = vec![
            TreeItem::new("plan", "Plan").children([
                TreeItem::new("plan/route", "Route"),
                TreeItem::new("plan/lunch", "Lunch"),
            ]),
            TreeItem::new("bring", "What to bring"),
            TreeItem::new("after", "Afterwards"),
        ];
        let mut outline = TreeState::default();
        outline.expand("plan");
        outline.selected = Some("plan/route".to_owned());
        Self {
            rail: false,
            share: false,
            share_tab: 0,
            folder: 1,
            list,
            search: String::new(),
            dock,
            outline,
            headings,
            tasks: [true, true, false, false],
        }
    }
}

/// A made-up portrait for avatar `seed`: a head and shoulders on a
/// coloured ground, drawn once into a texture, as an app holds the
/// pictures it downloaded.
fn portrait(ctx: &egui::Context, seed: usize) -> egui::Image<'static> {
    let key = egui::Id::NULL.with(("test-notes-portrait", seed));
    let texture = ctx.data_mut(|data| data.get_temp::<egui::TextureHandle>(key));
    let texture = texture.unwrap_or_else(|| {
        const SIDE: usize = 64;
        let grounds = [
            egui::Color32::from_rgb(0x8e, 0xb8, 0xd8),
            egui::Color32::from_rgb(0xd8, 0xb0, 0x8e),
            egui::Color32::from_rgb(0xa8, 0xc8, 0x9a),
        ];
        let skins = [
            egui::Color32::from_rgb(0xf1, 0xc2, 0x9b),
            egui::Color32::from_rgb(0x8d, 0x5a, 0x3b),
            egui::Color32::from_rgb(0xc6, 0x8e, 0x64),
        ];
        let shirts = [
            egui::Color32::from_rgb(0x2f, 0x4a, 0x6b),
            egui::Color32::from_rgb(0x6b, 0x2f, 0x3c),
            egui::Color32::from_rgb(0x3c, 0x5a, 0x2f),
        ];
        let (ground, skin, shirt) = (
            grounds[seed % 3],
            skins[(seed / 3 + seed) % 3],
            shirts[(seed + 1) % 3],
        );
        let mut image = egui::ColorImage::filled([SIDE, SIDE], ground);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let head = ((fx - 32.0) / 12.0).powi(2) + ((fy - 26.0) / 14.0).powi(2) <= 1.0;
                let body = ((fx - 32.0) / 26.0).powi(2) + ((fy - 66.0) / 22.0).powi(2) <= 1.0;
                if head {
                    image[(x, y)] = skin;
                } else if body {
                    image[(x, y)] = shirt;
                }
            }
        }
        let texture = ctx.load_texture(
            format!("test-notes-portrait-{seed}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        ctx.data_mut(|data| data.insert_temp(key, texture.clone()));
        texture
    });
    egui::Image::from_texture(egui::load::SizedTexture::from_handle(&texture))
}

/// A person's avatar: their picture when they have one, else their
/// initials.
fn person<'a>(ctx: &egui::Context, index: usize) -> Avatar<'a> {
    let (name, _, _, picture) = PEOPLE[index];
    let avatar = Avatar::new().name(name);
    if picture {
        avatar.image(portrait(ctx, index))
    } else {
        avatar
    }
}

/// Everyone the note is shared with, pictures and initials mixed, past
/// the five named: as a group shows them.
fn everyone<'a>(ctx: &egui::Context) -> Vec<Avatar<'a>> {
    let mut avatars: Vec<Avatar<'a>> = (0..PEOPLE.len()).map(|index| person(ctx, index)).collect();
    for name in ["Ana Ruiz", "Ivo Lund", "Rhea Stone", "Theo Vance"]
        .into_iter()
        .take(SHARED_WITH - PEOPLE.len())
    {
        avatars.push(Avatar::new().name(name));
    }
    avatars
}

fn draw(ui: &mut egui::Ui, state: &mut super::State, probe: &mut Probe) {
    let state = &mut state.notes;
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let title = TitleBar::new().title("Notes").show(ui, |bar| {
        bar.right(|ui| {
            let new = ui.add(Button::primary("New note").small());
            probe.bar("title bar actions", [&new]);
            new
        })
    });
    probe.trailing_edge("title bar", title.response.rect, [&title.inner]);
    // The status bar takes the height of what is in it, along the bottom.
    egui::Panel::bottom("notes-status")
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::NONE)
        .show(ui, |ui| status_bar(ui, probe));
    let body = ui.available_rect_before_wrap();
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    row.spacing_mut().item_spacing = egui::Vec2::ZERO;
    sidebar(&mut row, state);
    let list_width = 300.0;
    let list_rect =
        egui::Rect::from_min_size(row.cursor().min, egui::vec2(list_width, body.height()));
    let mut list_ui = row.new_child(
        egui::UiBuilder::new()
            .max_rect(list_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    list_ui.set_clip_rect(list_rect.intersect(row.clip_rect()));
    note_list(&mut list_ui, state, probe);
    row.allocate_rect(list_rect, egui::Sense::hover());
    row.painter().vline(
        list_rect.right() - 0.5,
        list_rect.y_range(),
        egui::Stroke::new(1.0, tokens(row.ctx()).border),
    );
    let dock_rect = egui::Rect::from_min_max(egui::pos2(list_rect.right(), body.top()), body.max);
    let mut dock_ui = row.new_child(egui::UiBuilder::new().max_rect(dock_rect));
    let mut panes = Panes {
        share: &mut state.share,
        share_tab: &mut state.share_tab,
        outline: &mut state.outline,
        headings: &state.headings,
        tasks: &mut state.tasks,
        probe,
    };
    Dock::new(&mut state.dock)
        .id_salt("test-notes-dock")
        .size(Size::Small)
        .show(&mut dock_ui, &mut panes);
}

fn sidebar(row: &mut egui::Ui, state: &mut State) {
    let folder = &mut state.folder;
    fastframe_ui::Sidebar::new("notes-sidebar")
        .width(224.0)
        .collapsed(state.rail)
        .show(row, |nav| {
            nav.header(|nav| {
                let tile = tokens(nav.ui().ctx()).hues.yellow;
                let icon = glyph(nav.ui().ctx(), "folder");
                nav.add_header(
                    SidebarHeader::new("Fern's notes")
                        .subtitle("Synced on 3 devices")
                        .icon(icon)
                        .tile(tile),
                );
            });
            nav.content(|nav| {
                let mut index = 0;
                for (group, folders) in [("Library", &LIBRARY), ("Folders", &FOLDERS)] {
                    nav.group(group, |nav| {
                        for entry in folders {
                            let mut item = SidebarMenuItem::new(entry.name)
                                .icon(glyph(nav.ui().ctx(), entry.icon))
                                .badge(entry.badge)
                                .active(*folder == index);
                            if let Some(count) = entry.count {
                                item = item.suffix(move |ui| {
                                    let muted = tokens(ui.ctx()).muted_foreground;
                                    ui.add(Label::new(count).font(TextRole::Caption).color(muted));
                                });
                            }
                            if nav.item(item).clicked() {
                                *folder = index;
                            }
                            index += 1;
                        }
                    });
                }
            });
        });
}

fn note_list(ui: &mut egui::Ui, state: &mut State, probe: &mut Probe) {
    let theme = tokens(ui.ctx());
    let spacing = theme.shape.spacing;
    let search = &mut state.search;
    let rail = &mut state.rail;
    let toolbar = Toolbar::new().size(Size::Small).show(ui, |bar| {
        let toggle = bar.add(SidebarToggleButton::new(*rail));
        if toggle.clicked() {
            *rail = !*rail;
        }
        let shortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::K);
        let field = bar.add(
            Input::search(search)
                .placeholder("Search notes")
                .small()
                .end(move |ui| {
                    ui.add(Kbd::shortcut(shortcut));
                }),
        );
        bar.right(|bar| {
            let sort = bar.button(Button::ghost("Sort"));
            probe.bar("note list toolbar", [&toggle, &field, &sort]);
            [toggle, sort]
        })
    });
    probe.bar_edges("toolbar", toolbar.response.rect, &toolbar.inner);
    padded(
        ui,
        probe,
        "list header",
        egui::vec2(super::inset(ui), spacing.small),
        |ui, probe| {
            centred_row(ui, |ui| {
                ui.spacing_mut().item_spacing.x = spacing.small;
                let name = ui.add(Label::new("Team wiki").font(TextRole::Headline));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let count = ui.add(
                        Label::new("128 notes")
                            .font(TextRole::Caption)
                            .color(theme.muted_foreground),
                    );
                    probe.centred("list header", [&name, &count]);
                });
            });
        },
    );
    let query = state.search.to_lowercase();
    let shown: Vec<&Note> = NOTES
        .iter()
        .filter(|note| note.title.to_lowercase().contains(&query))
        .collect();
    let mut rows = Vec::new();
    List::new(&mut state.list, shown.len())
        .id_salt("test-notes-list")
        .label(|index| shown[index.row].title.to_owned())
        .accessibility_label("Notes")
        .show(ui, |ui, row| {
            let note = shown[row.index.row];
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = spacing.xxsmall;
                let top = centred_row(ui, |ui| {
                    let title = ui.add(Label::new(note.title).font(TextRole::Headline));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let date = ui.add(
                            Label::new(note.date)
                                .font(TextRole::Caption)
                                .color(theme.muted_foreground),
                        );
                        probe.centred(format!("{} title and date", note.title), [&title, &date]);
                    });
                });
                let preview = ui.add(
                    Label::new(note.preview)
                        .font(TextRole::Subheadline)
                        .max_lines(2)
                        .color(theme.muted_foreground),
                );
                rows.push((top.response.rect, preview.rect));
            });
        });
    for (index, (top, preview)) in rows.into_iter().enumerate() {
        probe.stack(format!("note {index} lines"), [top, preview]);
    }
}

fn status_bar(ui: &mut egui::Ui, probe: &mut Probe) {
    let ctx = ui.ctx().clone();
    let shown = StatusBar::new().label("Note status").show(ui, |bar| {
        let words = bar.left(|ui| {
            let words = ui.add(Label::new("1,284 words"));
            ui.add(Separator::vertical().length(12.0));
            let read = ui.add(Label::new("6 min read"));
            probe.centred("status left", [&words, &read]);
            words
        });
        let sync = bar.right(|ui| {
            let editing = ui.add(
                AvatarGroup::new()
                    .children(everyone(&ctx))
                    .size(Size::XSmall)
                    .limit(3)
                    .ellipsis(),
            );
            let sync = Badge::new()
                .count(3)
                .label("3 changes waiting")
                .show(ui, |ui| ui.add(Button::ghost("Syncing").xsmall()));
            probe.centred("status right", [&editing, &sync]);
            sync
        });
        [words, sync]
    });
    probe.bar_edges("status bar", shown.response.rect, &shown.inner);
}

struct Panes<'a> {
    share: &'a mut bool,
    share_tab: &'a mut usize,
    outline: &'a mut TreeState,
    headings: &'a [TreeItem],
    tasks: &'a mut [bool; 4],
    probe: &'a mut Probe,
}

const TASKS: [&str; 4] = [
    "Book the hut for six",
    "Print the map",
    "Ask Dev for the compasses",
    "Check the bridge is open",
];

impl TabViewer for Panes<'_> {
    type Tab = Pane;

    fn id(&mut self, tab: &mut Pane) -> egui::Id {
        egui::Id::unique(tab.title())
    }

    fn title(&mut self, tab: &mut Pane) -> egui::WidgetText {
        tab.title().into()
    }

    // The outline's rows sit in from the pane's edge themselves.
    fn tab_style_override(
        &self,
        tab: &Pane,
        style: &fastframe_ui_dock::egui_dock::TabStyle,
    ) -> Option<fastframe_ui_dock::egui_dock::TabStyle> {
        (*tab == Pane::Outline).then(|| fastframe_ui_dock::flush_sides(style))
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Pane) {
        let theme = tokens(ui.ctx());
        let spacing = theme.shape.spacing;
        // The dock pads each pane by the look's content inset.
        match *tab {
            Pane::Note(index) => note(ui, index, self),
            Pane::Outline => {
                Tree::new(self.outline, self.headings)
                    .id_salt("test-notes-outline")
                    .accessibility_label("Outline")
                    .show(ui);
            }
            Pane::Backlinks => {
                ui.spacing_mut().item_spacing.y = spacing.small;
                for (from, line) in [
                    ("Packing list", "as planned in Ridge walk"),
                    ("Ideas for May", "after the Ridge walk"),
                ] {
                    ui.add(Label::new(from).font(TextRole::Headline));
                    ui.add(
                        Label::new(line)
                            .font(TextRole::Caption)
                            .color(theme.muted_foreground),
                    );
                }
            }
            Pane::Tasks => {
                ui.spacing_mut().item_spacing.y = spacing.small;
                let mut items = Vec::new();
                for (done, task) in self.tasks.iter_mut().zip(TASKS) {
                    items.push(ui.add(Toggle::new(done, task).small()).rect);
                }
                self.probe.stack("tasks", items);
            }
        }
    }
}

/// An open note: who is in it and the share button, its title, tags and
/// text.
fn note(ui: &mut egui::Ui, index: usize, panes: &mut Panes<'_>) {
    let theme = tokens(ui.ctx());
    let spacing = theme.shape.spacing;
    let note = &NOTES[index];
    let probe = &mut *panes.probe;
    let share = &mut *panes.share;
    let share_tab = &mut *panes.share_tab;
    ui.spacing_mut().item_spacing.y = spacing.medium;
    let header = centred_row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = spacing.small;
        let people = ui.add(
            AvatarGroup::new()
                .children(everyone(ui.ctx()))
                .small()
                .limit(4)
                .ellipsis(),
        );
        let edited = ui.add(
            Label::new("Edited 2 min ago")
                .font(TextRole::Caption)
                .color(theme.muted_foreground),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let button = ui.add(
                Button::new("Share")
                    .style(&button_styles::Outline)
                    .small()
                    .selected(*share),
            );
            Popover::new()
                .open(share)
                .show(&button, |ui| share_popover(ui, share_tab, probe));
            probe.centred("note header", [&people, &edited, &button]);
        });
    });
    let title = ui.add(Label::new(note.title).font(TextRole::Title2));
    let tags = centred_row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = spacing.xsmall;
        let a = ui.add(Tag::color(TagColor::Green, "hiking").size(Size::Small));
        let b = ui.add(Tag::new("planning").size(Size::Small));
        probe.controls("note tags", [&a, &b]);
    });
    let text = ui.add(Label::new(format!(
        "{}\n\nThe forecast is dry until the afternoon, so we take the ridge first and come \
         down by the river. If the second hut is open we stop there; if not, the bench by \
         the dam has the view.",
        note.preview
    )));
    probe.stack(
        "note parts",
        [
            header.response.rect,
            title.rect,
            tags.response.rect,
            text.rect,
        ],
    );
}

fn share_popover(ui: &mut egui::Ui, tab: &mut usize, probe: &mut Probe) {
    let theme = tokens(ui.ctx());
    let spacing = theme.shape.spacing;
    ui.set_width(340.0);
    ui.spacing_mut().item_spacing.y = spacing.medium;
    let heading = centred_row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = spacing.small;
        let group = ui.add(
            AvatarGroup::new()
                .children(everyone(ui.ctx()))
                .large()
                .limit(4)
                .ellipsis(),
        );
        let names = centred_stack(ui, |ui| {
            ui.spacing_mut().item_spacing.y = spacing.xxsmall;
            ui.add(Label::new("Share \u{201c}Ridge walk\u{201d}").font(TextRole::Headline));
            ui.add(
                Label::new(format!("{SHARED_WITH} people in Hiking club"))
                    .font(TextRole::Subheadline)
                    .color(theme.muted_foreground),
            );
        });
        probe.centred("share heading", [&group, &names.response]);
    });
    let tabs = TabBar::new("test-notes-share-tabs", tab)
        .style(&tab_bar_styles::Underline)
        .small()
        .tabs([
            Tab::new("People").suffix(SHARED_WITH.to_string()),
            Tab::new("Link"),
            Tab::new("Activity").suffix("128"),
        ])
        .show(ui);
    let mut rows = Vec::new();
    let list = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = spacing.small;
        for (index, (name, email, role, _)) in PEOPLE.into_iter().enumerate() {
            let row = centred_row(ui, |ui| {
                ui.spacing_mut().item_spacing.x = spacing.small;
                let avatar = ui.add(person(ui.ctx(), index));
                let names = centred_stack(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = spacing.xxsmall;
                    ui.add(Label::new(name));
                    ui.add(
                        Label::new(email)
                            .font(TextRole::Caption)
                            .color(theme.muted_foreground),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let role = ui.add(Tag::new(role).size(Size::Small));
                    probe.centred(format!("{name} row"), [&avatar, &names.response, &role]);
                    probe.right_edge("share roles", &role);
                });
            });
            rows.push(row.response.rect);
        }
    });
    probe.stack("share people", rows);
    let invite = centred_row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = spacing.small;
        let mut email = String::new();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let send = ui.add(Button::primary("Invite").small());
            let field = Input::new(&mut email)
                .placeholder("Add people by email")
                .small()
                .width(ui.available_width())
                .show(ui)
                .response;
            probe.controls("share invite", [&field, &send]);
        });
    });
    probe.stack(
        "share parts",
        [
            heading.response.rect,
            tabs.response.rect,
            list.response.rect,
            invite.response.rect,
        ],
    );
}
