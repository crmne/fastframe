//! A project tracker: tabs over a table of issues with status tags and
//! assignees and its filter toolbar attached on top, pagination, a "New
//! issue" dialog and a command palette.

use eframe::egui;
use fastframe_ui::{
    Avatar, AvatarGroup, Breadcrumb, Button, Column, Command, CommandDialog, CommandGroup,
    CommandItem, Dialog, Field, Form, Input, Kbd, Label, Pagination, Picker, Size, Tab, TabBar,
    Table, TableState, Tag, TagColor, TextRole, Textarea, TitleBar, Toolbar, tab_bar_styles,
    tokens,
};

use super::super::Story;
use super::super::empty::glyph;
use super::{Probe, TestApp, centred_row, inset, padded, page_inset};

pub(crate) const APP: TestApp = TestApp {
    name: "Tracker",
    slug: "test-tracker",
    click: None,
    draw,
};

/// The tracker with its "New issue" dialog open, for the checks and the
/// contact sheets.
pub(crate) const DIALOG: TestApp = TestApp {
    name: "Tracker, new issue",
    slug: "test-tracker-dialog",
    click: None,
    draw: |ui, state, probe| {
        state.tracker.dialog = true;
        draw(ui, state, probe);
    },
};

/// The tracker with its command palette open.
pub(crate) const PALETTE: TestApp = TestApp {
    name: "Tracker, command palette",
    slug: "test-tracker-palette",
    click: None,
    draw: |ui, state, probe| {
        state.tracker.palette = true;
        draw(ui, state, probe);
    },
};

pub(crate) const STORY: Story = Story {
    name: "Tracker",
    slug: "test-tracker",
    description: "A project tracker: tabs, a filter toolbar, a table of issues with tags and avatars, a dialog and a command palette.",
    show: |ui, state| super::window(ui, state, &APP),
};

/// A made-up issue: number, title, status, label, assignee, updated.
type Issue = (
    u32,
    &'static str,
    Status,
    Option<(TagColor, &'static str)>,
    &'static str,
    &'static str,
);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Open,
    Progress,
    Review,
    Done,
}

const ISSUES: [Issue; 10] = [
    (
        214,
        "Sidebar badge overlaps a long label",
        Status::Open,
        Some((TagColor::Red, "Bug")),
        "Mara Quint",
        "2h",
    ),
    (
        213,
        "Dark theme for the export dialog",
        Status::Progress,
        Some((TagColor::Blue, "Design")),
        "Ben Ito",
        "5h",
    ),
    (
        211,
        "Keyboard shortcut for archive",
        Status::Review,
        Some((TagColor::Green, "Feature")),
        "Cleo Marsh",
        "1d",
    ),
    (
        209,
        "Slow start with a large library",
        Status::Open,
        Some((TagColor::Orange, "Performance")),
        "Dev Patel",
        "1d",
    ),
    (
        208,
        "Translate the onboarding",
        Status::Progress,
        None,
        "Ana Ruiz",
        "2d",
    ),
    (
        205,
        "Crash when the network drops",
        Status::Open,
        Some((TagColor::Red, "Bug")),
        "Ivo Lund",
        "3d",
    ),
    (
        203,
        "Tidy the settings page",
        Status::Done,
        Some((TagColor::Blue, "Design")),
        "Rhea Stone",
        "4d",
    ),
    (
        201,
        "Remember the window size",
        Status::Done,
        Some((TagColor::Green, "Feature")),
        "Mara Quint",
        "5d",
    ),
    (
        198,
        "Wrong date in the footer",
        Status::Review,
        Some((TagColor::Red, "Bug")),
        "Ben Ito",
        "6d",
    ),
    (
        196,
        "Search inside attachments",
        Status::Open,
        Some((TagColor::Green, "Feature")),
        "Cleo Marsh",
        "1w",
    ),
];

pub(crate) struct State {
    tab: usize,
    search: String,
    status: Option<&'static str>,
    assignee: Option<&'static str>,
    table: TableState,
    page: usize,
    dialog: bool,
    palette: bool,
    title: String,
    body: String,
    label: Option<&'static str>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            tab: 0,
            search: String::new(),
            status: Some("open"),
            assignee: None,
            table: TableState::default(),
            page: 1,
            dialog: false,
            palette: false,
            title: String::new(),
            body: String::new(),
            label: Some("bug"),
        }
    }
}

fn draw(ui: &mut egui::Ui, state: &mut super::State, probe: &mut Probe) {
    let state = &mut state.tracker;
    let theme = tokens(ui.ctx());
    let spacing = theme.shape.spacing;
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let ctx = ui.ctx().clone();
    let inset = inset(ui);
    let title = TitleBar::new().title("Tracker").show(ui, |bar| {
        bar.left(|ui| {
            let _ = Breadcrumb::new()
                .item("Fieldwork")
                .item("Mobile app")
                .show(ui);
        });
        bar.right(|ui| {
            let search = ui.add(Button::ghost("Search").small());
            let kbd = ui.add(Kbd::shortcut(egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND,
                egui::Key::K,
            )));
            if search.clicked() {
                state.palette = true;
            }
            probe.centred("title bar search", [&search, &kbd]);
            kbd
        })
    });
    probe.trailing_edge("title bar", title.response.rect, [&title.inner]);
    // A tab bar has no inset of its own: the content inset across.
    let tab = &mut state.tab;
    padded(ui, probe, "tabs", egui::vec2(inset, 0.0), |ui, _| {
        let _ = TabBar::new("tracker-tabs", tab)
            .tab(Tab::new("Issues").icon(glyph(&ctx, "inbox")).suffix("24"))
            .tab(
                Tab::new("Pull requests")
                    .icon(glyph(&ctx, "download"))
                    .suffix("3"),
            )
            .tab(Tab::new("Milestones").icon(glyph(&ctx, "star")))
            .style(&tab_bar_styles::Underline)
            .show(ui);
    });
    let page = page_inset(ui);
    padded(ui, probe, "page", egui::vec2(page, page), |ui, probe| {
        ui.spacing_mut().item_spacing.y = spacing.medium;
        let query = state.search.to_lowercase();
        let shown: Vec<&Issue> = ISSUES
            .iter()
            .filter(|issue| issue.1.to_lowercase().contains(&query))
            .collect();
        let columns = [
            Column::new("id", "#").width(56.0).text_right(),
            Column::new("title", "Title").width(330.0).fill(),
            Column::new("status", "Status").width(110.0),
            Column::new("assignee", "Assignee").width(160.0),
            Column::new("updated", "Updated").width(80.0).text_right(),
        ];
        // The filters and actions on the issues are the table's top.
        let table = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            filters(ui, state, probe);
            Table::new(&mut state.table, &columns)
                .id_salt("issues")
                .attached_top(true)
                .max_height(ui.available_height() - 48.0)
                .show_cells(ui, shown.len(), |ui, cell| {
                    let (number, title, status, label, assignee, updated) = *shown[cell.row];
                    cell.gap(ui, spacing.small);
                    match cell.column {
                        0 => {
                            cell.label(ui, format!("{number}"));
                        }
                        1 => {
                            let name = cell.label(ui, title);
                            if let Some((color, text)) = label {
                                let tag = ui.add(Tag::color(color, text).size(Size::XSmall));
                                probe.centred(
                                    format!("issue {number} title and tag"),
                                    [&name, &tag],
                                );
                            }
                        }
                        2 => {
                            let tag = match status {
                                Status::Open => Tag::success("Open"),
                                Status::Progress => Tag::info("In progress"),
                                Status::Review => Tag::warning("In review"),
                                Status::Done => Tag::new("Done"),
                            };
                            ui.add(tag.size(Size::Small).rounded_full());
                        }
                        3 => {
                            let avatar = ui.add(Avatar::new().name(assignee).xsmall());
                            let name = cell.label(ui, assignee);
                            probe.centred(format!("issue {number} assignee"), [&avatar, &name]);
                        }
                        _ => {
                            cell.label(ui, updated);
                        }
                    }
                })
        });
        let footer = centred_row(ui, |ui| {
            let count = ui.add(
                Label::new("Showing 10 of 24 issues")
                    .font(TextRole::Subheadline)
                    .color(theme.muted_foreground),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let pages = ui.add(Pagination::new(&mut state.page, 3).size(Size::Small));
                probe.centred("issues footer", [&count, &pages]);
                probe.right_edge("issues page", &pages);
            });
        });
        probe.stack("issues page", [table.response.rect, footer.response.rect]);
        probe.right_edge("issues page", &table.response);
    });

    let title = &mut state.title;
    let body = &mut state.body;
    let label = &mut state.label;
    Dialog::new("new-issue")
        .title("New issue")
        .description("Describe what happened and what you expected.")
        .footer(|ui| {
            let create = ui.add(Button::primary("Create issue"));
            let cancel = ui.add(Button::new("Cancel"));
            probe.controls("dialog footer", [&create, &cancel]);
        })
        .show(&ctx, &mut state.dialog, |ui| {
            Form::vertical().show(ui, |form| {
                form.field(Field::new().label("Title").required(true), |ui| {
                    ui.add(Input::new(title).placeholder("A short summary"));
                });
                form.field(Field::new().label("Description"), |ui| {
                    ui.add(
                        Textarea::new(body)
                            .rows(4)
                            .placeholder("Steps to reproduce"),
                    );
                });
                form.field(Field::new().label("Label"), |ui| {
                    ui.add(
                        Picker::new("issue-label", label)
                            .items([
                                (Some("bug"), "Bug"),
                                (Some("feature"), "Feature"),
                                (Some("design"), "Design"),
                            ])
                            .width(160.0),
                    );
                });
            });
        });

    let palette = Command::new("tracker-palette")
        .placeholder("Type a command or search...")
        .group(CommandGroup::new("Issues").items([
            CommandItem::new("New issue").icon(glyph(&ctx, "plus")),
            CommandItem::new("Assign to me").icon(glyph(&ctx, "check")),
            CommandItem::new("Close issue").icon(glyph(&ctx, "inbox")),
        ]))
        .separator()
        .group(CommandGroup::new("Go to").items([
            CommandItem::new("Pull requests"),
            CommandItem::new("Milestones"),
            CommandItem::new("Settings"),
        ]));
    let _ = CommandDialog::new(&mut state.palette).show(&ctx, palette);
}

/// The toolbar on top of the issues: a search, two pickers, the team and
/// "New issue".
fn filters(ui: &mut egui::Ui, state: &mut State, probe: &mut Probe) {
    Toolbar::new().attached().show(ui, |bar| {
        let search = bar.add(
            Input::search(&mut state.search)
                .placeholder("Filter issues")
                .small()
                .width(220.0),
        );
        let status = bar.add(
            Picker::new("status", &mut state.status)
                .items([
                    (Some("open"), "Open"),
                    (Some("closed"), "Closed"),
                    (Some("all"), "All"),
                ])
                .small()
                .width(110.0),
        );
        let assignee = bar.add(
            Picker::new("assignee", &mut state.assignee)
                .placeholder("Assignee")
                .items([(Some("me"), "Me"), (Some("none"), "Nobody")])
                .small()
                .width(120.0),
        );
        bar.right(|bar| {
            let team = bar.add(
                AvatarGroup::new().small().limit(4).ellipsis().children(
                    [
                        "Mara Quint",
                        "Ben Ito",
                        "Cleo Marsh",
                        "Dev Patel",
                        "Ana Ruiz",
                    ]
                    .map(|name| Avatar::new().name(name)),
                ),
            );
            let new = bar.button(Button::primary("New issue"));
            if new.clicked() {
                state.dialog = true;
            }
            // The open palette lies over the toolbar, its own texts on top
            // of the pickers' labels: the toolbar is checked without it.
            if !state.palette {
                probe.bar("issues toolbar", [&search, &status, &assignee, &new]);
                probe.centred("issues toolbar and team", [&search, &team, &new]);
            }
        });
    });
}
