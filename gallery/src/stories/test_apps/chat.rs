//! A chat app: conversations in a sidebar, a header with the contact, a
//! scrolling transcript of messages and bubbles, and a composer with
//! attachments; a popover with the contact's details.

use eframe::egui;
use fastframe_ui::{
    Attachment, AttachmentGroup, Avatar, Bubble, BubbleVariant, Button, DescriptionList, Label,
    Marker, MarkerVariant, Message, MessageAlignment, MessageScroller, MessageScrollerState,
    MessageStatus, Popover, SidebarMenuItem, Tag, TextRole, Textarea, TitleBar, button_styles,
    tokens,
};

use super::super::Story;
use super::super::empty::glyph;
use super::{Probe, TestApp, centred_row, centred_stack, inset, padded};

pub(crate) const APP: TestApp = TestApp {
    name: "Chat",
    slug: "test-chat",
    click: None,
    draw,
};

/// The chat with the contact's details open in a popover.
pub(crate) const POPOVER: TestApp = TestApp {
    name: "Chat, contact details",
    slug: "test-chat-popover",
    click: None,
    draw: |ui, state, probe| {
        state.chat.details = true;
        draw(ui, state, probe);
    },
};

pub(crate) const STORY: Story = Story {
    name: "Chat",
    slug: "test-chat",
    description: "A chat app: conversations, a transcript of messages and bubbles, a composer with attachments and a popover.",
    show: |ui, state| super::window(ui, state, &APP),
};

/// A made-up message: whether it is mine, the text, the time.
const TRANSCRIPT: [(bool, &str, &str); 7] = [
    (
        false,
        "Morning! Are we still on for the ridge walk on Saturday?",
        "09:02",
    ),
    (true, "Yes, the forecast looks dry until three.", "09:04"),
    (
        false,
        "Great. I printed the map; it is in the attachment.",
        "09:05",
    ),
    (false, "Can you bring the second thermos?", "09:05"),
    (true, "Will do. Meet at the station at nine?", "09:07"),
    (false, "Nine works. Ben is coming too.", "09:10"),
    (true, "Perfect, see you there.", "09:11"),
];

const CONVERSATIONS: [(&str, usize); 5] = [
    ("Mara Quint", 2),
    ("Hiking club", 12),
    ("Ben Ito", 0),
    ("Cleo Marsh", 0),
    ("Dev Patel", 1),
];

pub(crate) struct State {
    conversation: usize,
    scroller: MessageScrollerState,
    draft: String,
    files: Vec<(&'static str, u64)>,
    details: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            conversation: 0,
            scroller: MessageScrollerState::default(),
            draft: String::new(),
            files: vec![("ridge-map.pdf", 2_400_000), ("route.gpx", 84_000)],
            details: false,
        }
    }
}

fn draw(ui: &mut egui::Ui, state: &mut super::State, probe: &mut Probe) {
    let state = &mut state.chat;
    let theme = tokens(ui.ctx());
    let spacing = theme.shape.spacing;
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    TitleBar::new().title("Chat").show(ui, |_| {});
    let body = ui.available_rect_before_wrap();
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    row.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let conversation = &mut state.conversation;
    fastframe_ui::Sidebar::new("chat-sidebar")
        .width(232.0)
        .show(&mut row, |nav| {
            nav.content(|nav| {
                nav.group("Conversations", |nav| {
                    for (index, (name, unread)) in CONVERSATIONS.into_iter().enumerate() {
                        let item = SidebarMenuItem::new(name)
                            .icon(glyph(
                                nav.ui().ctx(),
                                if index == 1 { "folder" } else { "inbox" },
                            ))
                            .badge(unread)
                            .active(*conversation == index);
                        if nav.item(item).clicked() {
                            *conversation = index;
                        }
                    }
                });
            });
        });
    row.vertical(|ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        header(ui, state, probe);
        // The composer takes the height of what is in it, and the
        // transcript the rest above it.
        let bar_inset = inset(ui);
        egui::Panel::bottom("chat-composer")
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE)
            .show(ui, |composer_ui| {
                let composer = composer_ui.max_rect();
                composer_ui.painter().hline(
                    composer.x_range(),
                    composer.top() + 0.5,
                    egui::Stroke::new(1.0, theme.border),
                );
                padded(
                    composer_ui,
                    probe,
                    "bar",
                    egui::vec2(bar_inset, spacing.medium),
                    |ui, probe| {
                        ui.spacing_mut().item_spacing.y = spacing.small;
                        let mut removed = None;
                        let files = ui.scope(|ui| {
                            AttachmentGroup::new("chat-files").show(ui, |ui| {
                                for (index, (name, bytes)) in state.files.iter().enumerate() {
                                    let shown = Attachment::new(*name)
                                        .bytes(*bytes)
                                        .removable(true)
                                        .id_salt(*name)
                                        .show(ui);
                                    if shown.remove_clicked {
                                        removed = Some(index);
                                    }
                                }
                            });
                        });
                        if let Some(index) = removed {
                            state.files.remove(index);
                        }
                        let input = centred_row(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = spacing.small;
                            let attach =
                                ui.add(Button::new("Attach").style(&button_styles::Outline));
                            // Send ends at the bar's edge and the field takes what
                            // is left between the two buttons.
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let send = ui.add(Button::primary("Send"));
                                    let field = Textarea::new(&mut state.draft)
                                        .placeholder("Write a message")
                                        .rows(1)
                                        .width(ui.available_width())
                                        .show(ui)
                                        .response;
                                    probe.controls("composer", [&attach, &field, &send]);
                                },
                            );
                        });
                        probe.stack("composer", [files.response.rect, input.response.rect]);
                    },
                );
            });
        let transcript = ui.available_rect_before_wrap();
        let mut transcript_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(transcript)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        MessageScroller::new(&mut state.scroller)
            .max_height(transcript.height())
            .row_gap(spacing.medium)
            .show_rows(&mut transcript_ui, TRANSCRIPT.len(), |ui, index| {
                if index == 0 {
                    ui.add(Marker::new("Today").variant(MarkerVariant::Separator));
                }
                let (mine, text, time) = TRANSCRIPT[index];
                let grouped = index > 0 && TRANSCRIPT[index - 1].0 == mine;
                let mut message = Message::new().time(time);
                if mine {
                    message = message
                        .alignment(MessageAlignment::End)
                        .status(MessageStatus::Read);
                } else if grouped {
                    message = message.empty_avatar();
                } else {
                    message = message
                        .avatar(Avatar::new().name("Mara Quint"))
                        .author("Mara Quint");
                }
                message.show(ui, |ui| {
                    let bubble = Bubble::new().text(text);
                    ui.add(if mine {
                        bubble
                    } else {
                        bubble.variant(BubbleVariant::Secondary)
                    });
                    if index == 2 {
                        Attachment::new("ridge-map.pdf").bytes(2_400_000).show(ui);
                    }
                });
            });
    });
}

fn header(ui: &mut egui::Ui, state: &mut State, probe: &mut Probe) {
    let theme = tokens(ui.ctx());
    let spacing = theme.shape.spacing;
    let top = ui.cursor().top();
    padded(
        ui,
        probe,
        "header",
        egui::vec2(inset(ui), spacing.small),
        |ui, probe| {
            centred_row(ui, |ui| {
                ui.spacing_mut().item_spacing.x = spacing.small;
                let avatar = ui.add(Avatar::new().name("Mara Quint").small());
                let name = ui.add(Label::new("Mara Quint").font(TextRole::Headline));
                let online = ui.add(
                    Tag::success("Online")
                        .size(fastframe_ui::Size::XSmall)
                        .rounded_full(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let details = ui.add(Button::ghost("Details").small().selected(state.details));
                    let call = ui.add(Button::new("Call").small());
                    Popover::new()
                        .open(&mut state.details)
                        .show(&details, |ui| {
                            ui.set_width(260.0);
                            ui.spacing_mut().item_spacing.y = spacing.medium;
                            centred_row(ui, |ui| {
                                ui.spacing_mut().item_spacing.x = spacing.small;
                                let avatar = ui.add(Avatar::new().name("Mara Quint"));
                                let names = centred_stack(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = spacing.xxsmall;
                                    ui.add(Label::new("Mara Quint").font(TextRole::Headline));
                                    ui.add(
                                        Label::new("mara@example.org")
                                            .font(TextRole::Subheadline)
                                            .color(theme.muted_foreground),
                                    );
                                });
                                probe.centred("popover header", [&avatar, &names.response]);
                            });
                            ui.add(
                                DescriptionList::new()
                                    .bordered(false)
                                    .columns(1)
                                    .label_width(80.0)
                                    .item("Local time", "09:14", 1)
                                    .item("Club", "Hiking club", 1)
                                    .item("Shared", "14 files", 1),
                            );
                        });
                    probe.controls("header buttons", [&call, &details]);
                    probe.centred("chat header", [&avatar, &name, &online, &call]);
                });
            });
        },
    );
    let bottom = ui.cursor().top();
    ui.painter().hline(
        ui.max_rect().x_range(),
        bottom - 0.5,
        egui::Stroke::new(1.0, theme.border),
    );
    let _ = top;
}
