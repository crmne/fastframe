//! One story per component: the component in each of its variants, sizes
//! and states.
//!
//! The documentation shows the code between `// docs:begin <name>` and
//! `// docs:end` comments in these files beside the running story, so each
//! example is written once and always compiles.

use eframe::egui;
use fastframe_ui::theme;

mod accordion;
mod alert;
mod avatar;
mod badge;
mod button;
mod button_group;
mod checkbox;
mod collapsible;
mod description_list;
mod empty;
mod group_box;
mod kbd;
mod link;
mod pagination;
mod progress;
mod radio;
mod rating;
mod separator;
mod skeleton;
mod slider;
mod spinner;
mod stepper;
mod switch;
mod tag;
mod toggle;
mod tooltip;

/// A component's page in the gallery.
pub(crate) struct Story {
    /// The component's name, as a heading.
    pub(crate) name: &'static str,
    /// The `?story=` value and documentation slug.
    pub(crate) slug: &'static str,
    /// One sentence on what the component is for.
    pub(crate) description: &'static str,
    /// Draws the story.
    pub(crate) show: fn(&mut egui::Ui, &mut State),
}

/// Every story, in the gallery's order.
pub(crate) const ALL: &[Story] = &[
    accordion::STORY,
    alert::STORY,
    avatar::STORY,
    badge::STORY,
    button::STORY,
    button_group::STORY,
    checkbox::STORY,
    collapsible::STORY,
    description_list::STORY,
    empty::STORY,
    group_box::STORY,
    kbd::STORY,
    link::STORY,
    pagination::STORY,
    progress::STORY,
    radio::STORY,
    rating::STORY,
    separator::STORY,
    skeleton::STORY,
    slider::STORY,
    spinner::STORY,
    stepper::STORY,
    switch::STORY,
    tag::STORY,
    toggle::STORY,
    tooltip::STORY,
];

/// What the stories' controls hold between frames.
#[derive(Default)]
pub(crate) struct State {
    pub(crate) accordion: accordion::State,
    pub(crate) alert: alert::State,
    pub(crate) avatar: avatar::State,
    pub(crate) badge: badge::State,
    pub(crate) button: button::State,
    pub(crate) button_group: button_group::State,
    pub(crate) checkbox: checkbox::State,
    pub(crate) collapsible: collapsible::State,
    pub(crate) description_list: description_list::State,
    pub(crate) empty: empty::State,
    pub(crate) group_box: group_box::State,
    pub(crate) kbd: kbd::State,
    pub(crate) link: link::State,
    pub(crate) pagination: pagination::State,
    pub(crate) progress: progress::State,
    pub(crate) radio: radio::State,
    pub(crate) rating: rating::State,
    pub(crate) separator: separator::State,
    pub(crate) skeleton: skeleton::State,
    pub(crate) slider: slider::State,
    pub(crate) spinner: spinner::State,
    pub(crate) stepper: stepper::State,
    pub(crate) switch: switch::State,
    pub(crate) tag: tag::State,
    pub(crate) toggle: toggle::State,
    pub(crate) tooltip: tooltip::State,
}

/// A titled example: the title, then the content in a bordered box, as
/// gpui-kit's stories lay out each section.
pub(crate) fn section(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let theme = theme(ui.ctx());
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(title).font(fastframe_fonts::Weight::Medium.font_id(theme.font_size)),
    );
    ui.add_space(6.0);
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, theme.border))
        .corner_radius(theme.radius_lg)
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                add(ui);
            });
        });
    ui.add_space(8.0);
}
