use eframe::egui;
use fastframe_ui::{Pagination, Size};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Pagination",
    slug: "pagination",
    description: "Moves between pages, folding far pages into ellipses that open a menu of them.",
    show,
};

pub(crate) struct State {
    basic: usize,
    many: usize,
    compact: usize,
    small: usize,
}

impl Default for State {
    fn default() -> Self {
        Self {
            basic: 1,
            many: 25,
            compact: 1,
            small: 3,
        }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.pagination;

    section(ui, "Default", |ui| {
        // docs:begin default
        ui.add(Pagination::new(&mut state.basic, 10));
        // docs:end
    });

    section(ui, "Visible pages", |ui| {
        // docs:begin visible
        ui.add(Pagination::new(&mut state.many, 50).visible_pages(10));
        // docs:end
    });

    section(ui, "Compact", |ui| {
        // docs:begin compact
        ui.add(Pagination::new(&mut state.compact, 10).compact());
        ui.label(format!("Page {} of 10", state.compact));
        // docs:end
    });

    section(ui, "Small", |ui| {
        // docs:begin small
        ui.add(Pagination::new(&mut state.small, 20).size(Size::Small));
        // docs:end
    });

    section(ui, "Disabled", |ui| {
        // docs:begin disabled
        let mut page = 4;
        ui.add(Pagination::new(&mut page, 10).disabled(true));
        // docs:end
    });
}
