//! Split view: the app shell, a sidebar, content and detail columns that
//! fold away as the window narrows, and an inspector.

use eframe::egui;
use fastframe_ui::{
    Button, Inspector, InspectorPane, SidebarMenuItem, SidebarSide, SidebarToggleButton, Slider,
    SplitColumn, SplitView, SplitViewState, tokens,
};

use super::empty::glyph;
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Split view",
    slug: "split-view",
    description: "A sidebar, a content column and a detail column that fold away in turn as the window narrows, as SwiftUI's NavigationSplitView, and an inspector shown beside a view.",
    show,
};

const MAILBOXES: [(&str, &str); 3] = [
    ("Inbox", "inbox"),
    ("Starred", "star"),
    ("Drafts", "folder"),
];

const MESSAGES: [(&str, &str); 5] = [
    ("Mara Quint", "Saturday's walk"),
    ("Ben Ito", "The second hut"),
    ("Cleo Marsh", "Train times"),
    ("Dev Patel", "Map and compass"),
    ("Ana Ruiz", "Thermos rota"),
];

pub(crate) struct State {
    split: SplitViewState,
    width: f32,
    mailbox: usize,
    message: usize,
    two: SplitViewState,
    inspector: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            split: SplitViewState::default(),
            width: 940.0,
            mailbox: 0,
            message: 0,
            two: SplitViewState::default(),
            inspector: true,
        }
    }
}

/// A box `width` by `height` points with a border, for a view that fills
/// its space.
fn window(ui: &mut egui::Ui, width: f32, height: f32, add: impl FnOnce(&mut egui::Ui)) {
    let theme = tokens(ui.ctx());
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, theme.border))
        .show(ui, |ui| {
            ui.allocate_ui(egui::vec2(width, height), |ui| {
                ui.set_min_size(egui::vec2(width, height));
                ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                add(ui);
            });
        });
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.split_view;

    section(ui, "Three columns: narrow the window", |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                if ui
                    .add(SidebarToggleButton::new(state.split.sidebar_collapsed()))
                    .clicked()
                {
                    state.split.toggle_sidebar();
                }
                ui.add_sized([280.0, 20.0], Slider::new(&mut state.width, 420.0..=940.0));
                ui.label(format!("{:.0} points", state.width));
            });
            ui.add_space(8.0);
            let width = state.width.min(ui.available_width());
            window(ui, width, 300.0, |ui| {
                // docs:begin three
                let mut picked = false;
                SplitView::new("mail", &mut state.split).detail(true).show(
                    ui,
                    |column| match column {
                        SplitColumn::Sidebar(nav) => {
                            nav.content(|nav| {
                                nav.group("Mailboxes", |nav| {
                                    for (index, (name, icon)) in MAILBOXES.iter().enumerate() {
                                        let item = SidebarMenuItem::new(*name)
                                            .icon(glyph(nav.ui().ctx(), icon))
                                            .active(state.mailbox == index);
                                        if nav.item(item).clicked() {
                                            state.mailbox = index;
                                        }
                                    }
                                });
                            });
                        }
                        SplitColumn::Content(ui) => {
                            ui.add_space(8.0);
                            ui.spacing_mut().item_spacing.y = 4.0;
                            for (index, (from, subject)) in MESSAGES.iter().enumerate() {
                                let chosen = state.message == index;
                                let row = ui.add(
                                    Button::ghost(format!("{from}: {subject}")).selected(chosen),
                                );
                                if row.clicked() {
                                    state.message = index;
                                    picked = true;
                                }
                            }
                        }
                        SplitColumn::Detail(ui) => {
                            let (from, subject) = MESSAGES[state.message];
                            egui::Frame::new().inner_margin(12).show(ui, |ui| {
                                ui.heading(subject);
                                ui.label(format!("From {from}"));
                            });
                        }
                    },
                );
                if picked {
                    // A narrow window goes on to the message.
                    state.split.show_detail();
                }
                // docs:end
            });
        });
    });

    section(ui, "Two columns", |ui| {
        window(ui, ui.available_width().min(640.0), 180.0, |ui| {
            // docs:begin two
            SplitView::new("notes", &mut state.two).show(ui, |column| match column {
                SplitColumn::Sidebar(nav) => {
                    nav.content(|nav| {
                        nav.item(SidebarMenuItem::new("All notes").active(true));
                        nav.item(SidebarMenuItem::new("Shared"));
                    });
                }
                SplitColumn::Content(ui) | SplitColumn::Detail(ui) => {
                    egui::Frame::new().inner_margin(12).show(ui, |ui| {
                        ui.label("Pick a note.");
                    });
                }
            });
            // docs:end
        });
    });

    section(ui, "Inspector", |ui| {
        ui.vertical(|ui| {
            // docs:begin inspector
            if ui
                .add(SidebarToggleButton::new(!state.inspector).side(SidebarSide::Right))
                .clicked()
            {
                state.inspector = !state.inspector;
            }
            window(ui, ui.available_width().min(640.0), 180.0, |ui| {
                Inspector::new("properties", state.inspector).show(ui, |pane| match pane {
                    InspectorPane::Main(ui) => {
                        egui::Frame::new().inner_margin(12).show(ui, |ui| {
                            ui.label("Glass Lead");
                        });
                    }
                    InspectorPane::Inspector(ui) => {
                        ui.label("Gain 6.2");
                        ui.label("Bass 5.0");
                    }
                });
            });
            // docs:end
        });
    });
}
