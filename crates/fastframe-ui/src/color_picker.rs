//! A colour picker in the shadcn look: a swatch (or a framed field) that
//! opens a popover with a palette of swatches, a saturation and value
//! square with hue and alpha sliders, and a hex input.

use egui::emath::GuiRounding as _;
use egui::{
    Align2, Color32, CornerRadius, Event, EventFilter, FontId, Id, Key, Mesh, Order, Pos2, Rect,
    Response, Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, WidgetText, pos2,
    vec2,
};

use crate::color::{darken, lighten, with_opacity};
use crate::{Icon, Size, Slider, Tokens, Tooltip, paint, tokens};

/// The popover's width, in points (gpui-kit's `w_72`).
const POPOVER_WIDTH: f32 = 288.0;
/// The popover's padding (gpui-kit's `p_3` plus the panel's `p_0p5`).
const POPOVER_PADDING: f32 = 14.0;
/// The gap between the trigger and the popover.
const POPOVER_GAP: f32 = 4.0;
/// A palette swatch's side (gpui-kit's `size_5`).
const SWATCH: f32 = 20.0;
/// The gap between swatches (gpui-kit's `gap_1`).
const SWATCH_GAP: f32 = 4.0;
/// The tailwind families of the palette, one row each (gpui-kit's order).
const PALETTE_FAMILIES: [&str; 9] = [
    "stone", "red", "orange", "yellow", "green", "cyan", "blue", "purple", "pink",
];
/// How tall the saturation and value square is.
const SQUARE_HEIGHT: f32 = 150.0;

/// A colour as hue (degrees), saturation, value and alpha, each but the
/// hue from 0 to 1, in sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hsva {
    pub(crate) h: f32,
    pub(crate) s: f32,
    pub(crate) v: f32,
    pub(crate) a: f32,
}

impl Hsva {
    /// The colour's hue, saturation, value and alpha.
    pub(crate) fn from_color(color: Color32) -> Self {
        let [r, g, b, a] = color.to_srgba_unmultiplied().map(|c| f32::from(c) / 255.0);
        let (h, s, v) = rgb_to_hsv(r, g, b);
        Self { h, s, v, a }
    }

    /// The colour, rounded to 8 bits a channel.
    pub(crate) fn to_color(self) -> Color32 {
        let (r, g, b) = hsv_to_rgb(self.h, self.s, self.v);
        let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_unmultiplied(byte(r), byte(g), byte(b), byte(self.a))
    }

    /// `self`, keeping `previous`'s hue where the colour has none (a grey)
    /// and its saturation where it has no value (black), so dragging
    /// through them does not lose where the user was.
    pub(crate) fn keeping(self, previous: Self) -> Self {
        let mut out = self;
        if out.v <= 0.0 {
            out.s = previous.s;
            out.h = previous.h;
        } else if out.s <= 0.0 {
            out.h = previous.h;
        }
        out
    }
}

/// RGB (0 to 1) as hue in degrees, saturation and value (0 to 1).
pub(crate) fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let h = if delta <= 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    let s = if max <= 0.0 { 0.0 } else { delta / max };
    (h, s, max)
}

/// Hue in degrees, saturation and value (0 to 1) as RGB (0 to 1).
pub(crate) fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    (r + m, g + m, b + m)
}

/// Parses `#rgb`, `#rgba`, `#rrggbb` and `#rrggbbaa`, with or without the
/// `#`, as gpui-kit's picker does.
pub(crate) fn parse_hex(value: &str) -> Option<Color32> {
    let value = value.trim();
    let value = value.strip_prefix('#').unwrap_or(value);
    if !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let (width, alpha) = match value.len() {
        3 => (1, false),
        4 => (1, true),
        6 => (2, false),
        8 => (2, true),
        _ => return None,
    };
    let channel = |index: usize| {
        let raw = u8::from_str_radix(&value[index * width..(index + 1) * width], 16).ok()?;
        // A single digit repeats, so `#fff` is white.
        Some(if width == 1 { raw * 0x11 } else { raw })
    };
    Some(Color32::from_rgba_unmultiplied(
        channel(0)?,
        channel(1)?,
        channel(2)?,
        if alpha { channel(3)? } else { 255 },
    ))
}

/// `#RRGGBB`, or `#RRGGBBAA` when the colour is translucent.
pub(crate) fn format_hex(color: Color32) -> String {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    if a < 255 {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

/// The palette's rows: each family from darkest to lightest, as gpui-kit
/// lays them out.
pub(crate) fn palette() -> Vec<Vec<Color32>> {
    PALETTE_FAMILIES
        .iter()
        .map(|family| {
            crate::tailwind::FAMILIES
                .iter()
                .find(|(name, _)| name == family)
                .map(|(_, shades)| {
                    shades
                        .iter()
                        .rev()
                        .map(|&(_, rgb)| crate::color::from_rgb(rgb))
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect()
}

/// gpui-kit's featured colours: the theme's six hues, each in full and
/// light.
fn featured(theme: &Tokens) -> Vec<Color32> {
    let h = &theme.hues;
    vec![
        h.red,
        h.red_light,
        h.blue,
        h.blue_light,
        h.green,
        h.green_light,
        h.yellow,
        h.yellow_light,
        h.cyan,
        h.cyan_light,
        h.magenta,
        h.magenta_light,
    ]
}

/// The side of `count` swatches that fit `width` with gaps, at most
/// [`SWATCH`] (gpui-kit's swatches shrink to fit their row).
pub(crate) fn swatch_side(width: f32, count: usize) -> f32 {
    if count == 0 {
        return SWATCH;
    }
    let gaps = SWATCH_GAP * (count as f32 - 1.0);
    ((width - gaps) / count as f32).clamp(0.0, SWATCH)
}

/// The colours a palette swatch draws with: its fill and border.
pub(crate) fn swatch_look(color: Color32, hovered: bool, pressed: bool) -> (Color32, Color32) {
    if pressed {
        (darken(color, 0.2), darken(color, 0.5))
    } else if hovered {
        (lighten(color, 0.1), darken(color, 0.3))
    } else {
        (color, darken(color, 0.1))
    }
}

/// The trigger square's side for `size` (gpui-kit's `size_with`).
pub(crate) fn trigger_side(size: Size) -> f32 {
    match size {
        Size::XSmall => 16.0,
        Size::Small => 20.0,
        Size::Medium => 32.0,
        Size::Large => 44.0,
    }
}

/// What a picker is bound to.
enum Value<'a> {
    Required(&'a mut Color32),
    Optional(&'a mut Option<Color32>),
}

impl Value<'_> {
    fn get(&self) -> Option<Color32> {
        match self {
            Self::Required(value) => Some(**value),
            Self::Optional(value) => **value,
        }
    }

    fn set(&mut self, color: Color32) {
        match self {
            Self::Required(value) => **value = color,
            Self::Optional(value) => **value = Some(color),
        }
    }
}

/// The panel showing in the popover.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Panel {
    #[default]
    Palette,
    Custom,
}

/// What a picker remembers between frames.
#[derive(Clone, Debug, Default)]
struct PickerState {
    open: bool,
    panel: Panel,
    /// The colour hovered or typed, shown before it is chosen.
    preview: Option<Color32>,
    /// The hex field's text.
    hex: String,
    /// The working colour, keeping a hue through greys.
    hsva: Option<Hsva>,
}

/// A colour picker: a swatch, or a framed field with
/// [`ColorPicker::field`], that opens a popover with gpui-kit's palette,
/// a saturation and value square with hue and alpha sliders, and a hex
/// input.
///
/// Clicking a swatch or pressing Enter in the hex input chooses the
/// colour and closes the popover; the square and sliders change it as they
/// move. Hovering a swatch previews it. Escape or a click outside closes the
/// popover, and the response is changed whenever the colour changes.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::ColorPicker;
///
/// let mut accent = egui::Color32::from_rgb(0x3b, 0x82, 0xf6);
/// if ui.add(ColorPicker::new(&mut accent).label("Accent")).changed() {
///     // save the colour
/// }
///
/// let mut tint: Option<egui::Color32> = None;
/// ui.add(ColorPicker::optional(&mut tint).field().placeholder("Pick a colour"));
/// # }
/// ```
#[must_use = "add it with `ui.add(picker)`"]
pub struct ColorPicker<'a> {
    value: Value<'a>,
    featured: Option<Vec<Color32>>,
    label: Option<WidgetText>,
    size: Size,
    field: bool,
    alpha: bool,
    placeholder: WidgetText,
    id_salt: Option<egui::IdSalt>,
    disabled: bool,
    open: Option<&'a mut bool>,
}

impl<'a> std::fmt::Debug for ColorPicker<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ColorPicker").finish_non_exhaustive()
    }
}

impl<'a> ColorPicker<'a> {
    /// A picker for `color`.
    pub fn new(color: &'a mut Color32) -> Self {
        Self::with_value(Value::Required(color))
    }

    /// A picker for a colour that may not be chosen yet.
    pub fn optional(color: &'a mut Option<Color32>) -> Self {
        Self::with_value(Value::Optional(color))
    }

    fn with_value(value: Value<'a>) -> Self {
        Self {
            value,
            featured: None,
            label: None,
            size: Size::Medium,
            field: false,
            alpha: true,
            placeholder: "Select...".into(),
            id_salt: None,
            disabled: false,
            open: None,
        }
    }

    /// Binds whether the popover is open, so the app can open or close it.
    pub fn open(mut self, open: &'a mut bool) -> Self {
        self.open = Some(open);
        self
    }

    /// The colours in the palette's first row, in place of the theme's
    /// twelve hues.
    pub fn featured_colors(mut self, colors: impl Into<Vec<Color32>>) -> Self {
        self.featured = Some(colors.into());
        self
    }

    /// Text beside the swatch, which also names the picker for assistive
    /// technology.
    pub fn label(mut self, label: impl Into<WidgetText>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The size of the swatch or field.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// A full-width framed field showing the swatch and its hex value, for
    /// forms (gpui-kit's `ColorSelect`).
    pub fn field(mut self) -> Self {
        self.field = true;
        self
    }

    /// What the field shows while no colour is chosen.
    pub fn placeholder(mut self, placeholder: impl Into<WidgetText>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Hides the alpha slider, for opaque colours only.
    pub fn no_alpha(mut self) -> Self {
        self.alpha = false;
        self
    }

    /// Distinguishes pickers whose position in the layout may change.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }

    /// Greys the picker out and ignores clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl egui::Widget for ColorPicker<'_> {
    fn ui(mut self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        let enabled = ui.is_enabled() && !self.disabled;
        let value = self.value.get();
        let (trigger, mut response) = if self.field {
            let width = if ui.available_width().is_finite() {
                ui.available_width()
            } else {
                240.0
            };
            ui.allocate_exact_size(
                vec2(width, theme.shape.controls.heights[self.size]),
                sense(enabled),
            )
        } else {
            let side = trigger_side(self.size);
            let label = self.label.as_ref().map(|label| {
                crate::bidi::reorder(label.clone().into_galley(
                    ui,
                    Some(egui::TextWrapMode::Extend),
                    f32::INFINITY,
                    FontId::proportional(theme.shape.controls.text_sizes[self.size]),
                ))
            });
            let width = side + label.as_ref().map_or(0.0, |g| 8.0 + g.size().x);
            let height = side.max(label.as_ref().map_or(0.0, |g| g.size().y));
            let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense(enabled));
            if let Some(galley) = label {
                let pos = pos2(
                    rect.left() + side + 8.0,
                    crate::paint::text_top(ui.ctx(), rect.center().y, &galley),
                );
                if let Some(text) = &self.label {
                    crate::rich_text::paint(ui.painter(), pos, galley, theme.foreground, text);
                }
            }
            (rect, response)
        };
        let id = self
            .id_salt
            .map_or(response.id, |salt| ui.make_persistent_id(salt))
            .with("fastframe-color-picker");
        let mut state: PickerState = ui.data(|data| data.get_temp(id)).unwrap_or_default();
        if let Some(open) = self.open.as_deref()
            && *open != state.open
        {
            state.open = *open;
            state.preview = value;
            state.hex = value.map(format_hex).unwrap_or_default();
        }

        if enabled && response.clicked() {
            state.open = !state.open;
            if state.open {
                state.preview = value;
                state.hex = value.map(format_hex).unwrap_or_default();
            }
        }
        if !enabled {
            state.open = false;
        }

        let name = self.label.as_ref().map_or("Colour", WidgetText::text);
        let hex = value.map(format_hex);
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::Button, enabled, name);
            info.current_text_value = hex.clone();
            info
        });
        let open = state.open;
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_expanded(open);
        });

        if ui.is_rect_visible(trigger) {
            if self.field {
                paint_field(
                    ui,
                    &theme,
                    trigger,
                    &response,
                    value,
                    self.size,
                    &self.placeholder,
                    open,
                );
            } else {
                paint_swatch_trigger(ui, &theme, trigger, &response, value, self.size, open);
            }
        }

        let mut changed = false;
        if state.open {
            let popup = show_popover(ui, &theme, id, trigger, &mut state, &mut self, value);
            changed = popup.changed;
            let (escape, pressed_at) = ui.input(|input| {
                (
                    input.key_pressed(Key::Escape),
                    input
                        .pointer
                        .any_pressed()
                        .then(|| input.pointer.interact_pos())
                        .flatten(),
                )
            });
            let outside =
                pressed_at.is_some_and(|pos| !popup.rect.contains(pos) && !trigger.contains(pos));
            if escape || outside || popup.close {
                state.open = false;
                if escape || popup.close {
                    response.request_focus();
                }
            }
        }
        if changed {
            response.mark_changed();
        }
        if let Some(open) = self.open.as_deref_mut() {
            *open = state.open;
        }
        ui.data_mut(|data| data.insert_temp(id, state));

        if !self.field
            && !open
            && let Some(hex) = hex
        {
            response = Tooltip::new(hex).show(response);
        }
        response
    }
}

fn sense(enabled: bool) -> Sense {
    if enabled {
        Sense::click()
    } else {
        Sense::hover()
    }
}

#[allow(clippy::too_many_arguments, reason = "one painter's inputs")]
fn paint_field(
    ui: &Ui,
    theme: &Tokens,
    rect: Rect,
    response: &Response,
    value: Option<Color32>,
    size: Size,
    placeholder: &WidgetText,
    open: bool,
) {
    let painter = ui.painter();
    let enabled = response.enabled();
    let outline = open || response.has_focus();
    painter.rect(
        rect,
        CornerRadius::from(theme.shape.radius),
        theme.background,
        Stroke::new(1.0, if outline { theme.ring } else { theme.input }),
        StrokeKind::Inside,
    );
    if crate::keyboard_focused(response) {
        paint::focus_ring(painter, rect, theme.shape.radius, theme);
    }
    let pad = theme.shape.controls.paddings[size];
    let side = match size {
        Size::XSmall => 12.0,
        Size::Small => 14.0,
        Size::Medium => 16.0,
        Size::Large => 20.0,
    };
    let swatch = Rect::from_min_size(
        pos2(rect.left() + pad, rect.center().y - side / 2.0),
        Vec2::splat(side),
    )
    .round_to_pixels(ui.pixels_per_point());
    let (fill, border) = match value {
        Some(color) => (color, darken(color, 0.3)),
        None => (Color32::TRANSPARENT, theme.input),
    };
    painter.rect(
        swatch,
        CornerRadius::from(theme.shape.radius / 2.0),
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let (text, color) = match value {
        Some(color) => (WidgetText::from(format_hex(color)), theme.foreground),
        None => (placeholder.clone(), theme.muted_foreground),
    };
    let color = if enabled {
        color
    } else {
        with_opacity(color, 0.5)
    };
    let caret = Rect::from_center_size(
        pos2(rect.right() - pad - side / 2.0, rect.center().y),
        Vec2::splat(side),
    );
    let text_rect = Rect::from_min_max(
        pos2(swatch.right() + 8.0, rect.top()),
        pos2(caret.left() - 8.0, rect.bottom()),
    );
    let font = if size == Size::XSmall {
        theme.shape.type_scale.caption.font_id(ui.ctx())
    } else {
        theme.shape.type_scale.body.font_id(ui.ctx())
    };
    let ink = crate::paint::cap_ink(ui.ctx(), &font);
    let galley = crate::bidi::reorder(crate::rich_text::no_wrap(ui, text, font, color));
    crate::paint::galley_with_ink(
        &painter.with_clip_rect(text_rect),
        pos2(text_rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        galley,
        color,
        ink,
    );
    Icon::ChevronDown.paint(painter, caret, theme.muted_foreground);
}

fn paint_swatch_trigger(
    ui: &Ui,
    theme: &Tokens,
    rect: Rect,
    response: &Response,
    value: Option<Color32>,
    size: Size,
    open: bool,
) {
    let side = trigger_side(size);
    let square = Rect::from_min_size(
        pos2(rect.left(), rect.center().y - side / 2.0),
        Vec2::splat(side),
    )
    .round_to_pixels(ui.pixels_per_point());
    let (fill, border) = match value {
        Some(color) => (color, darken(color, 0.3)),
        None => (theme.background, theme.input),
    };
    let fill = if response.enabled() {
        fill
    } else {
        with_opacity(fill, 0.5)
    };
    paint_checks(ui.painter(), square, theme.shape.radius, fill);
    ui.painter().rect(
        square,
        CornerRadius::from(theme.shape.radius),
        fill,
        Stroke::new(if open { 2.0 } else { 1.0 }, border),
        StrokeKind::Inside,
    );
    if crate::keyboard_focused(response) {
        paint::focus_ring(ui.painter(), square, theme.shape.radius, theme);
    }
}

/// A grey checkerboard behind a translucent colour, so its alpha shows.
fn paint_checks(painter: &egui::Painter, rect: Rect, radius: f32, color: Color32) {
    if color.a() == 255 {
        return;
    }
    let cell = 4.0;
    painter.rect_filled(rect, CornerRadius::from(radius), Color32::WHITE);
    let clip = painter.with_clip_rect(rect.shrink(radius.min(rect.width() / 2.0) * 0.3));
    let columns = (rect.width() / cell).ceil() as i32;
    let rows = (rect.height() / cell).ceil() as i32;
    for y in 0..rows {
        for x in 0..columns {
            if (x + y) % 2 == 0 {
                let min = rect.min + vec2(x as f32 * cell, y as f32 * cell);
                clip.rect_filled(
                    Rect::from_min_size(min, Vec2::splat(cell)).intersect(rect),
                    0.0,
                    Color32::from_gray(204),
                );
            }
        }
    }
}

/// What happened in the popover this frame.
struct Popup {
    rect: Rect,
    changed: bool,
    close: bool,
}

fn show_popover(
    ui: &Ui,
    theme: &Tokens,
    id: Id,
    trigger: Rect,
    state: &mut PickerState,
    picker: &mut ColorPicker<'_>,
    value: Option<Color32>,
) -> Popup {
    let ctx = ui.ctx().clone();
    let screen = ctx.content_rect();
    let size_id = id.with("size");
    let last_size: Vec2 = ctx
        .data(|data| data.get_temp(size_id))
        .unwrap_or(vec2(POPOVER_WIDTH, 360.0));
    let pos = popover_position(trigger, last_size, screen);
    let mut changed = false;
    let mut close = false;
    let area = egui::Area::new(id.with("popover"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .constrain(true)
        .show(&ctx, |ui| {
            let frame = egui::Frame::new()
                .fill(theme.popover)
                .stroke(Stroke::new(1.0, theme.border))
                .corner_radius(CornerRadius::from(
                    theme.shape.radius_lg.max(theme.shape.radius),
                ))
                .inner_margin(POPOVER_PADDING)
                .shadow(theme.shadows().color_picker);
            frame.show(ui, |ui| {
                let width = POPOVER_WIDTH - 2.0 * POPOVER_PADDING;
                ui.set_width(width);
                let space = crate::theme::spacing(ui.ctx());
                ui.spacing_mut().item_spacing = vec2(0.0, space.medium);
                panel_tabs(ui, theme, &mut state.panel, width);
                match state.panel {
                    Panel::Palette => {
                        let featured = picker.featured.clone().unwrap_or_else(|| featured(theme));
                        if let Some(color) = palette_panel(ui, theme, state, &featured, value) {
                            picker.value.set(color);
                            state.hsva = Some(Hsva::from_color(color));
                            changed = true;
                            close = true;
                        }
                    }
                    Panel::Custom => {
                        let black = Hsva {
                            h: 0.0,
                            s: 0.0,
                            v: 0.0,
                            a: 1.0,
                        };
                        let current = match (state.hsva, value) {
                            (Some(hsva), Some(color)) if hsva.to_color() == color => hsva,
                            (previous, Some(color)) => {
                                Hsva::from_color(color).keeping(previous.unwrap_or(black))
                            }
                            (previous, None) => previous.unwrap_or(black),
                        };
                        let next = custom_panel(ui, theme, current, width, picker.alpha);
                        if next != current {
                            state.hsva = Some(next);
                            let color = next.to_color();
                            picker.value.set(color);
                            state.preview = Some(color);
                            state.hex = format_hex(color);
                            changed = true;
                        }
                    }
                }
                if let Some(color) = hex_row(ui, theme, id, state, value) {
                    picker.value.set(color);
                    state.hsva = Some(Hsva::from_color(color));
                    changed = true;
                    close = true;
                }
            });
        });
    let rect = area.response.rect;
    ctx.data_mut(|data| data.insert_temp(size_id, rect.size()));
    Popup {
        rect,
        changed,
        close,
    }
}

/// Where the popover goes: below the trigger's left edge, above it when
/// there is no room below, and inside the screen.
pub(crate) fn popover_position(trigger: Rect, size: Vec2, screen: Rect) -> Pos2 {
    let below = trigger.bottom() + POPOVER_GAP;
    let above = trigger.top() - POPOVER_GAP - size.y;
    let y = if below + size.y > screen.bottom() && above >= screen.top() {
        above
    } else {
        below
    };
    let x = trigger
        .left()
        .min(screen.right() - size.x)
        .max(screen.left());
    pos2(x, y)
}

/// gpui-kit's segmented tab bar between the two panels.
fn panel_tabs(ui: &mut Ui, theme: &Tokens, panel: &mut Panel, width: f32) {
    let (bar, _) = ui.allocate_exact_size(vec2(width, 32.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(
        bar,
        CornerRadius::from(theme.shape.radius),
        theme.tab.bar_segmented,
    );
    let inner = bar.shrink(3.0);
    let half = inner.width() / 2.0;
    for (index, (label, which)) in [("Palette", Panel::Palette), ("Custom", Panel::Custom)]
        .into_iter()
        .enumerate()
    {
        let rect = Rect::from_min_size(
            inner.min + vec2(index as f32 * half, 0.0),
            vec2(half, inner.height()),
        );
        let response = ui.interact(rect, ui.scope_id().with(("panel", index)), Sense::click());
        let selected = *panel == which;
        response.widget_info(|| WidgetInfo::selected(Role::Tab, true, selected, label));
        if response.clicked() {
            *panel = which;
        }
        let painter = ui.painter();
        if selected {
            painter.rect_filled(
                rect.translate(vec2(0.0, 1.0)),
                CornerRadius::from((theme.shape.radius - 2.0).max(0.0)),
                Color32::from_black_alpha(12),
            );
            painter.rect_filled(
                rect,
                CornerRadius::from((theme.shape.radius - 2.0).max(0.0)),
                theme.tab.active,
            );
        }
        let color = if selected {
            theme.tab.active_foreground
        } else if response.hovered() {
            theme.foreground
        } else {
            theme.tab.foreground
        };
        crate::paint::text(
            painter,
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            theme.shape.type_scale.body.font_id(ui.ctx()),
            color,
        );
        if crate::keyboard_focused(&response) {
            paint::focus_ring(painter, rect, theme.shape.radius, theme);
        }
    }
}

/// The featured row and the palette grid. Returns the colour clicked.
fn palette_panel(
    ui: &mut Ui,
    theme: &Tokens,
    state: &mut PickerState,
    featured: &[Color32],
    value: Option<Color32>,
) -> Option<Color32> {
    let mut chosen = None;
    let width = ui.available_width();
    let mut row = |ui: &mut Ui, colors: &[Color32], chosen: &mut Option<Color32>| {
        let side = swatch_side(width, colors.len());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(SWATCH_GAP, 0.0);
            for &color in colors {
                let response = swatch(ui, theme, color, side, value == Some(color));
                if response.hovered() || response.gained_focus() {
                    state.preview = Some(color);
                    state.hex = format_hex(color);
                }
                if response.clicked() {
                    *chosen = Some(color);
                }
            }
        });
    };
    row(ui, featured, &mut chosen);
    separator(ui, theme);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, SWATCH_GAP);
        ui.vertical(|ui| {
            for colors in palette() {
                row(ui, &colors, &mut chosen);
            }
        });
    });
    chosen
}

/// One palette swatch, announced as a radio button named by its hex.
fn swatch(ui: &mut Ui, theme: &Tokens, color: Color32, side: f32, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let rect = rect.round_to_pixels(ui.pixels_per_point());
    response
        .widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, format_hex(color)));
    let (fill, border) = swatch_look(
        color,
        response.hovered(),
        response.is_pointer_button_down_on(),
    );
    let painter = ui.painter();
    painter.rect(
        rect,
        0.0,
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    // ZapFast marks the chosen swatch with a ring in the text colour.
    if selected {
        painter.rect_stroke(
            rect.expand(1.5),
            CornerRadius::from(2),
            Stroke::new(1.5, theme.foreground),
            StrokeKind::Outside,
        );
    }
    if crate::keyboard_focused(&response) {
        paint::focus_ring(painter, rect, 0.0, theme);
    }
    response
}

fn separator(ui: &mut Ui, theme: &Tokens) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, theme.border);
}

/// The saturation and value square, then the hue and alpha sliders.
fn custom_panel(ui: &mut Ui, theme: &Tokens, hsva: Hsva, width: f32, alpha: bool) -> Hsva {
    let mut next = hsva;
    let (s, v) = sv_square(ui, theme, hsva, width);
    next.s = s;
    next.v = v;
    ui.scope(|ui| {
        let space = crate::theme::spacing(ui.ctx());
        ui.spacing_mut().item_spacing = vec2(0.0, space.small);
        let mut hue = hsva.h;
        slider_row(ui, theme, "Hue", &mut hue, 0.0..=360.0, |painter, rect| {
            paint_hue_track(painter, rect);
        });
        next.h = hue;
        if alpha {
            let mut percent = (hsva.a * 100.0).round();
            let opaque = Hsva { a: 1.0, ..next }.to_color();
            slider_row(
                ui,
                theme,
                "Alpha",
                &mut percent,
                0.0..=100.0,
                |painter, rect| {
                    paint_checks(painter, rect, 0.0, Color32::TRANSPARENT);
                    paint_gradient(painter, rect, with_opacity(opaque, 0.0), opaque);
                },
            );
            if (percent - (hsva.a * 100.0).round()).abs() > f32::EPSILON {
                next.a = percent / 100.0;
            }
        }
    });
    next
}

/// One labelled slider over a painted track: label, slider, value.
fn slider_row(
    ui: &mut Ui,
    theme: &Tokens,
    label: &str,
    value: &mut f32,
    bounds: std::ops::RangeInclusive<f32>,
    track: impl FnOnce(&egui::Painter, Rect),
) {
    let label_color = with_opacity(theme.foreground, 0.7);
    let width = ui.available_width();
    let (row, _) = ui.allocate_exact_size(vec2(width, 32.0), Sense::hover());
    let painter = ui.painter();
    let font = theme.shape.type_scale.caption.font_id(ui.ctx());
    crate::paint::text(
        painter,
        pos2(row.left(), row.center().y),
        Align2::LEFT_CENTER,
        label,
        font.clone(),
        label_color,
    );
    crate::paint::text(
        painter,
        pos2(row.right(), row.center().y),
        Align2::RIGHT_CENTER,
        format!("{:.0}", value),
        font,
        label_color,
    );
    let slider_rect = Rect::from_min_max(
        pos2(row.left() + 64.0 + 8.0, row.top()),
        pos2(row.right() - 40.0 - 8.0, row.bottom()),
    );
    let track_rect = Rect::from_center_size(slider_rect.center(), vec2(slider_rect.width(), 10.0))
        .round_to_pixels(ui.pixels_per_point());
    track(painter, track_rect);
    let mut child = ui.new_child(UiBuilder::new().max_rect(slider_rect));
    child.add(
        Slider::new(value, bounds.clone())
            .step(1.0)
            .length(slider_rect.width())
            .bar_color(Color32::TRANSPARENT)
            .label(label),
    );
    // The transparent bar leaves the thumb without its edge; draw one so it
    // shows on light colours.
    let scale = (*value - bounds.start()) / (bounds.end() - bounds.start()).max(f32::EPSILON);
    let center = pos2(
        track_rect.left() + scale.clamp(0.0, 1.0) * track_rect.width(),
        track_rect.center().y,
    )
    .round_to_pixels(ui.pixels_per_point());
    ui.painter().circle_stroke(
        center,
        8.0,
        Stroke::new(1.0, with_opacity(theme.foreground, 0.3)),
    );
}

/// A rainbow through the six primary and secondary hues.
fn paint_hue_track(painter: &egui::Painter, rect: Rect) {
    let mut mesh = Mesh::default();
    let stops = 6;
    for i in 0..=stops {
        let t = i as f32 / stops as f32;
        let (r, g, b) = hsv_to_rgb(t * 360.0, 1.0, 1.0);
        let color = Color32::from_rgb(
            (r * 255.0).round() as u8,
            (g * 255.0).round() as u8,
            (b * 255.0).round() as u8,
        );
        let x = rect.left() + t * rect.width();
        mesh.colored_vertex(pos2(x, rect.top()), color);
        mesh.colored_vertex(pos2(x, rect.bottom()), color);
        if i > 0 {
            let base = (i as u32 - 1) * 2;
            mesh.add_triangle(base, base + 1, base + 2);
            mesh.add_triangle(base + 1, base + 2, base + 3);
        }
    }
    painter.add(mesh);
}

/// A left-to-right gradient.
fn paint_gradient(painter: &egui::Painter, rect: Rect, from: Color32, to: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), from);
    mesh.colored_vertex(rect.left_bottom(), from);
    mesh.colored_vertex(rect.right_top(), to);
    mesh.colored_vertex(rect.right_bottom(), to);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    painter.add(mesh);
}

/// Saturation and value at a point in the square: saturation grows to the
/// right, value to the top.
pub(crate) fn sv_at(rect: Rect, pos: Pos2) -> (f32, f32) {
    let s = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
    let v = 1.0 - ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
    (s, v)
}

/// The saturation and value square: white, the hue and black at its
/// corners. Drag in it, or focus it and use the arrow keys (Shift for ten
/// steps).
fn sv_square(ui: &mut Ui, theme: &Tokens, hsva: Hsva, width: f32) -> (f32, f32) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, SQUARE_HEIGHT), Sense::click_and_drag());
    let rect = rect.round_to_pixels(ui.pixels_per_point());
    let (mut s, mut v) = (hsva.s, hsva.v);
    if let Some(pos) = response.interact_pointer_pos() {
        (s, v) = sv_at(rect, pos);
        response.request_focus();
    }
    if response.has_focus() {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                response.id,
                EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
        });
        ui.input(|input| {
            for event in &input.events {
                if let Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = event
                {
                    let step = if modifiers.shift { 0.1 } else { 0.01 };
                    match key {
                        Key::ArrowLeft => s = (s - step).max(0.0),
                        Key::ArrowRight => s = (s + step).min(1.0),
                        Key::ArrowUp => v = (v + step).min(1.0),
                        Key::ArrowDown => v = (v - step).max(0.0),
                        _ => {}
                    }
                }
            }
        });
    }
    response.widget_info(|| {
        WidgetInfo::labeled(
            Role::Slider,
            true,
            format!("Saturation {:.0}%, brightness {:.0}%", s * 100.0, v * 100.0),
        )
    });

    let (r, g, b) = hsv_to_rgb(hsva.h, 1.0, 1.0);
    let hue = Color32::from_rgb(
        (r * 255.0).round() as u8,
        (g * 255.0).round() as u8,
        (b * 255.0).round() as u8,
    );
    // HSV is bilinear between these corners in sRGB, which is how the
    // mesh interpolates.
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), Color32::WHITE);
    mesh.colored_vertex(rect.right_top(), hue);
    mesh.colored_vertex(rect.left_bottom(), Color32::BLACK);
    mesh.colored_vertex(rect.right_bottom(), Color32::BLACK);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    let painter = ui.painter();
    painter.add(mesh);
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, theme.border),
        StrokeKind::Inside,
    );
    let thumb = pos2(
        rect.left() + s * rect.width(),
        rect.top() + (1.0 - v) * rect.height(),
    );
    painter.circle_stroke(thumb, 6.0, Stroke::new(2.0, Color32::WHITE));
    painter.circle_stroke(thumb, 7.5, Stroke::new(1.0, Color32::from_black_alpha(90)));
    if crate::keyboard_focused(&response) {
        paint::focus_ring(painter, rect, 0.0, theme);
    }
    (s, v)
}

/// The preview swatch and hex input under the panels. Returns a colour
/// entered with Enter.
fn hex_row(
    ui: &mut Ui,
    theme: &Tokens,
    id: Id,
    state: &mut PickerState,
    value: Option<Color32>,
) -> Option<Color32> {
    let shown = state.preview.or(value)?;
    separator(ui, theme);
    let mut chosen = None;
    ui.horizontal(|ui| {
        let space = crate::theme::spacing(ui.ctx());
        ui.spacing_mut().item_spacing = vec2(space.small, 0.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(SWATCH), Sense::hover());
        paint_checks(ui.painter(), rect, theme.shape.radius, shown);
        ui.painter().rect(
            rect,
            CornerRadius::from(theme.shape.radius),
            shown,
            Stroke::new(1.0, darken(shown, 0.2)),
            StrokeKind::Inside,
        );
        let height = theme.shape.controls.heights[Size::Small];
        let (field, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let edit_id = id.with("hex");
        let focused = ui.memory(|memory| memory.has_focus(edit_id));
        ui.painter().rect(
            field,
            CornerRadius::from(theme.shape.radius),
            theme.background,
            Stroke::new(1.0, if focused { theme.ring } else { theme.input }),
            StrokeKind::Inside,
        );
        // One line of the font, its capitals centred (`paint::line_rect`).
        let font = theme.shape.type_scale.body.font_id(ui.ctx());
        let line = crate::paint::line_rect(
            ui.ctx(),
            field.center().y,
            &font,
            field.shrink2(vec2(10.0, 0.0)).x_range(),
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(line));
        child.spacing_mut().interact_size.y = line.height();
        // Laid out as the text typed into it and `paint::line_rect` are,
        // on the line's baseline, not centred in egui's rounded row.
        child.style_mut().override_text_valign = Some(egui::Align::BOTTOM);
        child.visuals_mut().override_text_color = Some(theme.foreground);
        let output = egui::TextEdit::singleline(&mut state.hex)
            .id(edit_id)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .font(font)
            .align(egui::Align2::LEFT_CENTER)
            .min_size(vec2(field.width() - 20.0, line.height()))
            .desired_width(field.width() - 20.0)
            .char_limit(9)
            .show(&mut child);
        if output.response.changed()
            && let Some(color) = parse_hex(&state.hex)
        {
            state.preview = Some(color);
        }
        let entered =
            output.response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        if entered && let Some(color) = parse_hex(&state.hex) {
            chosen = Some(color);
        }
    });
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_round_trips_the_primaries_and_greys() {
        for (rgb, hsv) in [
            ((1.0, 0.0, 0.0), (0.0, 1.0, 1.0)),
            ((0.0, 1.0, 0.0), (120.0, 1.0, 1.0)),
            ((0.0, 0.0, 1.0), (240.0, 1.0, 1.0)),
            ((1.0, 1.0, 0.0), (60.0, 1.0, 1.0)),
            ((1.0, 0.0, 1.0), (300.0, 1.0, 1.0)),
            ((0.5, 0.5, 0.5), (0.0, 0.0, 0.5)),
            ((0.0, 0.0, 0.0), (0.0, 0.0, 0.0)),
        ] {
            assert_eq!(rgb_to_hsv(rgb.0, rgb.1, rgb.2), hsv);
            let back = hsv_to_rgb(hsv.0, hsv.1, hsv.2);
            assert!((back.0 - rgb.0).abs() < 1e-5 && (back.1 - rgb.1).abs() < 1e-5);
            assert!((back.2 - rgb.2).abs() < 1e-5);
        }
        assert_eq!(hsv_to_rgb(360.0, 1.0, 1.0), (1.0, 0.0, 0.0));
    }

    #[test]
    fn every_byte_colour_survives_hsva() {
        for r in (0..=255).step_by(17) {
            for g in (0..=255).step_by(51) {
                for b in (0..=255).step_by(85) {
                    let color = Color32::from_rgba_unmultiplied(r, g, b, 128);
                    assert_eq!(Hsva::from_color(color).to_color(), color);
                }
            }
        }
    }

    #[test]
    fn a_grey_keeps_the_hue_it_was_dragged_from() {
        let red = Hsva::from_color(Color32::RED);
        let grey = Hsva::from_color(Color32::from_gray(128)).keeping(red);
        assert_eq!(grey.h, red.h);
        let tinted = Hsva {
            h: 200.0,
            s: 0.7,
            v: 0.6,
            a: 1.0,
        };
        let black = Hsva::from_color(Color32::BLACK).keeping(tinted);
        assert_eq!((black.h, black.s), (200.0, 0.7));
    }

    #[test]
    fn hex_parses_every_form_and_rejects_the_rest() {
        assert_eq!(parse_hex("#fff"), Some(Color32::WHITE));
        assert_eq!(parse_hex("f00"), Some(Color32::RED));
        assert_eq!(
            parse_hex("#0000ff80"),
            Some(Color32::from_rgba_unmultiplied(0, 0, 255, 0x80))
        );
        assert_eq!(
            parse_hex("#1238"),
            Some(Color32::from_rgba_unmultiplied(0x11, 0x22, 0x33, 0x88))
        );
        assert_eq!(
            parse_hex(" #3B82F6 "),
            Some(Color32::from_rgb(0x3b, 0x82, 0xf6))
        );
        for bad in ["", "#", "#12", "#12345", "#gggggg", "+12345", "#1234567"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
    }

    #[test]
    fn hex_formats_upper_case_with_alpha_only_when_translucent() {
        assert_eq!(format_hex(Color32::from_rgb(0x3b, 0x82, 0xf6)), "#3B82F6");
        // Colour32 premultiplies, so only full channels survive half alpha.
        assert_eq!(
            format_hex(Color32::from_rgba_unmultiplied(0xff, 0x00, 0xff, 0x80)),
            "#FF00FF80"
        );
        let color = Color32::from_rgba_unmultiplied(1, 2, 3, 4);
        assert_eq!(parse_hex(&format_hex(color)), Some(color));
    }

    #[test]
    fn the_palette_runs_dark_to_light_in_nine_rows_of_eleven() {
        let rows = palette();
        assert_eq!(rows.len(), 9);
        for row in &rows {
            assert_eq!(row.len(), 11);
        }
        // stone-950 first, stone-50 last.
        assert_eq!(rows[0][0], crate::color::from_rgb(0x0c0a09));
        assert_eq!(rows[0][10], crate::color::from_rgb(0xfafaf9));
    }

    #[test]
    fn swatches_shrink_to_fit_their_row() {
        let inner = POPOVER_WIDTH - 2.0 * POPOVER_PADDING;
        assert_eq!(swatch_side(inner, 11), SWATCH);
        assert_eq!(swatch_side(inner, 12), (inner - 44.0) / 12.0);
        assert!(swatch_side(inner, 12) < SWATCH);
    }

    #[test]
    fn swatch_states_darken_the_border() {
        let color = Color32::from_rgb(0x3b, 0x82, 0xf6);
        assert_eq!(
            swatch_look(color, false, false),
            (color, darken(color, 0.1))
        );
        assert_eq!(swatch_look(color, true, false).1, darken(color, 0.3));
        assert_eq!(
            swatch_look(color, true, true),
            (darken(color, 0.2), darken(color, 0.5))
        );
    }

    #[test]
    fn the_square_maps_corners_to_saturation_and_value() {
        let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(100.0, 50.0));
        assert_eq!(sv_at(rect, rect.left_top()), (0.0, 1.0));
        assert_eq!(sv_at(rect, rect.right_bottom()), (1.0, 0.0));
        assert_eq!(sv_at(rect, pos2(-50.0, 500.0)), (0.0, 0.0));
        assert_eq!(sv_at(rect, rect.center()), (0.5, 0.5));
    }

    #[test]
    fn the_popover_flips_above_and_stays_on_screen() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let size = vec2(288.0, 300.0);
        let near_top = Rect::from_min_size(pos2(10.0, 10.0), vec2(32.0, 32.0));
        assert_eq!(popover_position(near_top, size, screen), pos2(10.0, 46.0));
        let near_bottom = Rect::from_min_size(pos2(700.0, 500.0), vec2(32.0, 32.0));
        assert_eq!(
            popover_position(near_bottom, size, screen),
            pos2(512.0, 196.0)
        );
    }

    #[test]
    fn the_trigger_follows_gpui_kit_sizes() {
        let mut sizes = Vec::new();
        crate::test_ui(|ui| {
            let mut color = Color32::RED;
            for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                sizes.push(
                    ui.add(ColorPicker::new(&mut color).size(size))
                        .rect
                        .height(),
                );
            }
        });
        assert_eq!(sizes, vec![16.0, 20.0, 32.0, 44.0]);
    }

    #[test]
    fn an_open_picker_draws_its_popover() {
        let ctx = egui::Context::default();
        let mut color = Color32::RED;
        for frame in 0..2 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.add(ColorPicker::new(&mut color).id_salt("picker"));
                if frame == 0 {
                    let key = ui
                        .make_persistent_id(egui::IdSalt::new("picker"))
                        .with("fastframe-color-picker");
                    ui.data_mut(|data| {
                        data.insert_temp(
                            key,
                            PickerState {
                                open: true,
                                ..PickerState::default()
                            },
                        );
                    });
                }
            });
            output.textures_delta.clear();
        }
        let popover = ctx.memory(|memory| {
            memory
                .areas()
                .visible_layer_ids()
                .into_iter()
                .any(|layer| layer.order == Order::Foreground)
        });
        assert!(popover);
    }
}
