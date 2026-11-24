//! Specimens from ZapFast (`~/Code/zapfast`): the components it draws that
//! gpui-kit has no counterpart for, copied onto synthetic data and
//! fastframe-ui's theme. Each submodule holds a few of them.

mod effects;
mod infra;
mod layout;
mod lists;
mod media;
mod picker;
mod text;

use eframe::egui;
use egui::{Color32, CornerRadius, Rect, Response, Sense, Stroke, Vec2, pos2, vec2};
use fastframe_fonts::Weight;
use fastframe_ui::{Icon, theme};

use super::super::Story;

/// The specimens, one story each.
pub(crate) const STORIES: &[Story] = &[
    media::RECORDING,
    media::MEDIA_CONTROLS,
    media::LIGHTBOX,
    media::CROPPER,
    media::QR_CODE,
    media::LINK_PREVIEW,
    lists::DROP_TARGET,
    lists::EDGE_AUTOSCROLL,
    lists::EDGE_FADE,
    layout::PAGE_HEAD,
    layout::SLIDE_NAV,
    layout::PINNED_BANNER,
    text::SECTION_TITLE,
    text::MARQUEE,
    text::INK_CENTRING,
    effects::RAISED,
    effects::GRADIENTS,
    effects::GLASS,
    effects::TYPING,
    effects::FLOATING_CIRCLE,
    effects::READABLE_COLOUR,
    infra::FOCUS_RING,
    infra::MENU_TYPEAHEAD,
    picker::EMOJI_PICKER,
];

/// What these specimens hold between frames.
#[derive(Default)]
pub(crate) struct State {
    pictures: Pictures,
    media: media::State,
    lists: lists::State,
    layout: layout::State,
    effects: effects::State,
    infra: infra::State,
    picker: picker::State,
}

/// ZapFast's palette, read off fastframe-ui's theme as
/// `Theme::from_base_colors` maps the app's names onto it, plus the few
/// derived colours and shadows the specimens use (`theme.rs:61`, `:400`).
#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub(super) dark: bool,
    pub(super) window: Color32,
    pub(super) panel: Color32,
    pub(super) surface: Color32,
    pub(super) surface_hover: Color32,
    pub(super) outline: Color32,
    pub(super) text: Color32,
    pub(super) secondary: Color32,
    pub(super) dim: Color32,
    pub(super) accent: Color32,
    pub(super) accent_hover: Color32,
    pub(super) on_accent: Color32,
    pub(super) danger: Color32,
    pub(super) warning: Color32,
    /// Menus and floating surfaces (ZapFast's `overlay`).
    pub(super) overlay: Color32,
    pub(super) shadow: Color32,
    /// The conversation's background.
    pub(super) chat: Color32,
    pub(super) bubble_in: Color32,
    pub(super) bubble_out: Color32,
    pub(super) link: Color32,
}

impl Palette {
    pub(super) fn of(ui: &egui::Ui) -> Self {
        let theme = theme(ui.ctx());
        let window = theme.background;
        Self {
            dark: theme.dark,
            window,
            panel: theme.sidebar,
            surface: theme.secondary.background,
            surface_hover: theme.accent,
            outline: theme.border,
            text: theme.foreground,
            secondary: theme.muted_foreground,
            dim: theme.muted_foreground.lerp_to_gamma(window, 0.2),
            accent: theme.primary.background,
            accent_hover: theme.primary.hover,
            on_accent: theme.primary.foreground,
            danger: theme.danger.background,
            warning: theme.warning.background,
            overlay: theme.popover,
            shadow: Color32::from_black_alpha(if theme.dark { 140 } else { 50 }),
            chat: window,
            bubble_in: theme.secondary.background,
            bubble_out: theme.primary.background.lerp_to_gamma(window, 0.45),
            link: theme.link,
        }
    }

    /// The palette's shadow, no heavier than the light theme's.
    pub(super) fn lift_shadow(&self) -> Color32 {
        let [r, g, b, a] = self.shadow.to_srgba_unmultiplied();
        Color32::from_rgba_unmultiplied(r, g, b, a.min(50))
    }

    /// The soft shadow that lifts bubbles and chips off the chat.
    pub(super) fn bubble_shadow(&self) -> egui::epaint::Shadow {
        let [r, g, b, a] = self.lift_shadow().to_srgba_unmultiplied();
        let alpha = (f32::from(a) * 1.04).round().clamp(0.0, 255.0) as u8;
        egui::epaint::Shadow {
            offset: [0, 2],
            blur: 6,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(r, g, b, alpha),
        }
    }

    /// The shadow under menus, toasts and the emoji picker.
    pub(super) fn float_shadow(&self) -> egui::epaint::Shadow {
        egui::epaint::Shadow {
            offset: [0, 6],
            blur: 20,
            spread: 0,
            color: self.shadow,
        }
    }

    /// The faint light along the top edge of a raised surface of `fill`.
    pub(super) fn raised_edge(&self, fill: Color32) -> Color32 {
        if self.dark {
            fill.lerp_to_gamma(self.text, 0.128)
        } else {
            fill.lerp_to_gamma(Color32::WHITE, 0.48)
        }
    }

    /// The veil of a vibrant header over what scrolls under it.
    pub(super) fn vibrant_header(&self, color: Color32) -> Color32 {
        color.gamma_multiply(if self.dark { 0.3 } else { 0.2 })
    }

    /// A glass pill under a vibrant header's name or buttons.
    pub(super) fn vibrant_pill(&self, color: Color32) -> Color32 {
        color.gamma_multiply(if self.dark { 0.72 } else { 0.5 })
    }

    /// An avatar's colour from its hue (`theme.rs`, `avatar`).
    /// `hue` is in degrees.
    pub(super) fn avatar(&self, hue: f32) -> Color32 {
        let (saturation, lightness) = if self.dark {
            (0.38, 0.42)
        } else {
            (0.45, 0.62)
        };
        hsl(hue, saturation, lightness)
    }
}

/// A colour from hue (degrees), saturation and lightness (`theme.rs:607`).
fn hsl(hue: f32, saturation: f32, lightness: f32) -> Color32 {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let sector = hue / 60.0;
    let x = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = lightness - chroma / 2.0;
    let channel = |value: f32| ((value + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(channel(r), channel(g), channel(b))
}

/// ZapFast's corner radius and the small one.
pub(super) const RADIUS: u8 = 8;
/// Extra room around an icon button's icon.
pub(super) const ICON_BUTTON_PAD: f32 = 12.0;

pub(super) fn regular(size: f32) -> egui::FontId {
    Weight::Regular.font_id(size)
}

pub(super) fn medium(size: f32) -> egui::FontId {
    Weight::Medium.font_id(size)
}

pub(super) fn semibold(size: f32) -> egui::FontId {
    Weight::SemiBold.font_id(size)
}

pub(super) fn bold(size: f32) -> egui::FontId {
    Weight::Bold.font_id(size)
}

/// One truncated line of text, as `theme::text` draws it.
pub(super) fn text(
    ui: &mut egui::Ui,
    text: impl Into<String>,
    font: egui::FontId,
    color: Color32,
) -> Response {
    ui.add(
        egui::Label::new(egui::RichText::new(text).font(font).color(color))
            .truncate()
            .selectable(false),
    )
}

/// Text laid out within `width` and `max_rows`, ending in an ellipsis
/// (`widgets.rs:45`, without colour emoji).
pub(super) fn line(
    ui: &egui::Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
    width: f32,
    max_rows: usize,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width);
    job.wrap.max_rows = max_rows;
    job.wrap.break_anywhere = max_rows == 1;
    job.wrap.overflow_character = Some('…');
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// A tinted icon with room around it that acts as a button (`theme.rs:1003`).
pub(super) fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    color: Color32,
    hover: Color32,
    tooltip: &str,
) -> Response {
    let edge = size + ICON_BUTTON_PAD;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(edge), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tooltip));
    if ui.is_rect_visible(rect) {
        let tint = if response.hovered() || response.has_focus() {
            hover
        } else {
            color
        };
        let scale = if response.is_pointer_button_down_on() {
            0.92
        } else {
            1.0
        };
        paint_icon(ui, icon, rect, size * scale, tint);
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

/// A round filled icon button that grows a little on hover
/// (`theme.rs:1041`).
pub(super) fn circle_button(
    ui: &mut egui::Ui,
    icon: Icon,
    diameter: f32,
    (fill, fill_hover): (Color32, Color32),
    icon_color: Color32,
    tooltip: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tooltip));
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let grow = if hovered { 1.05 } else { 1.0 };
        let fill = if hovered { fill_hover } else { fill };
        ui.painter()
            .circle_filled(rect.center(), diameter / 2.0 * grow, fill);
        paint_icon(ui, icon, rect, diameter * 0.46, icon_color);
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

/// A rounded button with a label, filled with the accent when `primary`
/// and outlined otherwise (`theme.rs:1134`).
pub(super) fn pill_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    primary: bool,
) -> Response {
    let color = if primary {
        palette.on_accent
    } else {
        palette.text
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), semibold(13.0), color);
    let size = galley.size() + vec2(18.0, 8.0) * 2.0;
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    if ui.is_rect_visible(rect) {
        let hovered = ui.is_enabled() && response.hovered();
        let radius = rect.height() / 2.0;
        if primary {
            let fill = if hovered {
                palette.accent_hover
            } else {
                palette.accent
            };
            ui.painter().rect_filled(rect, radius, fill);
        } else {
            let stroke = if hovered { palette.text } else { palette.dim };
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, stroke),
                egui::StrokeKind::Inside,
            );
        }
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, color);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A soft rounded button on the surface colour, tinted with the accent while
/// `active`, as a selected filter chip is (`theme.rs:1192`).
pub(super) fn soft_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    active: bool,
) -> Response {
    let color = if active { palette.accent } else { palette.text };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), medium(13.0), color);
    let icon_size = 15.0;
    let icon_width = if icon.is_some() { icon_size + 6.0 } else { 0.0 };
    let padding = vec2(12.0, 7.0);
    let size = vec2(galley.size().x + icon_width, galley.size().y) + padding * 2.0;
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), active, label)
    });
    if ui.is_rect_visible(rect) {
        let fill = if active {
            palette.accent.gamma_multiply(0.18)
        } else if response.hovered() {
            palette.surface_hover
        } else {
            palette.surface
        };
        ui.painter().rect_filled(rect, rect.height() / 2.0, fill);
        let mut x = rect.left() + padding.x;
        if let Some(icon) = icon {
            let at = Rect::from_center_size(
                pos2(x + icon_size / 2.0, rect.center().y),
                Vec2::splat(icon_size),
            );
            icon.paint(ui.painter(), at, color);
            x += icon_width;
        }
        ui.painter().galley(
            pos2(x, rect.center().y - galley.size().y / 2.0),
            galley,
            color,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Paints `icon` `size` points square in the middle of `rect`.
pub(super) fn paint_icon(ui: &egui::Ui, icon: Icon, rect: Rect, size: f32, color: Color32) {
    icon.paint(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(size)),
        color,
    );
}

/// A made-up person's initials on a colour from their name, as ZapFast
/// draws an avatar without a picture (`widgets.rs:309`).
pub(super) fn paint_avatar(ui: &egui::Ui, palette: &Palette, rect: Rect, name: &str) {
    let hue = name.bytes().fold(7_u32, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(u32::from(byte))
    }) % 360;
    ui.painter().circle_filled(
        rect.center(),
        rect.width() / 2.0,
        palette.avatar(hue as f32),
    );
    let mut initials = [0_u8; 8];
    let mut length = 0;
    for word in name.split_whitespace().take(2) {
        if let Some(letter) = word.chars().next() {
            length += letter.encode_utf8(&mut initials[length..]).len();
        }
    }
    let initials = std::str::from_utf8(&initials[..length]).unwrap_or_default();
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        initials,
        semibold(rect.width() * 0.4),
        Color32::WHITE,
    );
}

/// The corners of a message bubble: the one its tail leaves is square.
pub(super) fn bubble_corners(tail_left: Option<bool>) -> CornerRadius {
    let mut corners = CornerRadius::same(10);
    match tail_left {
        Some(true) => corners.nw = 0,
        Some(false) => corners.ne = 0,
        None => {}
    }
    corners
}

/// A WhatsApp-style bubble's backdrop: shadow, raised edge, fill and the
/// small tail at the top corner (`widgets.rs:1498`).
pub(super) fn bubble_shape(
    palette: &Palette,
    rect: Rect,
    fill: Color32,
    tail_left: Option<bool>,
) -> egui::Shape {
    const TAIL_WIDTH: f32 = 8.0;
    const TAIL_HEIGHT: f32 = 11.0;
    let corners = bubble_corners(tail_left);
    let shadow = palette.bubble_shadow();
    let mut shapes = vec![egui::Shape::Rect(shadow.as_shape(rect, corners))];
    let tail = tail_left.map(|left| {
        let (edge, out, into): (f32, f32, f32) = if left {
            (rect.left(), -TAIL_WIDTH, 3.0)
        } else {
            (rect.right(), TAIL_WIDTH, -3.0)
        };
        let reach = TAIL_HEIGHT * (TAIL_WIDTH + into.abs()) / TAIL_WIDTH;
        let mut points = vec![
            pos2(edge + into, rect.top()),
            pos2(edge + into, rect.top() + reach),
            pos2(edge + out, rect.top()),
        ];
        if !left {
            points.reverse();
        }
        points
    });
    let lift = vec2(0.0, -1.0);
    let edge = palette.raised_edge(fill);
    shapes.push(egui::Shape::rect_filled(
        rect.translate(lift),
        corners,
        edge,
    ));
    if let Some(points) = &tail {
        shapes.push(egui::Shape::convex_polygon(
            points.iter().map(|point| *point + lift).collect(),
            edge,
            Stroke::NONE,
        ));
    }
    shapes.push(egui::Shape::rect_filled(rect, corners, fill));
    if let Some(points) = tail {
        shapes.push(egui::Shape::convex_polygon(points, fill, Stroke::NONE));
    }
    egui::Shape::Vec(shapes)
}

/// Asks for the next frame of a decorative animation a thirtieth of a
/// second from now, as fastframe-ui's spinners pace themselves.
pub(super) fn next_frame(ui: &egui::Ui) {
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs_f64(1.0 / 30.0));
}

/// Painted stand-ins for photos: landscapes made of gradients and shapes,
/// built once.
#[derive(Default)]
pub(super) struct Pictures {
    textures: Vec<egui::TextureHandle>,
}

/// How many painted pictures there are.
pub(super) const PICTURES: usize = 6;

impl Pictures {
    /// The pictures, painting them on first use.
    pub(super) fn get(&mut self, ctx: &egui::Context) -> &[egui::TextureHandle] {
        if self.textures.is_empty() {
            self.textures = (0..PICTURES)
                .map(|index| {
                    ctx.load_texture(
                        format!("zapfast-picture-{index}"),
                        landscape(index),
                        egui::TextureOptions::LINEAR,
                    )
                })
                .collect();
        }
        &self.textures
    }
}

/// A 720 by 480 landscape: a sky in two colours, a sun, and two ranges of
/// hills, its hues turned by `index`.
fn landscape(index: usize) -> egui::ColorImage {
    const WIDE: usize = 720;
    const TALL: usize = 480;
    let turn = index as f32 / PICTURES as f32;
    let hsv = |hue: f32, saturation: f32, value: f32| -> [f32; 3] {
        let color: Color32 =
            egui::ecolor::Hsva::new(hue.rem_euclid(1.0), saturation, value, 1.0).into();
        [
            f32::from(color.r()),
            f32::from(color.g()),
            f32::from(color.b()),
        ]
    };
    let sky_top = hsv(0.6 + turn, 0.55, 0.55);
    let sky_low = hsv(0.08 + turn * 0.5, 0.45, 0.98);
    let far = hsv(0.62 + turn, 0.35, 0.45);
    let near = hsv(0.33 + turn * 0.7, 0.55, 0.32);
    let sun = hsv(0.12 + turn * 0.2, 0.35, 1.0);
    let sun_at = (WIDE as f32 * (0.25 + 0.5 * turn), TALL as f32 * 0.38);
    let phase = index as f32 * 1.7;
    let mut pixels = Vec::with_capacity(WIDE * TALL);
    for y in 0..TALL {
        let fy = y as f32;
        let t = fy / TALL as f32;
        for x in 0..WIDE {
            let fx = x as f32;
            let far_line = TALL as f32 * (0.58 + 0.06 * (fx / 90.0 + phase).sin());
            let near_line = TALL as f32 * (0.74 + 0.05 * (fx / 140.0 + phase * 0.6).cos());
            let mix = |a: [f32; 3], b: [f32; 3], k: f32| {
                [
                    a[0] + (b[0] - a[0]) * k,
                    a[1] + (b[1] - a[1]) * k,
                    a[2] + (b[2] - a[2]) * k,
                ]
            };
            let color = if fy > near_line {
                mix(
                    near,
                    [10.0, 20.0, 16.0],
                    ((fy - near_line) / 160.0).min(0.6),
                )
            } else if fy > far_line {
                mix(far, near, ((fy - far_line) / 200.0).min(0.4))
            } else {
                let distance = ((fx - sun_at.0).powi(2) + (fy - sun_at.1).powi(2)).sqrt();
                let sky = mix(sky_top, sky_low, (t / 0.62).min(1.0));
                if distance < 42.0 {
                    sun
                } else {
                    mix(
                        sky,
                        sun,
                        (1.0 - (distance - 42.0) / 90.0).clamp(0.0, 1.0) * 0.45,
                    )
                }
            };
            pixels.push(Color32::from_rgb(
                color[0] as u8,
                color[1] as u8,
                color[2] as u8,
            ));
        }
    }
    egui::ColorImage::new([WIDE, TALL], pixels)
}
