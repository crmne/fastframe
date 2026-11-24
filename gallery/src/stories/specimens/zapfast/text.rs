//! Text: the section title, marquee text and ink centring.

use std::time::Duration;

use eframe::egui;
use egui::{Color32, Rect, Sense, Stroke, UiBuilder, Vec2, pos2, vec2};
use fastframe_ui::Icon;

use super::lists::{fade_left, fade_right};
use super::{Palette, bold, medium, regular, semibold, text};
use crate::stories::{State as Gallery, Story, section};

pub(super) const SECTION_TITLE: Story = Story {
    name: "Section title",
    slug: "zapfast-section-title",
    description: "A page section's bold title with a quiet line beneath, as ZapFast heads its settings and info pages. From ZapFast, theme.rs:1444.",
    show: show_section_title,
};

pub(super) const MARQUEE: Story = Story {
    name: "Marquee text",
    slug: "zapfast-marquee",
    description: "One line that never leaves its room: too wide, it rests, eases across and back, and fades into the background wherever it is cut. From ZapFast, ui/widgets.rs:178.",
    show: show_marquee,
};

pub(super) const INK_CENTRING: Story = Story {
    name: "Ink centring",
    slug: "zapfast-ink-centring",
    description: "Centres a line by where its letters' ink sits, or a capital's, rather than by its line box, so text lines up with icons in any font. From ZapFast, ui/widgets.rs:981.",
    show: show_ink_centring,
};

// --- Section title ---------------------------------------------------------

fn show_section_title(ui: &mut egui::Ui, _state: &mut Gallery) {
    let palette = Palette::of(ui);
    section(ui, "On a settings page", |ui| {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width().min(460.0));
            for (title, subtle, rows) in [
                (
                    "Notifications",
                    "How ZapFast tells you about new messages.",
                    ["Show previews", "Play a sound"],
                ),
                (
                    "Privacy",
                    "Who sees when you were last online.",
                    ["Read receipts", "Lock the app after 5 minutes"],
                ),
            ] {
                text(ui, title, bold(17.0), palette.text);
                text(ui, subtle, regular(13.0), palette.secondary);
                ui.add_space(8.0);
                for row in rows {
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
                    ui.painter().rect_filled(rect, 8.0, palette.surface);
                    ui.painter().text(
                        rect.left_center() + vec2(14.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        row,
                        regular(14.0),
                        palette.text,
                    );
                    ui.add_space(2.0);
                }
                ui.add_space(18.0);
            }
        });
    });
}

// --- Marquee ---------------------------------------------------------------

/// How long it rests at each end before it moves.
const SCROLL_REST: f64 = 3.0;
/// Its average speed across, in points a second.
const SCROLL_SPEED: f64 = 40.0;
/// How wide the faded edge is where the text is cut.
const SCROLL_FADE: f32 = 24.0;

/// How far a line `overflow` points too wide has moved left `elapsed`
/// seconds after it appeared, and when it next needs painting.
fn scroll_offset(elapsed: f64, overflow: f32) -> (f32, Option<Duration>) {
    if overflow <= 0.0 {
        return (0.0, None);
    }
    let travel = f64::from(overflow) / SCROLL_SPEED;
    let cycle = 2.0 * (SCROLL_REST + travel);
    let phase = elapsed.max(0.0) % cycle;
    let crossing = |at: f64| {
        let t = (at / travel).clamp(0.0, 1.0);
        (t * t * (3.0 - 2.0 * t)) as f32 * overflow
    };
    let rest = |left: f64| Some(Duration::from_secs_f64(left));
    // While moving, a thirtieth of a second, as fastframe-ui paces its
    // animations; the app asks for every frame.
    let moving = Some(Duration::from_secs_f64(1.0 / 30.0));
    if phase < SCROLL_REST {
        (0.0, rest(SCROLL_REST - phase))
    } else if phase < SCROLL_REST + travel {
        (crossing(phase - SCROLL_REST), moving)
    } else if phase < 2.0 * SCROLL_REST + travel {
        (overflow, rest(2.0 * SCROLL_REST + travel - phase))
    } else {
        let back = phase - 2.0 * SCROLL_REST - travel;
        (overflow - crossing(back), moving)
    }
}

/// One line that scrolls end to end when too wide for its room, fading
/// into `background` wherever it is cut.
fn scrolling_text(
    ui: &mut egui::Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
    background: Color32,
) -> egui::Response {
    let width = ui.available_width().max(1.0);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let (rect, response) = ui.allocate_exact_size(
        vec2(galley.size().x.min(width), galley.size().y),
        Sense::hover(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), text));
    let overflow = galley.size().x - rect.width();
    // The clock starts when the text shows here, and again whenever it was
    // missing from the previous pass.
    let id = response.id.with(text);
    let now = ui.input(|input| input.time);
    let pass = ui.ctx().cumulative_pass_nr();
    let since = ui.ctx().data_mut(|data| {
        let (since, seen) = data.get_temp_mut_or(id, (now, pass));
        if *seen + 1 < pass {
            *since = now;
        }
        *seen = pass;
        *since
    });
    let (offset, repaint) = scroll_offset(now - since, overflow);
    if let Some(after) = repaint {
        ui.ctx().request_repaint_after(after);
    }
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let mut clipped = ui.new_child(
        UiBuilder::new()
            .layout(egui::Layout::top_down(egui::Align::Min))
            .max_rect(rect),
    );
    clipped.set_clip_rect(rect.intersect(ui.clip_rect()));
    clipped
        .painter()
        .galley(pos2(rect.left() - offset, rect.top()), galley, color);
    // Each edge fades in as the text starts to run past it.
    let fade = SCROLL_FADE.min(rect.width() / 3.0);
    let strength = |hidden: f32| (hidden / fade).clamp(0.0, 1.0);
    if offset > 0.0 {
        fade_left(
            &clipped,
            rect,
            fade,
            background.gamma_multiply(strength(offset)),
        );
    }
    if overflow - offset > 0.0 {
        fade_right(
            &clipped,
            rect,
            fade,
            background.gamma_multiply(strength(overflow - offset)),
        );
    }
    response
}

fn show_marquee(ui: &mut egui::Ui, _state: &mut Gallery) {
    let palette = Palette::of(ui);
    section(ui, "Too wide for its room", |ui| {
        ui.vertical(|ui| {
            for (width, words) in [
                (
                    220.0,
                    "Hill walkers: Theo, Mara, Jonas, Lena, Pia and 7 others",
                ),
                (160.0, "Voice message from Mara Quint (0:14)"),
            ] {
                let (rect, _) = ui.allocate_exact_size(vec2(width + 20.0, 34.0), Sense::hover());
                ui.painter().rect_filled(rect, 6.0, palette.panel);
                let mut child = ui.new_child(
                    UiBuilder::new()
                        .layout(egui::Layout::top_down(egui::Align::Min))
                        .max_rect(rect.shrink2(vec2(10.0, 8.0))),
                );
                scrolling_text(&mut child, words, medium(14.0), palette.text, palette.panel);
                ui.add_space(6.0);
            }
        });
    });
    section(ui, "Fits, so it holds still", |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(240.0, 34.0), Sense::hover());
        ui.painter().rect_filled(rect, 6.0, palette.panel);
        let mut child = ui.new_child(
            UiBuilder::new()
                .layout(egui::Layout::top_down(egui::Align::Min))
                .max_rect(rect.shrink2(vec2(10.0, 8.0))),
        );
        scrolling_text(
            &mut child,
            "Mara Quint",
            medium(14.0),
            palette.text,
            palette.panel,
        );
    });
    section(ui, "As a header's status line", |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(260.0, 52.0), Sense::hover());
        ui.painter().rect_filled(rect, 6.0, palette.surface);
        let mut child = ui.new_child(
            UiBuilder::new()
                .layout(egui::Layout::top_down(egui::Align::Min))
                .max_rect(rect.shrink2(vec2(12.0, 7.0))),
        );
        child.vertical(|ui| {
            text(ui, "Hill walkers", semibold(15.0), palette.text);
            scrolling_text(
                ui,
                "Theo Brandt, Mara Quint, Jonas Weber, Lena Ortiz, Pia Larsen, you",
                regular(12.5),
                palette.secondary,
                palette.surface,
            );
        });
    });
}

// --- Ink centring ----------------------------------------------------------

/// Where the ink of `galley`'s first row centres, from its top, laid out
/// from "Hy": halfway from a capital's top to a descender's bottom.
fn ink_middle(galley: &egui::Galley) -> Option<f32> {
    let row = galley.rows.first()?;
    let [capital, descender] = [row.glyphs.first()?, row.glyphs.get(1)?];
    let top = capital.pos.y + capital.uv_rect.offset.y;
    let bottom = descender.pos.y + descender.uv_rect.offset.y + descender.uv_rect.size.y;
    (!capital.uv_rect.is_nothing() && !descender.uv_rect.is_nothing())
        .then(|| row.pos.y + (top + bottom) / 2.0)
}

/// Where a capital's ink centres in `galley`'s first row, laid out from "H".
fn cap_middle(galley: &egui::Galley) -> Option<f32> {
    let row = galley.rows.first()?;
    let capital = row.glyphs.first()?;
    let top = capital.pos.y + capital.uv_rect.offset.y;
    let bottom = top + capital.uv_rect.size.y;
    (!capital.uv_rect.is_nothing()).then(|| row.pos.y + (top + bottom) / 2.0)
}

fn show_ink_centring(ui: &mut egui::Ui, _state: &mut Gallery) {
    let palette = Palette::of(ui);
    for (title, by_ink) in [("By the line box", false), ("By the ink", true)] {
        section(ui, title, |ui| {
            ui.vertical(|ui| {
                for (size, words) in [
                    (12.0, "Mute notifications"),
                    (15.0, "Starred messages"),
                    (20.0, "Hy, Ag, ÄÉ"),
                ] {
                    icon_row(ui, &palette, size, words, by_ink, false);
                }
                icon_row(ui, &palette, 13.0, "NEW", by_ink, true);
            });
        });
    }
}

/// An icon and a line beside it, centred on a shared guide either by the
/// line's box or by its ink (`cap` centres a capital instead).
fn icon_row(ui: &mut egui::Ui, palette: &Palette, size: f32, words: &str, by_ink: bool, cap: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(320.0, 40.0), Sense::hover());
    let middle = rect.center().y;
    ui.painter().hline(
        rect.x_range(),
        middle,
        Stroke::new(1.0, palette.danger.gamma_multiply(0.5)),
    );
    let icon = Rect::from_center_size(pos2(rect.left() + 12.0, middle), Vec2::splat(size + 2.0));
    Icon::Bell.paint(ui.painter(), icon, palette.accent);
    let font = regular(size);
    let color = if cap { palette.on_accent } else { palette.text };
    let galley = ui
        .painter()
        .layout_no_wrap(words.to_owned(), font.clone(), color);
    let offset = if by_ink {
        let probe = ui.painter().layout_no_wrap(
            if cap { "H" } else { "Hy" }.to_owned(),
            font,
            palette.text,
        );
        if cap {
            cap_middle(&probe)
        } else {
            ink_middle(&probe)
        }
        .unwrap_or(galley.size().y / 2.0)
    } else {
        galley.size().y / 2.0
    };
    let at = pos2(icon.right() + 10.0, middle - offset);
    if cap {
        let pill = Rect::from_min_size(at - vec2(6.0, 0.0), galley.size() + vec2(12.0, 0.0))
            .expand2(vec2(0.0, 2.0));
        ui.painter()
            .rect_filled(pill, pill.height() / 2.0, palette.accent);
    }
    ui.painter().galley(at, galley, color);
}
