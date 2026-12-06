use eframe::egui;
use fastframe_ui::{
    Button, Notification, NotificationId, NotificationPlacement, NotificationType, Notifications,
};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Notification",
    slug: "notification",
    description: "Toasts stacked in a corner: info, success, warning and error, with a title, a message and an action. They hide after five seconds, pause while the pointer is over them, and spread out on hover.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    seeded: bool,
    retries: u32,
    clicks: u32,
    closes: u32,
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.notification;
    let ctx = ui.ctx().clone();
    // Each id made once, for the notification and for asking about it.
    let retry = NotificationId::new("retry");
    let lifecycle = NotificationId::new("lifecycle");
    if !state.seeded {
        // Show a few at first, so the story has a stack to look at.
        state.seeded = true;
        Notifications::push(&ctx, Notification::info("This is a notification."));
        Notifications::push(
            &ctx,
            Notification::success("Your changes have been saved.").title("All changes saved"),
        );
        Notifications::push(
            &ctx,
            Notification::new()
                .id(retry)
                .title("Uh oh! Something went wrong.")
                .message("There was a problem with your request.")
                .action("Retry"),
        );
    }

    section(ui, "Default", |ui| {
        // docs:begin default
        if ui.add(Button::new("Show Notification")).clicked() {
            Notifications::push(ui.ctx(), "This is a notification.");
        }
        // docs:end
    });

    section(ui, "Types", |ui| {
        // docs:begin types
        if ui.add(Button::new("Info")).clicked() {
            Notifications::push(
                ui.ctx(),
                Notification::info("This is an info notification."),
            );
        }
        if ui.add(Button::new("Success")).clicked() {
            Notifications::push(
                ui.ctx(),
                Notification::success("Your changes have been saved."),
            );
        }
        if ui.add(Button::new("Warning")).clicked() {
            Notifications::push(
                ui.ctx(),
                Notification::warning("Your session expires soon."),
            );
        }
        if ui.add(Button::new("Error")).clicked() {
            // Errors stay until closed.
            Notifications::push(ui.ctx(), Notification::error("The upload failed."));
        }
        // docs:end
    });

    section(ui, "Title and description", |ui| {
        // docs:begin title
        for (label, kind, title, message) in [
            (
                "Info",
                NotificationType::Info,
                "All changes saved",
                "Your workspace is up to date.",
            ),
            (
                "Success",
                NotificationType::Success,
                "Payment received",
                "Thanks, your invoice is paid.",
            ),
            (
                "Warning",
                NotificationType::Warning,
                "Connection unstable",
                "Changes may take longer to sync.",
            ),
            (
                "Error",
                NotificationType::Error,
                "Request failed",
                "Check your connection and try again.",
            ),
        ] {
            if ui.add(Button::new(label)).clicked() {
                Notifications::push(
                    ui.ctx(),
                    Notification::new()
                        .with_type(kind)
                        .title(title)
                        .message(message),
                );
            }
        }
        // docs:end
    });

    section(ui, "Unique", |ui| {
        // docs:begin unique
        if ui.add(Button::new("Unique Notification")).clicked() {
            // Pushing the same id again replaces it instead of stacking.
            Notifications::push(
                ui.ctx(),
                Notification::info("This is a unique notification.")
                    .id(NotificationId::new("unique")),
            );
        }
        // docs:end
    });

    section(ui, "Action", |ui| {
        // docs:begin action
        if ui.add(Button::new("Notification with Action")).clicked() {
            Notifications::push(
                ui.ctx(),
                Notification::new()
                    .id(retry)
                    .title("Uh oh! Something went wrong.")
                    .message("There was a problem with your request.")
                    .action("Retry"),
            );
        }
        // docs:end
        ui.label(format!("Retried {} times", state.retries));
    });

    section(ui, "Lifecycle", |ui| {
        // docs:begin lifecycle
        if ui.add(Button::new("Click vs Close")).clicked() {
            Notifications::push(
                ui.ctx(),
                Notification::info("Click the body to report a click; the cross closes it.")
                    .id(lifecycle)
                    .title("Click vs close")
                    .autohide(false)
                    .clickable(true),
            );
        }
        // docs:end
        ui.label(format!(
            "Clicked {} times, closed {} times",
            state.clicks, state.closes
        ));
    });

    section(ui, "Placement per notification", |ui| {
        // docs:begin placement
        for placement in [
            NotificationPlacement::TopLeft,
            NotificationPlacement::TopCenter,
            NotificationPlacement::TopRight,
            NotificationPlacement::BottomLeft,
            NotificationPlacement::BottomCenter,
            NotificationPlacement::BottomRight,
        ] {
            if ui.add(Button::new(format!("{placement:?}"))).clicked() {
                Notifications::push(
                    ui.ctx(),
                    Notification::info(format!("This notification is at {placement:?}."))
                        .placement(placement),
                );
            }
        }
        // docs:end
        if ui.add(Button::new("Clear all").small()).clicked() {
            Notifications::clear(ui.ctx());
        }
    });

    // docs:begin show
    // Once per frame, after the rest of the UI.
    let response = Notifications::show(&ctx);
    if response.action_clicked(retry) {
        state.retries += 1;
    }
    // docs:end
    if response.clicked(lifecycle) {
        state.clicks += 1;
    }
    if response.closed(lifecycle) {
        state.closes += 1;
    }
}
