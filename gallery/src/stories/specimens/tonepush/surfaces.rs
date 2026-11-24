//! Heads, captions, cards, the waveform, size tiers, baseline alignment,
//! the paint primitives, the dotted board and the paced spinner, from
//! TonePush.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use fastframe_ui::{Button, Icon};

use super::kit::{self, Tokens, alpha, mix};
use super::paint;
use crate::stories::{Story, section};

pub(crate) const WAVEFORM: Story = Story {
    name: "Waveform",
    slug: "tonepush-waveform",
    description: "An impulse response drawn as a peak-normalised line over a centre line. From TonePush, pro/libraries.rs:1343.",
    show: show_waveform,
};

pub(crate) const CAPTION: Story = Story {
    name: "Section caption",
    slug: "tonepush-caption",
    description: "Small capitals spaced +0.07 em in the muted ink, alone, on a hairline that bleeds past the margins, or in a card. From TonePush, theme/widgets.rs:1219, library_view.rs:171 and pane.rs:1052.",
    show: show_caption,
};

pub(crate) const PAGE_HEAD: Story = Story {
    name: "Page head",
    slug: "tonepush-page-head",
    description: "A page's icon well, title and subtitle with controls laid out right to left that the title gives way to; the smaller lens head and a section head with an aside. From TonePush, shell.rs:1481, pane.rs:978 and pages.rs:107.",
    show: show_page_head,
};

pub(crate) const CALLOUT: Story = Story {
    name: "Call-out card",
    slug: "tonepush-callout-card",
    description: "An accent-tinted card with an icon, a title, a line and Cancel while something waits for a target, and quiet fact cards with a caption, a strong line and a quiet one. From TonePush, shell.rs:502 and pro/firmware.rs:2116.",
    show: show_callout,
};

pub(crate) const TIERS: Story = Story {
    name: "Size tiers",
    slug: "tonepush-tiers",
    description: "S, M and L by window width (up to 1100, from 1800), and pick(s, m, l) to size knobs, tiles and labels per tier. From TonePush, theme/mod.rs:482.",
    show: show_tiers,
};

pub(crate) const BASELINE: Story = Story {
    name: "Baseline alignment",
    slug: "tonepush-baseline",
    description: "A smaller hint or unit set on the label's baseline rather than centred on its own, so \"Save Ctrl+S\" and \"120.0 BPM\" read as one line. From TonePush, theme/widgets.rs:23 and shell.rs:1066.",
    show: show_baseline,
};

pub(crate) const PAINT: Story = Story {
    name: "Paint primitives",
    slug: "tonepush-paint",
    description: "Rounded-rect gradients with exact stops, horizontal fades, gradient and radial circles, dashed outlines, round-cap arcs and lines, and the one soft glow. From TonePush, theme/paint.rs:66-295.",
    show: show_paint,
};

pub(crate) const DOTS: Story = Story {
    name: "Dotted surface",
    slug: "tonepush-dots",
    description: "The chain board's background: one dot on a 16 point grid, in one mesh. From TonePush, theme/paint.rs:271.",
    show: show_dots,
};

pub(crate) const PACED_SPINNER: Story = Story {
    name: "Paced spinner",
    slug: "tonepush-paced-spinner",
    description: "A busy arc that asks for a frame every 33 ms instead of every frame, so drivers that ignore vsync cannot burn a core. From TonePush, theme/legacy.rs:21 and shell.rs:933.",
    show: show_spinner,
};

/// What these specimens hold between frames.
pub(crate) struct State {
    waves: [Vec<f32>; 3],
    width: f32,
    sending: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            waves: [
                impulse(1, 600, 0.012, 0.0),
                impulse(7, 600, 0.004, 0.3),
                impulse(13, 600, 0.025, 0.6),
            ],
            width: 1280.0,
            sending: true,
        }
    }
}

/// A made-up impulse response: a click, then noise decaying at `decay` per
/// sample, with an early reflection `echo` of the way in.
fn impulse(seed: u32, len: usize, decay: f32, echo: f32) -> Vec<f32> {
    let mut x = seed.wrapping_mul(2_654_435_761).max(1);
    let mut noise = move || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    };
    (0..len)
        .map(|i| {
            let t = i as f32;
            let tail = noise() * (-t * decay).exp();
            let click = if i < 3 { 1.0 - t * 0.4 } else { 0.0 };
            let reflection = if echo > 0.0 && i == (len as f32 * echo * 0.1) as usize {
                0.6
            } else {
                0.0
            };
            click + tail * 0.7 + reflection
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Waveform

/// An impulse response's shape, as a line (pro/libraries.rs:1343).
fn waveform(ui: &mut Ui, wave: &[f32], colour: Color32) {
    let t = Tokens::of(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 48.0), Sense::hover());
    let painter = ui.painter();
    let mid = rect.center().y;
    painter.hline(rect.x_range(), mid, Stroke::new(1.0, t.line));
    if wave.len() < 2 {
        return;
    }
    let peak = wave
        .iter()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
        .max(f32::EPSILON);
    let step = rect.width() / (wave.len() - 1) as f32;
    let points: Vec<Pos2> = wave
        .iter()
        .enumerate()
        .map(|(index, sample)| {
            Pos2::new(
                rect.left() + index as f32 * step,
                mid - sample / peak * (rect.height() / 2.0 - 2.0),
            )
        })
        .collect();
    painter.add(egui::Shape::line(points, Stroke::new(1.4, colour)));
}

fn show_waveform(ui: &mut Ui, state: &mut crate::stories::State) {
    let state = &state.specimens.tonepush.surfaces;
    let t = Tokens::of(ui);
    section(ui, "Impulse responses", |ui| {
        kit::column(ui, 560.0, |ui| {
            for (wave, (name, category)) in
                state
                    .waves
                    .iter()
                    .zip([("Small Room", 4), ("Hall Plate", 3), ("Tight Cab", 0)])
            {
                kit::caption(ui, name);
                waveform(ui, wave, t.categories[category]);
                ui.add_space(6.0);
            }
        });
    });
    section(ui, "Narrow", |ui| {
        kit::column(ui, 200.0, |ui| {
            waveform(ui, &state.waves[0], t.categories[5])
        });
    });
    section(ui, "Nothing loaded", |ui| {
        kit::column(ui, 320.0, |ui| waveform(ui, &[], t.categories[5]));
    });
}

// ---------------------------------------------------------------------------
// Captions

/// A caption between the sections of an inspector, with the hairline above
/// bleeding 16 points past the margins (library_view.rs:171).
fn ruled_section(ui: &mut Ui, caption: &str) {
    let t = Tokens::of(ui);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 40.0), Sense::hover());
    ui.painter().hline(
        (rect.left() - 16.0)..=(rect.right() + 16.0),
        rect.top() + 0.5,
        Stroke::new(1.0, t.line),
    );
    let galley = ui.painter().layout_job(kit::spaced(
        &caption.to_uppercase(),
        kit::semibold(kit::CAPTION),
        t.muted,
        0.07,
    ));
    let height = galley.size().y;
    ui.painter().galley(
        Pos2::new(rect.left(), rect.bottom() - 6.0 - height),
        galley,
        Color32::PLACEHOLDER,
    );
}

/// A caption between the sections of a card, its rule optional
/// (pane.rs:1052).
fn section_caption(ui: &mut Ui, text: &str, rule: bool) {
    let t = Tokens::of(ui);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(width, if rule { 34.0 } else { 30.0 }),
        Sense::hover(),
    );
    if rule {
        ui.painter()
            .hline(rect.x_range(), rect.top() + 4.0, Stroke::new(1.0, t.line));
    }
    let galley = ui.painter().layout_job(kit::spaced(
        &text.to_uppercase(),
        kit::semibold(kit::CAPTION),
        t.muted,
        0.07,
    ));
    let height = galley.size().y;
    ui.painter().galley(
        Pos2::new(rect.left() + 14.0, rect.bottom() - 6.0 - height),
        galley,
        Color32::PLACEHOLDER,
    );
}

fn key_value(ui: &mut Ui, key: &str, value: &str) {
    let t = Tokens::of(ui);
    let (place, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
    let k = kit::galley(ui, key, kit::regular(kit::SECONDARY), t.muted);
    kit::paint_line(ui, k, place.left(), place.center().y);
    let v = kit::galley(ui, value, kit::regular(kit::BODY), t.text);
    kit::paint_line(ui, v, place.left() + 100.0, place.center().y);
}

fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let t = Tokens::of(ui);
    egui::Frame::new()
        .fill(t.panel)
        .stroke(Stroke::new(1.0, t.line))
        .corner_radius(CornerRadius::same(14))
        .show(ui, add);
}

fn show_caption(ui: &mut Ui, _state: &mut crate::stories::State) {
    section(ui, "Alone", |ui| {
        kit::caption(ui, "Presets");
        kit::caption(ui, "Signal chain");
        kit::caption(ui, "Footswitches");
    });
    section(ui, "On a hairline, in an inspector", |ui| {
        kit::column(ui, 360.0, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            key_value(ui, "Name", "Glass Lead");
            key_value(ui, "Author", "Ana Ruiz");
            ruled_section(ui, "Where it lives");
            key_value(ui, "On the pedal", "01A");
            key_value(ui, "In setlists", "Spring Tour");
        });
    });
    section(ui, "In a card, with and without the rule", |ui| {
        kit::column(ui, 360.0, |ui| {
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                section_caption(ui, "Controls", false);
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    kit::label(
                        ui,
                        "Gain, Bass, Mid, Treble",
                        kit::regular(kit::BODY),
                        Tokens::of(ui).text_soft,
                    );
                });
                section_caption(ui, "Snapshots", true);
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    kit::label(
                        ui,
                        "Verse, Chorus, Solo",
                        kit::regular(kit::BODY),
                        Tokens::of(ui).text_soft,
                    );
                });
                ui.add_space(12.0);
            });
        });
    });
}

// ---------------------------------------------------------------------------
// Heads

/// A page's head (shell.rs:1481): an optional icon well, the title and a
/// line under it, and controls laid out right to left.
fn page_head(
    ui: &mut Ui,
    icon: Option<Icon>,
    title: &str,
    subtitle: &str,
    right: impl FnOnce(&mut Ui),
) {
    let t = Tokens::of(ui);
    let width = ui.available_width();
    let height = if icon.is_some() { 78.0 } else { 62.0 };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + 20.0, rect.top() + 18.0),
        Pos2::new(rect.right() - 16.0, rect.bottom() - 14.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .id_salt(("tonepush-page-head", title))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 12.0;
    right(&mut child);
    let controls = child.min_rect();
    let room_right = if controls.width() > 0.0 {
        controls.left() - 12.0
    } else {
        inner.right()
    };
    let mut x = inner.left();
    let y = inner.center().y;
    if let Some(icon) = icon {
        let well = Rect::from_min_size(Pos2::new(x, y - 20.0), Vec2::splat(40.0));
        ui.painter().rect(
            well,
            CornerRadius::same(11),
            t.raised,
            Stroke::new(1.0, t.line_strong),
            StrokeKind::Inside,
        );
        kit::paint_icon(ui, icon, well.center(), 20.0, t.text_soft);
        x = well.right() + 12.0;
    }
    let mut job = kit::spaced(title, kit::semibold(kit::PAGE_TITLE), t.text, -0.02);
    job.wrap = egui::text::TextWrapping {
        max_width: (room_right - x).max(40.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let title = ui.painter().layout_job(job);
    if subtitle.is_empty() {
        kit::paint_line(ui, title, x, y);
    } else {
        kit::paint_line(ui, title, x, y - 9.0);
        let sub = kit::elided(ui, subtitle, kit::regular(12.5), t.muted, room_right - x);
        kit::paint_line(ui, sub, x, y + 12.0);
    }
}

/// A head over a lens (pane.rs:978): its title, a line under it, and
/// controls at the right.
fn lens_head(ui: &mut Ui, title: &str, subtitle: &str, right: impl FnOnce(&mut Ui)) {
    let t = Tokens::of(ui);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 64.0), Sense::hover());
    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + 20.0, rect.top() + 14.0),
        Pos2::new(rect.right() - 16.0, rect.bottom() - 10.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .id_salt(("tonepush-lens-head", title))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 12.0;
    right(&mut child);
    let room = (child.min_rect().left() - 16.0 - inner.left()).max(60.0);
    let heading = kit::title_galley(ui, title, kit::BLOCK_NAME, t.text, room);
    kit::paint_line(ui, heading, inner.left(), inner.top() + 10.5);
    let line = kit::elided(ui, subtitle, kit::regular(kit::SECONDARY), t.muted, room);
    kit::paint_line(ui, line, inner.left(), inner.top() + 29.0);
}

/// A section's caption with something quieter beside it, and its actions
/// at the right (pages.rs:107); the aside is elided to the room left.
fn section_head(ui: &mut Ui, caption: &str, aside: &str, actions: impl FnOnce(&mut Ui)) {
    let t = Tokens::of(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover());
    let used = ui
        .scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                actions(ui);
            },
        )
        .response
        .rect;
    let caption = ui.painter().layout_job(kit::spaced(
        &caption.to_uppercase(),
        kit::semibold(kit::CAPTION),
        t.muted,
        0.07,
    ));
    let width = caption.size().x;
    kit::paint_line(ui, caption, rect.left(), rect.center().y);
    if !aside.is_empty() {
        let room = used.left().min(rect.right()) - (rect.left() + width + 10.0) - 8.0;
        let aside = kit::elided(ui, aside, kit::regular(12.0), t.muted, room);
        kit::paint_line(ui, aside, rect.left() + width + 10.0, rect.center().y);
    }
    ui.add_space(4.0);
}

fn show_page_head(ui: &mut Ui, _state: &mut crate::stories::State) {
    section(ui, "Page head with an icon", |ui| {
        kit::column(ui, 760.0, |ui| {
            page_head(
                ui,
                Some(Icon::Folder),
                "Library",
                "248 tones, 12 setlists, backed up 2 days ago",
                |ui| {
                    ui.add(Button::primary("New setlist").small());
                    ui.add(Button::new("Import").small());
                },
            );
        });
    });
    section(ui, "Without an icon or a subtitle", |ui| {
        kit::column(ui, 760.0, |ui| {
            page_head(ui, None, "Settings", "", |ui| {
                ui.add(Button::ghost("Reset").small());
            });
        });
    });
    section(ui, "Narrow: the title gives way to the controls", |ui| {
        kit::column(ui, 380.0, |ui| {
            page_head(
                ui,
                Some(Icon::Settings),
                "Global settings for the pedal",
                "Ins, outs, footswitches and the display",
                |ui| {
                    ui.add(Button::primary("Send").small());
                    ui.add(Button::new("Revert").small());
                },
            );
        });
    });
    section(ui, "Lens head", |ui| {
        kit::column(ui, 560.0, |ui| {
            lens_head(ui, "Plate Verb", "Reverb, after the amp, stereo", |ui| {
                ui.add(Button::ghost("Bypass").small());
            });
        });
    });
    section(ui, "Section head with an aside and actions", |ui| {
        kit::column(ui, 560.0, |ui| {
            section_head(ui, "Setlists", "12, the newest first", |ui| {
                ui.add(Button::ghost("Sort").small());
                ui.add(Button::new("New").small());
            });
        });
        kit::column(ui, 300.0, |ui| {
            section_head(
                ui,
                "Setlists",
                "12 setlists, the newest first, two shared",
                |ui| {
                    ui.add(Button::new("New").small());
                },
            );
        });
    });
}

// ---------------------------------------------------------------------------
// Call-out and fact cards

/// The accent card above a list while a tone waits for a slot
/// (shell.rs:502). Returns whether Cancel was pressed.
fn sending_card(ui: &mut Ui, name: &str) -> bool {
    let t = Tokens::of(ui);
    let mut cancel = false;
    let width = ui.available_width();
    egui::Frame::new()
        .fill(t.accent_soft)
        .stroke(Stroke::new(1.0, t.accent_line))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(10, 9))
        .show(ui, |ui| {
            ui.set_width(width - 22.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 2.0);
                let (icon, _) = ui.allocate_exact_size(Vec2::new(14.0, 16.0), Sense::hover());
                kit::paint_icon(ui, Icon::Download, icon.center(), 14.0, t.text);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let title = format!("Choose a slot for {name}.");
                    kit::wrapped(ui, &title, kit::semibold(12.0), t.text);
                    kit::wrapped(
                        ui,
                        "Free slots are lit; a used one says what it replaces. Esc cancels.",
                        kit::regular(12.0),
                        t.text_soft,
                    );
                    ui.add_space(4.0);
                    cancel = ui.add(Button::ghost("Cancel").small()).clicked();
                });
            });
        });
    cancel
}

/// A card of facts (pro/firmware.rs:2116): a caption, a strong line and a
/// quiet one, and a folder button on the backup's.
fn fact_card(ui: &mut Ui, caption: &str, strong: &str, quiet: &str, folder: bool) -> bool {
    let t = Tokens::of(ui);
    let mut show = false;
    egui::Frame::new()
        .fill(t.bg)
        .stroke(Stroke::new(1.0, t.line))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            kit::caption(ui, caption);
            ui.add_space(4.0);
            kit::label_truncated(ui, strong, kit::semibold(13.0), t.text);
            kit::label_truncated(ui, quiet, kit::regular(12.0), t.muted);
            if folder {
                ui.add_space(6.0);
                show = ui.add(Button::ghost("Show in folder").small()).clicked();
            }
        });
    show
}

fn show_callout(ui: &mut Ui, state: &mut crate::stories::State) {
    let state = &mut state.specimens.tonepush.surfaces;
    section(ui, "Waiting for a target", |ui| {
        kit::column(ui, 300.0, |ui| {
            if state.sending {
                if sending_card(ui, "Glass Lead") {
                    state.sending = false;
                }
            } else if ui.add(Button::new("Send Glass Lead").small()).clicked() {
                state.sending = true;
            }
        });
    });
    section(ui, "Fact cards", |ui| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for (caption, strong, quiet, folder) in [
                (
                    "Your backup",
                    "Backup 14 March.tpb",
                    "1,024 presets, 3.2 MB",
                    true,
                ),
                ("Firmware", "Version 4.2.0", "Released 2 weeks ago", false),
                (
                    "The pedal",
                    "Stomp, serial 0042",
                    "Connected over USB",
                    false,
                ),
            ] {
                kit::column(ui, 220.0, |ui| {
                    fact_card(ui, caption, strong, quiet, folder);
                });
            }
        });
    });
}

// ---------------------------------------------------------------------------
// Size tiers

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tier {
    S,
    M,
    L,
}

impl Tier {
    fn of(width: f32) -> Tier {
        if width <= 1100.0 {
            Tier::S
        } else if width >= 1800.0 {
            Tier::L
        } else {
            Tier::M
        }
    }

    fn pick<T>(self, s: T, m: T, l: T) -> T {
        match self {
            Tier::S => s,
            Tier::M => m,
            Tier::L => l,
        }
    }
}

fn show_tiers(ui: &mut Ui, state: &mut crate::stories::State) {
    let state = &mut state.specimens.tonepush.surfaces;
    let t = Tokens::of(ui);
    let window = ui.ctx().content_rect().width();
    section(ui, "Window width", |ui| {
        kit::column(ui, 560.0, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add(fastframe_ui::Slider::new(&mut state.width, 800.0..=2200.0).step(10.0));
            let tier = Tier::of(state.width);
            let line = format!(
                "{:.0} points wide is tier {}. This window, {:.0} wide, is tier {}.",
                state.width,
                tier.pick("S", "M", "L"),
                window,
                Tier::of(window).pick("S", "M", "L"),
            );
            kit::label(ui, &line, kit::regular(12.5), t.text_soft);
        });
    });
    let tier = Tier::of(state.width);
    section(ui, "What pick(s, m, l) sizes", |ui| {
        let tile = tier.pick(
            Vec2::new(80.0, 92.0),
            Vec2::new(96.0, 108.0),
            Vec2::new(116.0, 128.0),
        );
        let knob = tier.pick(28.0, 36.0, 44.0);
        for (i, (long, short)) in [
            ("Analog Chorus", "Chorus"),
            ("Plate Reverb", "Plate"),
            ("Tube Screamer", "Screamer"),
        ]
        .into_iter()
        .enumerate()
        {
            let colour = t.categories[[3, 5, 0][i]];
            let (rect, _) = ui.allocate_exact_size(tile, Sense::hover());
            ui.painter().rect(
                rect,
                CornerRadius::same(12),
                mix(t.panel, colour, 0.14),
                Stroke::new(1.0, alpha(colour, 0.6)),
                StrokeKind::Inside,
            );
            let name = tier.pick(short, long, long);
            let galley = kit::elided(ui, name, kit::medium(12.0), t.text, rect.width() - 12.0);
            kit::paint_line(ui, galley, rect.left() + 8.0, rect.top() + 14.0);
            let centre = Pos2::new(rect.center().x, rect.bottom() - knob / 2.0 - 10.0);
            paint::arc(
                ui.painter(),
                centre,
                knob / 2.0 - 2.5,
                std::f32::consts::PI * 0.75,
                std::f32::consts::PI * 1.5,
                Stroke::new(2.5, t.line_strong),
            );
            paint::gradient_circle(
                ui.painter(),
                centre,
                knob / 2.0 - 8.0,
                t.knob_top,
                t.knob_bottom,
            );
        }
        let note = format!(
            "Tiles {:.0} by {:.0}, knobs {:.0}, {} labels.",
            tile.x,
            tile.y,
            knob,
            tier.pick("short", "full", "full")
        );
        kit::label(ui, &note, kit::regular(12.0), t.muted);
    });
}

// ---------------------------------------------------------------------------
// Baseline alignment

/// A smaller hint after a label, on the label's baseline rather than
/// centred on its own (theme/widgets.rs:33).
fn hint_pair(ui: &mut Ui, label: &str, hint: &str, on_baseline: bool, unit_font: bool) {
    let t = Tokens::of(ui);
    let (label, hint) = if unit_font {
        (
            kit::title_galley(ui, label, 16.0, t.text, 200.0),
            ui.painter()
                .layout_job(kit::spaced(hint, kit::semibold(11.0), t.muted, 0.04)),
        )
    } else {
        (
            kit::galley(ui, label, kit::medium(kit::BODY), t.text),
            kit::galley(ui, hint, kit::regular(11.0), t.muted),
        )
    };
    let gap = 6.0;
    let size = Vec2::new(label.size().x + gap + hint.size().x + 24.0, 30.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        t.raised,
        Stroke::new(1.0, t.line_strong),
        StrokeKind::Inside,
    );
    let centre_y = rect.center().y;
    let left = rect.left() + 12.0;
    let label_top = centre_y - label.size().y / 2.0;
    let label_baseline = label_top + kit::baseline_of(&label);
    let hint_left = left + label.size().x + gap;
    let hint_top = if on_baseline {
        label_baseline - kit::baseline_of(&hint)
    } else {
        centre_y - hint.size().y / 2.0
    };
    // The baseline, faintly, so the difference shows.
    ui.painter().hline(
        (rect.left() + 6.0)..=(rect.right() - 6.0),
        label_baseline,
        Stroke::new(1.0, alpha(t.danger, 0.35)),
    );
    ui.painter()
        .galley(Pos2::new(left, label_top), label, Color32::PLACEHOLDER);
    ui.painter()
        .galley(Pos2::new(hint_left, hint_top), hint, Color32::PLACEHOLDER);
}

fn show_baseline(ui: &mut Ui, _state: &mut crate::stories::State) {
    let t = Tokens::of(ui);
    section(ui, "On the baseline (TonePush)", |ui| {
        hint_pair(ui, "Save", "Ctrl+S", true, false);
        hint_pair(ui, "Send to pedal", "Ctrl+Enter", true, false);
        hint_pair(ui, "120.0", "BPM", true, true);
    });
    section(ui, "Centred on its own, for comparison", |ui| {
        hint_pair(ui, "Save", "Ctrl+S", false, false);
        hint_pair(ui, "Send to pedal", "Ctrl+Enter", false, false);
        hint_pair(ui, "120.0", "BPM", false, true);
        kit::label(
            ui,
            "The faint red line is the label's baseline.",
            kit::regular(12.0),
            t.muted,
        );
    });
}

// ---------------------------------------------------------------------------
// Paint primitives

fn cell(ui: &mut Ui, title: &str, paint: impl FnOnce(&egui::Painter, Rect)) {
    ui.vertical(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(120.0, 90.0), Sense::hover());
        paint(ui.painter(), rect);
        kit::label(ui, title, kit::regular(12.0), Tokens::of(ui).muted);
    });
}

fn show_paint(ui: &mut Ui, _state: &mut crate::stories::State) {
    let t = Tokens::of(ui);
    let red = t.categories[0];
    let blue = t.categories[3];
    section(ui, "Gradients", |ui| {
        cell(ui, "Primary button", |painter, rect| {
            let button = Rect::from_center_size(rect.center(), Vec2::new(110.0, 32.0));
            paint::glow(
                painter,
                button,
                8.0,
                Vec2::new(0.0, 4.0),
                14.0,
                0.0,
                alpha(t.accent, 0.35),
            );
            paint::gradient_rect(
                painter,
                button,
                8.0,
                &[(0.0, t.accent_bright), (1.0, t.accent)],
            );
        });
        cell(ui, "Tile wash to 72%", |painter, rect| {
            let tile = rect.shrink(6.0);
            painter.rect_filled(tile, CornerRadius::same(12), t.panel);
            paint::gradient_rect(
                painter,
                tile,
                12.0,
                &[(0.0, alpha(red, 0.28)), (0.72, alpha(red, 0.0))],
            );
            painter.rect_stroke(
                tile,
                CornerRadius::same(12),
                Stroke::new(1.0, alpha(red, 0.6)),
                StrokeKind::Inside,
            );
        });
        cell(ui, "Horizontal fade", |painter, rect| {
            let row = Rect::from_center_size(rect.center(), Vec2::new(116.0, 26.0));
            paint::gradient_rect_horizontal(
                painter,
                row,
                &[(0.0, blue), (0.6, blue), (1.0, alpha(blue, 0.0))],
            );
        });
        cell(ui, "Knob face", |painter, rect| {
            paint::gradient_circle(painter, rect.center(), 26.0, t.knob_top, t.knob_bottom);
            painter.circle_stroke(rect.center(), 26.0, Stroke::new(1.0, t.knob_edge));
        });
        cell(ui, "Stomp button", |painter, rect| {
            paint::radial_circle(
                painter,
                rect.center(),
                26.0,
                t.switch_top,
                t.switch_bottom,
                0.35,
            );
            painter.circle_stroke(rect.center(), 26.0, Stroke::new(1.0, t.line_strong));
        });
    });
    section(ui, "Dashes, arcs and lines", |ui| {
        cell(ui, "Dashed slot", |painter, rect| {
            paint::dashed_rect(
                painter,
                rect.shrink(8.0),
                11.0,
                Stroke::new(1.5, t.faint),
                5.0,
                4.0,
            );
        });
        cell(ui, "Dashed ring", |painter, rect| {
            paint::dashed_circle(
                painter,
                rect.center(),
                26.0,
                Stroke::new(1.5, t.faint),
                3.0,
                3.0,
            );
        });
        cell(ui, "Round-cap arc", |painter, rect| {
            paint::arc(
                painter,
                rect.center(),
                28.0,
                std::f32::consts::PI * 0.75,
                std::f32::consts::PI * 1.5,
                Stroke::new(3.0, t.line_strong),
            );
            paint::arc(
                painter,
                rect.center(),
                28.0,
                std::f32::consts::PI * 0.75,
                std::f32::consts::PI * 0.9,
                Stroke::new(3.0, red),
            );
        });
        cell(ui, "Round-cap line", |painter, rect| {
            paint::rounded_line(
                painter,
                rect.left_center() + Vec2::new(14.0, 14.0),
                rect.right_center() + Vec2::new(-14.0, -14.0),
                Stroke::new(4.0, t.wire),
            );
        });
        cell(ui, "Glow", |painter, rect| {
            let card = rect.shrink(16.0);
            paint::glow(
                painter,
                card,
                12.0,
                Vec2::new(0.0, 8.0),
                24.0,
                0.0,
                Color32::from_black_alpha(if t.dark { 140 } else { 50 }),
            );
            painter.rect(
                card,
                CornerRadius::same(12),
                t.panel,
                Stroke::new(1.0, t.line),
                StrokeKind::Inside,
            );
        });
    });
}

// ---------------------------------------------------------------------------
// Dotted surface

fn show_dots(ui: &mut Ui, _state: &mut crate::stories::State) {
    let t = Tokens::of(ui);
    section(ui, "The board", |ui| {
        kit::column(ui, 640.0, |ui| {
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 220.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(12), t.bg_deep);
            paint::dots(ui.painter(), rect, t.dot);
            // Two tiles joined by a wire, to show the dots behind work.
            let a = Rect::from_min_size(rect.min + Vec2::new(64.0, 56.0), Vec2::new(96.0, 108.0));
            let b = a.translate(Vec2::new(176.0, 0.0));
            ui.painter()
                .hline(a.right()..=b.left(), a.center().y, Stroke::new(2.0, t.wire));
            for (tile, category, name) in [(a, 0, "Fuzz Face"), (b, 5, "Plate Verb")] {
                let colour = t.categories[category];
                ui.painter().rect(
                    tile,
                    CornerRadius::same(12),
                    mix(t.panel, colour, 0.14),
                    Stroke::new(1.0, alpha(colour, 0.6)),
                    StrokeKind::Inside,
                );
                let galley = kit::galley(ui, name, kit::medium(12.0), t.text);
                kit::paint_line(ui, galley, tile.left() + 10.0, tile.top() + 16.0);
            }
        });
    });
    section(ui, "On a window background", |ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(300.0, 120.0), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(12), t.bg);
        paint::dots(ui.painter(), rect, t.dot);
    });
}

// ---------------------------------------------------------------------------
// Paced spinner

/// The busy indicator, paced at 30 frames a second (theme/legacy.rs:21).
fn spinner(ui: &mut Ui, size: f32) {
    let t = Tokens::of(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::new(egui::Role::ProgressIndicator));
    if ui.is_rect_visible(rect) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
        let radius = size / 2.0 - 2.0;
        let start = ui.input(|input| input.time) * std::f64::consts::TAU;
        let sweep = 240_f64.to_radians();
        let points = (0..16)
            .map(|i| {
                let angle = start + sweep * f64::from(i) / 15.0;
                let (sin, cos) = angle.sin_cos();
                rect.center() + radius * egui::vec2(cos as f32, sin as f32)
            })
            .collect();
        ui.painter()
            .add(egui::Shape::line(points, Stroke::new(2.0, t.accent)));
    }
}

/// The small track and arc form (shell.rs:933).
fn spin(ui: &mut Ui, colour: Color32) {
    let t = Tokens::of(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(33));
    let turn = std::f32::consts::TAU;
    let start = (ui.input(|input| input.time) as f32 * turn) % turn;
    ui.painter().circle_stroke(
        rect.center(),
        5.5,
        Stroke::new(1.5, alpha(t.line_strong, 0.8)),
    );
    paint::arc(
        ui.painter(),
        rect.center(),
        5.5,
        start,
        std::f32::consts::PI * 1.2,
        Stroke::new(1.5, colour),
    );
}

fn show_spinner(ui: &mut Ui, _state: &mut crate::stories::State) {
    let t = Tokens::of(ui);
    section(ui, "Arc", |ui| {
        for size in [18.0, 24.0, 32.0, 48.0] {
            spinner(ui, size);
        }
    });
    section(ui, "Track and arc, inline", |ui| {
        spin(ui, t.accent);
        kit::label(
            ui,
            "Reading the pedal",
            kit::regular(kit::SECONDARY),
            t.text_soft,
        );
        ui.add_space(16.0);
        spin(ui, t.info);
        kit::label(ui, "Backing up", kit::regular(kit::SECONDARY), t.text_soft);
    });
}
