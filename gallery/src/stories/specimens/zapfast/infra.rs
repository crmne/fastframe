//! Infrastructure made visible: the keyboard focus ring, and letters that
//! move through an open menu.

use eframe::egui;
use egui::{CornerRadius, Id, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use fastframe_ui::Icon;

use super::{Palette, circle_button, icon_button, medium, pill_button, regular, soft_button, text};
use crate::stories::{State as Gallery, Story, section};

pub(super) const FOCUS_RING: Story = Story {
    name: "Focus ring",
    slug: "zapfast-focus-ring",
    description: "A one-point ring around the focused control only after keyboard use, inside the control so layout never moves, flipped to the text-on-accent colour on an accent fill, and scrolled into view once. From ZapFast, ui/mod.rs:470 and theme.rs:1263.",
    show: show_focus_ring,
};

pub(super) const MENU_TYPEAHEAD: Story = Story {
    name: "Menu type-ahead",
    slug: "zapfast-menu-typeahead",
    description: "In an open menu, a typed letter moves focus to the next row starting with it, wrapping and skipping disabled rows, and the keys go to no one else; the menu is as wide as its widest row. From ZapFast, ui/widgets.rs:825 and :508.",
    show: show_menu_typeahead,
};

/// What the infrastructure specimens keep between frames.
#[derive(Default)]
pub(super) struct State {
    /// Whether focus last moved by keyboard.
    keyboard: bool,
    /// The outlines the controls registered this frame: id, rect, radius,
    /// and whether the control is filled with the accent.
    outlines: Vec<(Id, Rect, f32, bool)>,
    /// The menu rows drawn last frame, and the letter each starts with.
    rows: Vec<(Id, Option<char>)>,
    chosen: Option<usize>,
    field: String,
}

// --- Focus ring ------------------------------------------------------------

fn show_focus_ring(ui: &mut egui::Ui, state: &mut Gallery) {
    let state = &mut state.specimens.zapfast.infra;
    let palette = Palette::of(ui);
    // Tab turns the ring on; pressing the pointer turns it off.
    let (tab, pressed) = ui.input(|input| {
        (
            input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Key {
                        key: egui::Key::Tab,
                        pressed: true,
                        ..
                    }
                )
            }),
            input.pointer.any_pressed(),
        )
    });
    if tab {
        state.keyboard = true;
    } else if pressed {
        state.keyboard = false;
    }
    state.outlines.clear();
    section(ui, "Press Tab to walk the controls", |ui| {
        let r = icon_button(
            ui,
            Icon::Search,
            18.0,
            palette.secondary,
            palette.text,
            "Search",
        );
        state.outlines.push((r.id, r.rect, 4.0, false));
        let r = icon_button(
            ui,
            Icon::Settings,
            18.0,
            palette.secondary,
            palette.text,
            "Settings",
        );
        state.outlines.push((r.id, r.rect, 4.0, false));
        let r = soft_button(ui, &palette, Some(Icon::Star), "Starred", false);
        state
            .outlines
            .push((r.id, r.rect, r.rect.height() / 2.0, false));
        let r = pill_button(ui, &palette, "Cancel", false);
        state
            .outlines
            .push((r.id, r.rect, r.rect.height() / 2.0, false));
        let r = pill_button(ui, &palette, "Send", true);
        state
            .outlines
            .push((r.id, r.rect, r.rect.height() / 2.0, true));
        let r = circle_button(
            ui,
            Icon::ArrowUp,
            36.0,
            (palette.accent, palette.accent_hover),
            palette.on_accent,
            "Send",
        );
        state.outlines.push((r.id, r.rect, 18.0, true));
        ui.add(
            egui::TextEdit::singleline(&mut state.field)
                .hint_text("Text fields keep egui's own stroke")
                .desired_width(240.0),
        );
    });
    section(ui, "Focus scrolls into view once", |ui| {
        let (frame, _) = ui.allocate_exact_size(vec2(280.0, 150.0), Sense::hover());
        ui.painter().rect_filled(frame, 8.0, palette.panel);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .layout(egui::Layout::top_down(egui::Align::Min))
                .max_rect(frame.shrink(6.0)),
        );
        egui::ScrollArea::vertical()
            .id_salt("zapfast-focus-list")
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                for name in [
                    "Mara Quint",
                    "Hill walkers",
                    "Jonas Weber",
                    "Lena Ortiz",
                    "Book club",
                    "Pia Larsen",
                    "Theo Brandt",
                    "Choir",
                ] {
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
                    response
                        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                    if state.keyboard && response.gained_focus() {
                        let mut target = response.clone();
                        target.rect = target.rect.expand(4.0);
                        target.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
                    }
                    if response.hovered() {
                        ui.painter().rect_filled(rect, 6.0, palette.surface_hover);
                    }
                    ui.painter().text(
                        rect.left_center() + vec2(10.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        name,
                        regular(14.0),
                        palette.text,
                    );
                    state.outlines.push((response.id, rect, 6.0, false));
                }
            });
    });
    ui.add_space(4.0);
    text(
        ui,
        if state.keyboard {
            "Keyboard focus: the ring shows."
        } else {
            "Pointer: no ring until Tab."
        },
        medium(12.5),
        palette.secondary,
    );
    // The ring, in the focused control's own layer.
    let Some(focused) = ui.memory(egui::Memory::focused) else {
        return;
    };
    if !state.keyboard {
        return;
    }
    if let Some(&(_, rect, radius, on_accent)) =
        state.outlines.iter().find(|(id, ..)| *id == focused)
    {
        let color = if on_accent {
            palette.on_accent
        } else {
            palette.accent
        };
        ui.painter()
            .rect_stroke(rect, radius, Stroke::new(1.0, color), StrokeKind::Inside);
    }
}

// --- Menu type-ahead -------------------------------------------------------

const CITIES: [(&str, bool); 14] = [
    ("Amsterdam", true),
    ("Antwerp", true),
    ("Athens", true),
    ("Barcelona", true),
    ("Bergen", true),
    ("Berlin", true),
    ("Bern (no flights)", false),
    ("Bologna", true),
    ("Bordeaux", true),
    ("Copenhagen", true),
    ("Cork", true),
    ("Dublin", true),
    ("Dubrovnik", true),
    ("Edinburgh", true),
];

/// Folds a letter for matching: lower case, and Arabic alef forms to alef.
fn fold_letter(letter: char) -> char {
    match letter {
        '\u{623}' | '\u{625}' | '\u{622}' | '\u{671}' => '\u{627}',
        _ => letter.to_lowercase().next().unwrap_or(letter),
    }
}

/// The next row after `from` starting with `typed`, wrapping.
fn next_with_letter(
    letters: &[(Id, Option<char>)],
    from: Option<usize>,
    typed: char,
) -> Option<usize> {
    if !typed.is_alphanumeric() || letters.is_empty() {
        return None;
    }
    let typed = fold_letter(typed);
    let start = from.map_or(0, |from| from + 1);
    (0..letters.len())
        .map(|step| (start + step) % letters.len())
        .find(|&index| letters[index].1 == Some(typed))
}

/// Takes this frame's typed letters, and the presses that typed them.
fn take_typed(input: &mut egui::InputState, typed: &mut Vec<char>) {
    input.events.retain(|event| match event {
        egui::Event::Text(text) if !text.trim().is_empty() => {
            typed.extend(text.chars().filter(|letter| !letter.is_whitespace()));
            false
        }
        _ => true,
    });
    if !typed.is_empty() {
        input.events.retain(|event| {
            !matches!(
                event,
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if !matches!(key, egui::Key::ArrowDown | egui::Key::ArrowLeft | egui::Key::ArrowRight | egui::Key::ArrowUp)
                    && key.symbol_or_name().chars().count() == 1
                    && !(modifiers.ctrl || modifiers.command || modifiers.mac_cmd || modifiers.alt)
            )
        });
    }
}

fn show_menu_typeahead(ui: &mut egui::Ui, state: &mut Gallery) {
    let state = &mut state.specimens.zapfast.infra;
    let palette = Palette::of(ui);
    // First, before anything reads the keys: move by letter in the menu.
    if let Some(focused) = ui.memory(egui::Memory::focused)
        && let Some(at) = state.rows.iter().position(|(id, _)| *id == focused)
    {
        let mut typed = Vec::new();
        ui.input_mut(|input| take_typed(input, &mut typed));
        let mut at = Some(at);
        for letter in typed {
            if let Some(found) = next_with_letter(&state.rows, at, letter) {
                at = Some(found);
            }
        }
        if let Some((id, _)) = at.and_then(|at| state.rows.get(at))
            && *id != focused
        {
            ui.memory_mut(|memory| memory.request_focus(*id));
        }
    }
    section(ui, "Open the menu, then type a letter (b, b, b...)", |ui| {
        let button = soft_button(ui, &palette, Some(Icon::Globe), "Destination", false);
        let width = {
            let widest = CITIES
                .iter()
                .map(|(label, _)| {
                    ui.painter()
                        .layout_no_wrap((*label).to_owned(), regular(13.5), palette.text)
                        .size()
                        .x
                })
                .fold(0.0, f32::max);
            widest + 26.0 + 20.0 + 2.0 * (6.0 + 1.0)
        };
        let popup = egui::Popup::menu(&button).width(width).frame(
            egui::Frame::new()
                .fill(palette.overlay)
                .stroke(Stroke::new(1.0, palette.outline))
                .corner_radius(CornerRadius::same(super::RADIUS))
                .inner_margin(egui::Margin::same(6))
                .shadow(palette.float_shadow()),
        );
        let opened_now = button.clicked();
        let shown = popup.show(|ui| {
            state.rows.clear();
            for (index, (label, enabled)) in CITIES.iter().enumerate() {
                let response = menu_row(ui, &palette, label, *enabled, state.chosen == Some(index));
                if *enabled {
                    state
                        .rows
                        .push((response.id, label.chars().next().map(fold_letter)));
                    if opened_now && state.rows.len() == 1 {
                        response.request_focus();
                    }
                }
                if response.clicked() && *enabled {
                    state.chosen = Some(index);
                    ui.close();
                }
            }
        });
        if shown.is_none() {
            state.rows.clear();
        }
        text(
            ui,
            match state.chosen {
                Some(index) => CITIES[index].0,
                None => "Nothing chosen",
            },
            regular(13.0),
            palette.secondary,
        );
    });
}

/// A 28-point menu row: a check slot, the label, the hover card; a
/// disabled row stays readable in the dim colour and takes no focus.
fn menu_row(
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    enabled: bool,
    checked: bool,
) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, 28.0),
        if enabled {
            Sense::click()
        } else {
            Sense::CLICK
        },
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    if ui.is_rect_visible(rect) {
        if (response.hovered() || response.has_focus()) && enabled {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), palette.surface_hover);
        }
        let color = if enabled { palette.text } else { palette.dim };
        if checked {
            Icon::Check.paint(
                ui.painter(),
                Rect::from_center_size(
                    pos2(rect.left() + 18.0, rect.center().y),
                    Vec2::splat(16.0),
                ),
                palette.accent,
            );
        }
        ui.painter().text(
            pos2(rect.left() + 36.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            regular(13.5),
            color,
        );
    }
    response
}
