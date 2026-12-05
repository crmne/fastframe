//! A mail client: mailboxes in a sidebar whose header switches accounts
//! from a menu, a searchable message list, the open message with its
//! toolbar, tags and attachments, a reply box and a status bar.

use eframe::egui;
use fastframe_ui::{
    Attachment, Avatar, Button, Input, Label, List, ListState, Menu, MenuItem, SidebarHeader,
    SidebarMenuItem, Size, SplitColumn, SplitView, SplitViewState, StatusBar, Tag, TagColor,
    TextRole, Textarea, TitleBar, Toolbar, button_styles, tokens,
};

use super::super::Story;
use super::super::empty::glyph;
use super::{Probe, TestApp, centred_row, centred_stack, padded, page_inset};

pub(crate) const APP: TestApp = TestApp {
    name: "Mail",
    slug: "test-mail",
    click: None,
    draw,
};

/// The mail client with its account menu open, for the checks and the
/// contact sheets.
pub(crate) const ACCOUNTS: TestApp = TestApp {
    name: "Mail, accounts",
    slug: "test-mail-accounts",
    click: Some("fern@example.org"),
    draw,
};

/// The accounts the sidebar's header switches between: name, address and
/// icon.
const ACCOUNT_NAMES: [(&str, &str, &str); 2] = [
    ("Fern Post", "fern@example.org", "inbox"),
    ("Fieldwork", "fern@fieldwork.org", "building"),
];

pub(crate) const STORY: Story = Story {
    name: "Mail",
    slug: "test-mail",
    description: "A mail client: mailboxes, a message list, the open message, a reply box and a status bar.",
    show: |ui, state| super::window(ui, state, &APP),
};

/// A made-up message.
struct Message {
    from: &'static str,
    subject: &'static str,
    preview: &'static str,
    time: &'static str,
    unread: bool,
}

const MESSAGES: [Message; 7] = [
    Message {
        from: "Mara Quint",
        subject: "Saturday's walk",
        preview: "We meet at the station at nine. Bring water and a map.",
        time: "09:41",
        unread: true,
    },
    Message {
        from: "Ben Ito",
        subject: "The second hut",
        preview: "The warden says the hut is open from May, beds on request.",
        time: "08:12",
        unread: true,
    },
    Message {
        from: "Cleo Marsh",
        subject: "Train times",
        preview: "The 08:20 is the last one that makes the bus connection.",
        time: "Yesterday",
        unread: false,
    },
    Message {
        from: "Dev Patel",
        subject: "Map and compass",
        preview: "I can lend two compasses; the map I still have to find.",
        time: "Yesterday",
        unread: true,
    },
    Message {
        from: "Ana Ruiz",
        subject: "Thermos rota",
        preview: "Week one is mine, then Ben, then Cleo. Swap if you need.",
        time: "Tue",
        unread: false,
    },
    Message {
        from: "Ivo Lund",
        subject: "Photos from March",
        preview: "Forty-two pictures, most of them of the same waterfall.",
        time: "Mon",
        unread: false,
    },
    Message {
        from: "Rhea Stone",
        subject: "Club fees",
        preview: "Fees are due by the end of the month, same as last year.",
        time: "Sun",
        unread: false,
    },
];

const MAILBOXES: [(&str, &str, usize); 5] = [
    ("Inbox", "inbox", 3),
    ("Starred", "star", 0),
    ("Drafts", "folder", 1),
    ("Sent", "download", 0),
    ("Archive", "hard-drive", 0),
];

pub(crate) struct State {
    split: SplitViewState,
    mailbox: usize,
    account: usize,
    list: ListState,
    search: String,
    reply: String,
}

impl Default for State {
    fn default() -> Self {
        let mut list = ListState::default();
        list.selected = Some(fastframe_ui::ListIndex::new(0, 0));
        Self {
            split: SplitViewState::default(),
            mailbox: 0,
            account: 0,
            list,
            search: String::new(),
            reply: String::new(),
        }
    }
}

fn draw(ui: &mut egui::Ui, state: &mut super::State, probe: &mut Probe) {
    let state = &mut state.mail;
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let title = TitleBar::new().title("Mail").show(ui, |bar| {
        bar.right(|ui| {
            let compose = ui.add(Button::primary("Compose").small());
            // As tall as the button beside it, in every look.
            let account = ui.add(
                Avatar::new()
                    .name("Fern Post")
                    .diameter(compose.rect.height()),
            );
            probe.bar_items("title bar actions", [&compose, &account]);
            account
        })
    });
    probe.trailing_edge("title bar", title.response.rect, [&title.inner]);
    // The status bar goes along the bottom, so the columns stop above it.
    let status_height = tokens(ui.ctx()).shape.metrics.status_bar.height;
    let body = ui.available_rect_before_wrap();
    let columns =
        egui::Rect::from_min_max(body.min, egui::pos2(body.max.x, body.max.y - status_height));
    let mut columns_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(columns)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let mailbox = &mut state.mailbox;
    let account = &mut state.account;
    let list = &mut state.list;
    let search = &mut state.search;
    let reply = &mut state.reply;
    SplitView::new("mail", &mut state.split)
        .detail(true)
        .sidebar_width(208.0, 180.0..=320.0)
        .content_width(320.0, 260.0..=420.0)
        .show(&mut columns_ui, |column| match column {
            SplitColumn::Sidebar(nav) => {
                nav.header(|nav| {
                    let ui = nav.ui();
                    let menu = ui.scope_id().with("accounts");
                    let hues = tokens(ui.ctx()).hues;
                    let tiles = [hues.blue, hues.green];
                    let (name, address, icon) = ACCOUNT_NAMES[*account];
                    let icon = glyph(ui.ctx(), icon);
                    let open = egui::Popup::is_id_open(ui.ctx(), menu);
                    let header = nav.add_header(
                        SidebarHeader::new(name)
                            .subtitle(address)
                            .icon(icon)
                            .tile(tiles[*account])
                            .selected(open),
                    );
                    Menu::new()
                        .id(menu)
                        .min_width(header.rect.width().ceil())
                        .checks_on_right()
                        .show(&header, |menu| {
                            let ctx = menu.ui().ctx().clone();
                            menu.label("Accounts");
                            for (index, (name, _, icon)) in ACCOUNT_NAMES.into_iter().enumerate() {
                                let item = MenuItem::new(name)
                                    .icon(glyph(&ctx, icon))
                                    .checked(*account == index);
                                if menu.add(item).clicked() {
                                    *account = index;
                                }
                            }
                            menu.separator();
                            menu.add(
                                MenuItem::new("Add account\u{2026}").icon(glyph(&ctx, "plus")),
                            );
                            menu.add(
                                MenuItem::new("Account settings").icon(glyph(&ctx, "settings")),
                            );
                        });
                });
                nav.content(|nav| {
                    nav.group("Mailboxes", |nav| {
                        for (index, (name, icon, count)) in MAILBOXES.into_iter().enumerate() {
                            let item = SidebarMenuItem::new(name)
                                .icon(glyph(nav.ui().ctx(), icon))
                                .badge(count)
                                .active(*mailbox == index);
                            if nav.item(item).clicked() {
                                *mailbox = index;
                            }
                        }
                    });
                    nav.group("Labels", |nav| {
                        for name in ["Family", "Hiking club", "Receipts"] {
                            nav.item(SidebarMenuItem::new(name));
                        }
                    });
                });
            }
            SplitColumn::Content(ui) => message_list(ui, probe, list, search),
            SplitColumn::Detail(ui) => message_view(ui, probe, list, reply),
        });
    let status = egui::Rect::from_min_max(egui::pos2(body.min.x, columns.max.y), body.max);
    let mut status_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(status)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let shown = StatusBar::new().show(&mut status_ui, |bar| {
        let first = bar.left(|ui| ui.label("Synced two minutes ago"));
        let last = bar.right(|ui| {
            ui.label("3 unread");
            ui.label("7 messages")
        });
        (first, last)
    });
    let (first, last) = &shown.inner;
    probe.bar_edges("status bar", shown.response.rect, [first, last]);
}

fn message_list(ui: &mut egui::Ui, probe: &mut Probe, list: &mut ListState, search: &mut String) {
    let spacing = tokens(ui.ctx()).shape.spacing;
    let row_padding = tokens(ui.ctx()).shape.metrics.list_row.padding;
    let toolbar = Toolbar::new().size(Size::Small).show(ui, |bar| {
        let field = bar.add(Input::search(search).placeholder("Search mail").small());
        bar.right(|bar| {
            let filter = bar.button(Button::new("Unread"));
            probe.bar("message list toolbar", [&field, &filter]);
            [field, filter]
        })
    });
    probe.bar_edges("toolbar", toolbar.response.rect, &toolbar.inner);
    let query = search.to_lowercase();
    let shown: Vec<&Message> = MESSAGES
        .iter()
        .filter(|message| message.subject.to_lowercase().contains(&query))
        .collect();
    let muted = tokens(ui.ctx()).muted_foreground;
    let mut rows = Vec::new();
    List::new(list, shown.len())
        .id_salt("messages")
        .label(|index| shown[index.row].subject.to_owned())
        .accessibility_label("Messages")
        .show(ui, |ui, row| {
            let message = shown[row.index.row];
            ui.spacing_mut().item_spacing = egui::vec2(spacing.small, 0.0);
            let avatar = ui.add(Avatar::new().name(message.from).small());
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = spacing.xxsmall;
                let top = centred_row(ui, |ui| {
                    let role = if message.unread {
                        TextRole::Headline
                    } else {
                        TextRole::Body
                    };
                    let from = ui.add(Label::new(message.from).font(role));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let time = ui.add(
                            Label::new(message.time)
                                .font(TextRole::Caption)
                                .color(muted),
                        );
                        probe.centred(format!("{} sender and time", message.from), [&from, &time]);
                    });
                });
                let subject = ui.add(Label::new(message.subject).font(TextRole::Subheadline));
                let preview = ui.add(
                    Label::new(message.preview)
                        .font(TextRole::Caption)
                        .max_lines(1)
                        .color(muted),
                );
                rows.push((avatar.rect, top.response.rect, subject.rect, preview.rect));
            });
        });
    for (index, (_, top, subject, preview)) in rows.iter().enumerate() {
        probe.stack(format!("message {index} lines"), [*top, *subject, *preview]);
    }
    let _ = row_padding;
}

fn message_view(ui: &mut egui::Ui, probe: &mut Probe, list: &ListState, reply: &mut String) {
    let theme = tokens(ui.ctx());
    let spacing = theme.shape.spacing;
    let message = &MESSAGES[list.selected.map_or(0, |index| index.row)];
    let toolbar = Toolbar::new().size(Size::Small).show(ui, |bar| {
        let reply = bar.button(Button::new("Reply"));
        let all = bar.button(Button::new("Reply all"));
        let forward = bar.button(Button::new("Forward"));
        bar.separator();
        let archive = bar.button(Button::new("Archive"));
        bar.right(|bar| {
            let delete = bar.button(Button::destructive("Delete"));
            probe.bar(
                "message toolbar",
                [&reply, &all, &forward, &archive, &delete],
            );
            [reply, delete]
        })
    });
    probe.bar_edges("toolbar", toolbar.response.rect, &toolbar.inner);
    let page = page_inset(ui);
    padded(ui, probe, "page", egui::vec2(page, page), |ui, probe| {
        ui.spacing_mut().item_spacing.y = spacing.medium;
        let title = ui.add(Label::new(message.subject).font(TextRole::Title3));
        let header = centred_row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = spacing.small;
            let avatar = ui.add(Avatar::new().name(message.from));
            let from = centred_stack(ui, |ui| {
                ui.spacing_mut().item_spacing.y = spacing.xxsmall;
                let name = ui.add(Label::new(message.from).font(TextRole::Headline));
                let to = ui.add(
                    Label::new("To: hiking club")
                        .font(TextRole::Subheadline)
                        .color(theme.muted_foreground),
                );
                probe.stack("sender lines", [name.rect, to.rect]);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let time = ui.add(
                    Label::new(message.time)
                        .font(TextRole::Caption)
                        .color(theme.muted_foreground),
                );
                probe.centred("sender and time", [&avatar, &from.response, &time]);
            });
        });
        let tags = centred_row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = spacing.xsmall;
            let a = ui.add(Tag::color(TagColor::Green, "Hiking club").size(Size::Small));
            let b = ui.add(Tag::new("Weekend").size(Size::Small));
            probe.controls("message tags", [&a, &b]);
        });
        let body = ui.add(Label::new(format!(
                "{}\n\nThe forecast is dry until the afternoon, so we take the ridge first and \
                 come down by the river. Lunch at the second hut if it is open.\n\nSee you there,\n{}",
                message.preview, message.from
            )));
        let files = centred_row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = spacing.small;
            let a = Attachment::new("route.gpx").bytes(84_000).show(ui);
            let b = Attachment::new("hut-menu.pdf").bytes(1_200_000).show(ui);
            probe.controls("attachments", [&a.response, &b.response]);
        });
        let composer = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = spacing.small;
            Textarea::new(reply)
                .placeholder("Write a reply")
                .rows(3)
                .show(ui);
            centred_row(ui, |ui| {
                ui.spacing_mut().item_spacing.x = spacing.small;
                let send = ui.add(Button::primary("Send"));
                let attach = ui.add(Button::new("Attach").style(&button_styles::Outline));
                probe.controls("reply buttons", [&send, &attach]);
            });
        });
        probe.stack(
            "message parts",
            [
                title.rect,
                header.response.rect,
                tags.response.rect,
                body.rect,
                files.response.rect,
                composer.response.rect,
            ],
        );
    });
}
