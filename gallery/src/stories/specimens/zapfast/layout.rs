//! Layout: the list header whose title yields to its buttons, the narrow
//! window's slide between list and chat, and the pinned-message banner.

use eframe::egui;
use egui::{Align, Layout, Margin, Rect, Sense, UiBuilder, Vec2, pos2, vec2};
use fastframe_ui::Icon;

use super::{
    ICON_BUTTON_PAD, Palette, bold, icon_button, line, next_frame, paint_avatar, paint_icon,
    regular, semibold, text,
};
use crate::stories::{State as Gallery, Story, section};

pub(super) const PAGE_HEAD: Story = Story {
    name: "List header",
    slug: "zapfast-page-head",
    description: "A page title with its buttons laid out from the right; the title is left out rather than run under them when the list is narrow. From ZapFast, ui/chats.rs:384.",
    show: show_page_head,
};

pub(super) const SLIDE_NAV: Story = Story {
    name: "Narrow slide",
    slug: "zapfast-slide-nav",
    description: "In a narrow window an opened chat slides in from the right over the dimmed list, and Back brings the list in from the left, eased over 0.22 seconds. From ZapFast, ui/mod.rs:224.",
    show: show_slide_nav,
};

pub(super) const PINNED_BANNER: Story = Story {
    name: "Pinned banner",
    slug: "zapfast-pinned-banner",
    description: "One line under a chat's header showing a pinned message; each click moves on to the next pin, and a bar with a segment per pin lights the one shown. From ZapFast, ui/conversation.rs:189.",
    show: show_pinned_banner,
};

/// What the layout specimens keep between frames.
pub(super) struct State {
    header_width: f32,
    slide: Slide,
    pins: [usize; 3],
}

impl Default for State {
    fn default() -> Self {
        Self {
            header_width: 360.0,
            slide: Slide::default(),
            pins: [0; 3],
        }
    }
}

// --- List header -----------------------------------------------------------

const HEADER_ICON: f32 = 18.0;

fn show_page_head(ui: &mut egui::Ui, state: &mut Gallery) {
    let state = &mut state.specimens.zapfast.layout;
    let palette = Palette::of(ui);
    section(ui, "Drag to resize the list", |ui| {
        ui.vertical(|ui| {
            ui.add(egui::Slider::new(&mut state.header_width, 120.0..=480.0).text("width"));
            ui.add_space(8.0);
            header(ui, &palette, state.header_width, "Chats", false, 2);
            ui.add_space(8.0);
            header(ui, &palette, state.header_width, "Archived", true, 1);
            ui.add_space(8.0);
            header(ui, &palette, state.header_width, "Calls", false, 1);
        });
    });
    section(ui, "Fixed widths", |ui| {
        ui.vertical(|ui| {
            for width in [360.0, 200.0, 150.0] {
                header(ui, &palette, width, "Chats", false, 2);
                ui.add_space(6.0);
            }
        });
    });
}

/// A header `width` wide: Back when `back`, the title when it fits, then
/// `buttons` icon buttons from the right.
fn header(
    ui: &mut egui::Ui,
    palette: &Palette,
    width: f32,
    title: &str,
    back: bool,
    buttons: usize,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 56.0), Sense::hover());
    ui.painter().rect_filled(rect, 8.0, palette.panel);
    let mut child = ui.new_child(
        UiBuilder::new()
            .layout(egui::Layout::top_down(egui::Align::Min))
            .max_rect(rect.shrink2(vec2(14.0, 8.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    let ui = &mut child;
    if back {
        icon_button(
            ui,
            Icon::ArrowLeft,
            18.0,
            palette.secondary,
            palette.text,
            "Back to chats",
        );
    }
    let spacing = ui.spacing().item_spacing.x;
    let edge = HEADER_ICON + ICON_BUTTON_PAD;
    let buttons_width = buttons as f32 * edge + buttons.saturating_sub(1) as f32 * spacing;
    let font = bold(20.0);
    let title_width = ui
        .painter()
        .layout_no_wrap(title.to_owned(), font.clone(), palette.text)
        .size()
        .x;
    // The title is drawn only where it fits before the buttons.
    if title_width + spacing + buttons_width <= ui.available_width() {
        text(ui, title, font, palette.text);
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let all = [
            (Icon::PanelLeft, "Hide the chat list (Ctrl+B)"),
            (Icon::Pencil, "New chat"),
        ];
        for (icon, hint) in all.iter().take(buttons) {
            icon_button(
                ui,
                *icon,
                HEADER_ICON,
                palette.secondary,
                palette.text,
                hint,
            );
        }
    });
}

// --- Narrow slide ----------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum View {
    #[default]
    List,
    Chat(usize),
}

#[derive(Default)]
struct Slide {
    view: View,
    /// The view the slide leaves, and when it started.
    moving: Option<(View, f64)>,
}

const SLIDE_SECONDS: f64 = 0.22;
const CHATS: [(&str, &str); 6] = [
    ("Mara Quint", "See you at the station"),
    ("Hill walkers", "Theo: the second hut is booked"),
    ("Jonas Brandt", "Thanks for the photos!"),
    ("Lena Ortiz", "Voice message (0:14)"),
    ("Book club", "Next month: the lighthouse one"),
    ("Pia Larsen", "Shall I bring the map?"),
];

fn show_slide_nav(ui: &mut egui::Ui, state: &mut Gallery) {
    let slide = &mut state.specimens.zapfast.layout.slide;
    let palette = Palette::of(ui);
    section(ui, "A narrow window: open a chat, then go back", |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(340.0, 420.0), Sense::hover());
        let now = ui.input(|input| input.time);
        let progress = slide.moving.and_then(|(_, start)| {
            let t = ((now - start) / SLIDE_SECONDS) as f32;
            (t < 1.0).then(|| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3))
        });
        if progress.is_none() {
            slide.moving = None;
        }
        let mut next = None;
        let mut window = ui.new_child(
            UiBuilder::new()
                .layout(egui::Layout::top_down(egui::Align::Min))
                .max_rect(rect),
        );
        window.set_clip_rect(rect.intersect(ui.clip_rect()));
        match (progress, slide.moving) {
            (Some(progress), Some((from, _))) => {
                // The view it covers, beneath and dimmed; going back, the
                // chat is gone and only the backdrop shows.
                let back = slide.view == View::List;
                if back {
                    window.painter().rect_filled(rect, 8.0, palette.window);
                } else {
                    window.scope_builder(
                        UiBuilder::new()
                            .layout(egui::Layout::top_down(egui::Align::Min))
                            .max_rect(rect),
                        |ui| {
                            ui.disable();
                            draw_view(ui, &palette, from, rect);
                        },
                    );
                }
                let direction = if back { -1.0 } else { 1.0 };
                let offset = (1.0 - progress) * rect.width() * direction;
                window.scope_builder(
                    UiBuilder::new()
                        .layout(egui::Layout::top_down(egui::Align::Min))
                        .max_rect(rect),
                    |ui| {
                        ui.with_visual_transform(
                            egui::emath::TSTransform::from_translation(vec2(offset, 0.0)),
                            |ui| draw_view(ui, &palette, slide.view, rect),
                        );
                    },
                );
                // A slide moves what is drawn but not where presses land, so
                // nothing takes a click until it settles.
                ui.ctx().request_repaint();
            }
            _ => next = draw_view(&mut window, &palette, slide.view, rect),
        }
        if let Some(view) = next {
            slide.moving = Some((slide.view, now));
            slide.view = view;
            next_frame(ui);
        }
    });
}

/// Draws `view` filling `rect`, and returns the view a click asked for.
fn draw_view(ui: &mut egui::Ui, palette: &Palette, view: View, rect: Rect) -> Option<View> {
    let mut next = None;
    ui.painter().rect_filled(rect, 8.0, palette.panel);
    let mut child = ui.new_child(
        UiBuilder::new()
            .layout(egui::Layout::top_down(egui::Align::Min))
            .max_rect(rect),
    );
    let ui = &mut child;
    match view {
        View::List => {
            ui.allocate_ui_with_layout(
                vec2(rect.width(), 52.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.add_space(14.0);
                    text(ui, "Chats", bold(20.0), palette.text);
                },
            );
            for (index, (name, last)) in CHATS.iter().enumerate() {
                let (row, response) =
                    ui.allocate_exact_size(vec2(rect.width(), 60.0), Sense::click());
                if response.hovered() {
                    ui.painter().rect_filled(
                        row.shrink2(vec2(8.0, 2.0)),
                        10.0,
                        palette.surface_hover,
                    );
                }
                let avatar = Rect::from_center_size(
                    pos2(row.left() + 36.0, row.center().y),
                    Vec2::splat(44.0),
                );
                paint_avatar(ui, palette, avatar, name);
                let x = avatar.right() + 12.0;
                ui.painter().text(
                    pos2(x, row.center().y - 2.0),
                    egui::Align2::LEFT_BOTTOM,
                    *name,
                    semibold(14.5),
                    palette.text,
                );
                ui.painter().text(
                    pos2(x, row.center().y + 2.0),
                    egui::Align2::LEFT_TOP,
                    *last,
                    regular(13.0),
                    palette.secondary,
                );
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    next = Some(View::Chat(index));
                }
            }
        }
        View::Chat(index) => {
            ui.painter().rect_filled(rect, 8.0, palette.chat);
            let (name, last) = CHATS[index];
            egui::Frame::new()
                .fill(palette.panel)
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.set_width(rect.width() - 16.0);
                    ui.horizontal(|ui| {
                        if icon_button(
                            ui,
                            Icon::ArrowLeft,
                            18.0,
                            palette.secondary,
                            palette.text,
                            "Back",
                        )
                        .clicked()
                        {
                            next = Some(View::List);
                        }
                        let (avatar, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                        paint_avatar(ui, palette, avatar, name);
                        text(ui, name, semibold(15.0), palette.text);
                    });
                });
            ui.add_space(12.0);
            for (own, words) in [
                (false, last),
                (true, "On my way."),
                (false, "Great, see you!"),
            ] {
                let layout = if own {
                    Layout::right_to_left(Align::Min)
                } else {
                    Layout::left_to_right(Align::Min)
                };
                ui.allocate_ui_with_layout(vec2(rect.width(), 34.0), layout, |ui| {
                    ui.add_space(16.0);
                    let galley =
                        ui.painter()
                            .layout_no_wrap(words.to_owned(), regular(14.0), palette.text);
                    let (bubble, _) =
                        ui.allocate_exact_size(galley.size() + vec2(20.0, 12.0), Sense::hover());
                    ui.painter().add(super::bubble_shape(
                        palette,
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
        }
    }
    next
}

// --- Pinned banner ---------------------------------------------------------

const PIN_ROW_HEIGHT: f32 = 44.0;
const PIN_ROW_INSET: f32 = 12.0;
const PIN_ICON: f32 = 16.0;
const PIN_BAR_WIDTH: f32 = 3.0;
const PIN_BAR_GAP: f32 = 2.0;

const PINS: [&str; 5] = [
    "Train leaves at 8:12 from platform 4, the front carriage is quieter.",
    "Hut booking reference: HW-2041",
    "Bring a head torch for the way back",
    "Shared kitty: 20 each, Theo collects",
    "Forecast check on Friday evening",
];

fn show_pinned_banner(ui: &mut egui::Ui, state: &mut Gallery) {
    let state = &mut state.specimens.zapfast.layout;
    let palette = Palette::of(ui);
    for (slot, (title, count)) in [("One pin", 1), ("Three pins", 3), ("Five pins", 5)]
        .into_iter()
        .enumerate()
    {
        section(ui, title, |ui| {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width().min(520.0));
                let shown = &mut state.pins[slot];
                pin_banner(ui, &palette, &PINS[..count], shown);
            });
        });
    }
}

/// Where each segment of the bar goes, top to bottom, for `count` pins.
fn pin_bar_segments(top: f32, height: f32, count: usize) -> impl Iterator<Item = (f32, f32)> {
    let count = count.max(1);
    let gaps = PIN_BAR_GAP * (count - 1) as f32;
    let segment = ((height - gaps) / count as f32).max(1.0);
    (0..count).map(move |index| {
        let start = top + (segment + PIN_BAR_GAP) * index as f32;
        (start, start + segment)
    })
}

fn pin_banner(ui: &mut egui::Ui, palette: &Palette, pins: &[&str], shown: &mut usize) {
    let (bar, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), PIN_ROW_HEIGHT), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect_filled(
        bar,
        0.0,
        if response.hovered() {
            palette.surface_hover
        } else {
            palette.panel
        },
    );
    // Newest pin at the bottom, so the bar fills upward as pins are added.
    let left = bar.left() + PIN_ROW_INSET;
    for (index, (top, bottom)) in
        pin_bar_segments(bar.top() + 8.0, bar.height() - 16.0, pins.len()).enumerate()
    {
        let pin = pins.len() - 1 - index;
        let colour = if pin == *shown {
            palette.accent
        } else {
            palette.dim
        };
        ui.painter().rect_filled(
            Rect::from_x_y_ranges(left..=left + PIN_BAR_WIDTH, top..=bottom),
            PIN_BAR_WIDTH / 2.0,
            colour,
        );
    }
    let icon_left = left + PIN_BAR_WIDTH + 10.0;
    let icon = Rect::from_center_size(
        pos2(icon_left + PIN_ICON / 2.0, bar.center().y),
        Vec2::splat(PIN_ICON),
    );
    paint_icon(ui, Icon::Pin, icon, 14.0, palette.accent);
    let text_left = icon_left + PIN_ICON + 8.0;
    let text_width = (bar.right() - PIN_ROW_INSET - text_left).max(1.0);
    let label = line(ui, pins[*shown], regular(13.0), palette.text, text_width, 1);
    ui.painter().galley(
        pos2(text_left, bar.center().y - label.size().y / 2.0),
        label,
        palette.text,
    );
    if response.clicked() {
        *shown = (*shown + 1) % pins.len();
    }
}
