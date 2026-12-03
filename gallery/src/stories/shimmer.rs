use std::time::Duration;

use eframe::egui;
use fastframe_ui::{Button, Shimmer, ShimmerSpread};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Shimmer",
    slug: "shimmer",
    description: "A highlight sweeping across text or a block while something loads.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    replays: u32,
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.shimmer;

    section(ui, "Default", |ui| {
        ui.vertical(|ui| {
            // docs:begin default
            ui.add(Shimmer::new("Thinking…"));
            ui.add(Shimmer::new("Searching the current project…"));
            // docs:end
        });
    });

    section(ui, "Color", |ui| {
        ui.vertical(|ui| {
            // docs:begin color
            let theme = fastframe_ui::tokens(ui.ctx());
            ui.add(Shimmer::new("Automatic theme-aware highlight"));
            ui.add(
                Shimmer::new("Primary highlight")
                    .color(theme.muted_foreground)
                    .highlight_color(theme.primary.background),
            );
            ui.add(
                Shimmer::new("Success highlight")
                    .color(theme.muted_foreground)
                    .highlight_color(theme.success.background),
            );
            // docs:end
        });
    });

    section(ui, "Duration", |ui| {
        ui.vertical(|ui| {
            // docs:begin duration
            ui.add(Shimmer::new("Quick sweep · 1 second").duration(Duration::from_secs(1)));
            ui.add(Shimmer::new("Default sweep · 2 seconds"));
            ui.add(Shimmer::new("Relaxed sweep · 4 seconds").duration(Duration::from_secs(4)));
            // docs:end
        });
    });

    section(ui, "Spread", |ui| {
        ui.vertical(|ui| {
            // docs:begin spread
            ui.add(Shimmer::new("Narrow highlight · 0.12").spread(ShimmerSpread::Relative(0.12)));
            ui.add(Shimmer::new("Default highlight · 0.30"));
            ui.add(Shimmer::new("Wide highlight · 0.60").spread(ShimmerSpread::Relative(0.6)));
            ui.add(
                Shimmer::new("Fixed highlight · 48 points").spread(ShimmerSpread::Absolute(48.0)),
            );
            // docs:end
        });
    });

    section(ui, "Direction", |ui| {
        ui.vertical(|ui| {
            // docs:begin direction
            ui.add(Shimmer::new("Forward · left to right"));
            ui.add(Shimmer::new("Reverse · right to left").reverse(true));
            // docs:end
        });
    });

    section(ui, "Play once", |ui| {
        ui.vertical(|ui| {
            // docs:begin once
            ui.add(
                Shimmer::new("A single sweep completes and then stops")
                    .once(true)
                    .id_salt(state.replays),
            );
            if ui.add(Button::new("Replay").small()).clicked() {
                state.replays += 1;
            }
            // docs:end
        });
    });

    section(ui, "Typography and wrapping", |ui| {
        ui.vertical(|ui| {
            // docs:begin typography
            ui.add(Shimmer::new(egui::RichText::new("Compact supporting status").size(12.0)));
            ui.add(Shimmer::new(egui::RichText::new("Prominent status").size(20.0).strong()));
            ui.set_max_width(260.0);
            ui.add(Shimmer::new(
                "A longer status wraps across lines, and the highlight sweeps over every line at once.",
            ));
            // docs:end
        });
    });

    section(ui, "Blocks", |ui| {
        ui.vertical(|ui| {
            // docs:begin blocks
            ui.horizontal(|ui| {
                ui.add(Shimmer::block([40.0, 40.0]).rounded(20.0));
                ui.vertical(|ui| {
                    ui.add(Shimmer::block([220.0, 14.0]).rounded(4.0));
                    ui.add(Shimmer::block([160.0, 14.0]).rounded(4.0));
                });
            });
            // docs:end
        });
    });
}
