use eframe::egui;
use fastframe_ui::{
    Alert, AlertConfiguration, AlertLayout, AlertStyle, Button, Size, Tint, UiExt, alert_styles,
    tokens,
};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Alert",
    slug: "alert",
    description: "Tells people about a change in status without interrupting them, tinted for its kind of news, drawn by a style: a card, a banner, a call-out or one of your own.",
    show,
};

pub(crate) struct State {
    banner_visible: bool,
    info_visible: bool,
    sending: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            banner_visible: true,
            info_visible: true,
            sending: true,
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
            let banner = &alert_styles::Banner;
            if state.banner_visible {
                let alert = Alert::new("Reporting is read-only while the nightly ledger closes.")
                    .style(banner)
                    .closable();
                if alert.show(ui).closed {
                    state.banner_visible = false;
                }
            } else if ui
                .add(Button::new("Show the banner again").small())
                .clicked()
            {
                state.banner_visible = true;
            }
            ui.add(
                Alert::info("A new desktop update will install after you restart.").style(banner),
            );
            ui.add(Alert::success("All 1,284 records finished importing.").style(banner));
            ui.add(
                Alert::warning("Your API key expires in 6 days. Rotate it before August 19.")
                    .style(banner),
            );
            ui.add(
                Alert::error("Live updates are disconnected. Changes may be delayed.")
                    .style(banner),
            );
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
    section(ui, "Styles", |ui| {
        column(ui, 560.0, |ui| {
            // docs:begin styles
            let message = "Maintenance starts Friday at 22:00 UTC.";
            ui.add(
                Alert::info(message)
                    .title("Standard")
                    .style(&alert_styles::Standard),
            );
            ui.add(
                Alert::info(message)
                    .title("Banner")
                    .style(&alert_styles::Banner),
            );
            ui.add(
                Alert::info(message)
                    .title("Callout")
                    .style(&alert_styles::Callout),
            );
            // docs:end
        });
    });

    section(ui, "Callout", |ui| {
        column(ui, 300.0, |ui| {
            // docs:begin callout
            // TonePush's card above a list while a tone waits for a slot.
            if state.sending {
                let callout = Alert::new(
                    "Free slots are lit; a used one says what it replaces. Esc cancels.",
                )
                .title("Choose a slot for Glass Lead.")
                .icon(super::empty::glyph(ui.ctx(), "download"))
                .style(&alert_styles::Callout);
                callout.show_with_actions(ui, |ui| {
                    if ui.add(Button::ghost("Cancel").small()).clicked() {
                        state.sending = false;
                    }
                });
            } else if ui.add(Button::new("Send Glass Lead").small()).clicked() {
                state.sending = true;
            }
            ui.add(
                Alert::new("The pedal restarts when the update finishes.")
                    .title("Keep it plugged in")
                    .tint(Tint::Warning)
                    .style(&alert_styles::Callout),
            );
            // docs:end
        });
    });

    section(ui, "A style for a whole area", |ui| {
        column(ui, 560.0, |ui| {
            // docs:begin environment
            // Every alert inside takes the style and size, unless it picks
            // its own.
            ui.control_size(Size::Small, |ui| {
                ui.alert_style(alert_styles::Banner, |ui| {
                    ui.add(Alert::success("Synced 12 seconds ago."));
                    ui.add(Alert::warning("Two devices are offline."));
                    ui.add(
                        Alert::info("Backups run at 02:00.")
                            .title("Nightly backups")
                            .style(&alert_styles::Standard),
                    );
                });
            });
            // docs:end
        });
    });

    section(ui, "Your own style", |ui| {
        column(ui, 560.0, |ui| {
            // docs:begin your-own
            ui.alert_style(Rule, |ui| {
                ui.add(Alert::new("Comments are on for everyone in the workspace."));
                ui.add(
                    Alert::success("The transfer settled this morning.").title("Transfer complete"),
                );
                Alert::error("The card was declined.")
                    .title("Unable to renew")
                    .closable()
                    .show(ui);
            });
            // docs:end
        });
    });
}

// docs:begin custom-style
/// A quiet strip with a rule in the tint's colour down its start.
struct Rule;

impl AlertStyle for Rule {
    fn layout(&self, ui: &egui::Ui, tint: Option<Tint>, size: Size) -> AlertLayout {
        let theme = tokens(ui.ctx());
        AlertLayout {
            padding: egui::vec2(16.0, 10.0),
            ..AlertLayout::standard(ui, tint, size)
        }
        .colors(theme.foreground, theme.muted_foreground)
    }

    fn paint(&self, ui: &egui::Ui, alert: &AlertConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let color = alert
            .tint
            .map_or(theme.border, |tint| tint.fill(&theme).background);
        let rule = egui::Rect::from_min_size(alert.rect.min, egui::vec2(3.0, alert.rect.height()));
        alert.paint_behind(egui::Shape::rect_filled(rule, 1.5, color));
        alert.paint_icon(ui, color);
        alert.paint_close(&theme, theme.muted, theme.foreground);
    }
}
// docs:end
