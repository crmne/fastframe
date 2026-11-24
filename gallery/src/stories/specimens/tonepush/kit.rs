//! TonePush's palette roles, type scale and text helpers, read from
//! fastframe-ui's theme instead of TonePush's own `Palette`
//! (theme/mod.rs:33), so the specimens follow the gallery's theme.

use std::sync::Arc;

use eframe::egui::{self, Color32, FontId, Galley, Pos2, Rect, Ui, Vec2};
use fastframe_fonts::Weight;
use fastframe_ui::Icon;

// Type sizes, as TonePush's theme/mod.rs:451 names them.
pub(super) const CAPTION: f32 = 11.0;
pub(super) const LABEL: f32 = 11.5;
pub(super) const SECONDARY: f32 = 12.5;
pub(super) const BODY: f32 = 13.0;
pub(super) const BLOCK_NAME: f32 = 17.0;
pub(super) const PRESET_NAME: f32 = 20.0;
pub(super) const PAGE_TITLE: f32 = 22.0;

pub(super) fn regular(size: f32) -> FontId {
    Weight::Regular.font_id(size)
}

pub(super) fn medium(size: f32) -> FontId {
    Weight::Medium.font_id(size)
}

pub(super) fn semibold(size: f32) -> FontId {
    Weight::SemiBold.font_id(size)
}

pub(super) fn bold(size: f32) -> FontId {
    Weight::Bold.font_id(size)
}

/// `colour` at `alpha`, as CSS's `color-mix(colour a%, transparent)`.
pub(super) fn alpha(colour: Color32, alpha: f32) -> Color32 {
    let [r, g, b, a] = colour.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(
        r,
        g,
        b,
        (f32::from(a) * alpha.clamp(0.0, 1.0)).round() as u8,
    )
}

/// `amount` of `colour` over `base`.
pub(super) fn mix(base: Color32, colour: Color32, amount: f32) -> Color32 {
    base.lerp_to_gamma(colour, amount.clamp(0.0, 1.0))
}

/// TonePush's colour roles, each taken from the nearest fastframe-ui theme
/// field: window to `bg`, cards to `panel`, controls at rest to `raised`,
/// the accent to `primary`, hot to `warning`, ok to `success`.
#[derive(Clone, Copy)]
pub(super) struct Tokens {
    pub(super) dark: bool,
    pub(super) bg_deep: Color32,
    pub(super) bg: Color32,
    pub(super) panel: Color32,
    pub(super) raised: Color32,
    pub(super) hover: Color32,
    pub(super) line_soft: Color32,
    pub(super) line: Color32,
    pub(super) line_strong: Color32,
    pub(super) wire: Color32,
    pub(super) dot: Color32,
    pub(super) text: Color32,
    pub(super) text_soft: Color32,
    pub(super) muted: Color32,
    pub(super) faint: Color32,
    pub(super) accent: Color32,
    pub(super) accent_bright: Color32,
    pub(super) accent_ink: Color32,
    pub(super) accent_soft: Color32,
    pub(super) accent_line: Color32,
    pub(super) hot: Color32,
    pub(super) hot_soft: Color32,
    pub(super) ok: Color32,
    pub(super) ok_soft: Color32,
    pub(super) danger: Color32,
    pub(super) danger_soft: Color32,
    pub(super) info: Color32,
    pub(super) info_soft: Color32,
    pub(super) knob_top: Color32,
    pub(super) knob_bottom: Color32,
    pub(super) knob_edge: Color32,
    pub(super) knob_shadow: Color32,
    pub(super) switch_top: Color32,
    pub(super) switch_bottom: Color32,
    /// Block categories, as TonePush colours a tile by what it is.
    pub(super) categories: [Color32; 6],
}

impl Tokens {
    /// The roles for the theme `ui` draws with this frame.
    pub(super) fn of(ui: &Ui) -> Self {
        let theme = fastframe_ui::theme(ui.ctx());
        let dark = theme.dark;
        let bg = theme.background;
        let fg = theme.foreground;
        let soft = |c: Color32| alpha(c, 0.12);
        let accent = theme.primary.background;
        let hues = theme.hues;
        Self {
            dark,
            bg_deep: if dark {
                mix(bg, Color32::BLACK, 0.4)
            } else {
                theme.group_box
            },
            bg,
            panel: theme.popover,
            raised: theme.muted,
            hover: theme.secondary.hover,
            line_soft: mix(theme.border, bg, 0.5),
            line: theme.border,
            line_strong: mix(theme.border, fg, 0.15),
            wire: mix(theme.border, fg, 0.3),
            dot: alpha(fg, if dark { 0.14 } else { 0.16 }),
            text: fg,
            text_soft: mix(fg, theme.muted_foreground, 0.3),
            muted: theme.muted_foreground,
            faint: mix(theme.muted_foreground, bg, 0.4),
            accent,
            accent_bright: theme.primary.hover,
            accent_ink: theme.primary.foreground,
            accent_soft: soft(accent),
            accent_line: alpha(accent, 0.45),
            hot: theme.warning.background,
            hot_soft: soft(theme.warning.background),
            ok: theme.success.background,
            ok_soft: soft(theme.success.background),
            danger: theme.danger.background,
            danger_soft: soft(theme.danger.background),
            info: theme.info.background,
            info_soft: soft(theme.info.background),
            knob_top: if dark {
                mix(bg, fg, 0.17)
            } else {
                Color32::WHITE
            },
            knob_bottom: if dark {
                mix(bg, fg, 0.07)
            } else {
                mix(bg, fg, 0.09)
            },
            knob_edge: mix(bg, fg, if dark { 0.24 } else { 0.22 }),
            knob_shadow: Color32::from_black_alpha(if dark { 115 } else { 26 }),
            switch_top: if dark {
                mix(bg, fg, 0.22)
            } else {
                Color32::WHITE
            },
            switch_bottom: mix(bg, fg, if dark { 0.1 } else { 0.13 }),
            categories: [
                hues.red,
                hues.yellow,
                hues.green,
                hues.blue,
                hues.cyan,
                hues.magenta,
            ],
        }
    }
}

// ---------------------------------------------------------------------------
// Text, as TonePush's shell.rs:64-120 lays it out

/// One line of text, laid out.
pub(super) fn galley(ui: &Ui, text: &str, font: FontId, colour: Color32) -> Arc<Galley> {
    ui.painter().layout_no_wrap(text.to_owned(), font, colour)
}

/// One line of text cut to `width` with an ellipsis.
pub(super) fn elided(
    ui: &Ui,
    text: &str,
    font: FontId,
    colour: Color32,
    width: f32,
) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, colour);
    job.wrap = egui::text::TextWrapping {
        max_width: width.max(8.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.painter().layout_job(job)
}

/// Paint a laid-out line with its left edge at `left`, centred on `y`.
pub(super) fn paint_line(ui: &Ui, galley: Arc<Galley>, left: f32, y: f32) {
    let top = y - galley.size().y / 2.0;
    ui.painter()
        .galley(Pos2::new(left, top), galley, Color32::PLACEHOLDER);
}

/// A title, tightened the way the design sets large type (-0.015 em).
pub(super) fn title_galley(
    ui: &Ui,
    text: &str,
    size: f32,
    colour: Color32,
    width: f32,
) -> Arc<Galley> {
    let mut job = spaced(text, semibold(size), colour, -0.015);
    job.wrap = egui::text::TextWrapping {
        max_width: width.max(8.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.painter().layout_job(job)
}

/// Text with letter spacing, which captions in capitals carry (`+0.07em`).
pub(super) fn spaced(text: &str, font: FontId, colour: Color32, em: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let spacing = font.size * em;
    job.append(
        text,
        0.0,
        egui::TextFormat {
            font_id: font,
            color: colour,
            extra_letter_spacing: spacing,
            ..Default::default()
        },
    );
    job.wrap.max_rows = 1;
    job
}

/// How far below a laid-out line's top its baseline sits.
pub(super) fn baseline_of(galley: &Galley) -> f32 {
    galley
        .rows
        .first()
        .and_then(|row| row.glyphs.first().map(|glyph| row.pos.y + glyph.pos.y))
        .unwrap_or(galley.size().y * 0.8)
}

/// Text in one font and colour, allocated where the layout puts it.
pub(super) fn label(ui: &mut Ui, text: &str, font: FontId, colour: Color32) -> egui::Response {
    ui.add(egui::Label::new(egui::RichText::new(text).font(font).color(colour)).selectable(false))
}

/// The same, truncated with an ellipsis to the room it is given.
pub(super) fn label_truncated(
    ui: &mut Ui,
    text: &str,
    font: FontId,
    colour: Color32,
) -> egui::Response {
    ui.add(
        egui::Label::new(egui::RichText::new(text).font(font).color(colour))
            .selectable(false)
            .truncate(),
    )
}

/// Wrapped text in one font and colour.
pub(super) fn wrapped(ui: &mut Ui, text: &str, font: FontId, colour: Color32) -> egui::Response {
    ui.add(
        egui::Label::new(egui::RichText::new(text).font(font).color(colour))
            .selectable(false)
            .wrap(),
    )
}

/// A section caption: capitals, letter-spaced, in the muted ink
/// (theme/widgets.rs:1219).
pub(super) fn caption(ui: &mut Ui, text: &str) -> egui::Response {
    let t = Tokens::of(ui);
    let job = spaced(&text.to_uppercase(), semibold(CAPTION), t.muted, 0.07);
    let galley = ui.painter().layout_job(job);
    let (rect, response) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    ui.painter().galley(rect.min, galley, Color32::PLACEHOLDER);
    response
}

/// An icon centred on `centre`, `size` points across, as TonePush's
/// `paint_icon` places one.
pub(super) fn paint_icon(ui: &Ui, icon: Icon, centre: Pos2, size: f32, colour: Color32) {
    icon.paint(
        ui.painter(),
        Rect::from_center_size(centre, Vec2::splat(size)),
        colour,
    );
}

/// A column as wide as what is left of the section's row, so full-width
/// specimens lay out top to bottom inside the gallery's wrapped sections.
pub(super) fn column<R>(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let width = width.min(ui.available_width());
    ui.allocate_ui_with_layout(
        Vec2::new(width, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_width(width);
            add(ui)
        },
    )
    .inner
}
