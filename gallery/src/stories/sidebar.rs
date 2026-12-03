use eframe::egui;
use fastframe_ui::{
    Button, Separator, Sidebar, SidebarCollapsible, SidebarFold, SidebarHeader, SidebarMenuItem,
    SidebarSide, SidebarToggleButton, Toggle, tokens,
};

use super::empty::glyph;
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Sidebar",
    slug: "sidebar",
    description: "Navigation along a window's edge: a header, labelled groups of items with icons, badges and sub-items, and a footer. It folds to an icon rail or slides away.",
    show,
};

pub(crate) struct State {
    fold: SidebarFold,
    collapsible: SidebarCollapsible,
    side: SidebarSide,
    click_to_open: bool,
    active: &'static str,
    synced: bool,
    fold_below: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            fold: SidebarFold::default(),
            collapsible: SidebarCollapsible::Icon,
            side: SidebarSide::Left,
            click_to_open: false,
            active: "History",
            synced: true,
            fold_below: false,
        }
    }
}

const PLATFORM: [(&str, &str, &[&str]); 4] = [
    ("Playground", "inbox", &["History", "Starred", "Settings"]),
    ("Models", "star", &["Genesis", "Explorer", "Quantum"]),
    (
        "Documentation",
        "folder",
        &["Introduction", "Get Started", "Tutorial", "Changelog"],
    ),
    ("Settings", "sun", &["General", "Team", "Billing", "Limits"]),
];

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.sidebar;
    ui.horizontal_wrapped(|ui| {
        for (label, choice) in [
            ("Icon", SidebarCollapsible::Icon),
            ("Offcanvas", SidebarCollapsible::Offcanvas),
            ("None", SidebarCollapsible::None),
        ] {
            let selected = state.collapsible == choice;
            if ui
                .add(Button::new(label).small().selected(selected))
                .clicked()
            {
                state.collapsible = choice;
            }
        }
        ui.add(Separator::vertical().length(16.0));
        let right = state.side == SidebarSide::Right;
        if ui
            .add(Button::new("Right side").small().selected(right))
            .clicked()
        {
            state.side = if right {
                SidebarSide::Left
            } else {
                SidebarSide::Right
            };
        }
        if ui
            .add(
                Button::new("Click to open")
                    .small()
                    .selected(state.click_to_open),
            )
            .clicked()
        {
            state.click_to_open = !state.click_to_open;
        }
        if ui
            .add(
                Button::new("Fold below 900")
                    .small()
                    .selected(state.fold_below),
            )
            .clicked()
        {
            state.fold_below = !state.fold_below;
        }
    });
    if state.fold_below {
        state
            .fold
            .fold_below(ui.ctx().content_rect().width(), 900.0);
    }

    section(ui, "Sidebar", |ui| {
        let theme = tokens(ui.ctx());
        let height = 560.0;
        egui::Frame::new()
            .stroke(egui::Stroke::new(1.0, theme.border))
            .corner_radius(theme.shape.radius)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(height);
                let layout = if state.side == SidebarSide::Right {
                    egui::Layout::right_to_left(egui::Align::Min)
                } else {
                    egui::Layout::left_to_right(egui::Align::Min)
                };
                ui.with_layout(layout, |ui| {
                    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                    sidebar(ui, state);
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| page(ui, state),
                    );
                });
            });
    });
}

fn sidebar(ui: &mut egui::Ui, state: &mut State) {
    // docs:begin sidebar
    let collapsed = state.fold.is_collapsed();
    Sidebar::new("story-sidebar")
        .width(220.0)
        .side(state.side)
        .collapsible(state.collapsible)
        .collapsed(collapsed)
        .show(ui, |nav| {
            nav.header(|nav| {
                let logo = glyph(nav.ui().ctx(), "building");
                let green = tokens(nav.ui().ctx()).success.background;
                let header = SidebarHeader::new("Company Name")
                    .subtitle("Enterprise")
                    .icon(logo)
                    .tile(green);
                nav.add_header(header);
            });
            nav.content(|nav| {
                nav.group("Platform", |nav| {
                    for (index, (label, icon, children)) in PLATFORM.into_iter().enumerate() {
                        let icon = glyph(nav.ui().ctx(), icon);
                        let item = SidebarMenuItem::new(label)
                            .icon(icon)
                            .active(state.active == label)
                            .shortcut(format!("Ctrl+{}", index + 1))
                            .default_open(index == 0)
                            .click_to_open(state.click_to_open);
                        let submenu = nav.submenu(item, |nav| {
                            for &child in children {
                                let mut item = SidebarMenuItem::new(child)
                                    .active(state.active == child)
                                    .disabled(child == "Quantum");
                                if child == "History" {
                                    let synced = &mut state.synced;
                                    item = item.suffix(move |ui| {
                                        ui.add(Toggle::without_label(synced).xsmall());
                                    });
                                }
                                if nav.item(item).clicked() {
                                    state.active = child;
                                }
                            }
                        });
                        if submenu.response.clicked() {
                            state.active = label;
                        }
                    }
                });
                let new_project = |ui: &mut egui::Ui| {
                    let plus = glyph(ui.ctx(), "plus");
                    ui.add(
                        Button::icon_only(plus)
                            .xsmall()
                            .style(&fastframe_ui::button_styles::Ghost),
                    )
                    .on_hover_text("New project");
                };
                nav.group_with_suffix("Projects", new_project, |nav| {
                    for (label, icon, badge) in [
                        ("Design Engineering", "hard-drive", 3),
                        ("Sales and Marketing", "bell", 128),
                        ("Travel", "search", 0),
                    ] {
                        let icon = glyph(nav.ui().ctx(), icon);
                        let item = SidebarMenuItem::new(label)
                            .icon(icon)
                            .badge(badge)
                            .active(state.active == label)
                            .disabled(label == "Travel");
                        if nav.item(item).clicked() {
                            state.active = label;
                        }
                    }
                });
            });
            nav.footer(|nav| {
                let user = glyph(nav.ui().ctx(), "check");
                nav.add_header(SidebarHeader::new("Jason Lee").icon(user));
            });
        });
    // docs:end
}

fn page(ui: &mut egui::Ui, state: &mut State) {
    egui::Frame::new().inner_margin(16.0).show(ui, |ui| {
        ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
        ui.horizontal(|ui| {
            if state.collapsible != SidebarCollapsible::None {
                // docs:begin toggle
                let collapsed = state.fold.is_collapsed();
                let toggle = SidebarToggleButton::new(collapsed).side(state.side);
                if ui.add(toggle).clicked() {
                    state.fold.toggle();
                }
                // docs:end
                ui.add(Separator::vertical().length(16.0));
            }
            ui.label("Home");
            ui.label("/");
            ui.label(state.active);
        });
        let muted = tokens(ui.ctx()).muted_foreground;
        ui.label(
            egui::RichText::new(
                "Fold the sidebar with the button above. On the icon rail, each item's \
                 badge sits over its icon and the tooltip names it with its shortcut.",
            )
            .color(muted),
        );
    });
}
