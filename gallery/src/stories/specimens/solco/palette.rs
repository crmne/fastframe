//! Solco's palette roles (`theme::Palette`, theme.rs:333) read from
//! fastframe-ui's theme, as `Theme::from_base_colors` maps them, plus the
//! font roles and the menu row every Solco menu draws with.

use eframe::egui::{self, Color32, Response, Sense, Stroke, Vec2};
use fastframe_ui::Icon;

/// `a` moved `t` of the way to `b`, channel by channel.
pub(super) fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
        channel(a.a(), b.a()),
    )
}

/// Solco's 21 palette roles, from the theme in use.
#[derive(Clone, Copy)]
pub(super) struct Pal {
    pub dark: bool,
    pub background: Color32,
    pub panel: Color32,
    pub surface: Color32,
    pub well: Color32,
    pub hover: Color32,
    pub active: Color32,
    pub line: Color32,
    pub line_strong: Color32,
    pub line_soft: Color32,
    pub selection: Color32,
    pub selection_soft: Color32,
    pub text: Color32,
    pub secondary: Color32,
    pub dim: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub success: Color32,
    pub danger: Color32,
}

impl Pal {
    pub(super) fn of(ui: &egui::Ui) -> Self {
        Self::from_theme(&fastframe_ui::theme(ui.ctx()))
    }

    pub(super) fn from_theme(theme: &fastframe_ui::Theme) -> Self {
        let background = theme.background;
        let accent = theme.primary.background;
        Self {
            dark: theme.dark,
            background,
            panel: theme.sidebar,
            surface: theme.secondary.background,
            well: if theme.dark {
                mix(background, Color32::BLACK, 0.35)
            } else {
                mix(background, theme.muted, 0.7)
            },
            hover: theme.list_hover,
            active: theme.secondary.active,
            line: theme.border,
            line_strong: mix(theme.border, theme.foreground, 0.22),
            line_soft: mix(theme.border, background, 0.45),
            selection: mix(background, accent, if theme.dark { 0.2 } else { 0.14 }),
            selection_soft: mix(background, accent, if theme.dark { 0.1 } else { 0.07 }),
            text: theme.foreground,
            secondary: theme.muted_foreground,
            dim: mix(theme.muted_foreground, background, 0.3),
            faint: mix(theme.muted_foreground, background, 0.58),
            accent,
            on_accent: theme.primary.foreground,
            success: theme.success.background,
            danger: theme.danger.background,
        }
    }

    /// A barely-there stripe on odd table rows (theme.rs:592).
    pub(super) fn stripe(self) -> Color32 {
        if self.dark {
            Color32::from_white_alpha(3)
        } else {
            Color32::from_black_alpha(5)
        }
    }

    /// The faint wash over a waveform's visible window (theme.rs:602).
    pub(super) fn wash(self) -> Color32 {
        if self.dark {
            Color32::from_white_alpha(16)
        } else {
            Color32::from_black_alpha(14)
        }
    }

    /// What dims the overview outside the zoomed window (theme.rs:613).
    pub(super) fn outside_window(self) -> Color32 {
        if self.dark {
            Color32::from_black_alpha(76)
        } else {
            Color32::from_white_alpha(110)
        }
    }

    /// The band behind the bar numbers (theme.rs:623).
    pub(super) fn ruler_band(self) -> Color32 {
        if self.dark {
            Color32::from_black_alpha(90)
        } else {
            Color32::from_black_alpha(8)
        }
    }

    /// The waveform's high band: cream on dark, warm grey on light
    /// (theme.rs:633).
    pub(super) fn waveform_high(self) -> Color32 {
        if self.dark {
            Color32::from_rgb(246, 229, 205)
        } else {
            Color32::from_rgb(150, 142, 132)
        }
    }
}

/// One colour scale for every 0 to 100 reading: cool blue at 0, violet in
/// the middle, warm orange at 100 (theme.rs:4346).
pub(super) fn scale_color(value: f64) -> Color32 {
    let t = (value / 100.0).clamp(0.0, 1.0) as f32;
    let stops = [
        (0.0, [0x4f_u8, 0x7c, 0xff]),
        (0.5, [0xb9, 0x8c, 0xf0]),
        (1.0, [0xff, 0x8a, 0x4c]),
    ];
    let (low, high) = if t <= 0.5 {
        (stops[0], stops[1])
    } else {
        (stops[1], stops[2])
    };
    let local = (t - low.0) / (high.0 - low.0);
    let channel = |index: usize| {
        (f32::from(low.1[index]) + (f32::from(high.1[index]) - f32::from(low.1[index])) * local)
            .round() as u8
    };
    Color32::from_rgb(channel(0), channel(1), channel(2))
}

pub(super) fn semibold(size: f32) -> egui::FontId {
    fastframe_fonts::Weight::SemiBold.font_id(size)
}

pub(super) fn medium(size: f32) -> egui::FontId {
    fastframe_fonts::Weight::Medium.font_id(size)
}

/// Counters and readings whose value changes over time: tabular figures.
pub(super) fn mono(size: f32) -> egui::FontId {
    egui::FontId::monospace(size)
}

/// One physical pixel, in points.
pub(super) fn physical_pixel(ctx: &egui::Context) -> f32 {
    ctx.pixels_per_point().recip()
}

/// Thousands separators for counts (theme.rs:2385).
pub(super) fn grouped_count(count: usize) -> String {
    let digits = count.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, character) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(character);
    }
    grouped
}

/// One line of text cut with an ellipsis at `max_width` (theme.rs:2302).
pub(super) fn elided_galley(
    ui: &egui::Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping {
        max_width: max_width.max(0.0),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// Paints `icon` `size` points square, centred on `center`.
pub(super) fn icon_at(ui: &egui::Ui, icon: Icon, center: egui::Pos2, size: f32, color: Color32) {
    icon.paint(
        ui.painter(),
        egui::Rect::from_center_size(center, Vec2::splat(size)),
        color,
    );
}

/// Row height of a menu item.
pub(super) const MENU_ROW_HEIGHT: f32 = 28.0;

/// What sits in a menu row's icon slot (theme.rs:4041).
#[derive(Clone, Copy)]
pub(super) enum MenuMark {
    Icon(Icon),
    Check(bool),
}

/// Solco's one menu row (theme.rs:4060): a 16-point slot, the label and a
/// right-aligned hint; danger rows in the danger colour.
pub(super) fn menu_row(
    ui: &mut egui::Ui,
    pal: &Pal,
    mark: MenuMark,
    label: &str,
    hint: Option<&str>,
    danger_row: bool,
) -> Response {
    let enabled = ui.is_enabled();
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), MENU_ROW_HEIGHT),
        Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let hovered = response.hovered() && enabled;
    if hovered {
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(5),
            if danger_row {
                pal.danger.gamma_multiply(0.13)
            } else {
                pal.active
            },
        );
    }
    let (text_color, icon_color) = match (enabled, danger_row, hovered) {
        (false, _, _) => (pal.faint, pal.faint),
        (true, true, _) => (pal.danger, pal.danger),
        (true, false, true) => (pal.text, pal.text),
        (true, false, false) => (pal.text, pal.secondary),
    };
    let slot = egui::pos2(rect.left() + 18.0, rect.center().y);
    match mark {
        MenuMark::Icon(icon) => icon_at(ui, icon, slot, 15.0, icon_color),
        MenuMark::Check(true) => icon_at(
            ui,
            Icon::Check,
            slot,
            15.0,
            if enabled { pal.accent } else { pal.faint },
        ),
        MenuMark::Check(false) => {}
    }
    let text_left = rect.left() + 36.0;
    let mut right = rect.right() - 10.0;
    if let Some(hint) = hint {
        let galley =
            ui.painter()
                .layout_no_wrap(hint.to_owned(), egui::FontId::proportional(12.0), pal.dim);
        let left = right - galley.size().x;
        ui.painter().galley(
            egui::pos2(left, rect.center().y - galley.size().y / 2.0),
            galley,
            if enabled { pal.dim } else { pal.faint },
        );
        right = left - 16.0;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(
        label.to_owned(),
        egui::FontId::proportional(13.0),
        text_color,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width((right - text_left).max(20.0));
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        egui::pos2(text_left, rect.center().y - galley.size().y / 2.0),
        galley,
        text_color,
    );
    response
}

/// A section label inside a menu (theme.rs:4271).
pub(super) fn menu_section(ui: &mut egui::Ui, pal: &Pal, label: &str) {
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 16.0), Sense::hover());
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &label.to_uppercase(),
        0.0,
        egui::TextFormat {
            font_id: semibold(11.0),
            color: pal.dim,
            extra_letter_spacing: 0.77,
            ..Default::default()
        },
    );
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        egui::pos2(rect.left() + 10.0, rect.center().y - galley.size().y / 2.0),
        galley,
        pal.dim,
    );
    ui.add_space(4.0);
}

/// The separator between menu groups (theme.rs:4300).
pub(super) fn menu_separator(ui: &mut egui::Ui, pal: &Pal) {
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .rect_filled(rect.shrink2(Vec2::new(4.0, 0.0)), 0.0, pal.line_soft);
    ui.add_space(6.0);
}

/// A menu's floating panel, drawn in place so the specimen shows it open.
pub(super) fn menu_panel<R>(
    ui: &mut egui::Ui,
    pal: &Pal,
    width: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::Frame::new()
        .fill(pal.background)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(8)
        .inner_margin(6)
        .shadow(egui::Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(if pal.dark { 120 } else { 40 }),
        })
        .show(ui, |ui| {
            ui.set_width(width - 12.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui)
        })
        .inner
}

/// A labelled column inside a section: a small caption above its contents.
pub(super) fn labelled(ui: &mut egui::Ui, pal: &Pal, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.label(egui::RichText::new(label).size(11.5).color(pal.dim));
        ui.add_space(2.0);
        add(ui);
    });
}
