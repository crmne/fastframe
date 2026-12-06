use eframe::egui;
use fastframe_ui::{
    Button, ButtonGroup, Label, Size, Slider, TextRole, ViewThatFits, button_styles, tokens,
};

use super::empty::glyph;
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "View that fits",
    slug: "view-that-fits",
    description: "Several layouts of one thing, of which it draws the first that fits the width: labels that give way to icons, a toolbar that moves tools behind a menu, tiles that shrink. Each layout is measured once and remembered.",
    show,
};

pub(crate) struct State {
    actions_width: f32,
    toolbar_width: f32,
    toolbar_open: bool,
    tiles_width: f32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            actions_width: 420.0,
            toolbar_width: 640.0,
            toolbar_open: true,
            tiles_width: 400.0,
        }
    }
}

/// Lays `add` out `width` points wide, inside a hairline that shows the
/// width.
fn bounded<R>(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let theme = tokens(ui.ctx());
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, theme.border))
        .corner_radius(theme.shape.radius)
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.set_width(width);
            add(ui)
        })
        .inner
}

fn width_slider(ui: &mut egui::Ui, width: &mut f32, range: std::ops::RangeInclusive<f32>) {
    let muted = tokens(ui.ctx()).muted_foreground;
    ui.horizontal(|ui| {
        ui.set_width(320.0);
        ui.add(Slider::new(width, range).step(10.0));
        let caption = TextRole::Caption.font_id(ui.ctx());
        ui.label(
            egui::RichText::new(format!("{width:.0} points"))
                .font(caption)
                .color(muted),
        );
    });
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.view_that_fits;
    section(ui, "Labels that give way", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            width_slider(ui, &mut state.actions_width, 80.0..=520.0);
            bounded(ui, state.actions_width, |ui| {
                // docs:begin actions
                ViewThatFits::new(3).show(ui, |ui, layout| {
                    ui.horizontal(|ui| match layout {
                        0 => {
                            ui.add(Button::primary("Save changes").icon(glyph(ui.ctx(), "check")));
                            ui.add(Button::new("New document").icon(glyph(ui.ctx(), "plus")));
                        }
                        1 => {
                            ui.add(Button::primary("Save").icon(glyph(ui.ctx(), "check")));
                            ui.add(Button::new("New").icon(glyph(ui.ctx(), "plus")));
                        }
                        _ => {
                            ui.add(
                                Button::icon_only(glyph(ui.ctx(), "check"))
                                    .role(fastframe_ui::ButtonRole::Primary),
                            );
                            ui.add(Button::icon_only(glyph(ui.ctx(), "plus")));
                        }
                    });
                });
                // docs:end
            });
        });
    });

    section(ui, "A toolbar that moves tools behind a menu", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            width_slider(ui, &mut state.toolbar_width, 300.0..=1000.0);
            let muted = tokens(ui.ctx()).muted_foreground;
            let width = state.toolbar_width.min(ui.available_width() - 16.0);
            let open = &mut state.toolbar_open;
            let step = bounded(ui, width, |ui| {
                let step = ViewThatFits::new(Plan::STEPS.len())
                    .show(ui, |ui, step| {
                        first_row(ui, Plan::STEPS[step], open);
                        step
                    })
                    .inner;
                if *open {
                    behind(ui, Plan::STEPS[step]);
                }
                step
            });
            ui.add(
                Label::new(format!(
                    "Plan {} of {}, the first whose top row fits.",
                    step + 1,
                    Plan::STEPS.len()
                ))
                .font(TextRole::Caption)
                .color(muted),
            );
        });
    });

    section(ui, "Tiles that shrink", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            width_slider(ui, &mut state.tiles_width, 200.0..=520.0);
            let muted = tokens(ui.ctx()).muted_foreground;
            let tier = bounded(ui, state.tiles_width, |ui| {
                ViewThatFits::new(TIERS.len())
                    .show(ui, |ui, index| {
                        tiles(ui, &TIERS[index]);
                        TIERS[index].name
                    })
                    .inner
            });
            ui.add(
                Label::new(format!("Drawn at size {tier}."))
                    .font(TextRole::Caption)
                    .color(muted),
            );
        });
    });
}

// A toolbar that moves tools behind a menu: Solco's deck toolbar, which
// picks the first of eleven plans whose top row fits. Solco adds up each
// plan's width by hand; here each plan is drawn and measured.

/// Which grid tools wait behind the menu.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Overflow {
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

/// The groups that leave the top row, in the order they leave.
const LEAVING: [Group; 4] = [
    Group::Zoom,
    Group::QuantizeClick,
    Group::Loop,
    Group::Memory,
];
const TOOLS: [Tool; 3] = [Tool::Downbeat, Tool::Tempo, Tool::Review];

/// One layout of the toolbar.
#[derive(Clone, Copy)]
struct Plan {
    overflow: Overflow,
    click_label: bool,
    toggle_label: bool,
    compact: bool,
    left: usize,
}

impl Plan {
    const fn step(
        overflow: Overflow,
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

    /// Widest first: the controls get smaller, labels give way to icons,
    /// then tools and groups move behind the menu.
    const STEPS: [Self; 11] = [
        Self::step(Overflow::None, true, true, false, 0),
        Self::step(Overflow::None, true, true, true, 0),
        Self::step(Overflow::None, false, true, true, 0),
        Self::step(Overflow::Tempo, false, true, true, 0),
        Self::step(Overflow::Tempo, false, false, true, 0),
        Self::step(Overflow::All, false, true, true, 0),
        Self::step(Overflow::All, false, false, true, 0),
        Self::step(Overflow::All, false, false, true, 1),
        Self::step(Overflow::All, false, false, true, 2),
        Self::step(Overflow::All, false, false, true, 3),
        Self::step(Overflow::All, false, false, true, 4),
    ];

    fn inline(self, tool: Tool) -> bool {
        match self.overflow {
            Overflow::None => true,
            Overflow::Tempo => tool != Tool::Tempo,
            Overflow::All => false,
        }
    }

    fn has_toggle(self) -> bool {
        self.overflow != Overflow::None || self.left > 0
    }

    fn shows(self, group: Group) -> bool {
        !LEAVING[..self.left].contains(&group)
    }

    fn size(self) -> Size {
        if self.compact {
            Size::Small
        } else {
            Size::Medium
        }
    }

    fn gap(self) -> f32 {
        if self.compact { 8.0 } else { 10.0 }
    }
}

/// Draws one item of the toolbar.
fn item(ui: &mut egui::Ui, plan: Plan, item: Item) {
    let size = plan.size();
    let group = |ui: &mut egui::Ui, buttons: Vec<Button<'static>>| {
        ui.add(
            ButtonGroup::new()
                .style(&button_styles::Outline)
                .size(size)
                .buttons(buttons),
        );
    };
    match item {
        Item::Group(Group::Memory) => {
            ui.add(Button::new("M").style(&button_styles::Outline).size(size));
        }
        Item::Group(Group::Loop) => group(
            ui,
            vec![Button::new("‹"), Button::new("Loop 4"), Button::new("›")],
        ),
        Item::Group(Group::QuantizeClick) => group(
            ui,
            vec![
                Button::new("Q"),
                if plan.click_label {
                    Button::new("♪ Click")
                } else {
                    Button::new("♪")
                },
            ],
        ),
        Item::Group(Group::Zoom) => group(ui, vec![Button::new("−"), Button::new("+")]),
        Item::Tool(Tool::Downbeat) => group(
            ui,
            vec![Button::new("‹"), Button::new("Downbeat"), Button::new("›")],
        ),
        Item::Tool(Tool::Tempo) => group(
            ui,
            vec![
                Button::new("½"),
                Button::new("124.00 BPM"),
                Button::new("2×"),
            ],
        ),
        Item::Tool(Tool::Review) => {
            ui.add(Button::new("✓").style(&button_styles::Outline).size(size));
        }
    }
}

/// The items at the right of the top row, left to right.
fn right_items(plan: Plan) -> impl Iterator<Item = Item> {
    let zoom = plan.shows(Group::Zoom).then_some(Item::Group(Group::Zoom));
    zoom.into_iter().chain(
        TOOLS
            .into_iter()
            .filter(move |tool| plan.inline(*tool))
            .map(Item::Tool),
    )
}

/// The top row: play and the pads at the left with the groups that still
/// fit, the zoom, the tools and the menu toggle at the right. Measured,
/// the two sides sit a gap apart; drawn, the right side keeps to the right
/// edge.
fn first_row(ui: &mut egui::Ui, plan: Plan, open: &mut bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = plan.gap();
        let size = plan.size();
        ui.add(
            Button::new("▶")
                .role(fastframe_ui::ButtonRole::Primary)
                .size(size),
        );
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for pad in ["A", "B", "C", "D", "E", "F", "G", "H"] {
                ui.add(Button::new(pad).style(&button_styles::Outline).size(size));
            }
        });
        for group in [Group::Memory, Group::Loop, Group::QuantizeClick] {
            if plan.shows(group) {
                item(ui, plan, Item::Group(group));
            }
        }
        let mut toggle = |ui: &mut egui::Ui| {
            if !plan.has_toggle() {
                return;
            }
            let button = if plan.toggle_label {
                Button::new("Grid & more ▾")
            } else {
                Button::new("⋯")
            };
            let button = button
                .style(&button_styles::Outline)
                .size(size)
                .selected(*open);
            if ui.add(button).clicked() {
                *open = !*open;
            }
        };
        if ui.is_sizing_pass() {
            for right in right_items(plan) {
                item(ui, plan, right);
            }
            toggle(ui);
        } else {
            // Keeps the right side to the right edge: a spacer as wide as
            // what is left after the right side's width, remembered from
            // the last frame (and the frame drawn again when it changed).
            let id = ui.scope_id().with("right-side");
            let known: f32 = ui.data(|data| data.get_temp(id)).unwrap_or(0.0);
            ui.add_space((ui.available_width() - known).max(0.0));
            let width = ui
                .allocate_ui_with_layout(
                    egui::vec2(
                        known,
                        fastframe_ui::tokens(ui.ctx()).shape.controls.heights[size],
                    ),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        for right in right_items(plan) {
                            item(ui, plan, right);
                        }
                        toggle(ui);
                    },
                )
                .response
                .rect
                .width();
            if (width - known).abs() > 0.5 {
                ui.data_mut(|data| data.insert_temp(id, width));
                ui.ctx()
                    .request_discard("the toolbar's right side changed width");
            }
        }
    });
}

/// What waits behind the menu, in rows under the toolbar.
fn behind(ui: &mut egui::Ui, plan: Plan) {
    let items: Vec<Item> = [
        Group::Memory,
        Group::Loop,
        Group::QuantizeClick,
        Group::Zoom,
    ]
    .into_iter()
    .filter(|group| !plan.shows(*group))
    .map(Item::Group)
    .chain(
        TOOLS
            .into_iter()
            .filter(|tool| !plan.inline(*tool))
            .map(Item::Tool),
    )
    .collect();
    if items.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(plan.gap(), 8.0);
        for behind in items {
            item(ui, plan, behind);
        }
    });
}

// Tiles that shrink: TonePush's size tiers, which pick small, medium or
// large tiles by the window's width. Here the tiles take the largest size
// whose row fits where they are.

struct Tier {
    name: &'static str,
    tile: egui::Vec2,
    knob: f32,
    short: bool,
}

const TIERS: [Tier; 3] = [
    Tier {
        name: "L",
        tile: egui::vec2(116.0, 128.0),
        knob: 44.0,
        short: false,
    },
    Tier {
        name: "M",
        tile: egui::vec2(96.0, 108.0),
        knob: 36.0,
        short: false,
    },
    Tier {
        name: "S",
        tile: egui::vec2(80.0, 92.0),
        knob: 28.0,
        short: true,
    },
];

fn tiles(ui: &mut egui::Ui, tier: &Tier) {
    let theme = tokens(ui.ctx());
    ui.horizontal(|ui| {
        for (index, (long, short)) in [
            ("Analog Chorus", "Chorus"),
            ("Plate Reverb", "Plate"),
            ("Tube Screamer", "Screamer"),
        ]
        .into_iter()
        .enumerate()
        {
            let tint = theme.chart.series[index % theme.chart.series.len()];
            let (rect, _) = ui.allocate_exact_size(tier.tile, egui::Sense::hover());
            let painter = ui.painter();
            painter.rect(
                rect,
                theme.shape.radius_lg,
                theme.muted,
                egui::Stroke::new(1.0, theme.border),
                egui::StrokeKind::Inside,
            );
            let name = if tier.short { short } else { long };
            let galley = painter.layout(
                name.to_owned(),
                TextRole::Caption.font_id(ui.ctx()),
                theme.foreground,
                rect.width() - 16.0,
            );
            painter.galley(rect.min + egui::vec2(8.0, 8.0), galley, theme.foreground);
            let centre = egui::pos2(rect.center().x, rect.bottom() - tier.knob / 2.0 - 10.0);
            painter.circle(
                centre,
                tier.knob / 2.0,
                theme.background,
                egui::Stroke::new(2.5, tint),
            );
        }
    });
}
