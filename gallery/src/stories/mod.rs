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
mod attachment;
mod avatar;
mod badge;
mod breadcrumb;
mod bubble;
mod button;
mod button_group;
mod calendar;
mod carousel;
mod checkbox;
mod clipboard;
mod collapsible;
mod color_picker;
mod combobox;
mod command;
mod date_picker;
mod description_list;
mod dialog;
mod dropdown_button;
mod empty;
mod form;
mod grid_layout;
mod group_box;
mod hover_card;
mod icon;
mod image;
mod input;
mod kbd;
mod label;
mod link;
mod list;
mod marker;
mod menu;
mod message;
mod message_scroller;
mod notification;
mod number_input;
mod otp_input;
mod pagination;
mod popover;
mod progress;
mod questionnaire;
mod radio;
mod rating;
mod resizable;
mod scrollable;
mod select;
mod separator;
mod settings;
mod sheet;
mod shimmer;
mod sidebar;
mod skeleton;
mod slider;
pub(crate) mod specimens;
mod speech;
mod spinner;
mod status_bar;
mod stepper;
mod switch;
mod table;
mod tabs;
mod tag;
mod text_view;
mod textarea;
mod time_field;
mod title_bar;
mod toggle;
mod toolbar;
mod tooltip;
mod tree;
mod virtual_list;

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
    attachment::STORY,
    avatar::STORY,
    badge::STORY,
    breadcrumb::STORY,
    bubble::STORY,
    button::STORY,
    button_group::STORY,
    calendar::STORY,
    carousel::STORY,
    checkbox::STORY,
    clipboard::STORY,
    collapsible::STORY,
    color_picker::STORY,
    combobox::STORY,
    command::STORY,
    date_picker::STORY,
    description_list::STORY,
    dialog::STORY,
    dropdown_button::STORY,
    empty::STORY,
    form::STORY,
    grid_layout::STORY,
    group_box::STORY,
    hover_card::STORY,
    icon::STORY,
    image::STORY,
    input::STORY,
    kbd::STORY,
    label::STORY,
    link::STORY,
    list::STORY,
    marker::STORY,
    menu::STORY,
    message::STORY,
    message_scroller::STORY,
    notification::STORY,
    number_input::STORY,
    otp_input::STORY,
    pagination::STORY,
    popover::STORY,
    progress::STORY,
    questionnaire::STORY,
    radio::STORY,
    rating::STORY,
    resizable::STORY,
    scrollable::STORY,
    select::STORY,
    separator::STORY,
    settings::STORY,
    sheet::STORY,
    shimmer::STORY,
    sidebar::STORY,
    skeleton::STORY,
    slider::STORY,
    speech::STORY,
    spinner::STORY,
    status_bar::STORY,
    stepper::STORY,
    switch::STORY,
    table::STORY,
    tabs::STORY,
    tag::STORY,
    text_view::STORY,
    textarea::STORY,
    time_field::STORY,
    title_bar::STORY,
    toggle::STORY,
    toolbar::STORY,
    tooltip::STORY,
    tree::STORY,
    virtual_list::STORY,
];

/// What the stories' controls hold between frames.
#[derive(Default)]
pub(crate) struct State {
    pub(crate) specimens: specimens::State,
    pub(crate) accordion: accordion::State,
    pub(crate) alert: alert::State,
    pub(crate) attachment: attachment::State,
    pub(crate) avatar: avatar::State,
    pub(crate) badge: badge::State,
    pub(crate) breadcrumb: breadcrumb::State,
    pub(crate) bubble: bubble::State,
    pub(crate) button: button::State,
    pub(crate) button_group: button_group::State,
    pub(crate) calendar: calendar::State,
    pub(crate) carousel: carousel::State,
    pub(crate) checkbox: checkbox::State,
    pub(crate) clipboard: clipboard::State,
    pub(crate) collapsible: collapsible::State,
    pub(crate) color_picker: color_picker::State,
    pub(crate) combobox: combobox::State,
    pub(crate) command: command::State,
    pub(crate) date_picker: date_picker::State,
    pub(crate) description_list: description_list::State,
    pub(crate) dialog: dialog::State,
    pub(crate) dropdown_button: dropdown_button::State,
    pub(crate) empty: empty::State,
    pub(crate) form: form::State,
    pub(crate) grid_layout: grid_layout::State,
    pub(crate) group_box: group_box::State,
    pub(crate) image: image::State,
    pub(crate) input: input::State,
    pub(crate) kbd: kbd::State,
    pub(crate) label: label::State,
    pub(crate) link: link::State,
    pub(crate) list: list::State,
    pub(crate) marker: marker::State,
    pub(crate) menu: menu::State,
    pub(crate) message: message::State,
    pub(crate) message_scroller: message_scroller::State,
    pub(crate) notification: notification::State,
    pub(crate) number_input: number_input::State,
    pub(crate) otp_input: otp_input::State,
    pub(crate) pagination: pagination::State,
    pub(crate) popover: popover::State,
    pub(crate) progress: progress::State,
    pub(crate) questionnaire: questionnaire::State,
    pub(crate) radio: radio::State,
    pub(crate) rating: rating::State,
    pub(crate) resizable: resizable::State,
    pub(crate) select: select::State,
    pub(crate) separator: separator::State,
    pub(crate) settings: settings::State,
    pub(crate) sheet: sheet::State,
    pub(crate) shimmer: shimmer::State,
    pub(crate) sidebar: sidebar::State,
    pub(crate) skeleton: skeleton::State,
    pub(crate) slider: slider::State,
    pub(crate) speech: speech::State,
    pub(crate) spinner: spinner::State,
    pub(crate) status_bar: status_bar::State,
    pub(crate) stepper: stepper::State,
    pub(crate) switch: switch::State,
    pub(crate) table: table::State,
    pub(crate) tabs: tabs::State,
    pub(crate) tag: tag::State,
    pub(crate) text_view: text_view::State,
    pub(crate) textarea: textarea::State,
    pub(crate) time_field: time_field::State,
    pub(crate) title_bar: title_bar::State,
    pub(crate) toggle: toggle::State,
    pub(crate) toolbar: toolbar::State,
    pub(crate) tooltip: tooltip::State,
    pub(crate) tree: tree::State,
    pub(crate) virtual_list: virtual_list::State,
}

/// A titled example: the title, then the content in a bordered box, as
/// gpui-kit's stories lay out each section.
/// The tallest a section can be and still be one row of controls: the
/// largest control is 44 points tall.
const ONE_ROW: f32 = 50.0;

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
            // egui centres each item of a wrapping row on the row's height
            // so far, so a row of growing sizes steps down like a
            // staircase. A one-row section takes its tallest item's height
            // from the last frame, so every item shares one centre line.
            let row = ui.scope_id().with(("section-row", title));
            let tallest: Option<f32> = ui.data(|data| data.get_temp(row));
            let content = ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                if let Some(tallest) = tallest {
                    ui.set_row_height(tallest);
                }
                add(ui);
            });
            let height = content.response.rect.height();
            ui.data_mut(|data| {
                if height <= ONE_ROW {
                    data.insert_temp(row, height);
                } else {
                    data.remove::<f32>(row);
                }
            });
        });
    ui.add_space(8.0);
}

/// Every story the gallery shows: the components, then each app's
/// specimens.
pub(crate) fn everything() -> Vec<&'static Story> {
    ALL.iter()
        .chain(
            specimens::APPS
                .iter()
                .flat_map(|(_, stories)| stories.iter()),
        )
        .collect()
}
