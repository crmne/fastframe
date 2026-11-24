use eframe::egui;
use fastframe_ui::{
    Bubble, BubbleVariant, Button, Marker, MarkerVariant, MessageAlignment, MessageScroller,
    MessageScrollerState,
};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Message scroller",
    slug: "message-scroller",
    description: "A transcript that follows new messages, keeps its place when older ones load, and offers a jump to the latest with the unread count.",
    show,
};

pub(crate) struct State {
    messages: Vec<String>,
    scroller: MessageScrollerState,
    older: u32,
    newer: u32,
    started: bool,
    seeded: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            messages: (1..=30).map(|n| format!("Message {n}")).collect(),
            scroller: MessageScrollerState::new(),
            older: 0,
            newer: 30,
            started: false,
            seeded: false,
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.message_scroller;

    section(ui, "Transcript", |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                if ui.add(Button::new("Add a message")).clicked() {
                    state.newer += 1;
                    state.messages.push(format!("Message {}", state.newer));
                    state.scroller.append(1);
                }
                if ui.add(Button::new("Load older")).clicked() {
                    for _ in 0..5 {
                        state.older += 1;
                        state
                            .messages
                            .insert(0, format!("Older message {}", state.older));
                    }
                    state.scroller.prepend(5);
                }
            });
            ui.add_space(8.0);
            // The story opens scrolled up with unread messages, to show the
            // jump button.
            if !state.started {
                state.started = true;
                state.scroller.scroll_to_top();
            } else if !state.seeded && state.scroller.is_scrolled_up() {
                state.seeded = true;
                for _ in 0..3 {
                    state.newer += 1;
                    state.messages.push(format!("Message {}", state.newer));
                }
                state.scroller.append(3);
            }
            // docs:begin transcript
            let messages = &state.messages;
            MessageScroller::new(&mut state.scroller)
                .max_height(360.0)
                .bottom_fade(true)
                .row_gap(12.0)
                .show_rows(ui, messages.len(), |ui, index| {
                    if index == 0 {
                        ui.add(Marker::new("Today").variant(MarkerVariant::Separator));
                    }
                    let mine = index % 3 == 2;
                    let bubble = Bubble::new().text(messages[index].as_str());
                    ui.add(if mine {
                        bubble.alignment(MessageAlignment::End)
                    } else {
                        bubble.variant(BubbleVariant::Secondary)
                    });
                });
            // docs:end
        });
    });
}
