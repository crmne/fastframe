use eframe::egui;
use fastframe_ui::{Breadcrumb, BreadcrumbItem};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Breadcrumb",
    slug: "breadcrumb",
    description: "A breadcrumb navigation element that shows the current location in a hierarchy.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    clicked: Option<String>,
    folded: Option<String>,
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.breadcrumb;

    section(ui, "Default", |ui| {
        // docs:begin default
        let _ = Breadcrumb::new()
            .item("Home")
            .item("Documents")
            .item("Projects")
            .show(ui);
        // docs:end
    });

    section(ui, "Interactive", |ui| {
        ui.vertical(|ui| {
            // docs:begin interactive
            let levels = ["Home", "Documents", "Projects", "Current"];
            let trail = Breadcrumb::new()
                .item("Home")
                .item(BreadcrumbItem::new("Documents").clickable(true))
                .item(BreadcrumbItem::new("Projects").clickable(true))
                .item(BreadcrumbItem::new("Current").clickable(true))
                .show(ui);
            if let Some(level) = trail.clicked {
                state.clicked = Some(levels[level].to_owned());
            }
            if let Some(clicked) = &state.clicked {
                ui.label(format!("Selected: {clicked}"));
            }
            // docs:end
        });
    });

    section(ui, "Collapsed", |ui| {
        ui.vertical(|ui| {
            // docs:begin collapsed
            let levels = ["Home", "Library", "Music", "Albums", "2026", "Spring"];
            let trail = Breadcrumb::new()
                .items(levels)
                .clickable(true)
                .max_items(3)
                .show(ui);
            if let Some(level) = trail.clicked {
                state.folded = Some(levels[level].to_owned());
            }
            if let Some(folded) = &state.folded {
                ui.label(format!("Went to: {folded}"));
            }
            // docs:end
        });
    });

    section(ui, "Disabled level", |ui| {
        // docs:begin disabled
        let _ = Breadcrumb::new()
            .item(BreadcrumbItem::new("Home").clickable(true))
            .item(
                BreadcrumbItem::new("Archive")
                    .clickable(true)
                    .disabled(true),
            )
            .item("Report")
            .show(ui);
        // docs:end
    });
}
