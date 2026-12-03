use eframe::egui;
use fastframe_ui::{DescriptionList, Size};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "DescriptionList",
    slug: "description-list",
    description: "Labels and values in rows and columns, beside or above each other, with or without borders.",
    show,
};

pub(crate) struct State {
    vertical: bool,
    bordered: bool,
    small: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            vertical: false,
            bordered: true,
            small: false,
        }
    }
}

/// The details of a crate, as gpui-kit's story lists them.
fn details() -> DescriptionList {
    DescriptionList::new()
        .columns(3)
        .item("Name", "gpui-kit", 1)
        .item(
            "Description",
            "UI components for building fantastic desktop applications with GPUI: \
             Button, Input, Table, List, Select, DatePicker and many more.",
            2,
        )
        .item("Version", "0.1.0", 1)
        .item("License", "Apache-2.0", 1)
        .item("Author", "Longbridge", 1)
        .separator()
        .item("Repository", "https://github.com/longbridge/gpui-kit", 2)
        .item("Category", "UI, Desktop, Framework", 1)
        .item(
            "This is a long label for Platform",
            "macOS, Windows, Linux",
            1,
        )
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.description_list;

    section(ui, "Description list", |ui| {
        ui.vertical(|ui| {
            ui.set_width(720.0_f32.min(ui.available_width()));
            ui.horizontal(|ui| {
                ui.checkbox(&mut state.vertical, "Vertical");
                ui.checkbox(&mut state.bordered, "Bordered");
                ui.checkbox(&mut state.small, "Small");
            });
            ui.add_space(8.0);
            // docs:begin options
            let mut list = details().bordered(state.bordered).size(if state.small {
                Size::Small
            } else {
                Size::Medium
            });
            if state.vertical {
                list = list.vertical(true);
            }
            ui.add(list);
            // docs:end
        });
    });

    section(ui, "Vertical", |ui| {
        ui.vertical(|ui| {
            ui.set_width(720.0_f32.min(ui.available_width()));
            // docs:begin vertical
            ui.add(
                DescriptionList::new()
                    .vertical(true)
                    .columns(2)
                    .item("Status", "Shipped", 1)
                    .item("Tracking", "1Z 999 AA1 01 2345 6784", 1)
                    .item("Address", "100 Market St, San Francisco, CA 94105", 2),
            );
            // docs:end
        });
    });

    section(ui, "Without borders", |ui| {
        ui.vertical(|ui| {
            ui.set_width(480.0_f32.min(ui.available_width()));
            // docs:begin borderless
            ui.add(
                DescriptionList::new()
                    .bordered(false)
                    .columns(1)
                    .label_width(100.0)
                    .item("Plan", "Team", 1)
                    .item("Seats", "12 of 20", 1)
                    .item("Renews", "1 March 2027", 1),
            );
            // docs:end
        });
    });
}
