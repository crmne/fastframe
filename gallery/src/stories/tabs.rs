use eframe::egui;
use fastframe_ui::{
    Button, Size, Tab, TabBar, TabBarConfiguration, TabBarStyle, TabConfiguration, TabMetrics,
    UiExt, tab_bar_styles, tokens,
};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Tabs",
    slug: "tabs",
    description: "A bar of tabs drawn by a style (tab, underline, pill, outline, segmented or your own), with the chosen tab's content below.",
    show,
};

pub(crate) struct State {
    tabs: usize,
    underline: usize,
    pill: usize,
    outline: usize,
    segmented: usize,
    icons: usize,
    sizes: [usize; 4],
    fill: usize,
    counts: usize,
    area: [usize; 2],
    own: usize,
    documents: Vec<String>,
    document: usize,
    next_document: usize,
}

impl Default for State {
    fn default() -> Self {
        Self {
            tabs: 0,
            underline: 0,
            pill: 0,
            outline: 2,
            segmented: 1,
            icons: 0,
            sizes: [0; 4],
            fill: 0,
            counts: 0,
            area: [0, 1],
            own: 0,
            documents: ["README.md", "main.rs", "lib.rs"]
                .map(str::to_owned)
                .to_vec(),
            document: 0,
            next_document: 1,
        }
    }
}

const PAGES: [&str; 8] = [
    "Account",
    "Profile",
    "Documents & Files",
    "Mail",
    "Appearance",
    "Settings",
    "About",
    "License",
];

/// The story's pages, the second one disabled, as gpui-kit's story.
fn pages() -> Vec<Tab<'static>> {
    PAGES
        .iter()
        .enumerate()
        .map(|(index, page)| Tab::new(*page).disabled(index == 1))
        .collect()
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.tabs;

    section(ui, "Tabs", |ui| {
        ui.vertical(|ui| {
            // docs:begin tabs
            TabBar::new("tabs", &mut state.tabs)
                .tabs(pages())
                .show_content(ui, |ui, selected| {
                    ui.label(format!("The {} page.", PAGES[selected]));
                });
            // docs:end
        });
    });

    section(ui, "Underline", |ui| {
        // docs:begin underline
        let _ = TabBar::new("underline", &mut state.underline)
            .tabs(pages())
            .style(&tab_bar_styles::Underline)
            .show(ui);
        // docs:end
    });

    section(ui, "Pill", |ui| {
        // docs:begin pill
        let _ = TabBar::new("pill", &mut state.pill)
            .tabs(pages())
            .style(&tab_bar_styles::Pill)
            .show(ui);
        // docs:end
    });

    section(ui, "Outline", |ui| {
        // docs:begin outline
        let _ = TabBar::new("outline", &mut state.outline)
            .tabs(pages())
            .style(&tab_bar_styles::Outline)
            .show(ui);
        // docs:end
    });

    section(ui, "Segmented", |ui| {
        ui.vertical(|ui| {
            // docs:begin segmented
            let _ = TabBar::new("segmented", &mut state.segmented)
                .tabs(["Day", "Week", "Month", "Year"])
                .style(&tab_bar_styles::Segmented)
                .show(ui);
            ui.add_space(8.0);
            let ctx = ui.ctx().clone();
            let _ = TabBar::new("icons", &mut state.icons)
                .tab(Tab::icon_only(super::empty::glyph(&ctx, "inbox"), "Inbox"))
                .tab(Tab::icon_only(super::empty::glyph(&ctx, "bell"), "Alerts"))
                .tab(Tab::icon_only(super::empty::glyph(&ctx, "star"), "Starred"))
                .style(&tab_bar_styles::Segmented)
                .show(ui);
            // docs:end
        });
    });

    section(ui, "Sizes", |ui| {
        ui.vertical(|ui| {
            // docs:begin sizes
            let sizes = [Size::XSmall, Size::Small, Size::Medium, Size::Large];
            for (index, size) in sizes.into_iter().enumerate() {
                let _ = TabBar::new(("size", index), &mut state.sizes[index])
                    .tabs(["Overview", "Activity", "Settings"])
                    .style(&tab_bar_styles::Segmented)
                    .size(size)
                    .show(ui);
                ui.add_space(8.0);
            }
            // docs:end
        });
    });

    section(ui, "Counts and icons", |ui| {
        // docs:begin counts
        let ctx = ui.ctx().clone();
        let _ = TabBar::new("counts", &mut state.counts)
            .tab(
                Tab::new("Inbox")
                    .icon(super::empty::glyph(&ctx, "inbox"))
                    .suffix("12"),
            )
            .tab(
                Tab::new("Starred")
                    .icon(super::empty::glyph(&ctx, "star"))
                    .suffix("3"),
            )
            .tab(Tab::new("Archive").icon(super::empty::glyph(&ctx, "folder")))
            .style(&tab_bar_styles::Underline)
            .show(ui);
        // docs:end
    });

    section(ui, "Closable tabs", |ui| {
        ui.vertical(|ui| {
            // docs:begin closable
            let documents = &mut state.documents;
            let bar = TabBar::new("documents", &mut state.document)
                .tabs(
                    documents
                        .iter()
                        .map(|name| Tab::new(name.clone()).closable()),
                )
                .show(ui);
            if let Some(closed) = bar.closed {
                documents.remove(closed);
                if state.document >= documents.len() && state.document > 0 {
                    state.document -= 1;
                }
            }
            ui.add_space(8.0);
            if ui.add(Button::new("New tab").small()).clicked() {
                documents.push(format!("untitled-{}.rs", state.next_document));
                state.next_document += 1;
                state.document = documents.len() - 1;
            }
            // docs:end
        });
    });

    section(ui, "Filling space", |ui| {
        ui.vertical(|ui| {
            ui.set_width(360.0);
            // docs:begin fill
            let _ = TabBar::new("fill", &mut state.fill)
                .tabs(["About", "Profile"])
                .style(&tab_bar_styles::Segmented)
                .fill()
                .show(ui);
            // docs:end
        });
    });
    section(ui, "A style for a whole area", |ui| {
        ui.vertical(|ui| {
            // docs:begin environment
            // Every tab bar inside takes the style and size, unless it
            // picks its own.
            ui.control_size(Size::Small, |ui| {
                ui.tab_bar_style(tab_bar_styles::Pill, |ui| {
                    let [view, range] = &mut state.area;
                    let _ = TabBar::new("area-view", view)
                        .tabs(["List", "Board", "Calendar"])
                        .show(ui);
                    ui.add_space(8.0);
                    let _ = TabBar::new("area-range", range)
                        .tabs(["Day", "Week", "Month"])
                        .style(&tab_bar_styles::Segmented)
                        .show(ui);
                });
            });
            // docs:end
        });
    });

    section(ui, "Your own style", |ui| {
        // docs:begin your-own
        let ctx = ui.ctx().clone();
        let _ = TabBar::new("own", &mut state.own)
            .tab(Tab::new("Tones").suffix("128"))
            .tab(Tab::new("Setlists").icon(super::empty::glyph(&ctx, "star")))
            .tab(Tab::new("Backups").disabled(true))
            .tab("Firmware")
            .style(&Lamp)
            .show(ui);
        // docs:end
    });
}

// docs:begin custom-style
/// Muted labels that light up when chosen, with a short lamp under the
/// chosen one that slides from tab to tab.
struct Lamp;

impl TabBarStyle for Lamp {
    fn metrics(&self, size: Size) -> TabMetrics {
        let inner_height = match size {
            Size::XSmall => 24.0,
            Size::Small => 32.0,
            Size::Medium => 36.0,
            Size::Large => 40.0,
        };
        TabMetrics {
            height: inner_height + 8.0,
            inner_height,
            padding: 12.0,
            gap: 2.0,
            bar_padding: 0.0,
        }
    }

    fn paint(&self, ui: &egui::Ui, tab: &TabConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let s = tab.state;
        let color = if !s.enabled {
            theme.muted_foreground.gamma_multiply(0.5)
        } else if s.selected || s.hovered {
            theme.foreground
        } else {
            theme.muted_foreground
        };
        tab.paint_content(ui, &theme, color);
        tab.paint_focus_ring(&theme, tab.rect, theme.shape.radius);
    }

    fn slides(&self) -> bool {
        true
    }

    fn paint_indicator(&self, ui: &egui::Ui, bar: &TabBarConfiguration<'_>, rect: egui::Rect) {
        let theme = tokens(ui.ctx());
        let lamp = egui::Rect::from_center_size(
            egui::pos2(rect.center().x, rect.bottom() - 2.0),
            egui::vec2(rect.width() * 0.4, 3.0),
        );
        bar.strip_painter()
            .rect_filled(lamp, 1.5, theme.primary.background);
    }
}
// docs:end
