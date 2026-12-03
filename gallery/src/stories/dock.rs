//! Dock: tabbed panels to drag, split and float, from fastframe-ui-dock.
use eframe::egui;
use fastframe_ui::{Size, Tokens, UiExt, tokens};
use fastframe_ui_dock::{
    Dock, DockState, DockStyle, DockUiExt, NodeIndex, TabViewer, dock_styles, egui_dock,
};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Dock",
    slug: "dock",
    description: "Tabbed panels to drag between, split and float, as in an IDE, from the fastframe-ui-dock crate.",
    show,
};

pub(crate) struct State {
    panels: DockState<String>,
    pill: DockState<String>,
    small: DockState<String>,
    own: DockState<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            panels: ide(),
            pill: two_panels(),
            small: two_panels(),
            own: two_panels(),
        }
    }
}

// docs:begin state
/// Files on the left, an outline beside them and a terminal below: built
/// once, then changed by dragging.
fn ide() -> DockState<String> {
    let tabs = ["main.rs", "lib.rs", "Cargo.toml"].map(str::to_owned);
    let mut state = DockState::new(tabs.to_vec());
    let surface = state.main_surface_mut();
    let [files, _outline] =
        surface.split_right(NodeIndex::root(), 0.72, vec!["Outline".to_owned()]);
    surface.split_below(
        files,
        0.7,
        vec!["Terminal".to_owned(), "Problems".to_owned()],
    );
    state
}

/// What each tab is called and shows.
struct Panes;

impl TabViewer for Panes {
    type Tab = String;

    fn id(&mut self, tab: &mut String) -> egui::Id {
        egui::Id::unique(tab.as_str())
    }

    fn title(&mut self, tab: &mut String) -> egui::WidgetText {
        tab.as_str().into()
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut String) {
        let theme = tokens(ui.ctx());
        ui.label(egui::RichText::new(tab.as_str()).strong());
        ui.label(
            egui::RichText::new("Drag this tab onto another panel, or onto an edge to split it.")
                .color(theme.muted_foreground),
        );
    }
}
// docs:end

fn two_panels() -> DockState<String> {
    let mut state = DockState::new(vec!["Editor".to_owned(), "Preview".to_owned()]);
    state
        .main_surface_mut()
        .split_right(NodeIndex::root(), 0.6, vec!["Inspector".to_owned()]);
    state
}

// docs:begin custom-style
/// The standard look, with the lines between panels in the primary colour
/// and no tinted bar behind the tabs.
struct Wired;

impl DockStyle for Wired {
    fn dock_style(&self, theme: &Tokens, size: Size) -> egui_dock::Style {
        let mut style = dock_styles::Standard.dock_style(theme, size);
        style.separator.color_idle = theme.primary.background;
        style.separator.width = 2.0;
        style.tab_bar.bg_fill = theme.background;
        style
    }
}
// docs:end

/// Gives the dock a fixed area to fill.
fn area(ui: &mut egui::Ui, height: f32, add: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width().min(720.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let theme = tokens(ui.ctx());
    ui.painter().rect_stroke(
        rect,
        theme.shape.radius,
        egui::Stroke::new(1.0, theme.border),
        egui::StrokeKind::Outside,
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), add);
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.dock;

    section(ui, "Panels", |ui| {
        // docs:begin panels
        area(ui, 300.0, |ui| {
            Dock::new(&mut state.panels)
                .id_salt("panels")
                .show(ui, &mut Panes);
        });
        // docs:end
    });

    section(ui, "Pill style", |ui| {
        // docs:begin pill
        area(ui, 200.0, |ui| {
            Dock::new(&mut state.pill)
                .id_salt("pill")
                .style(&dock_styles::Pill)
                .show(ui, &mut Panes);
        });
        // docs:end
    });

    section(ui, "Small tab bars, from the environment", |ui| {
        // docs:begin small
        area(ui, 200.0, |ui| {
            ui.control_size(Size::Small, |ui| {
                ui.dock_style(dock_styles::Pill, |ui| {
                    Dock::new(&mut state.small)
                        .id_salt("small")
                        .show(ui, &mut Panes);
                });
            });
        });
        // docs:end
    });

    section(ui, "Your own style", |ui| {
        // docs:begin your-own
        area(ui, 200.0, |ui| {
            Dock::new(&mut state.own)
                .id_salt("own")
                .style(&Wired)
                .show(ui, &mut Panes);
        });
        // docs:end
    });
}
