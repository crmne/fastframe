//! The rest of Solco's general pieces: the value scale and its readings
//! (theme.rs:4346, ui.rs:35511, :27626), readouts (ui.rs:29455, :29576),
//! the sidebar section caption (theme.rs:2336), panel edges (theme.rs:723),
//! activity glyphs (ui.rs:35121, :35206), the responsive deck toolbar plan
//! (ui.rs:31901), layout guards (ui.rs:34931, ui/export_page.rs:2771,
//! ui/first_run.rs:397) and the font roles (theme.rs:1087).

use eframe::egui::{self, Color32, Stroke, Vec2};
use fastframe_ui::{Button, Icon};

use super::super::super::{Story, section};
use super::palette::{
    Pal, grouped_count, icon_at, labelled, medium, menu_section, mono, physical_pixel, scale_color,
    semibold,
};

pub(crate) const VALUE_SCALE: Story = Story {
    name: "Value scale",
    slug: "solco-value-scale",
    description: "One 0 to 100 colour scale, cool blue through violet to warm orange, shared by every reading: right-aligned numbers in table cells, a dash until known, and the deck's character meters with hover text, one column when narrow. From Solco, theme.rs:4346, ui.rs:35511 and :27626.",
    show: show_value_scale,
};

pub(crate) const READOUT: Story = Story {
    name: "Readout",
    slug: "solco-readout",
    description: "Values over small caps labels in tabular figures: Elapsed and Remaining split by a rule, a boxed Zoom reading, smaller when the block is narrow. From Solco, ui.rs:29455 and :29576.",
    show: show_readout,
};

pub(crate) const CAPTION: Story = Story {
    name: "Section caption",
    slug: "solco-section-caption",
    description: "A small uppercase, letter-spaced caption on its baseline with an aside and actions at the right, as sidebar sections and menu sections label their groups. From Solco, theme.rs:2336 and :4271.",
    show: show_caption,
};

pub(crate) const PANEL_EDGES: Story = Story {
    name: "Panel edges",
    slug: "solco-panel-edges",
    description: "One pass draws where panels meet: a short cubic shadow from the raised main area onto a side panel, one physical-pixel hairline between two side panels and under the deck. From Solco, theme.rs:723.",
    show: show_panel_edges,
};

pub(crate) const ACTIVITY: Story = Story {
    name: "Activity glyphs",
    slug: "solco-activity-glyphs",
    description: "Painted marks for background work: a turning ring repainted every 50 ms rather than every frame, a waiting dot, a dot in a ring, a done check, the ring over a dimmed cover, a failed badge and five-step progress. From Solco, ui.rs:35121, :35206 and :35226.",
    show: show_activity,
};

pub(crate) const RESPONSIVE: Story = Story {
    name: "Responsive toolbar plan",
    slug: "solco-responsive-toolbar",
    description: "A toolbar that picks, per width, the widest of eleven plans whose first row fits: groups narrow, labels drop to icons, then tools and groups move behind a toggle in rows of their own. Drag the width. From Solco, ui.rs:31901.",
    show: show_responsive,
};

pub(crate) const LAYOUT_GUARDS: Story = Story {
    name: "Layout guards",
    slug: "solco-layout-guards",
    description: "Small layout helpers: lay out in the width left and clip instead of widening, keep a block's widget state when it moves, and centre a row by measuring it and redrawing the frame it changes width. From Solco, ui.rs:34931, ui/export_page.rs:2771 and ui/first_run.rs:397.",
    show: show_layout_guards,
};

pub(crate) const FONT_ROLES: Story = Story {
    name: "Font roles",
    slug: "solco-font-roles",
    description: "Named font roles instead of sizes and families at every call: medium, semibold, display titles, code and tabular figures for values that change. From Solco, theme.rs:1087.",
    show: show_font_roles,
};

pub(crate) struct State {
    toolbar_width: f32,
    toolbar_open: bool,
    moved: bool,
    extra_button: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            toolbar_width: 900.0,
            toolbar_open: true,
            moved: false,
            extra_button: false,
        }
    }
}

fn state(all: &mut super::super::super::State) -> &mut State {
    &mut all.specimens.solco.misc
}

// Value scale

const READINGS: [(&str, Option<f64>); 6] = [
    ("Energy", Some(78.0)),
    ("Club", Some(64.0)),
    ("Edge", Some(22.0)),
    ("Vocals", Some(9.0)),
    ("Happy", Some(51.0)),
    ("Stability", None),
];

/// The deck's character panel (ui.rs:27626): six readings in two columns,
/// or three in one, each a bar on the scale.
fn character_panel(ui: &mut egui::Ui, pal: &Pal, width: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 64.0), egui::Sense::hover());
    let columns = if width >= 292.0 { 2 } else { 1 };
    let painter = ui.painter_at(rect);
    painter.line_segment(
        [
            egui::pos2(rect.left() + 20.0, rect.top()),
            egui::pos2(rect.left() + 20.0, rect.bottom()),
        ],
        Stroke::new(physical_pixel(ui.ctx()), pal.line),
    );
    let left = rect.left() + 36.0;
    let column_width = (rect.right() - left - 16.0 * (columns - 1) as f32) / columns as f32;
    for (index, (name, value)) in READINGS.into_iter().take(3 * columns).enumerate() {
        let column = (index / 3) as f32;
        let row = (index % 3) as f32;
        let x = left + column * (column_width + 16.0);
        let center_y = rect.top() + 11.0 + row * 21.0;
        painter.text(
            egui::pos2(x, center_y),
            egui::Align2::LEFT_CENTER,
            name,
            egui::FontId::proportional(11.5),
            pal.dim,
        );
        let bar = egui::Rect::from_min_max(
            egui::pos2(x + 46.0, center_y - 2.0),
            egui::pos2(x + column_width - 26.0, center_y + 2.0),
        );
        painter.rect_filled(bar, egui::CornerRadius::same(2), pal.active);
        if let Some(value) = value {
            painter.rect_filled(
                egui::Rect::from_min_size(
                    bar.min,
                    egui::vec2(
                        bar.width() * (value / 100.0).clamp(0.0, 1.0) as f32,
                        bar.height(),
                    ),
                ),
                egui::CornerRadius::same(2),
                scale_color(value),
            );
        }
        painter.text(
            egui::pos2(x + column_width, center_y),
            egui::Align2::RIGHT_CENTER,
            value.map_or_else(|| "—".to_owned(), |value| format!("{value:.0}")),
            egui::FontId::proportional(11.5),
            pal.secondary,
        );
        let row_rect = egui::Rect::from_min_max(
            egui::pos2(x - 4.0, center_y - 10.5),
            egui::pos2(x + column_width + 4.0, center_y + 10.5),
        );
        ui.interact(
            row_rect,
            ui.scope_id().with(("solco-character", index)),
            egui::Sense::hover(),
        )
        .on_hover_text(match value {
            Some(value) => format!("{name} {value:.0} of 100"),
            None => format!("{name}: not analysed yet"),
        });
    }
}

fn show_value_scale(ui: &mut egui::Ui, _all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    section(ui, "The scale", |ui| {
        ui.vertical(|ui| {
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width().min(520.0), 14.0),
                egui::Sense::hover(),
            );
            let mut mesh = egui::Mesh::default();
            let steps = 64;
            for step in 0..steps {
                let left = rect.left() + rect.width() * step as f32 / steps as f32;
                let right = rect.left() + rect.width() * (step + 1) as f32 / steps as f32;
                mesh.add_colored_rect(
                    egui::Rect::from_x_y_ranges(left..=right, rect.y_range()),
                    scale_color(100.0 * (f64::from(step) + 0.5) / f64::from(steps)),
                );
            }
            ui.painter().add(egui::Shape::mesh(mesh));
            let (labels, _) =
                ui.allocate_exact_size(egui::vec2(rect.width(), 16.0), egui::Sense::hover());
            for value in [0, 25, 50, 75, 100] {
                ui.painter().text(
                    egui::pos2(
                        labels.left() + labels.width() * value as f32 / 100.0,
                        labels.center().y,
                    ),
                    match value {
                        0 => egui::Align2::LEFT_CENTER,
                        100 => egui::Align2::RIGHT_CENTER,
                        _ => egui::Align2::CENTER_CENTER,
                    },
                    value.to_string(),
                    egui::FontId::proportional(11.0),
                    pal.dim,
                );
            }
        });
    });
    section(
        ui,
        "Readings in table cells: right-aligned, a dash until analysed",
        |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let width = 360.0;
                let names = ["Energy", "Drive", "Peak", "Mood"];
                let rows: [(&str, [Option<f64>; 4]); 4] = [
                    (
                        "Lantern Season",
                        [Some(82.0), Some(71.0), Some(90.0), Some(64.0)],
                    ),
                    (
                        "Paper Harbour",
                        [Some(46.0), Some(38.0), Some(55.0), Some(80.0)],
                    ),
                    (
                        "Slow Engine",
                        [Some(12.0), Some(20.0), Some(31.0), Some(18.0)],
                    ),
                    ("Night Ferry", [None, None, None, None]),
                ];
                let (header, _) =
                    ui.allocate_exact_size(egui::vec2(width, 22.0), egui::Sense::hover());
                for (index, name) in names.iter().enumerate() {
                    ui.painter().text(
                        egui::pos2(
                            header.left() + 170.0 + 50.0 * (index + 1) as f32 - 8.0,
                            header.center().y,
                        ),
                        egui::Align2::RIGHT_CENTER,
                        *name,
                        medium(11.5),
                        pal.dim,
                    );
                }
                for (row, (title, values)) in rows.iter().enumerate() {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(width, 26.0), egui::Sense::hover());
                    if row % 2 == 1 {
                        ui.painter().rect_filled(rect, 0.0, pal.stripe());
                    }
                    ui.painter().text(
                        egui::pos2(rect.left() + 8.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        *title,
                        egui::FontId::proportional(13.0),
                        pal.text,
                    );
                    for (index, value) in values.iter().enumerate() {
                        let (text, color) = match value {
                            Some(value) => (format!("{value:.0}"), scale_color(*value)),
                            None => ("—".to_owned(), pal.dim),
                        };
                        ui.painter().text(
                            egui::pos2(
                                rect.left() + 170.0 + 50.0 * (index + 1) as f32 - 8.0,
                                rect.center().y,
                            ),
                            egui::Align2::RIGHT_CENTER,
                            text,
                            egui::FontId::proportional(13.0),
                            color,
                        );
                    }
                }
            });
        },
    );
    section(
        ui,
        "Character meters: two columns, then one when narrow",
        |ui| {
            labelled(ui, &pal, "292 wide", |ui| character_panel(ui, &pal, 292.0));
            labelled(ui, &pal, "180 wide", |ui| character_panel(ui, &pal, 180.0));
        },
    );
}

// Readout

fn time_block(painter: &egui::Painter, pal: &Pal, rect: egui::Rect, value: &str, label: &str) {
    painter.text(
        egui::pos2(rect.center().x, rect.top() + 13.5),
        egui::Align2::CENTER_CENTER,
        value,
        mono(if rect.width() < 105.0 { 14.0 } else { 17.0 }),
        pal.text,
    );
    painter.text(
        egui::pos2(rect.center().x, rect.top() + 33.0),
        egui::Align2::CENTER_CENTER,
        label,
        semibold(10.5),
        pal.secondary,
    );
}

/// Elapsed and Remaining with a rule between (ui.rs:29455).
fn time_group(
    ui: &mut egui::Ui,
    pal: &Pal,
    block_width: f32,
    gap: f32,
    elapsed: &str,
    remaining: &str,
) {
    let total = block_width * 2.0 + gap * 2.0 + 1.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(total, 42.0), egui::Sense::hover());
    let first = egui::Rect::from_min_size(rect.min, egui::vec2(block_width, rect.height()));
    let divider_x = first.right() + gap + 0.5;
    let second = egui::Rect::from_min_size(
        egui::pos2(divider_x + 0.5 + gap, rect.top()),
        egui::vec2(block_width, rect.height()),
    );
    let painter = ui.painter().with_clip_rect(rect);
    time_block(&painter, pal, first, elapsed, "ELAPSED");
    painter.line_segment(
        [
            egui::pos2(divider_x, rect.top() + 4.0),
            egui::pos2(divider_x, rect.bottom() - 4.0),
        ],
        Stroke::new(1.0, pal.line),
    );
    time_block(&painter, pal, second, remaining, "REMAINING");
    response.on_hover_text(format!("Elapsed {elapsed} · Remaining {remaining}"));
}

/// The boxed Zoom reading (ui.rs:29576).
fn zoom_value(ui: &mut egui::Ui, pal: &Pal, value: &str) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(64.0, 38.0), egui::Sense::hover());
    ui.painter().rect(
        rect,
        egui::CornerRadius::same(3),
        pal.surface,
        Stroke::new(1.0, pal.line),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        egui::pos2(rect.center().x, rect.top() + 10.0),
        egui::Align2::CENTER_CENTER,
        "ZOOM",
        semibold(9.5),
        pal.secondary,
    );
    ui.painter().text(
        egui::pos2(rect.center().x, rect.top() + 26.0),
        egui::Align2::CENTER_CENTER,
        value,
        mono(11.5),
        pal.text,
    );
    response.on_hover_text("Time visible in the detailed waveform");
}

fn show_readout(ui: &mut egui::Ui, _all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    // A clock that runs, so the tabular figures show they keep still.
    let time = ui.input(|input| input.time);
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(100));
    let elapsed = 95.0 + time % 60.0;
    let remaining = 341.0 - elapsed;
    let clock = |seconds: f64| format!("{}:{:04.1}", (seconds / 60.0) as u32, seconds % 60.0);
    section(ui, "Elapsed and Remaining, running", |ui| {
        time_group(
            ui,
            &pal,
            112.0,
            10.0,
            &clock(elapsed),
            &format!("-{}", clock(remaining)),
        );
    });
    section(ui, "Narrow blocks take the smaller figures", |ui| {
        time_group(
            ui,
            &pal,
            90.0,
            6.0,
            &clock(elapsed),
            &format!("-{}", clock(remaining)),
        );
    });
    section(ui, "Zoom", |ui| {
        zoom_value(ui, &pal, "16 s");
        zoom_value(ui, &pal, "4 bars");
        zoom_value(ui, &pal, "1:04");
    });
    section(ui, "Grouped counts", |ui| {
        for count in [7, 1_204, 48_312, 1_250_000] {
            ui.label(
                egui::RichText::new(grouped_count(count))
                    .font(semibold(14.0))
                    .color(pal.text),
            );
        }
    });
}

// Section caption

/// The sidebar section label (theme.rs:2336).
fn section_label(
    ui: &mut egui::Ui,
    pal: &Pal,
    label: &str,
    aside: Option<&str>,
    actions: impl FnOnce(&mut egui::Ui),
) {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), egui::Sense::hover());
    let baseline_y = rect.bottom() - 11.0;
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &label.to_uppercase(),
        0.0,
        egui::TextFormat {
            font_id: semibold(11.0),
            color: pal.dim,
            extra_letter_spacing: 0.8,
            ..Default::default()
        },
    );
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        egui::pos2(rect.left() + 8.0, baseline_y - galley.size().y / 2.0),
        galley,
        pal.dim,
    );
    let right = egui::Rect::from_min_max(
        egui::pos2(rect.center().x, rect.top()),
        egui::pos2(rect.right() - 4.0, rect.bottom() - 3.0),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(right)
            .layout(egui::Layout::right_to_left(egui::Align::Max)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            actions(ui);
            if let Some(aside) = aside {
                ui.label(egui::RichText::new(aside).size(12.0).color(pal.dim));
            }
        },
    );
}

fn small_icon_button(ui: &mut egui::Ui, pal: &Pal, icon: Icon, tip: &str) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 5, pal.hover);
    }
    icon_at(
        ui,
        icon,
        rect.center(),
        13.0,
        if response.hovered() {
            pal.text
        } else {
            pal.dim
        },
    );
    response.on_hover_text(tip);
}

fn show_caption(ui: &mut egui::Ui, _all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    section(ui, "In a sidebar", |ui| {
        egui::Frame::new()
            .fill(pal.panel)
            .stroke(Stroke::new(1.0, pal.line_soft))
            .corner_radius(8)
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_width(260.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                section_label(ui, &pal, "Library", None, |_| {});
                section_label(ui, &pal, "Playlists", Some("12"), |ui| {
                    small_icon_button(ui, &pal, Icon::Plus, "New playlist");
                    small_icon_button(ui, &pal, Icon::Folder, "New folder");
                });
                section_label(ui, &pal, "Devices", Some("2 connected"), |_| {});
            });
    });
    section(ui, "In a menu", |ui| {
        super::palette::menu_panel(ui, &pal, 240.0, |ui| {
            menu_section(ui, &pal, "Column presets");
            ui.add_space(4.0);
            menu_section(ui, &pal, "Columns");
            ui.add_space(4.0);
        });
    });
}

// Panel edges

/// How far the main area's shadow reaches onto a side panel, in points.
const PANEL_SHADOW_REACH: f32 = 3.5;

fn shadow_alpha(pal: &Pal, distance: f32) -> f32 {
    if !(0.0..=PANEL_SHADOW_REACH).contains(&distance) {
        return 0.0;
    }
    let edge = if pal.dark { 120.0 } else { 40.0 };
    edge / 255.0 * (1.0 - distance / PANEL_SHADOW_REACH).powi(3)
}

/// The main area's shadow onto a side panel from the shared edge at `x`,
/// going `inward` (theme.rs:851).
fn paint_side_shadow(
    painter: &egui::Painter,
    pal: &Pal,
    ppp: f32,
    x: f32,
    top: f32,
    bottom: f32,
    inward: f32,
) {
    let snap = |value: f32| (value * ppp).round() / ppp;
    let (x, top, bottom) = (snap(x), snap(top), snap(bottom));
    let mut mesh = egui::Mesh::default();
    const STEPS: u32 = 12;
    for step in 0..=STEPS {
        let distance = PANEL_SHADOW_REACH * step as f32 / STEPS as f32;
        let color = Color32::from_black_alpha((shadow_alpha(pal, distance) * 255.0).round() as u8);
        let at = x + inward * distance;
        mesh.colored_vertex(egui::pos2(at, top), color);
        mesh.colored_vertex(egui::pos2(at, bottom), color);
        if step > 0 {
            let i = 2 * step;
            mesh.add_triangle(i - 2, i - 1, i);
            mesh.add_triangle(i - 1, i, i + 1);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// One physical pixel of `line_soft` on the pixel grid (theme.rs:822).
fn paint_hairline(painter: &egui::Painter, pal: &Pal, ppp: f32, rect: egui::Rect) {
    let snap = |value: f32| (value * ppp).round() / ppp;
    painter.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(snap(rect.left()), snap(rect.top())),
            egui::pos2(snap(rect.left()) + 1.0 / ppp, snap(rect.bottom())),
        ),
        0.0,
        pal.line_soft.to_opaque(),
    );
}

fn show_panel_edges(ui: &mut egui::Ui, _all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    section(
        ui,
        "A window: sidebar, deck over the library, two right panels",
        |ui| {
            let width = ui.available_width().min(680.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 260.0), egui::Sense::hover());
            let ppp = ui.ctx().pixels_per_point();
            let painter = ui.painter_at(rect);
            let sidebar = rect.with_max_x(rect.left() + 150.0);
            let second = rect.with_min_x(rect.right() - 120.0);
            let first =
                egui::Rect::from_x_y_ranges(second.left() - 140.0..=second.left(), rect.y_range());
            let main = egui::Rect::from_x_y_ranges(sidebar.right()..=first.left(), rect.y_range());
            let deck = main.with_max_y(main.top() + 96.0);
            painter.rect_filled(rect, 6, pal.panel);
            painter.rect_filled(main, 0.0, pal.background);
            painter.rect_filled(deck, 0.0, pal.surface);
            // Placeholder content, so the panels read as panels.
            let bar = |rect: egui::Rect, row: f32, length: f32, color: Color32| {
                painter.rect_filled(
                    egui::Rect::from_min_size(
                        rect.min + egui::vec2(14.0, 18.0 + row * 22.0),
                        egui::vec2((rect.width() - 28.0) * length, 6.0),
                    ),
                    3,
                    color,
                );
            };
            for (row, length) in [0.7, 0.5, 0.6, 0.4].into_iter().enumerate() {
                bar(
                    sidebar,
                    row as f32,
                    length,
                    if row == 1 { pal.accent } else { pal.faint },
                );
                bar(first, row as f32, length * 0.9, pal.faint);
                bar(second, row as f32, length * 0.8, pal.faint);
            }
            let library = main.with_min_y(deck.bottom());
            for row in 0..6 {
                bar(library, row as f32, 0.9 - row as f32 * 0.08, pal.line);
            }
            bar(deck, 0.0, 0.4, pal.text);
            bar(deck, 1.5, 1.0, pal.well);
            // The edges, in one pass, after every panel.
            paint_side_shadow(
                &painter,
                &pal,
                ppp,
                sidebar.right(),
                rect.top(),
                rect.bottom(),
                -1.0,
            );
            paint_side_shadow(
                &painter,
                &pal,
                ppp,
                first.left(),
                rect.top(),
                rect.bottom(),
                1.0,
            );
            paint_hairline(&painter, &pal, ppp, second);
            let pixel = 1.0 / ppp;
            let y = (deck.bottom() * ppp).round() / ppp;
            painter.rect_filled(
                egui::Rect::from_x_y_ranges(main.x_range(), y..=y + pixel),
                0.0,
                pal.line_soft.to_opaque(),
            );
            for (panel, label) in [
                (sidebar, "Sidebar"),
                (deck, "Deck"),
                (library, "Library"),
                (first, "Panel"),
                (second, "Panel"),
            ] {
                painter.text(
                    panel.left_bottom() + egui::vec2(14.0, -10.0),
                    egui::Align2::LEFT_BOTTOM,
                    label,
                    egui::FontId::proportional(11.0),
                    pal.dim,
                );
            }
            painter.rect_stroke(
                rect,
                6,
                Stroke::new(1.0, pal.line),
                egui::StrokeKind::Inside,
            );
        },
    );
}

// Activity glyphs

/// The turning ring, `radius` across its centre line, repainted every
/// 50 ms (ui.rs:35206).
fn turning_ring(ui: &egui::Ui, pal: &Pal, center: egui::Pos2, radius: f32, width: f32) {
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(50));
    let painter = ui.painter();
    painter.circle_stroke(center, radius, Stroke::new(width, pal.line));
    let start = ui.input(|input| input.time) * std::f64::consts::TAU * 0.8;
    let points = (0..12)
        .map(|index| {
            let angle = start + 1.8 * f64::from(index) / 11.0;
            center + radius * egui::vec2(angle.cos() as f32, angle.sin() as f32)
        })
        .collect();
    painter.add(egui::Shape::line(points, Stroke::new(width, pal.accent)));
}

fn glyph_cell(
    ui: &mut egui::Ui,
    pal: &Pal,
    label: &str,
    paint: impl FnOnce(&mut egui::Ui, egui::Rect),
) {
    ui.vertical(|ui| {
        ui.set_width(96.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(96.0, 44.0), egui::Sense::hover());
        paint(
            ui,
            egui::Rect::from_center_size(rect.center(), egui::vec2(32.0, 32.0)),
        );
        ui.label(egui::RichText::new(label).size(11.5).color(pal.dim));
    });
}

/// A painted stand-in for a cover: a two-tone gradient square.
fn cover(ui: &egui::Ui, rect: egui::Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().circle_filled(
        rect.center() + egui::vec2(5.0, -4.0),
        rect.width() * 0.22,
        Color32::from_white_alpha(70),
    );
}

fn show_activity(ui: &mut egui::Ui, _all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    section(ui, "The marks", |ui| {
        glyph_cell(ui, &pal, "Analysing", |ui, rect| {
            turning_ring(ui, &pal, rect.center(), 5.5, 1.5)
        });
        glyph_cell(ui, &pal, "Waiting", |ui, rect| {
            ui.painter().circle_filled(rect.center(), 2.5, pal.faint);
        });
        glyph_cell(ui, &pal, "Tracks wait", |ui, rect| {
            ui.painter().circle_filled(rect.center(), 2.5, pal.faint);
            ui.painter()
                .circle_stroke(rect.center(), 5.5, Stroke::new(1.5, pal.line));
        });
        glyph_cell(ui, &pal, "Up to date", |ui, rect| {
            icon_at(ui, Icon::CircleCheck, rect.center(), 14.0, pal.dim)
        });
        glyph_cell(ui, &pal, "Large ring", |ui, rect| {
            turning_ring(ui, &pal, rect.center(), 11.0, 2.0)
        });
    });
    section(ui, "Over a cover", |ui| {
        glyph_cell(ui, &pal, "Analysing", |ui, rect| {
            cover(
                ui,
                rect,
                Color32::from_rgb(0x6a, 0x4f, 0xd8),
                Color32::from_rgb(0xf2, 0x8b, 0x36),
            );
            ui.painter()
                .rect_filled(rect, 3, Color32::from_black_alpha(150));
            turning_ring(ui, &pal, rect.center(), 5.5, 1.5);
        });
        glyph_cell(ui, &pal, "Failed", |ui, rect| {
            cover(
                ui,
                rect,
                Color32::from_rgb(0x30, 0xc8, 0xb0),
                Color32::from_rgb(0x1c, 0x6c, 0xe8),
            );
            let center = rect.right_bottom() - egui::vec2(5.0, 5.0);
            ui.painter().circle_filled(center, 7.5, pal.surface);
            icon_at(ui, Icon::CircleAlert, center, 13.0, pal.danger);
        });
    });
    section(ui, "Five-step progress", |ui| {
        for (fraction, label) in [
            (0.1_f32, "Starting"),
            (0.45, "Key"),
            (0.7, "Beatgrid"),
            (1.0, "Saving"),
        ] {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(130.0, 22.0), egui::Sense::hover());
            let lit = (fraction.clamp(0.0, 1.0) * 5.0).ceil() as usize;
            for index in 0..5 {
                let x = rect.left() + index as f32 * 11.0;
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(x, rect.center().y - 1.5),
                        egui::vec2(8.0, 3.0),
                    ),
                    egui::CornerRadius::same(2),
                    if index < lit { pal.accent } else { pal.line },
                );
            }
            ui.painter().text(
                egui::pos2(rect.left() + 59.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(13.0),
                pal.text,
            );
        }
    });
}

// Responsive toolbar plan

#[derive(Clone, Copy, PartialEq, Eq)]
enum GridOverflow {
    None,
    Tempo,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Zoom,
    QuantizeClick,
    Loop,
    Memory,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Downbeat,
    Tempo,
    Review,
}

#[derive(Clone, Copy)]
enum Item {
    Group(Group),
    Tool(Tool),
}

const LEAVING: [Group; 4] = [
    Group::Zoom,
    Group::QuantizeClick,
    Group::Loop,
    Group::Memory,
];
const TOOLS: [Tool; 3] = [Tool::Downbeat, Tool::Tempo, Tool::Review];
const PLAY: f32 = 42.0;
const PAD: f32 = 28.0;
const PAD_GAP: f32 = 4.0;
const PADS: f32 = 8.0 * PAD + 7.0 * PAD_GAP;
const MEMORY_GAP: f32 = 8.0;

/// The deck toolbar's layout for a width (ui.rs:31901).
#[derive(Clone, Copy)]
struct Plan {
    overflow: GridOverflow,
    click_label: bool,
    toggle_label: bool,
    compact: bool,
    left: usize,
}

impl Plan {
    const fn step(
        overflow: GridOverflow,
        click_label: bool,
        toggle_label: bool,
        compact: bool,
        left: usize,
    ) -> Self {
        Self {
            overflow,
            click_label,
            toggle_label,
            compact,
            left,
        }
    }

    const STEPS: [Self; 11] = [
        Self::step(GridOverflow::None, true, true, false, 0),
        Self::step(GridOverflow::None, true, true, true, 0),
        Self::step(GridOverflow::None, false, true, true, 0),
        Self::step(GridOverflow::Tempo, false, true, true, 0),
        Self::step(GridOverflow::Tempo, false, false, true, 0),
        Self::step(GridOverflow::All, false, true, true, 0),
        Self::step(GridOverflow::All, false, false, true, 0),
        Self::step(GridOverflow::All, false, false, true, 1),
        Self::step(GridOverflow::All, false, false, true, 2),
        Self::step(GridOverflow::All, false, false, true, 3),
        Self::step(GridOverflow::All, false, false, true, 4),
    ];

    fn for_width(width: f32) -> (usize, Self) {
        Self::STEPS
            .into_iter()
            .enumerate()
            .find(|(_, plan)| plan.first_row_width() <= width)
            .unwrap_or((Self::STEPS.len() - 1, Self::STEPS[Self::STEPS.len() - 1]))
    }

    fn inline(self, tool: Tool) -> bool {
        match self.overflow {
            GridOverflow::None => true,
            GridOverflow::Tempo => tool != Tool::Tempo,
            GridOverflow::All => false,
        }
    }

    fn has_toggle(self) -> bool {
        self.overflow != GridOverflow::None || self.left > 0
    }

    fn shows(self, group: Group) -> bool {
        !LEAVING[..self.left].contains(&group)
    }

    fn segment(self) -> f32 {
        if self.compact { 30.0 } else { 34.0 }
    }

    fn gap(self) -> f32 {
        if self.compact { 8.0 } else { 10.0 }
    }

    fn group_width(self, group: Group) -> f32 {
        match group {
            Group::Memory => PAD,
            Group::Loop => 2.0 * self.segment() + if self.compact { 52.0 } else { 64.0 },
            Group::QuantizeClick => {
                self.segment()
                    + if self.click_label {
                        72.0
                    } else {
                        self.segment()
                    }
            }
            Group::Zoom => 2.0 * self.segment(),
        }
    }

    fn tool_width(self, tool: Tool) -> f32 {
        match tool {
            Tool::Downbeat => 2.0 * self.segment() + 102.0,
            Tool::Tempo => 2.0 * self.segment() + 100.0,
            Tool::Review => self.segment(),
        }
    }

    fn toggle_width(self) -> f32 {
        if self.toggle_label {
            112.0
        } else {
            self.segment()
        }
    }

    fn item_width(self, item: Item) -> f32 {
        match item {
            Item::Group(group) => self.group_width(group),
            Item::Tool(tool) => self.tool_width(tool),
        }
    }

    fn run(self, widths: impl IntoIterator<Item = f32>) -> f32 {
        let (total, count) = widths
            .into_iter()
            .fold((0.0, 0_usize), |(total, count), width| {
                (total + width, count + 1)
            });
        total + self.gap() * count.saturating_sub(1) as f32
    }

    fn left_width(self) -> f32 {
        let mut width = PLAY + self.gap() + PADS;
        if self.shows(Group::Memory) {
            width += MEMORY_GAP + PAD;
        }
        for group in [Group::Loop, Group::QuantizeClick] {
            if self.shows(group) {
                width += self.gap() + self.group_width(group);
            }
        }
        width
    }

    fn right_items(self) -> impl Iterator<Item = Item> {
        let zoom = self.shows(Group::Zoom).then_some(Item::Group(Group::Zoom));
        zoom.into_iter().chain(
            TOOLS
                .into_iter()
                .filter(move |tool| self.inline(*tool))
                .map(Item::Tool),
        )
    }

    fn right_width(self) -> f32 {
        let toggle = self.has_toggle().then(|| self.toggle_width());
        self.run(
            self.right_items()
                .map(|item| self.item_width(item))
                .chain(toggle),
        )
    }

    fn first_row_width(self) -> f32 {
        self.left_width() + self.gap() + self.right_width()
    }

    fn behind(self) -> Vec<Item> {
        [
            Group::Memory,
            Group::Loop,
            Group::QuantizeClick,
            Group::Zoom,
        ]
        .into_iter()
        .filter(|group| !self.shows(*group))
        .map(Item::Group)
        .chain(
            TOOLS
                .into_iter()
                .filter(|tool| !self.inline(*tool))
                .map(Item::Tool),
        )
        .collect()
    }

    fn rows_behind(self, width: f32) -> Vec<Vec<Item>> {
        let mut rows: Vec<Vec<Item>> = Vec::new();
        let mut used = 0.0;
        for item in self.behind() {
            let item_width = self.item_width(item);
            match rows.last_mut() {
                Some(row) if used + self.gap() + item_width <= width => {
                    row.push(item);
                    used += self.gap() + item_width;
                }
                _ => {
                    rows.push(vec![item]);
                    used = item_width;
                }
            }
        }
        rows
    }
}

/// A group of segments in one shared outline, dividers between them, the
/// outer corners rounded (theme.rs:1672).
fn deck_group(painter: &egui::Painter, pal: &Pal, rect: egui::Rect, segments: &[(f32, &str)]) {
    painter.rect_filled(rect, 6, pal.surface);
    let mut x = rect.left();
    for (index, (width, label)) in segments.iter().enumerate() {
        let segment = egui::Rect::from_x_y_ranges(x..=x + width, rect.y_range());
        painter.text(
            segment.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            medium(12.0),
            pal.secondary,
        );
        x += width;
        if index + 1 < segments.len() {
            painter.line_segment(
                [
                    egui::pos2(x, rect.top() + 1.0),
                    egui::pos2(x, rect.bottom() - 1.0),
                ],
                Stroke::new(1.0, pal.line_soft),
            );
        }
    }
    painter.rect_stroke(
        rect,
        6,
        Stroke::new(1.0, pal.line),
        egui::StrokeKind::Inside,
    );
}

fn paint_item(
    painter: &egui::Painter,
    pal: &Pal,
    plan: Plan,
    item: Item,
    left: f32,
    y: f32,
) -> f32 {
    let s = plan.segment();
    let width = plan.item_width(item);
    let rect = egui::Rect::from_min_size(egui::pos2(left, y - 16.0), egui::vec2(width, 32.0));
    match item {
        Item::Group(Group::Memory) => {
            painter.rect(
                rect.shrink2(egui::vec2(0.0, 2.0)),
                4,
                pal.surface,
                Stroke::new(1.0, pal.line),
                egui::StrokeKind::Inside,
            );
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "M",
                semibold(12.0),
                pal.dim,
            );
        }
        Item::Group(Group::Loop) => deck_group(
            painter,
            pal,
            rect,
            &[(s, "‹"), (width - 2.0 * s, "Loop 4"), (s, "›")],
        ),
        Item::Group(Group::QuantizeClick) => deck_group(
            painter,
            pal,
            rect,
            &[
                (s, "Q"),
                (width - s, if plan.click_label { "Click" } else { "♪" }),
            ],
        ),
        Item::Group(Group::Zoom) => deck_group(painter, pal, rect, &[(s, "−"), (s, "+")]),
        Item::Tool(Tool::Downbeat) => deck_group(
            painter,
            pal,
            rect,
            &[(s, "‹"), (102.0, "Downbeat"), (s, "›")],
        ),
        Item::Tool(Tool::Tempo) => deck_group(
            painter,
            pal,
            rect,
            &[(s, "½"), (100.0, "124.00 BPM"), (s, "2×")],
        ),
        Item::Tool(Tool::Review) => deck_group(painter, pal, rect, &[(s, "✓")]),
    }
    width
}

fn show_responsive(ui: &mut egui::Ui, all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    let state = state(all);
    section(ui, "Drag the toolbar's width; click the toggle", |ui| {
        ui.vertical(|ui| {
            let most = ui.available_width().max(300.0);
            ui.add(
                egui::Slider::new(&mut state.toolbar_width, 300.0..=most.max(1000.0)).text("width"),
            );
            let width = state.toolbar_width.min(ui.available_width());
            let (step, plan) = Plan::for_width(width);
            ui.label(
                egui::RichText::new(format!(
                    "Plan {} of 11 · first row {:.0} of {:.0} points",
                    step + 1,
                    plan.first_row_width(),
                    width
                ))
                .size(11.5)
                .color(pal.dim),
            );
            ui.add_space(6.0);
            let rows = if state.toolbar_open {
                plan.rows_behind(width)
            } else {
                Vec::new()
            };
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(width, 48.0 * (1 + rows.len()) as f32),
                egui::Sense::hover(),
            );
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 6, pal.panel);
            let y = rect.top() + 24.0;
            // Play, the eight pads, Memory, the loop, Q and Click.
            painter.circle(
                egui::pos2(rect.left() + PLAY / 2.0, y),
                PLAY / 2.0 - 1.0,
                pal.accent,
                Stroke::NONE,
            );
            painter.text(
                egui::pos2(rect.left() + PLAY / 2.0 + 1.0, y),
                egui::Align2::CENTER_CENTER,
                "▶",
                semibold(15.0),
                pal.on_accent,
            );
            let mut x = rect.left() + PLAY + plan.gap();
            for pad in 0..8_u8 {
                let pad_rect =
                    egui::Rect::from_min_size(egui::pos2(x, y - PAD / 2.0), egui::vec2(PAD, PAD));
                let set = pad % 3 != 2;
                painter.rect(
                    pad_rect,
                    4,
                    if set {
                        super::track::cue_color(&super::track::CUES[usize::from(pad % 5)])
                    } else {
                        pal.surface
                    },
                    Stroke::new(1.0, if set { Color32::TRANSPARENT } else { pal.line }),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    pad_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    super::track::slot_letter(pad),
                    semibold(11.0),
                    if set {
                        super::track::CUE_INK
                    } else {
                        pal.faint
                    },
                );
                x += PAD + PAD_GAP;
            }
            x -= PAD_GAP;
            if plan.shows(Group::Memory) {
                x += MEMORY_GAP;
                x += paint_item(&painter, &pal, plan, Item::Group(Group::Memory), x, y);
            }
            for group in [Group::Loop, Group::QuantizeClick] {
                if plan.shows(group) {
                    x += plan.gap();
                    x += paint_item(&painter, &pal, plan, Item::Group(group), x, y);
                }
            }
            // Zoom, the grid tools that fit, the toggle, from the right.
            let mut x = rect.right() - plan.right_width();
            for item in plan.right_items() {
                x += paint_item(&painter, &pal, plan, item, x, y) + plan.gap();
            }
            if plan.has_toggle() {
                let toggle = egui::Rect::from_min_size(
                    egui::pos2(x, y - 16.0),
                    egui::vec2(plan.toggle_width(), 32.0),
                );
                let response = ui.interact(
                    toggle,
                    ui.scope_id().with("solco-toolbar-toggle"),
                    egui::Sense::click(),
                );
                painter.rect(
                    toggle,
                    6,
                    if state.toolbar_open {
                        pal.active
                    } else if response.hovered() {
                        pal.hover
                    } else {
                        pal.surface
                    },
                    Stroke::new(1.0, pal.line),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    toggle.center(),
                    egui::Align2::CENTER_CENTER,
                    if plan.toggle_label {
                        "Grid & more ▾"
                    } else {
                        "⋯"
                    },
                    medium(12.0),
                    pal.text,
                );
                if response.clicked() {
                    state.toolbar_open = !state.toolbar_open;
                }
            }
            // What waits behind the toggle, each row right-aligned under it.
            for (index, row) in rows.iter().enumerate() {
                let y = rect.top() + 48.0 * (index + 1) as f32 + 24.0;
                let mut x = rect.right() - plan.run(row.iter().map(|item| plan.item_width(*item)));
                for item in row {
                    x += paint_item(&painter, &pal, plan, *item, x, y) + plan.gap();
                }
            }
        });
    });
}

// Layout guards

/// Lay out `add` in the width left, clipping what overflows instead of
/// widening the parent (ui.rs:34931).
fn without_widening(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let rect = egui::Rect::from_min_size(ui.cursor().min, ui.available_size());
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(*ui.layout()));
    child.shrink_clip_rect(rect);
    add(&mut child);
    let height = child.min_rect().bottom() - rect.top();
    if height > 0.0 {
        ui.advance_cursor_after_rect(egui::Rect::from_min_size(
            rect.min,
            egui::vec2(rect.width(), height),
        ));
    }
}

/// A block under a fixed id, so its widgets keep their state when it moves
/// between columns (ui/export_page.rs:2771).
fn steady<R>(ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.scope_builder(egui::UiBuilder::new().scope_id(egui::Id::unique(name)), add)
        .inner
}

/// A row centred in the column: its width is measured as drawn and kept
/// for the next frame, and a frame whose row changed width is drawn again
/// before it shows (ui/first_run.rs:397).
fn centered_row(ui: &mut egui::Ui, salt: &str, contents: impl FnOnce(&mut egui::Ui)) {
    let id = ui.scope_id().with(("centered_row", salt));
    let known: Option<f32> = ui.data(|data| data.get_temp(id));
    let available = ui.available_width();
    ui.horizontal(|ui| {
        ui.add_space(((available - known.unwrap_or(0.0)) / 2.0).max(0.0));
        let width = ui.horizontal(contents).response.rect.width();
        if known.is_none_or(|known| (known - width).abs() > 0.5) {
            ui.data_mut(|data| data.insert_temp(id, width));
            ui.ctx().request_discard("centring a row");
        }
    });
}

fn guard_box(ui: &mut egui::Ui, pal: &Pal, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.label(egui::RichText::new(title).size(11.5).color(pal.dim));
        egui::Frame::new()
            .stroke(Stroke::new(1.0, pal.line))
            .corner_radius(6)
            .inner_margin(8)
            .show(ui, |ui| {
                ui.set_max_width(200.0);
                add(ui);
            });
    });
}

const LONG: &str = "Peak time at the Lantern Room, extended edit";

fn show_layout_guards(ui: &mut egui::Ui, all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    let state = state(all);
    section(
        ui,
        "Without widening: overflow is clipped, the box keeps its width",
        |ui| {
            guard_box(ui, &pal, "Plain egui: the box widens", |ui| {
                ui.add(egui::Label::new(egui::RichText::new(LONG).color(pal.text)).extend());
                ui.separator();
                ui.label(egui::RichText::new("Later rows move").color(pal.secondary));
            });
            guard_box(ui, &pal, "without_widening", |ui| {
                without_widening(ui, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(LONG).color(pal.text)).extend());
                });
                ui.separator();
                ui.label(egui::RichText::new("Later rows stay").color(pal.secondary));
            });
        },
    );
    section(ui, "Steady: open the block, then move it", |ui| {
        ui.vertical(|ui| {
            ui.checkbox(&mut state.moved, "In the right column");
            ui.columns(2, |columns| {
                let side = usize::from(state.moved);
                columns[side].push_id("column", |ui| {
                    steady(ui, "solco-steady-options", |ui| {
                        egui::CollapsingHeader::new("Options (steady)").show(ui, |ui| {
                            ui.label("Stays open when it moves.");
                        });
                    });
                    egui::CollapsingHeader::new("Options (plain)").show(ui, |ui| {
                        ui.label("Forgets it was open.");
                    });
                });
            });
        });
    });
    section(
        ui,
        "Centred row: never a frame off-centre when it changes width",
        |ui| {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width().min(520.0));
                centered_row(ui, "solco-centred", |ui| {
                    ui.add(Button::new("Skip"));
                    if state.extra_button {
                        ui.add(Button::new("Import from another app"));
                    }
                    if ui
                        .add(Button::primary(if state.extra_button {
                            "Fewer"
                        } else {
                            "More"
                        }))
                        .clicked()
                    {
                        state.extra_button = !state.extra_button;
                    }
                });
            });
        },
    );
}

// Font roles

fn show_font_roles(ui: &mut egui::Ui, _all: &mut super::super::super::State) {
    let pal = Pal::of(ui);
    section(ui, "Roles", |ui| {
        ui.vertical(|ui| {
            for (role, font) in [
                ("display · titles", semibold(24.0)),
                ("semibold · headings", semibold(15.0)),
                ("medium · labels and chips", medium(13.0)),
                ("regular · body", egui::FontId::proportional(13.0)),
                ("code · paths and the search language", mono(12.0)),
            ] {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [230.0, 20.0],
                        egui::Label::new(egui::RichText::new(role).size(11.5).color(pal.dim)),
                    );
                    ui.label(
                        egui::RichText::new("Glad To Know You")
                            .font(font)
                            .color(pal.text),
                    );
                });
            }
        });
    });
    section(
        ui,
        "Tabular figures: values that change keep their width",
        |ui| {
            ui.vertical(|ui| {
                for value in ["1:11.1", "8:88.8", "4:20.5"] {
                    ui.label(egui::RichText::new(value).font(mono(17.0)).color(pal.text));
                }
            });
        },
    );
}
