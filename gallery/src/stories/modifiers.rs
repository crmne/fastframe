//! Modifiers: a badge, a tooltip, edge fades and paging on any element or
//! scroll area.

use std::time::Duration;

use eframe::egui;
use fastframe_ui::{
    Button, Progress, ResponseExt, ScrollOutputExt, Scrollable, ScrollbarMode, Tag, tokens,
};

use super::empty::glyph;
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Modifiers",
    slug: "modifiers",
    description: "SwiftUI's modifiers on any element: a badge, a help tooltip, an edge fade while more lies beyond, and asking for the next page near the end.",
    show,
};

const PAGE: usize = 30;
const TOTAL: usize = 150;

pub(crate) struct State {
    unread: usize,
    loaded: usize,
    loading_since: Option<f64>,
    chip: usize,
}

impl Default for State {
    fn default() -> Self {
        Self {
            unread: 3,
            loaded: PAGE,
            loading_since: None,
            chip: 0,
        }
    }
}

const SONGS: [&str; 12] = [
    "Lantern Season",
    "Paper Harbour",
    "Slow Engine",
    "Glass Lead",
    "Amber Crunch",
    "Desert Fuzz",
    "Late Night Wash",
    "Octave Bloom",
    "Paper Tiger",
    "Slow Swell",
    "Tin Roof",
    "Clean Room",
];

const CHIPS: [&str; 9] = [
    "All",
    "Playlists",
    "Albums",
    "Artists",
    "Podcasts and shows",
    "Downloaded",
    "By you",
    "Recently added",
    "Alphabetical",
];

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.modifiers;

    section(ui, "Badge", |ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        // docs:begin badge
        if ui
            .add(Button::new("Inbox"))
            .badge(ui, state.unread)
            .clicked()
        {
            state.unread = 0;
        }
        ui.add(Button::new("Archive")).badge(ui, 120);
        ui.add(Button::icon_only(glyph(ui.ctx(), "bell")))
            .badge_dot(ui);
        // docs:end
    });

    section(ui, "Help", |ui| {
        // docs:begin help
        ui.add(Button::new("Shuffle"))
            .help("Plays the queue in any order");
        ui.add(Button::icon_only(glyph(ui.ctx(), "star")))
            .help("Adds it to your favourites")
            .badge_dot(ui);
        // docs:end
    });

    section(ui, "Edge fade", |ui| {
        // docs:begin edge-fade
        ui.vertical(|ui| {
            ui.set_width(360.0);
            Scrollable::horizontal()
                .id_salt("chips")
                .mode(ScrollbarMode::Hidden)
                .edge_fade()
                .wheel_scrolls_only_direction()
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (index, chip) in CHIPS.iter().enumerate() {
                            let tag = if index == state.chip {
                                Tag::primary(*chip)
                            } else {
                                Tag::new(*chip)
                            };
                            let response = ui.add(tag).interact(egui::Sense::click());
                            if response.clicked() {
                                response.scroll_to_me(None);
                                state.chip = index;
                            }
                        }
                    });
                });
            ui.add_space(12.0);
            egui::Frame::new()
                .fill(tokens(ui.ctx()).muted)
                .corner_radius(tokens(ui.ctx()).shape.radius_lg)
                .inner_margin(8)
                .show(ui, |ui| {
                    Scrollable::vertical()
                        .id_salt("column")
                        .edge_fade_size(28.0)
                        .max_height(180.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            for song in SONGS {
                                ui.add_sized([ui.available_width(), 28.0], egui::Label::new(song));
                            }
                        });
                });
        });
        // docs:end
    });

    section(ui, "Load more", |ui| {
        let now = ui.input(|input| input.time);
        if let Some(since) = state.loading_since {
            // The next page arrives after a moment, as from a server.
            if now - since >= 0.6 {
                state.loaded = (state.loaded + PAGE).min(TOTAL);
                state.loading_since = None;
            } else {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(since + 0.6 - now));
            }
        }
        // docs:begin load-more
        ui.vertical(|ui| {
            ui.set_width(360.0);
            ui.label(format!("{} of {TOTAL} songs loaded", state.loaded));
            let loaded = state.loaded;
            let loading = state.loading_since.is_some();
            Scrollable::vertical()
                .id_salt("songs")
                .max_height(240.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for index in 0..loaded {
                        ui.label(format!("{}. {}", index + 1, SONGS[index % SONGS.len()]));
                    }
                    if loading {
                        ui.horizontal(|ui| {
                            ui.add(Progress::new());
                            ui.label("Loading...");
                        });
                    }
                })
                .load_more_within(240.0, || {
                    if !loading && loaded < TOTAL {
                        state.loading_since = Some(now);
                    }
                });
        });
        // docs:end
    });
}
