//! Drag ghosts and drop zones, from TonePush.

use eframe::egui::{
    self, Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use fastframe_ui::Icon;

use super::kit::{self, Tokens, alpha, mix};
use super::paint;
use crate::stories::{Story, section};

pub(crate) const DRAG_GHOST: Story = Story {
    name: "Drag ghost",
    slug: "tonepush-drag-ghost",
    description: "A card beside the pointer on the tooltip layer saying what is dragged and what a drop there would do, or why not; and a plain tile centred on the pointer for aiming. From TonePush, dnd.rs:839 and theme/legacy.rs:75.",
    show: show_ghost,
};

pub(crate) const DROP_ZONE: Story = Story {
    name: "Drop zone",
    slug: "tonepush-drop-zone",
    description: "A faint dashed edge with a sentence saying what dropping there does, brighter with a wash while the pointer is over it, and a dashed note saying where dropped files go. From TonePush, dnd.rs:741 and pro/libraries.rs:1370.",
    show: show_drop,
};

/// What the drag examples hold between frames.
#[derive(Default)]
pub(crate) struct State {
    dropped: Option<usize>,
    tile_at: Option<usize>,
}

/// A dragged thing's first line and what a drop would do.
struct Ghost<'a> {
    family: &'a str,
    model: &'a str,
    plays: bool,
    name: &'a str,
    /// Category index and whether the block is on.
    chain: &'a [(usize, bool)],
    /// Icon, words, and whether the drop is refused.
    outcome: Option<(Icon, &'a str, bool)>,
    count: usize,
}

const CHAIN_A: [(usize, bool); 5] = [(0, true), (1, true), (3, false), (4, true), (5, true)];
const CHAIN_B: [(usize, bool); 3] = [(2, true), (4, true), (5, false)];

/// TonePush's two-part marker chip, "HX | Stomp", solid or dashed when the
/// pedal cannot play it (theme/widgets.rs:1084).
fn marker(ui: &mut Ui, family: &str, model: &str, solid: bool) -> Response {
    let t = Tokens::of(ui);
    let (family_ink, model_ink) = if solid {
        (t.text_soft, t.muted)
    } else {
        (t.faint, t.faint)
    };
    let family = ui
        .painter()
        .layout_job(kit::spaced(family, kit::bold(10.5), family_ink, 0.05));
    let model = kit::galley(ui, model, kit::medium(10.5), model_ink);
    let split_at = family.size().x + 10.0;
    let size = Vec2::new(split_at + 1.0 + model.size().x + 11.0, 18.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    let split = rect.left() + split_at;
    if solid {
        painter.rect_filled(
            Rect::from_min_max(rect.min, Pos2::new(split, rect.bottom())),
            CornerRadius {
                nw: 5,
                sw: 5,
                ne: 0,
                se: 0,
            },
            t.raised,
        );
        painter.rect_stroke(
            rect,
            CornerRadius::same(5),
            Stroke::new(1.0, t.line_strong),
            StrokeKind::Inside,
        );
        painter.vline(
            split + 0.5,
            (rect.top() + 1.0)..=(rect.bottom() - 1.0),
            Stroke::new(1.0, t.line),
        );
    } else {
        paint::dashed_rect(
            painter,
            rect.shrink(0.5),
            4.5,
            Stroke::new(1.0, t.line_strong),
            3.0,
            2.0,
        );
    }
    let y = rect.center().y;
    kit::paint_line(ui, family, rect.left() + 5.0, y);
    kit::paint_line(ui, model, split + 6.0, y);
    response
}

/// A preset's chain as a strip of category colours, dashed where a block
/// is off (shell.rs:1252).
fn mini_chain(ui: &mut Ui, chain: &[(usize, bool)]) {
    const SQUARE: f32 = 14.0;
    const WIRE: f32 = 7.0;
    let t = Tokens::of(ui);
    let width = chain.len() as f32 * SQUARE + chain.len().saturating_sub(1) as f32 * WIRE;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, SQUARE), Sense::hover());
    let painter = ui.painter();
    let mid = rect.center().y;
    let mut x = rect.left();
    for (index, (category, on)) in chain.iter().enumerate() {
        if index > 0 {
            painter.hline((x - WIRE)..=x, mid, Stroke::new(2.0, t.wire));
        }
        let colour = t.categories[*category];
        let r = Rect::from_min_size(Pos2::new(x, mid - SQUARE / 2.0), Vec2::splat(SQUARE));
        if *on {
            painter.rect(
                r,
                CornerRadius::same(4),
                mix(t.panel, colour, 0.3),
                Stroke::new(1.5, colour),
                StrokeKind::Inside,
            );
        } else {
            paint::dashed_rect(
                painter,
                r.shrink(0.75),
                3.25,
                Stroke::new(1.5, t.faint),
                2.5,
                2.0,
            );
        }
        x += SQUARE + WIRE;
    }
}

/// The ghost's card: its marker, name and chain, then the drop's outcome
/// under a hairline, and a count badge when several are dragged.
fn ghost_card(ui: &mut Ui, ghost: &Ghost<'_>) {
    let t = Tokens::of(ui);
    let frame = egui::Frame::new()
        .fill(t.panel)
        .stroke(Stroke::new(1.0, t.line_strong))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(12, 10))
        .shadow(egui::epaint::Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(if t.dark { 90 } else { 40 }),
        });
    let shown = frame.show(ui, |ui| {
        ui.set_min_width(230.0);
        ui.set_max_width(420.0);
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        ui.horizontal(|ui| {
            marker(ui, ghost.family, ghost.model, ghost.plays);
            kit::label(ui, ghost.name, kit::semibold(13.0), t.text);
            if !ghost.chain.is_empty() {
                mini_chain(ui, ghost.chain);
            }
        });
        if let Some((icon, words, refused)) = ghost.outcome {
            let (spot, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter()
                .hline(spot.x_range(), spot.center().y, Stroke::new(1.0, t.line));
            ui.horizontal(|ui| {
                let ink = if refused { t.muted } else { t.accent };
                let (place, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                kit::paint_icon(ui, icon, place.center(), 13.0, ink);
                let font = if refused {
                    kit::regular(12.5)
                } else {
                    kit::semibold(12.5)
                };
                kit::label(ui, words, font, ink);
            });
        }
    });
    if ghost.count > 1 {
        let rect = shown.response.rect;
        let badge = Pos2::new(rect.right() - 2.0, rect.top() + 2.0);
        ui.painter().circle_filled(badge, 10.0, t.accent);
        let galley = kit::galley(
            ui,
            &ghost.count.to_string(),
            kit::semibold(11.0),
            t.accent_ink,
        );
        let width = galley.size().x;
        kit::paint_line(ui, galley, badge.x - width / 2.0, badge.y);
    }
}

/// The plain tile riding under the pointer, centred on it for aiming
/// (theme/legacy.rs:75).
fn paint_tile_ghost(painter: &egui::Painter, t: &Tokens, at: Pos2, name: &str, colour: Color32) {
    let rect = Rect::from_center_size(at, Vec2::new(96.0 * 0.8, 108.0 * 0.55));
    painter.rect_filled(rect, CornerRadius::same(5), t.raised);
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(2.0, colour),
        StrokeKind::Middle,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        name,
        egui::FontId::proportional(11.0),
        t.text,
    );
}

/// Drop targets in the "Try it" section: slot, name, and what dropping
/// there does or why not.
const TARGETS: [(&str, &str, Icon, &str, bool); 3] = [
    (
        "02A",
        "Clean Room",
        Icon::Download,
        "Replace Clean Room in 02A",
        false,
    ),
    ("02B", "Empty", Icon::Download, "Put it in 02B", false),
    (
        "03A",
        "Factory Lead",
        Icon::Lock,
        "03A is a factory slot and stays as it is",
        true,
    ),
];

/// A ghost drawn in place rather than at the pointer: up to 420 points
/// wide, as the floating card is.
fn still_ghost(ui: &mut Ui, ghost: &Ghost<'_>) {
    ui.allocate_ui_with_layout(
        Vec2::new(420.0, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| ghost_card(ui, ghost),
    );
}

fn show_ghost(ui: &mut Ui, state: &mut crate::stories::State) {
    let state = &mut state.specimens.tonepush.drag;
    let t = Tokens::of(ui);

    section(ui, "Says what a drop does", |ui| {
        ui.horizontal_top(|ui| {
            still_ghost(
                ui,
                &Ghost {
                    family: "HX",
                    model: "Stomp",
                    plays: true,
                    name: "Glass Lead",
                    chain: &CHAIN_A,
                    outcome: Some((Icon::Download, "Replace Clean Room in 02A", false)),
                    count: 1,
                },
            );
            still_ghost(
                ui,
                &Ghost {
                    family: "PRO",
                    model: "Floor",
                    plays: false,
                    name: "Late Night Wash",
                    chain: &CHAIN_B,
                    outcome: Some((Icon::Lock, "This pedal cannot play PRO tones", true)),
                    count: 1,
                },
            );
        });
    });

    section(ui, "Several, and nowhere to drop yet", |ui| {
        ui.horizontal_top(|ui| {
            still_ghost(
                ui,
                &Ghost {
                    family: "HX",
                    model: "Stomp",
                    plays: true,
                    name: "Glass Lead and 2 more",
                    chain: &[],
                    outcome: Some((Icon::Plus, "Add 3 tones to Spring Tour", false)),
                    count: 3,
                },
            );
            still_ghost(
                ui,
                &Ghost {
                    family: "HX",
                    model: "Effects",
                    plays: true,
                    name: "Desert Fuzz",
                    chain: &CHAIN_B,
                    outcome: None,
                    count: 1,
                },
            );
        });
    });

    section(ui, "Tile ghost", |ui| {
        for (name, category) in [("Fuzz Face", 0), ("Plate Verb", 5), ("Analog Chorus", 3)] {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(90.0, 72.0), Sense::hover());
            paint_tile_ghost(
                ui.painter(),
                &t,
                rect.center(),
                name,
                t.categories[category],
            );
        }
    });

    section(ui, "Try it: drag the tone onto a slot", |ui| {
        kit::column(ui, 520.0, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let pointer = ui.input(|i| i.pointer.latest_pos());
            let source = ui
                .horizontal(|ui| {
                    let (rect, hit) = ui.allocate_exact_size(Vec2::new(150.0, 30.0), Sense::drag());
                    ui.painter().rect(
                        rect,
                        CornerRadius::same(8),
                        if hit.hovered() || hit.dragged() {
                            t.hover
                        } else {
                            t.raised
                        },
                        Stroke::new(1.0, t.line_strong),
                        StrokeKind::Inside,
                    );
                    let galley = kit::galley(ui, "Glass Lead", kit::medium(kit::BODY), t.text);
                    kit::paint_line(ui, galley, rect.left() + 12.0, rect.center().y);
                    kit::label(ui, "Drag me", kit::regular(12.0), t.muted);
                    hit
                })
                .inner;
            ui.add_space(6.0);
            let mut over = None;
            for (i, (slot, name, ..)) in TARGETS.iter().enumerate() {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::hover());
                let hovered = source.dragged() && pointer.is_some_and(|p| rect.contains(p));
                if hovered {
                    over = Some(i);
                    let refused = TARGETS[i].4;
                    if !refused {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(7), t.accent_soft);
                        paint::dashed_rect(
                            ui.painter(),
                            rect.shrink(0.75),
                            6.5,
                            Stroke::new(1.5, t.accent_line),
                            4.0,
                            3.0,
                        );
                    }
                } else if state.dropped == Some(i) {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(7), t.hover);
                }
                let y = rect.center().y;
                let galley = kit::galley(ui, slot, kit::medium(kit::LABEL), t.muted);
                kit::paint_line(ui, galley, rect.left() + 8.0, y);
                let shown = if state.dropped == Some(i) {
                    "Glass Lead"
                } else {
                    name
                };
                let galley = kit::galley(ui, shown, kit::regular(kit::BODY), t.text_soft);
                kit::paint_line(ui, galley, rect.left() + 44.0, y);
            }
            if source.dragged()
                && let Some(pointer) = pointer
            {
                let outcome = over.map(|i| (TARGETS[i].2, TARGETS[i].3, TARGETS[i].4));
                egui::Area::new(egui::Id::unique("tonepush-drop-ghost"))
                    .order(egui::Order::Tooltip)
                    .fixed_pos(pointer + Vec2::new(14.0, 16.0))
                    .interactable(false)
                    .show(ui.ctx(), |ui| {
                        ghost_card(
                            ui,
                            &Ghost {
                                family: "HX",
                                model: "Stomp",
                                plays: true,
                                name: "Glass Lead",
                                chain: &CHAIN_A,
                                outcome,
                                count: 1,
                            },
                        );
                    });
            }
            if source.drag_stopped()
                && let Some(i) = over
                && !TARGETS[i].4
            {
                state.dropped = Some(i);
            }
        });
    });

    section(ui, "Try it: drag a tile along the board", |ui| {
        kit::column(ui, 520.0, |ui| {
            let (board, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 110.0), Sense::hover());
            ui.painter()
                .rect_filled(board, CornerRadius::same(12), t.bg_deep);
            paint::dots(ui.painter(), board, t.dot);
            let pointer = ui.input(|i| i.pointer.latest_pos());
            let names = ["Fuzz Face", "Plate Verb", "Analog Chorus", "Studio EQ"];
            let order = state.tile_at.unwrap_or(0);
            let mut place = 0;
            for (i, name) in names.iter().enumerate() {
                let slot = |n: usize| {
                    Rect::from_min_size(
                        board.min + Vec2::new(16.0 + n as f32 * 110.0, 25.0),
                        Vec2::new(90.0, 60.0),
                    )
                };
                let colour = t.categories[[0, 5, 3, 2][i]];
                let rect = slot(if i == 0 {
                    order
                } else if i <= order {
                    i - 1
                } else {
                    i
                });
                let hit = ui.interact(
                    rect,
                    ui.scope_id().with(("tonepush-tile", i)),
                    Sense::drag(),
                );
                if i == 0 && hit.dragged() {
                    paint::dashed_rect(
                        ui.painter(),
                        rect.shrink(0.75),
                        11.0,
                        Stroke::new(1.5, t.faint),
                        5.0,
                        4.0,
                    );
                    if let Some(p) = pointer {
                        place = (((p.x - board.left() - 16.0) / 110.0).round().max(0.0) as usize)
                            .min(names.len() - 1);
                        let painter = ui.ctx().layer_painter(egui::LayerId::new(
                            egui::Order::Tooltip,
                            egui::Id::unique("tonepush-tile-ghost"),
                        ));
                        paint_tile_ghost(&painter, &t, p, name, colour);
                    }
                } else {
                    ui.painter().rect(
                        rect,
                        CornerRadius::same(12),
                        mix(t.panel, colour, 0.14),
                        Stroke::new(1.0, alpha(colour, 0.6)),
                        StrokeKind::Inside,
                    );
                    let galley = kit::galley(ui, name, kit::medium(12.0), t.text);
                    let width = galley.size().x;
                    kit::paint_line(ui, galley, rect.center().x - width / 2.0, rect.center().y);
                }
                if i == 0 && hit.drag_stopped() {
                    state.tile_at = Some(place);
                }
            }
        });
    });
}

/// The board while something that plays is dragged (dnd.rs:741): a faint
/// dashed edge, and what a drop there does; brighter with a wash while the
/// pointer is over it.
fn board_drop(ui: &mut Ui, width: f32, forced_over: bool) {
    let t = Tokens::of(ui);
    let (rect, hit) = ui.allocate_exact_size(Vec2::new(width, 170.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(12), t.bg_deep);
    paint::dots(ui.painter(), rect, t.dot);
    let over = forced_over || hit.hovered();
    let inner = rect.shrink(6.0);
    if over {
        ui.painter()
            .rect_filled(inner, CornerRadius::same(12), alpha(t.accent, 0.06));
    }
    paint::dashed_rect(
        ui.painter(),
        inner,
        11.5,
        Stroke::new(
            1.5,
            if over {
                t.accent_line
            } else {
                alpha(t.accent_line, 0.5)
            },
        ),
        5.0,
        4.0,
    );
    let words = kit::galley(
        ui,
        "Drop on the board to hear it",
        kit::medium(12.0),
        t.accent,
    );
    let total = 13.0 + 7.0 + words.size().x;
    let left = inner.center().x - total / 2.0;
    let y = rect.top() + 20.0;
    kit::paint_icon(ui, Icon::Volume, Pos2::new(left + 6.5, y), 13.0, t.accent);
    kit::paint_line(ui, words, left + 20.0, y);
}

/// Where a dropped file goes, said under the table (pro/libraries.rs:1370).
fn drop_note(ui: &mut Ui, width: f32) {
    let t = Tokens::of(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 68.0), Sense::hover());
    paint::dashed_rect(
        ui.painter(),
        rect.shrink(0.75),
        14.0 - 0.75,
        Stroke::new(1.0, t.line_strong),
        5.0,
        4.0,
    );
    let colour = t.categories[0];
    let well = Rect::from_min_size(
        Pos2::new(rect.left() + 16.0, rect.center().y - 18.0),
        Vec2::splat(36.0),
    );
    ui.painter()
        .rect_filled(well, CornerRadius::same(10), alpha(colour, 0.14));
    kit::paint_icon(ui, Icon::File, well.center(), 18.0, colour);
    let x = well.right() + 14.0;
    let title = kit::galley(ui, "Drop WAV files here", kit::semibold(13.0), t.text);
    kit::paint_line(ui, title, x, rect.center().y - 9.0);
    let body = kit::elided(
        ui,
        "48 kHz. A mono file takes one slot; a stereo file takes two free slots side by side, left then right.",
        kit::regular(12.0),
        t.muted,
        rect.right() - x - 16.0,
    );
    kit::paint_line(ui, body, x, rect.center().y + 10.0);
}

fn show_drop(ui: &mut Ui, _state: &mut crate::stories::State) {
    section(
        ui,
        "Board: at rest (hover it) and with the pointer over it",
        |ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            board_drop(ui, 300.0, false);
            board_drop(ui, 300.0, true);
        },
    );
    section(ui, "File drop note", |ui| {
        drop_note(ui, 620.0_f32.min(ui.available_width()));
    });
    section(ui, "File drop note, narrow", |ui| {
        drop_note(ui, 360.0);
    });
}
