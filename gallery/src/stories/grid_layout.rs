use eframe::egui;
use fastframe_ui::{Button, GridArea, GridAxis, GridLayout, tokens};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Grid layout",
    slug: "grid-layout",
    description: "A grid whose items the person drags and resizes into place. Others make way and float up; the keyboard moves and resizes the selected item; narrow widths reflow it.",
    show,
};

pub(crate) struct State {
    dashboard: Vec<GridArea>,
    tiles: Vec<GridArea>,
    draggable: bool,
    resizable: bool,
    compact: bool,
    saved: usize,
    selected: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            dashboard: dashboard(),
            tiles: (0..6)
                .map(|n| {
                    GridArea::new(format!("Tile {}", n + 1))
                        .col_span(4)
                        .row_span(2)
                })
                .collect(),
            draggable: true,
            resizable: true,
            compact: true,
            saved: 0,
            selected: None,
        }
    }
}

/// gpui-kit's dashboard story: six tiles and a locked note.
fn dashboard() -> Vec<GridArea> {
    vec![
        GridArea::new("Revenue")
            .col_span(6)
            .row_span(4)
            .min_span(3, 2),
        GridArea::new("Orders").col(6).col_span(3).row_span(2),
        GridArea::new("Visitors").col(9).col_span(3).row_span(2),
        GridArea::new("Conversion")
            .col(6)
            .row(2)
            .col_span(6)
            .row_span(2)
            .max_span(8, 4),
        GridArea::new("Refunds").row(4).col_span(4).row_span(3),
        GridArea::new("Inventory")
            .col(4)
            .row(4)
            .col_span(4)
            .row_span(3),
        GridArea::new("Notes")
            .col(8)
            .row(4)
            .col_span(4)
            .row_span(3)
            .locked(true),
    ]
}

/// A tile's card: gpui-kit's story card, bordered on the background with
/// the large radius, a big value and a muted note.
fn card(ui: &mut egui::Ui, area: &GridArea) {
    let theme = tokens(ui.ctx());
    let rect = ui.max_rect();
    ui.painter().rect(
        rect,
        theme.shape.radius_lg,
        theme.background,
        egui::Stroke::new(1.0, theme.border),
        egui::StrokeKind::Inside,
    );
    let (value, note) = match area.id.as_str() {
        "Revenue" => ("$45,231", "+20.1% from last month"),
        "Orders" => ("2,350", "+180 this week"),
        "Visitors" => ("12,234", "+19% from last month"),
        "Conversion" => ("3.2%", "Up to eight columns wide"),
        "Refunds" => ("$1,204", "14 open requests"),
        "Inventory" => ("573", "Items in stock"),
        "Notes" => ("Pinned", "Locked: the others flow around it"),
        _ => ("", ""),
    };
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(16.0)));
    inner.spacing_mut().item_spacing.y = 4.0;
    inner.label(
        egui::RichText::new(&area.id)
            .size(14.0)
            .color(theme.muted_foreground),
    );
    if !value.is_empty() {
        inner.label(
            egui::RichText::new(value)
                .size(24.0)
                .strong()
                .color(theme.foreground),
        );
        inner.label(
            egui::RichText::new(note)
                .size(14.0)
                .color(theme.muted_foreground),
        );
    }
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.grid_layout;
    ui.horizontal_wrapped(|ui| {
        for (label, on) in [
            ("Draggable", &mut state.draggable),
            ("Resizable", &mut state.resizable),
            ("Compact", &mut state.compact),
        ] {
            if ui.add(Button::new(label).small().selected(*on)).clicked() {
                *on = !*on;
            }
        }
        if ui.add(Button::new("Reset").small()).clicked() {
            state.dashboard = dashboard();
        }
    });

    section(ui, "Dashboard", |ui| {
        ui.vertical(|ui| {
            // docs:begin dashboard
            let compaction = state.compact.then_some(GridAxis::Vertical);
            let shown = GridLayout::new("dashboard", &mut state.dashboard)
                .draggable(state.draggable)
                .resizable(state.resizable)
                .compaction(compaction)
                .breakpoints([(0.0, 1), (560.0, 12)])
                .label("Dashboard")
                .show(ui, card);
            if shown.changed {
                state.saved += 1; // save the areas here
            }
            state.selected = shown.selected;
            // docs:end
            let muted = tokens(ui.ctx()).muted_foreground;
            ui.label(
                egui::RichText::new(format!(
                    "Saved {} times. Selected: {}. Tab into the grid, then use the arrows to \
                     move and Shift with the arrows to resize.",
                    state.saved,
                    state.selected.as_deref().unwrap_or("nothing"),
                ))
                .color(muted),
            );
        });
    });

    section(ui, "Responsive tiles", |ui| {
        ui.vertical(|ui| {
            // docs:begin tiles
            // Read-only tiles that flow into rows: three across when wide,
            // two below 720 points and one below 420.
            GridLayout::new("tiles", &mut state.tiles)
                .draggable(false)
                .resizable(false)
                .compaction(Some(GridAxis::Horizontal))
                .row_height(32.0)
                .breakpoints([(0.0, 1), (420.0, 2), (720.0, 12)])
                .show(ui, card);
            // docs:end
        });
    });
}
