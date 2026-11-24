use eframe::egui;
use fastframe_ui::{Alert, Button, Size};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Alert",
    slug: "alert",
    description: "Tells people about a change in status without interrupting them, in five variants, as a card or a banner.",
    show,
};

pub(crate) struct State {
    banner_visible: bool,
    info_visible: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            banner_visible: true,
            info_visible: true,
        }
    }
}

/// Lays examples out top to bottom, at most `width` points wide.
fn column(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.set_width(width.min(ui.available_width()));
        ui.spacing_mut().item_spacing.y = 12.0;
        add(ui);
    });
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.alert;

    section(ui, "Default", |ui| {
        column(ui, 560.0, |ui| {
            // docs:begin default
            ui.add(
                Alert::new("Your workspace is ready for the team. 12 members have access.")
                    .title("Workspace settings saved"),
            );
            // docs:end
        });
    });

    section(ui, "Variants", |ui| {
        column(ui, 560.0, |ui| {
            // docs:begin variants
            if state.info_visible {
                let info = Alert::info("Maintenance starts Friday at 22:00 UTC.")
                    .title("Scheduled maintenance")
                    .closable();
                if info.show(ui).closed {
                    state.info_visible = false;
                }
            } else if ui
                .add(Button::new("Show the info alert again").small())
                .clicked()
            {
                state.info_visible = true;
            }
            ui.add(
                Alert::success(
                    "The transfer is queued and usually settles within one business day.",
                )
                .title("Transfer submitted"),
            );
            ui.add(Alert::warning(
                "Two teammates still use recovery codes generated more than a year ago. \
                 Ask them to generate a fresh set in Security settings.",
            ));
            ui.add(
                Alert::error("Please verify your billing information and try again.")
                    .title("Unable to process your payment."),
            );
            // docs:end
        });
    });

    section(ui, "Banner", |ui| {
        column(ui, 560.0, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            // docs:begin banner
            if state.banner_visible {
                let banner = Alert::new("Reporting is read-only while the nightly ledger closes.")
                    .banner()
                    .closable();
                if banner.show(ui).closed {
                    state.banner_visible = false;
                }
            } else if ui
                .add(Button::new("Show the banner again").small())
                .clicked()
            {
                state.banner_visible = true;
            }
            ui.add(Alert::info("A new desktop update will install after you restart.").banner());
            ui.add(Alert::success("All 1,284 records finished importing.").banner());
            ui.add(
                Alert::warning("Your API key expires in 6 days. Rotate it before August 19.")
                    .banner(),
            );
            ui.add(Alert::error("Live updates are disconnected. Changes may be delayed.").banner());
            // docs:end
        });
    });

    section(ui, "Actions", |ui| {
        column(ui, 560.0, |ui| {
            // docs:begin actions
            Alert::warning("The quarterly planning review overlaps with the APAC operations call by 30 minutes.")
                .title("Two events overlap")
                .show_with_actions(ui, |ui| {
                    ui.add(Button::primary("Move the review").small());
                    ui.add(Button::new("Keep both").small());
                });
            // docs:end
        });
    });

    section(ui, "Sizes", |ui| {
        column(ui, 560.0, |ui| {
            // docs:begin sizes
            for (name, size) in [
                ("Extra small", Size::XSmall),
                ("Small", Size::Small),
                ("Medium", Size::Medium),
                ("Large", Size::Large),
            ] {
                ui.add(
                    Alert::info("Maintenance starts Friday at 22:00 UTC.")
                        .title(name)
                        .size(size),
                );
            }
            // docs:end
        });
    });
}
