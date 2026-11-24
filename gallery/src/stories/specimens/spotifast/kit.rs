//! What every Spotifast specimen shares: the app's palette names read from
//! fastframe-ui's theme, its four font weights, its small controls, and
//! painted stand-ins for album art.

use eframe::egui;
use egui::{
    Color32, ColorImage, Context, CornerRadius, Id, Rect, Response, Sense, Stroke, TextureHandle,
    TextureOptions, Ui, Vec2, pos2, vec2,
};
use fastframe_ui::{Icon, theme};

/// Spotifast's palette names (`theme::Palette`, theme.rs:17), each read
/// from the theme field `Theme::from_base_colors` maps it onto.
#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub dark: bool,
    pub window: Color32,
    pub panel: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub surface_active: Color32,
    pub outline: Color32,
    pub text: Color32,
    pub secondary: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub on_accent: Color32,
    /// Popup fill: the app's `overlay` is its menus' colour, not a scrim.
    pub overlay: Color32,
    pub shadow: Color32,
}

impl Palette {
    pub(super) fn of(ui: &Ui) -> Self {
        let theme = theme(ui.ctx());
        Self {
            dark: theme.dark,
            window: theme.background,
            panel: theme.sidebar,
            surface: theme.secondary.background,
            surface_hover: theme.secondary.hover,
            surface_active: theme.secondary.active,
            outline: theme.border,
            text: theme.foreground,
            secondary: theme.muted_foreground,
            // The theme has no `dim`: halfway from secondary text to the
            // window, as the app's own dim sits.
            dim: theme.muted_foreground.lerp_to_gamma(theme.background, 0.35),
            accent: theme.primary.background,
            accent_hover: theme.primary.hover,
            on_accent: theme.primary.foreground,
            overlay: theme.popover,
            shadow: Color32::from_black_alpha(if theme.dark { 140 } else { 50 }),
        }
    }
}

/// The app's corner radius (`theme::RADIUS`).
pub(super) const RADIUS: u8 = 8;

pub(super) fn regular(size: f32) -> egui::FontId {
    fastframe_fonts::Weight::Regular.font_id(size)
}

pub(super) fn medium(size: f32) -> egui::FontId {
    fastframe_fonts::Weight::Medium.font_id(size)
}

pub(super) fn semibold(size: f32) -> egui::FontId {
    fastframe_fonts::Weight::SemiBold.font_id(size)
}

pub(super) fn bold(size: f32) -> egui::FontId {
    fastframe_fonts::Weight::Bold.font_id(size)
}

/// A single-line, truncating, non-selectable label (theme.rs:953).
pub(super) fn text(
    ui: &mut Ui,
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

/// Layout-neutral keyboard focus ring that scrolls its widget into view
/// when it gains focus (theme.rs:559).
pub(super) fn focus_ring(ui: &Ui, response: &Response) {
    if response.has_focus() {
        let ring = theme(ui.ctx()).ring;
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            4.0,
            Stroke::new(2.0, ring),
            egui::StrokeKind::Outside,
        );
    }
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
}

/// Paints `icon` centred in `rect` at `size`, without allocating.
pub(super) fn paint_icon(ui: &Ui, icon: Icon, rect: Rect, size: f32, color: Color32) {
    icon.paint(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(size)),
        color,
    );
}

/// Padding an icon button keeps around its glyph (theme.rs:580).
pub(super) const ICON_BUTTON_PAD: f32 = 12.0;

/// A frameless icon control whose colour lifts on hover and shrinks while
/// pressed (theme.rs:580).
pub(super) fn icon_button(
    ui: &mut Ui,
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
    focus_ring(ui, &response);
    response.on_hover_text(tooltip)
}

/// A filled disc with its icon at 46% of the diameter, growing 5% under the
/// pointer: the big play button (theme.rs:659).
pub(super) fn circle_button(
    ui: &mut Ui,
    palette: &Palette,
    icon: Icon,
    diameter: f32,
    tooltip: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tooltip));
    if ui.is_rect_visible(rect) {
        paint_circle_button(ui, palette, icon, rect, response.hovered());
    }
    focus_ring(ui, &response);
    response.on_hover_text(tooltip)
}

/// The circle button's drawing, for a preview that holds a hover still.
pub(super) fn paint_circle_button(
    ui: &Ui,
    palette: &Palette,
    icon: Icon,
    rect: Rect,
    hovered: bool,
) {
    let grow = if hovered { 1.05 } else { 1.0 };
    let fill = if hovered {
        palette.accent_hover
    } else {
        palette.accent
    };
    ui.painter()
        .circle_filled(rect.center(), rect.width() / 2.0 * grow, fill);
    paint_icon(ui, icon, rect, rect.width() * 0.46, palette.on_accent);
}

/// A muted pill with an optional leading icon; `active` inverts it
/// (theme.rs:766).
pub(super) fn soft_button(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    active: bool,
) -> Response {
    let font = medium(13.0);
    let color = if active { palette.window } else { palette.text };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, color);
    let icon_size = 15.0;
    let icon_width = if icon.is_some() { icon_size + 6.0 } else { 0.0 };
    let padding = vec2(12.0, 7.0);
    let size = vec2(galley.size().x + icon_width, galley.size().y) + padding * 2.0;
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    if ui.is_rect_visible(rect) {
        let fill = if active {
            palette.text
        } else if response.hovered() {
            palette.surface_hover
        } else {
            palette.surface
        };
        ui.painter().rect_filled(rect, rect.height() / 2.0, fill);
        let mut x = rect.left() + padding.x;
        if let Some(icon) = icon {
            let icon_rect = Rect::from_center_size(
                pos2(x + icon_size / 2.0, rect.center().y),
                Vec2::splat(icon_size),
            );
            icon.paint(ui.painter(), icon_rect, color);
            x += icon_width;
        }
        let pos = pos2(x, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(pos, galley, color);
    }
    focus_ring(ui, &response);
    response
}

/// Linear mix with forced opaque alpha (ui/mod.rs:694).
pub(super) fn blend(base: Color32, tint: Color32, amount: f32) -> Color32 {
    let a = egui::Rgba::from(base);
    let b = egui::Rgba::from(tint);
    let mut color = Color32::from(a * (1.0 - amount) + b * amount);
    color[3] = 255;
    color
}

/// Fills `rect` with a vertical gradient (ui/widgets.rs:329).
pub(super) fn vertical_gradient(rect: Rect, top: Color32, bottom: Color32) -> egui::Shape {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    egui::Shape::mesh(mesh)
}

/// The soft shadow under a cover or card, dark theme only
/// (ui/widgets.rs:314).
pub(super) fn paint_shadow(ui: &Ui, palette: &Palette, rect: Rect, radius: f32) {
    if !palette.dark {
        return;
    }
    let shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(120),
    };
    ui.painter()
        .add(shadow.as_shape(rect, CornerRadius::same(radius.min(127.0) as u8)));
}

/// Made-up songs: title, artist, and which painted cover they wear.
pub(super) const SONGS: [(&str, &str); 24] = [
    ("Lantern Song", "Mara Quill"),
    ("Night Ferry", "The Paper Tides"),
    ("Copper Hours", "Ilse Varga"),
    ("Slow Orbit", "Kestrel Union"),
    ("Glass Harbour", "Noor & the Fens"),
    ("Paper Moons", "Otto Brannigan"),
    ("Saltwater Radio", "The Low Meridian"),
    ("Hollow Pines", "Wren Okafor"),
    ("Tin Roof Rain", "Juniper Static"),
    ("Midnight Arcade", "Polly Strand"),
    ("Velvet Engine", "Cassius Rowe"),
    ("Small Fires", "Hettie Lark"),
    ("Blue Hour Drive", "Kestrel Union"),
    ("Undertow", "Mara Quill"),
    ("Wire and Wool", "The Paper Tides"),
    ("Quiet Machines", "Ilse Varga"),
    ("Silver Static", "Polly Strand"),
    ("Long Way Round", "Otto Brannigan"),
    ("Cinder Bloom", "Noor & the Fens"),
    ("Paper Lanterns", "Hettie Lark"),
    ("Northbound", "Wren Okafor"),
    ("Orchard Light", "Juniper Static"),
    ("Second Sun", "Cassius Rowe"),
    ("Low Tide Waltz", "The Low Meridian"),
];

/// The two colours of each painted cover, and its accent.
const ART: [([u8; 3], [u8; 3], [u8; 3]); 8] = [
    ([0xf2, 0x7a, 0x3c], [0x6b, 0x1f, 0x5c], [0xff, 0xd1, 0x66]),
    ([0x1d, 0x4e, 0x89], [0x0b, 0x13, 0x2b], [0x5e, 0xd1, 0xc8]),
    ([0x2a, 0x9d, 0x8f], [0x26, 0x46, 0x53], [0xe9, 0xc4, 0x6a]),
    ([0xe6, 0x39, 0x46], [0x45, 0x1d, 0x2f], [0xf1, 0xfa, 0xee]),
    ([0x8e, 0x7d, 0xbe], [0x2e, 0x1f, 0x4d], [0xf6, 0xae, 0x99]),
    ([0xd4, 0xa3, 0x73], [0x5a, 0x3e, 0x2b], [0xfa, 0xed, 0xcd]),
    ([0x3a, 0x86, 0xff], [0x8a, 0x2b, 0xe2], [0xff, 0xbe, 0x0b]),
    ([0x60, 0x6c, 0x38], [0x28, 0x36, 0x18], [0xfe, 0xfa, 0xe0]),
];

/// How many painted covers there are.
pub(super) const ART_COUNT: usize = ART.len();

/// The cover's main colour, as the app reads one from real art.
pub(super) fn art_color(index: usize) -> Color32 {
    let [r, g, b] = ART[index % ART.len()].0;
    Color32::from_rgb(r, g, b)
}

/// A painted cover, made once per context and kept: a gradient with a
/// shape, `pixels` square.
fn painted(ctx: &Context, index: usize, pixels: usize, kind: &'static str) -> TextureHandle {
    let index = index % ART.len();
    let id = Id::unique(("spotifast-art", kind, index));
    if let Some(texture) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    let (from, to, mark) = ART[index];
    let mix = |a: [u8; 3], b: [u8; 3], t: f32| {
        let t = t.clamp(0.0, 1.0);
        [0, 1, 2].map(|c| (f32::from(a[c]) + (f32::from(b[c]) - f32::from(a[c])) * t) as u8)
    };
    let mut pixels_rgba = Vec::with_capacity(pixels * pixels * 4);
    let side = pixels as f32;
    for y in 0..pixels {
        for x in 0..pixels {
            let (u, v) = ((x as f32 + 0.5) / side, (y as f32 + 0.5) / side);
            let mut rgb = mix(from, to, (u * 0.4 + v * 0.8) / 1.2);
            let (dx, dy) = (u - 0.62, v - 0.4);
            let distance = (dx * dx + dy * dy).sqrt();
            let shape = match index % 3 {
                0 => (0.26 - distance) * 40.0,
                1 => ((distance * 22.0).sin() * 0.5 + 0.5 - 0.55) * 3.0 * (0.45 - distance),
                _ => ((v * 9.0).fract() - 0.55) * 4.0 * (0.7 - v),
            };
            rgb = mix(rgb, mark, shape.clamp(0.0, 0.85));
            pixels_rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    let image = ColorImage::from_rgba_unmultiplied([pixels, pixels], &pixels_rgba);
    let texture = ctx.load_texture(
        format!("spotifast-{kind}-{index}"),
        image,
        TextureOptions::LINEAR,
    );
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

/// A painted cover at full size.
pub(super) fn art(ctx: &Context, index: usize) -> TextureHandle {
    painted(ctx, index, 128, "art")
}

/// The same cover as an 8-pixel thumbnail, which linear filtering softens
/// when drawn large: the app's "softened thumbnail".
pub(super) fn thumbnail(ctx: &Context, index: usize) -> TextureHandle {
    painted(ctx, index, 8, "thumb")
}

/// Paints a cover, or the app's placeholder (a fill with a dim icon) when
/// there is none; round when the radius is half the width
/// (ui/widgets.rs:69).
pub(super) fn paint_cover(
    ui: &Ui,
    palette: &Palette,
    texture: Option<&TextureHandle>,
    rect: Rect,
    radius: f32,
    fallback: Icon,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let corner = CornerRadius::same(radius.min(127.0) as u8);
    if let Some(texture) = texture {
        egui::Image::new(egui::load::SizedTexture::from_handle(texture))
            .corner_radius(corner)
            .paint_at(ui, rect);
        return;
    }
    let fill = if palette.dark {
        palette.surface_hover
    } else {
        palette.surface_active
    };
    if radius >= rect.width() / 2.0 - 0.5 {
        ui.painter()
            .circle_filled(rect.center(), rect.width() / 2.0, fill);
    } else {
        ui.painter().rect_filled(rect, corner, fill);
    }
    let icon_size = (rect.width() * 0.42).clamp(12.0, 64.0);
    paint_icon(ui, fallback, rect, icon_size, palette.dim);
}

/// Allocates and paints a cover.
pub(super) fn cover(
    ui: &mut Ui,
    palette: &Palette,
    texture: Option<&TextureHandle>,
    size: f32,
    radius: f32,
) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_cover(ui, palette, texture, rect, radius, Icon::Image);
    rect
}

/// Lays out only the rows intersecting the clip rect, keeping a neighbour
/// on each side for Tab (ui/widgets.rs:347).
pub(super) fn virtual_rows(
    ui: &mut Ui,
    count: usize,
    row_height: f32,
    mut row: impl FnMut(&mut Ui, usize),
) {
    if count == 0 {
        return;
    }
    let previous_spacing = ui.spacing().item_spacing;
    ui.spacing_mut().item_spacing.y = 0.0;
    let clip = ui.clip_rect();
    let start_y = ui.cursor().top();
    let width = ui.available_width();
    let first = (((clip.top() - start_y) / row_height).floor().max(0.0) as usize)
        .min(count)
        .saturating_sub(1);
    let last = (((clip.bottom() - start_y) / row_height).ceil().max(0.0) as usize + 1).min(count);
    if first > 0 {
        ui.allocate_space(vec2(width, first as f32 * row_height));
    }
    for index in first..last {
        row(ui, index);
    }
    if last < count {
        ui.allocate_space(vec2(width, (count - last) as f32 * row_height));
    }
    ui.spacing_mut().item_spacing = previous_spacing;
}

/// A song row as the queue draws one: cover, title, artist, hover fill,
/// moved down by `shift` while rows part for a drop.
pub(super) fn song_row(
    ui: &mut Ui,
    palette: &Palette,
    id: Id,
    song: usize,
    height: f32,
    shift: f32,
    sense: Sense,
) -> Response {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let response = ui.interact(rect, id, sense);
    let (title, artist) = SONGS[song % SONGS.len()];
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{title}, {artist}"))
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let rect = rect.translate(vec2(0.0, shift));
    if ui.rect_contains_pointer(rect) || response.has_focus() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            palette
                .surface_hover
                .gamma_multiply(if palette.dark { 0.7 } else { 1.0 }),
        );
    }
    paint_song(ui, palette, rect, song);
    response
}

/// A row's cover and two lines inside `rect`.
pub(super) fn paint_song(ui: &Ui, palette: &Palette, rect: Rect, song: usize) {
    let (title, artist) = SONGS[song % SONGS.len()];
    let art_side = (rect.height() - 12.0).min(40.0);
    let art_rect = Rect::from_min_size(
        pos2(rect.left() + 8.0, rect.center().y - art_side / 2.0),
        Vec2::splat(art_side),
    );
    paint_cover(
        ui,
        palette,
        Some(&art(ui.ctx(), song)),
        art_rect,
        4.0,
        Icon::Image,
    );
    let left = art_rect.right() + 12.0;
    let painter = ui.painter();
    painter.text(
        pos2(left, rect.center().y - 1.0),
        egui::Align2::LEFT_BOTTOM,
        title,
        medium(14.0),
        palette.text,
    );
    painter.text(
        pos2(left, rect.center().y + 1.0),
        egui::Align2::LEFT_TOP,
        artist,
        regular(12.5),
        palette.secondary,
    );
}
