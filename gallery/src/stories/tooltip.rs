use std::time::Duration;

use eframe::egui;
use fastframe_ui::{Button, ButtonVariant, Tooltip, TooltipPlacement};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Tooltip",
    slug: "tooltip",
    description: "Describes a control after the pointer rests on it, with an optional keyboard shortcut.",
    show,
};

pub(crate) struct State {
    removable: bool,
}

impl Default for State {
    fn default() -> Self {
        Self { removable: true }
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.tooltip;

    section(ui, "Placement", |ui| {
        // docs:begin placement
        let search = ui.add(Button::primary("Search"));
        Tooltip::new("This is a search button.")
            .placement(TooltipPlacement::Left)
            .show(search);
        let info = ui.add(Button::new("Info"));
        Tooltip::new("A tooltip with a keyboard shortcut.")
            .shortcut("Ctrl+I")
            .placement(TooltipPlacement::Bottom)
            .show(info);
        let right = ui.add(Button::new("Hover me"));
        Tooltip::new("This tooltip prefers the right side.")
            .placement(TooltipPlacement::Right)
            .show(right);
        let top = ui.add(Button::new("Above"));
        Tooltip::new("Above is the default.").show(top);
        // docs:end
    });

    section(ui, "Show delay", |ui| {
        // docs:begin delay
        let immediate = ui.add(Button::new("Immediate"));
        Tooltip::new("Shows as soon as the pointer enters.")
            .delay(Duration::ZERO)
            .show(immediate);
        let default = ui.add(Button::new("Default"));
        Tooltip::new("Shows after half a second.").show(default);
        let slow = ui.add(Button::new("Slow"));
        Tooltip::new("Shows after 1 second.")
            .delay(Duration::from_secs(1))
            .show(slow);
        // docs:end
    });

    section(ui, "Other controls", |ui| {
        // docs:begin controls
        let label = ui.label("Hover me");
        Tooltip::new("Tooltips work on any response, even a label.").show(label);
        let disabled = ui.add(Button::new("Disabled").disabled(true));
        Tooltip::new("Explains why it is disabled.").show(disabled);
        // docs:end
    });

    section(ui, "Removed trigger", |ui| {
        // docs:begin removed
        if state.removable {
            let remove = ui.add(Button::new("Remove me").variant(ButtonVariant::Danger));
            if Tooltip::new("Clicking this button removes it.")
                .show(remove)
                .clicked()
            {
                state.removable = false;
            }
        } else if ui.add(Button::new("Restore button")).clicked() {
            state.removable = true;
        }
        // docs:end
    });
}
