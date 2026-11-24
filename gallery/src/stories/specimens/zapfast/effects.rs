//! Effects: raised surfaces and shadows, gradient quads, the glass header,
//! typing dots, the floating circle and the readable-colour helpers.

use eframe::egui;
use egui::{
    Align, Color32, CornerRadius, Layout, Margin, Rect, Sense, Stroke, UiBuilder, Vec2, pos2, vec2,
};
use fastframe_ui::Icon;

use super::lists::{fade_bottom, fade_left, fade_right, fade_top, quad};
use super::{
    Palette, bubble_shape, medium, next_frame, paint_avatar, paint_icon, regular, semibold, text,
};
use crate::stories::{State as Gallery, Story, section};

pub(super) const RAISED: Story = Story {
    name: "Raised surface",
    slug: "zapfast-raised",
    description: "Lifts any frame off the chat with one soft shadow and a faint lit top edge, and casts a soft shadow below a bar or beside a panel. From ZapFast, ui/widgets.rs:923 and :1413.",
    show: show_raised,
};

pub(super) const GRADIENTS: Story = Story {
    name: "Gradient quads",
    slug: "zapfast-gradients",
    description: "Single-quad gradients: a vertical wash and fades from each edge into a colour, for content that runs on past a clipped edge. From ZapFast, ui/widgets.rs:1227 and :1334.",
    show: show_gradients,
};

pub(super) const GLASS: Story = Story {
    name: "Glass header",
    slug: "zapfast-glass",
    description: "A header that messages scroll under: a veil easing off at its foot, the name and buttons on glass pills with a faint edge. The app also blurs what is beneath with OpenGL. From ZapFast, ui/glass.rs:28 and ui/conversation.rs:340.",
    show: show_glass,
};

pub(super) const TYPING: Story = Story {
    name: "Typing indicator",
    slug: "zapfast-typing",
    description: "Three dots rising in a wave inside an incoming bubble, beside the stacked avatars of who is typing, with a microphone while someone records. From ZapFast, ui/conversation.rs:4495 and :4564.",
    show: show_typing,
};

pub(super) const FLOATING_CIRCLE: Story = Story {
    name: "Floating circle",
    slug: "zapfast-floating-circle",
    description: "An opaque, lifted disc behind a hover control beside a message, so the chat's wallpaper does not show through it. From ZapFast, ui/conversation.rs:4439.",
    show: show_floating_circle,
};

pub(super) const READABLE_COLOUR: Story = Story {
    name: "Readable colour",
    slug: "zapfast-readable-colour",
    description: "Moves a colour toward another only as far as it takes to reach a WCAG contrast on its background, so secondary text stays readable on any bubble. From ZapFast, theme.rs:1453-1482.",
    show: show_readable_colour,
};

/// What the effect specimens keep between frames.
#[derive(Default)]
pub(super) struct State {
    reactions: u32,
}

// --- Raised surface --------------------------------------------------------

/// Shows `frame` raised like a message bubble: the lift shadow below it and
/// the raised edge along its top, painted under its fill.
fn raised<R>(
    ui: &mut egui::Ui,
    palette: &Palette,
    frame: egui::Frame,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let edge_at = ui.painter().add(egui::Shape::Noop);
    let (fill, radius) = (frame.fill, frame.corner_radius);
    let shown = frame.shadow(palette.bubble_shadow()).show(ui, add);
    ui.painter().set(
        edge_at,
        egui::Shape::rect_filled(
            shown.response.rect.translate(vec2(0.0, -1.0)),
            radius,
            palette.raised_edge(fill),
        ),
    );
    shown
}

/// How far a bar's or panel's shadow reaches.
const SHADOW_REACH: f32 = 9.0;

/// A quad over `rect`, dark at the corners marked in `dark`.
fn shadow_mesh(ui: &egui::Ui, palette: &Palette, rect: Rect, dark: [bool; 4]) {
    let shade = palette.lift_shadow().gamma_multiply(0.64);
    quad(
        ui,
        rect,
        dark.map(|dark| if dark { shade } else { Color32::TRANSPARENT }),
    );
}

fn composer(ui: &mut egui::Ui, palette: &Palette, raised_frame: bool) {
    let frame = egui::Frame::new()
        .fill(palette.surface)
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::symmetric(14, 10));
    let add = |ui: &mut egui::Ui| {
        ui.set_width(300.0);
        ui.horizontal(|ui| {
            Icon::Plus.paint(
                ui.painter(),
                Rect::from_min_size(ui.cursor().min, Vec2::splat(18.0)),
                palette.secondary,
            );
            ui.add_space(26.0);
            text(ui, "Type a message", regular(14.0), palette.secondary);
        });
    };
    if raised_frame {
        raised(ui, palette, frame, add);
    } else {
        frame.show(ui, add);
    }
}

fn show_raised(ui: &mut egui::Ui, _state: &mut Gallery) {
    let palette = Palette::of(ui);
    section(ui, "On the chat: flat, then raised", |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(400.0, 150.0), Sense::hover());
        ui.painter().rect_filled(rect, 8.0, palette.chat);
        let mut child = ui.new_child(
            UiBuilder::new()
                .layout(egui::Layout::top_down(egui::Align::Min))
                .max_rect(rect.shrink(20.0)),
        );
        child.vertical(|ui| {
            composer(ui, &palette, false);
            ui.add_space(22.0);
            composer(ui, &palette, true);
        });
    });
    section(ui, "A reply strip above the composer", |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(400.0, 130.0), Sense::hover());
        ui.painter().rect_filled(rect, 8.0, palette.chat);
        let mut child = ui.new_child(
            UiBuilder::new()
                .layout(egui::Layout::top_down(egui::Align::Min))
                .max_rect(rect.shrink(20.0)),
        );
        child.vertical(|ui| {
            raised(
                ui,
                &palette,
                egui::Frame::new()
                    .fill(palette.overlay)
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(12, 8)),
                |ui| {
                    ui.set_width(326.0);
                    text(ui, "Replying to Mara Quint", semibold(12.5), palette.accent);
                    text(
                        ui,
                        "Train leaves at 8:12.",
                        regular(13.0),
                        palette.secondary,
                    );
                },
            );
            ui.add_space(10.0);
            composer(ui, &palette, true);
        });
    });
    section(ui, "Shadow below a bar, and beside a panel", |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(420.0, 200.0), Sense::hover());
        ui.painter().rect_filled(rect, 8.0, palette.chat);
        let panel = Rect::from_min_max(rect.min, pos2(rect.left() + 140.0, rect.bottom()));
        ui.painter().rect_filled(
            panel,
            CornerRadius {
                nw: 8,
                sw: 8,
                ne: 0,
                se: 0,
            },
            palette.panel,
        );
        // The panel's hairline inside it, then its shadow over the chat.
        ui.painter().rect_filled(
            Rect::from_min_max(pos2(panel.right() - 1.0, panel.top()), panel.max),
            0.0,
            palette.outline,
        );
        let bar = Rect::from_min_max(
            pos2(panel.right(), rect.top()),
            pos2(rect.right(), rect.top() + 48.0),
        );
        ui.painter().rect_filled(
            bar,
            CornerRadius {
                ne: 8,
                ..Default::default()
            },
            palette.panel,
        );
        ui.painter().rect_filled(
            Rect::from_min_max(pos2(bar.left(), bar.bottom() - 1.0), bar.max),
            0.0,
            palette.outline,
        );
        shadow_mesh(
            ui,
            &palette,
            Rect::from_min_max(
                bar.left_bottom(),
                pos2(bar.right(), bar.bottom() + SHADOW_REACH),
            ),
            [true, true, false, false],
        );
        shadow_mesh(
            ui,
            &palette,
            Rect::from_min_max(
                pos2(panel.right(), bar.bottom()),
                pos2(panel.right() + SHADOW_REACH, rect.bottom()),
            ),
            [true, false, false, true],
        );
        ui.painter().text(
            bar.left_center() + vec2(14.0, 0.0),
            egui::Align2::LEFT_CENTER,
            "Mara Quint",
            semibold(15.0),
            palette.text,
        );
    });
}

// --- Gradient quads --------------------------------------------------------

fn show_gradients(ui: &mut egui::Ui, _state: &mut Gallery) {
    let palette = Palette::of(ui);
    section(ui, "Vertical gradient", |ui| {
        for (top, bottom) in [
            (palette.accent, palette.window),
            (palette.surface, palette.panel),
            (Color32::from_black_alpha(0), Color32::from_black_alpha(160)),
        ] {
            let (rect, _) = ui.allocate_exact_size(vec2(140.0, 90.0), Sense::hover());
            ui.painter().rect_stroke(
                rect,
                0.0,
                Stroke::new(1.0, palette.outline),
                egui::StrokeKind::Outside,
            );
            quad(ui, rect, [top, top, bottom, bottom]);
        }
    });
    section(ui, "Fades from each edge", |ui| {
        for edge in 0..4 {
            let (rect, _) = ui.allocate_exact_size(vec2(150.0, 100.0), Sense::hover());
            ui.painter().rect_filled(rect, 0.0, palette.panel);
            let mut child = ui.new_child(
                UiBuilder::new()
                    .layout(egui::Layout::top_down(egui::Align::Min))
                    .max_rect(rect),
            );
            child.set_clip_rect(rect.intersect(ui.clip_rect()));
            for row in 0..5 {
                child.painter().text(
                    pos2(rect.left() - 10.0, rect.top() + 4.0 + row as f32 * 19.0),
                    egui::Align2::LEFT_TOP,
                    "Saturday, the ridge loop and back",
                    regular(13.0),
                    palette.text,
                );
            }
            match edge {
                0 => fade_left(&child, rect, 28.0, palette.panel),
                1 => fade_right(&child, rect, 28.0, palette.panel),
                2 => fade_top(&child, rect, 28.0, palette.panel),
                _ => fade_bottom(&child, rect, 28.0, palette.panel),
            }
        }
    });
}

// --- Glass header ----------------------------------------------------------

const HEADER: f32 = 64.0;
const HEADER_TAIL: f32 = 24.0;
const HEADER_EASE: f32 = 0.35;
const VEIL_STEPS: usize = 8;
const BUTTON_GLASS: f32 = 36.0;

/// The veil over the header: the palette's at the top, easing to nothing
/// over the bottom `ease` points along a smoothstep.
fn header_veil(palette: &Palette, rect: Rect, ease: f32) -> egui::Shape {
    let top = palette.vibrant_header(palette.chat);
    let start = rect.bottom() - ease;
    let mut mesh = egui::Mesh::default();
    let mut row = |y: f32, color: Color32| {
        mesh.colored_vertex(pos2(rect.left(), y), color);
        mesh.colored_vertex(pos2(rect.right(), y), color);
    };
    row(rect.top(), top);
    for step in 0..=VEIL_STEPS {
        let t = step as f32 / VEIL_STEPS as f32;
        let strength = 1.0 - t * t * (3.0 - 2.0 * t);
        row(start + ease * t, top.gamma_multiply(strength));
    }
    let rows = mesh.vertices.len() as u32 / 2;
    for row in 0..rows - 1 {
        let at = row * 2;
        mesh.add_triangle(at, at + 1, at + 3);
        mesh.add_triangle(at, at + 3, at + 2);
    }
    egui::Shape::mesh(mesh)
}

/// Glass under a name or a button: the veil thickened, with a faint edge.
fn glass(palette: &Palette, rect: Rect, radius: f32) -> egui::Shape {
    let radius = CornerRadius::from(radius);
    egui::Shape::Vec(vec![
        egui::Shape::rect_filled(rect, radius, palette.vibrant_pill(palette.chat)),
        egui::Shape::rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, palette.text.gamma_multiply(0.08)),
            egui::StrokeKind::Inside,
        ),
    ])
}

const CHAT: [(bool, &str); 10] = [
    (false, "Morning! Did you see the forecast?"),
    (true, "Sun after ten, apparently."),
    (false, "Then we take the 8:12."),
    (true, "Booked the second hut for the night."),
    (false, "Perfect. I'll bring the thermos."),
    (false, "And the big map."),
    (true, "Theo says he has a spare head torch."),
    (false, "We'll need it for the way down."),
    (true, "Platform 4, front carriage."),
    (false, "See you there!"),
];

fn show_glass(ui: &mut egui::Ui, _state: &mut Gallery) {
    let palette = Palette::of(ui);
    section(ui, "Scroll the messages under the header", |ui| {
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width().min(560.0), 340.0), Sense::hover());
        ui.painter().rect_filled(rect, 8.0, palette.chat);
        let mut child = ui.new_child(
            UiBuilder::new()
                .layout(egui::Layout::top_down(egui::Align::Min))
                .max_rect(rect),
        );
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical()
            .id_salt("zapfast-glass")
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                ui.add_space(HEADER + 8.0);
                for (own, words) in CHAT {
                    let layout = if own {
                        Layout::right_to_left(Align::Min)
                    } else {
                        Layout::left_to_right(Align::Min)
                    };
                    ui.allocate_ui_with_layout(vec2(ui.available_width(), 34.0), layout, |ui| {
                        ui.add_space(18.0);
                        let galley = ui.painter().layout_no_wrap(
                            words.to_owned(),
                            regular(14.0),
                            palette.text,
                        );
                        let (bubble, _) = ui
                            .allocate_exact_size(galley.size() + vec2(20.0, 12.0), Sense::hover());
                        ui.painter().add(bubble_shape(
                            &palette,
                            bubble,
                            if own {
                                palette.bubble_out
                            } else {
                                palette.bubble_in
                            },
                            Some(!own),
                        ));
                        ui.painter()
                            .galley(bubble.min + vec2(10.0, 6.0), galley, palette.text);
                    });
                    ui.add_space(6.0);
                }
            });
        let header = Rect::from_min_size(rect.min, vec2(rect.width(), HEADER));
        let veil = Rect::from_min_max(
            header.min,
            pos2(header.right(), header.bottom() + HEADER_TAIL),
        );
        child.painter().add(header_veil(
            &palette,
            veil,
            HEADER_TAIL + HEADER * HEADER_EASE,
        ));
        // The name and status on their glass.
        let avatar = Rect::from_center_size(
            pos2(header.left() + 34.0, header.center().y),
            Vec2::splat(40.0),
        );
        let name =
            child
                .painter()
                .layout_no_wrap("Hill walkers".to_owned(), semibold(15.0), palette.text);
        let status = child.painter().layout_no_wrap(
            "Theo, Mara, Jonas and you".to_owned(),
            regular(12.0),
            palette.secondary,
        );
        let lines = 32.0;
        let width = name.size().x.max(status.size().x);
        let pill = Rect::from_min_size(
            pos2(avatar.right() + 8.0, header.center().y - lines / 2.0 - 3.5),
            vec2(width + 28.0, lines + 7.0),
        );
        child.painter().add(glass(&palette, pill, 12.0));
        paint_avatar(&child, &palette, avatar, "Hill walkers");
        child.painter().galley(
            pos2(pill.left() + 14.0, header.center().y - lines / 2.0),
            name,
            palette.text,
        );
        child.painter().galley(
            pos2(pill.left() + 14.0, header.center().y + 1.0),
            status,
            palette.secondary,
        );
        // The buttons on round glass, from the right.
        let mut x = header.right() - 14.0 - BUTTON_GLASS / 2.0;
        for (index, icon) in [Icon::Ellipsis, Icon::Search, Icon::Mic]
            .into_iter()
            .enumerate()
        {
            let button =
                Rect::from_center_size(pos2(x, header.center().y), Vec2::splat(BUTTON_GLASS));
            let response = child
                .interact(
                    button,
                    child.scope_id().with(("glass-button", index)),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            child
                .painter()
                .add(glass(&palette, button, BUTTON_GLASS / 2.0));
            paint_icon(
                &child,
                icon,
                button,
                18.0,
                if response.hovered() {
                    palette.text
                } else {
                    palette.secondary
                },
            );
            x -= BUTTON_GLASS + 10.0;
        }
    });
}

// --- Typing indicator ------------------------------------------------------

const SENDER_AVATAR: f32 = 28.0;

fn typing_dots(ui: &mut egui::Ui, palette: &Palette) {
    let radius = 3.0;
    let gap = 5.0;
    let lift = 3.0;
    let (rect, _) = ui.allocate_exact_size(
        vec2(radius * 6.0 + gap * 2.0, radius * 2.0 + lift),
        Sense::hover(),
    );
    if !ui.is_rect_visible(rect) {
        return;
    }
    next_frame(ui);
    let time = ui.input(|input| input.time);
    for index in 0..3 {
        let wave = ((time * std::f64::consts::TAU / 1.2) - f64::from(index) * 0.9).sin() as f32;
        let rise = wave.max(0.0);
        let center = pos2(
            rect.left() + radius + (radius * 2.0 + gap) * index as f32,
            rect.bottom() - radius - rise * lift,
        );
        ui.painter().circle_filled(
            center,
            radius,
            palette.secondary.gamma_multiply(0.45 + 0.55 * rise),
        );
    }
}

/// Stacked avatars of up to three typers, then the bubble with a
/// microphone while someone records and dots while someone types.
fn typing_bubble(
    ui: &mut egui::Ui,
    palette: &Palette,
    typers: &[&str],
    typing: bool,
    recording: bool,
) {
    ui.horizontal(|ui| {
        if !typers.is_empty() {
            let count = typers.len().min(3);
            let step = SENDER_AVATAR * 0.6;
            let width = SENDER_AVATAR + step * (count - 1) as f32;
            let (rect, _) = ui.allocate_exact_size(vec2(width, SENDER_AVATAR), Sense::hover());
            for (index, name) in typers.iter().take(count).enumerate() {
                let avatar = Rect::from_min_size(
                    rect.min + vec2(step * index as f32, 0.0),
                    Vec2::splat(SENDER_AVATAR),
                );
                if index > 0 {
                    // Outlined with the chat's colour where they overlap.
                    ui.painter().circle_filled(
                        avatar.center(),
                        SENDER_AVATAR / 2.0 + 1.5,
                        palette.chat,
                    );
                }
                paint_avatar(ui, palette, avatar, name);
            }
            ui.add_space(2.0);
        }
        let backdrop = ui.painter().add(egui::Shape::Noop);
        let rect = egui::Frame::new()
            .inner_margin(Margin::symmetric(12, 9))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if recording {
                        ui.add(Icon::Mic.size(18.0).color(palette.secondary));
                    }
                    if typing {
                        typing_dots(ui, palette);
                    }
                });
            })
            .response
            .rect;
        ui.painter().set(
            backdrop,
            bubble_shape(palette, rect, palette.bubble_in, Some(true)),
        );
    });
}

fn show_typing(ui: &mut egui::Ui, _state: &mut Gallery) {
    let palette = Palette::of(ui);
    section(ui, "In a chat", |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(420.0, 290.0), Sense::hover());
        ui.painter().rect_filled(rect, 8.0, palette.chat);
        let mut child = ui.new_child(
            UiBuilder::new()
                .layout(egui::Layout::top_down(egui::Align::Min))
                .max_rect(rect.shrink(18.0)),
        );
        child.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 14.0;
            typing_bubble(ui, &palette, &[], true, false);
            typing_bubble(ui, &palette, &["Mara Quint"], true, false);
            typing_bubble(
                ui,
                &palette,
                &["Theo Brandt", "Lena Ortiz", "Pia Larsen", "Jonas Weber"],
                true,
                false,
            );
            typing_bubble(ui, &palette, &["Jonas Weber"], false, true);
            typing_bubble(ui, &palette, &["Lena Ortiz", "Mara Quint"], true, true);
        });
    });
}

// --- Floating circle -------------------------------------------------------

/// The disc behind a message's react or reply button: opaque and lifted.
fn floating_circle(ui: &egui::Ui, palette: &Palette, rect: Rect, hovered: bool) {
    let radius = CornerRadius::from(rect.width() / 2.0);
    ui.painter()
        .add(palette.bubble_shadow().as_shape(rect, radius));
    ui.painter().circle_filled(
        rect.center(),
        rect.width() / 2.0,
        if hovered {
            palette.surface_hover
        } else {
            palette.overlay
        },
    );
}

fn show_floating_circle(ui: &mut egui::Ui, state: &mut Gallery) {
    let state = &mut state.specimens.zapfast.effects;
    let palette = Palette::of(ui);
    section(ui, "At rest and hovered", |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(160.0, 70.0), Sense::hover());
        ui.painter().rect_filled(rect, 8.0, palette.chat);
        for (index, hovered) in [false, true].into_iter().enumerate() {
            let disc = Rect::from_center_size(
                pos2(rect.left() + 50.0 + index as f32 * 60.0, rect.center().y),
                Vec2::splat(26.0),
            );
            floating_circle(ui, &palette, disc, hovered);
            paint_icon(ui, Icon::Heart, disc, 14.0, palette.secondary);
        }
    });
    section(ui, "Hover a message", |ui| {
        ui.vertical(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(440.0, 160.0), Sense::hover());
            // A painted wallpaper, which the disc must not show through.
            quad(
                ui,
                rect,
                [
                    palette.accent.gamma_multiply(0.35),
                    palette.chat,
                    palette.warning.gamma_multiply(0.3),
                    palette.chat,
                ],
            );
            for (row, (own, words)) in [(false, "Who has the map?"), (true, "I do, the big one.")]
                .into_iter()
                .enumerate()
            {
                let galley =
                    ui.painter()
                        .layout_no_wrap(words.to_owned(), regular(14.0), palette.text);
                let size = galley.size() + vec2(20.0, 12.0);
                let top = rect.top() + 30.0 + row as f32 * 60.0;
                let left = if own {
                    rect.right() - 24.0 - size.x
                } else {
                    rect.left() + 24.0
                };
                let bubble = Rect::from_min_size(pos2(left, top), size);
                // The bubble and the room its control takes beside it.
                let control = Rect::from_center_size(
                    pos2(
                        if own {
                            bubble.left() - 6.0 - 13.0
                        } else {
                            bubble.right() + 6.0 + 13.0
                        },
                        bubble.center().y,
                    ),
                    Vec2::splat(26.0),
                );
                let hover_zone = bubble.union(control);
                let hovering = ui.rect_contains_pointer(hover_zone);
                ui.painter().add(bubble_shape(
                    &palette,
                    bubble,
                    if own {
                        palette.bubble_out
                    } else {
                        palette.bubble_in
                    },
                    Some(!own),
                ));
                ui.painter()
                    .galley(bubble.min + vec2(10.0, 6.0), galley, palette.text);
                if hovering {
                    let response = ui
                        .interact(control, ui.scope_id().with(("react", row)), Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("React");
                    floating_circle(ui, &palette, control, response.hovered());
                    paint_icon(ui, Icon::Heart, control, 14.0, palette.secondary);
                    if response.clicked() {
                        state.reactions += 1;
                    }
                }
            }
            ui.add_space(6.0);
            text(
                ui,
                format!("Reactions: {}", state.reactions),
                medium(12.5),
                palette.secondary,
            );
        });
    });
}

// --- Readable colour -------------------------------------------------------

/// Mixes two colours; `t = 1` returns `b`.
fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

/// WCAG contrast between two opaque colours, from 1 to 21.
fn contrast(a: Color32, b: Color32) -> f32 {
    fn luminance(color: Color32) -> f32 {
        let channel = |value: u8| {
            let value = f32::from(value) / 255.0;
            if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `color` blended toward `toward` only as far as needed to reach `target`
/// contrast on `background`.
fn readable_on(background: Color32, color: Color32, toward: Color32, target: f32) -> Color32 {
    let mut step = 0.0;
    loop {
        let candidate = blend(color, toward, step);
        if step >= 1.0 || contrast(candidate, background) >= target {
            return candidate;
        }
        step = (step + 0.05_f32).min(1.0);
    }
}

fn show_readable_colour(ui: &mut egui::Ui, _state: &mut Gallery) {
    let palette = Palette::of(ui);
    let grey = palette.secondary;
    for (title, adjust) in [
        ("As the palette has it", false),
        ("Readable on each, 4.5:1", true),
    ] {
        section(ui, title, |ui| {
            for (name, fill) in [
                ("Outgoing bubble", palette.bubble_out),
                ("Accent", palette.accent),
                ("Warning", palette.warning),
                ("Panel", palette.panel),
            ] {
                // ZapFast moves toward its text colour; here the toward
                // colour is whichever of text and window contrasts more,
                // since the gallery's accent can be as light as its text.
                let toward = if contrast(palette.text, fill) >= contrast(palette.window, fill) {
                    palette.text
                } else {
                    palette.window
                };
                let color = if adjust {
                    readable_on(fill, grey, toward, 4.5)
                } else {
                    grey
                };
                let (rect, _) = ui.allocate_exact_size(vec2(170.0, 74.0), Sense::hover());
                ui.painter().rect_filled(rect, 10.0, fill);
                ui.painter().text(
                    rect.left_top() + vec2(12.0, 12.0),
                    egui::Align2::LEFT_TOP,
                    name,
                    medium(13.5),
                    color,
                );
                ui.painter().text(
                    rect.left_bottom() + vec2(12.0, -12.0),
                    egui::Align2::LEFT_BOTTOM,
                    format!("{:.1}:1", contrast(color, fill)),
                    regular(12.5),
                    color,
                );
            }
        });
    }
}
