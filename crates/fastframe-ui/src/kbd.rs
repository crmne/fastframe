//! Keyboard shortcuts drawn as keycaps.

use std::borrow::Cow;

use egui::{
    Color32, CornerRadius, Key, KeyboardShortcut, Modifiers, Response, Role, Sense, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo, os::OperatingSystem,
};

use crate::{Weight, tokens};

/// How a look draws its keycaps: a [`Kbd`] and the shortcut of a menu row
/// shown with [`MenuItem::keycap`](crate::MenuItem::keycap). A look sets it
/// once in [`Shape::keycap`](crate::Shape::keycap); the default is a
/// borderless cap filled with the muted colour, in the caption style's
/// weight. Its colours, corners and padding come from the look's tokens
/// unless the style names its own, so a look's keycaps do not depend on
/// its tokens lining up.
///
/// ```
/// use fastframe_ui::{KeycapStyle, Look, Weight};
///
/// let look = Look::shadcn().with_shape(|shape| {
///     // Bordered caps with medium text, in every menu and every `Kbd`.
///     shape.keycap = KeycapStyle {
///         outline: true,
///         weight: Some(Weight::Medium),
///         ..KeycapStyle::default()
///     };
/// });
/// # let _ = look;
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KeycapStyle {
    /// Bordered on the background, as [`Kbd::outline`] draws one, rather
    /// than filled with the muted colour.
    pub outline: bool,
    /// The weight of the keycap's text. `None` takes the caption style's.
    pub weight: Option<Weight>,
    /// The cap's fill. `None` takes the muted colour, or the background
    /// when [`outline`](Self::outline)d.
    pub fill: Option<Color32>,
    /// The colour of a one-point border round the cap, which a cap that
    /// is not [`outline`](Self::outline)d then has too. `None` takes the
    /// border colour when outlined, and no border otherwise.
    pub border: Option<Color32>,
    /// The radius of its corners, in points. `None` takes half the look's
    /// [`radius`](crate::Shape::radius).
    pub radius: Option<f32>,
    /// The space between the text and the cap's edge on each side, in
    /// points: across, then up and down. `None` takes 4 by 2. The cap is
    /// never narrower than 20 points.
    pub padding: Option<Vec2>,
}

impl KeycapStyle {
    /// The font a keycap's text draws with under `theme`: the caption
    /// style, in this style's weight when it sets one.
    pub(crate) fn font_id(self, theme: &crate::Tokens, ctx: &egui::Context) -> egui::FontId {
        let mut caption = theme.shape.type_scale.caption;
        if let Some(weight) = self.weight {
            caption.weight = weight;
        }
        caption.font_id(ctx)
    }

    /// The width of the border round a keycap: one point when outlined
    /// or given a border colour.
    pub(crate) fn border(self) -> f32 {
        if self.outline || self.border.is_some() {
            1.0
        } else {
            0.0
        }
    }

    /// The cap's fill and its border under `theme`.
    fn colors(self, theme: &crate::Tokens) -> (Color32, Stroke) {
        let (fill, stroke) = if self.outline {
            (theme.background, Stroke::new(1.0, theme.border))
        } else {
            (theme.muted, Stroke::NONE)
        };
        (
            self.fill.unwrap_or(fill),
            self.border.map_or(stroke, |color| Stroke::new(1.0, color)),
        )
    }
}

/// What a keycap shows.
enum Keys<'a> {
    Text(Cow<'a, str>),
    Shortcut(KeyboardShortcut),
}

/// A keycap showing a key or a shortcut, such as "Ctrl+K" or "⌘K".
///
/// A [`KeyboardShortcut`] is written the way the platform writes it:
/// modifier symbols in the order ⌃⌥⇧⌘ on macOS, and names joined by "+"
/// elsewhere.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use egui::{Key, KeyboardShortcut, Modifiers};
/// use fastframe_ui::Kbd;
///
/// ui.add(Kbd::shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::K)));
/// ui.add(Kbd::new("Esc").outline());
/// # }
/// ```
#[must_use = "add it with `ui.add(kbd)`"]
pub struct Kbd<'a> {
    keys: Keys<'a>,
    /// `Some(true)` from [`Kbd::outline`]; `None` follows the look.
    outline: Option<bool>,
    plain: bool,
}

impl std::fmt::Debug for Kbd<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Kbd").finish_non_exhaustive()
    }
}

impl<'a> Kbd<'a> {
    /// A keycap with this text as is.
    pub fn new(text: impl Into<Cow<'a, str>>) -> Self {
        Self {
            keys: Keys::Text(text.into()),
            outline: None,
            plain: false,
        }
    }

    /// A keycap for a shortcut, written for the platform the app runs on.
    pub fn shortcut(shortcut: KeyboardShortcut) -> Self {
        Self {
            keys: Keys::Shortcut(shortcut),
            outline: None,
            plain: false,
        }
    }

    /// A bordered keycap on the background, for dense surfaces, whatever
    /// the look's [`KeycapStyle`] says.
    pub fn outline(mut self) -> Self {
        self.outline = Some(true);
        self
    }

    /// Only the text, in muted colour, without the keycap: for a shortcut
    /// hint in a menu row.
    pub fn plain(mut self) -> Self {
        self.plain = true;
        self
    }

    /// `shortcut` written out for its keycap: `⌃⌥⇧⌘K` on macOS,
    /// `Ctrl+Alt+Shift+K` elsewhere.
    #[must_use]
    pub fn format(shortcut: &KeyboardShortcut, mac: bool) -> String {
        let Modifiers {
            alt,
            ctrl,
            shift,
            mac_cmd,
            command,
        } = shortcut.modifiers;
        // `command` is Cmd on macOS and Ctrl elsewhere.
        let ctrl = ctrl || (command && !mac);
        let cmd = mac_cmd || (command && mac);
        let mut parts: Vec<&str> = Vec::new();
        if ctrl {
            parts.push(if mac { "⌃" } else { "Ctrl" });
        }
        if alt {
            parts.push(if mac { "⌥" } else { "Alt" });
        }
        if shift {
            parts.push(if mac { "⇧" } else { "Shift" });
        }
        if cmd {
            parts.push(if mac { "⌘" } else { "Win" });
        }
        let key = key_name(shortcut.logical_key, mac);
        parts.push(&key);
        parts.join(if mac { "" } else { "+" })
    }
}

/// A key written out for a keycap: a symbol on macOS where it has one,
/// a name elsewhere.
fn key_name(key: Key, mac: bool) -> String {
    let symbol = |mac_symbol: &str, name: &str| {
        if mac {
            mac_symbol.to_owned()
        } else {
            name.to_owned()
        }
    };
    match key {
        Key::Backspace => symbol("⌫", "Backspace"),
        Key::Delete => symbol("⌫", "Delete"),
        Key::Escape => symbol("⎋", "Esc"),
        Key::Enter => symbol("⏎", "Enter"),
        Key::ArrowLeft => symbol("←", "Left"),
        Key::ArrowRight => symbol("→", "Right"),
        Key::ArrowUp => symbol("↑", "Up"),
        Key::ArrowDown => symbol("↓", "Down"),
        Key::PageUp => "Page Up".to_owned(),
        Key::PageDown => "Page Down".to_owned(),
        // Punctuation as its character ("/", "-"), the rest by name.
        Key::Minus => "-".to_owned(),
        key => {
            let symbol = key.symbol_or_name();
            if symbol.chars().count() == 1 {
                symbol.to_uppercase()
            } else {
                key.name().to_owned()
            }
        }
    }
}

/// The size of a keycap in `style` around text of `text` size in
/// `font_size` points: caption text (12 points by default) with a line
/// height of 1, the style's padding (2 and 4 points by default), and at
/// least 20 points wide, plus its border on every side.
pub(crate) fn keycap_size(text: Vec2, font_size: f32, style: KeycapStyle) -> Vec2 {
    let border = style.border();
    let padding = style.padding.unwrap_or(Vec2::new(4.0, 2.0));
    Vec2::new(
        (text.x + 2.0 * padding.x).max(20.0).ceil() + 2.0 * border,
        (font_size + 2.0 * padding.y).ceil() + 2.0 * border,
    )
}

/// Paints a keycap in `style` at `rect`, on whole pixels, with `galley`
/// centred in it in `color`: filled with the muted colour, or outlined on
/// the background, unless the style names its own colours.
pub(crate) fn paint_keycap(
    painter: &egui::Painter,
    theme: &crate::Tokens,
    rect: egui::Rect,
    galley: std::sync::Arc<egui::Galley>,
    color: egui::Color32,
    style: KeycapStyle,
) {
    let (fill, stroke) = style.colors(theme);
    painter.rect(
        rect,
        CornerRadius::from(style.radius.unwrap_or(theme.shape.radius / 2.0)),
        fill,
        stroke,
        StrokeKind::Inside,
    );
    let position = (rect.center() - galley.size() / 2.0).round();
    painter.galley_with_override_text_color(position, galley, color);
}

impl egui::Widget for Kbd<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        let text = match self.keys {
            Keys::Text(text) => text.into_owned(),
            Keys::Shortcut(shortcut) => {
                Kbd::format(&shortcut, ui.ctx().os() == OperatingSystem::Mac)
            }
        };
        let mut style = theme.shape.keycap;
        if let Some(outline) = self.outline {
            style.outline = outline;
        }
        // Plain text is a menu row's plain hint: the caption as it is.
        let font = if self.plain {
            theme.shape.type_scale.caption.font_id(ui.ctx())
        } else {
            style.font_id(&theme, ui.ctx())
        };
        let font_size = font.size;
        let galley = ui
            .painter()
            .layout_no_wrap(text, font, theme.muted_foreground);
        let size = if self.plain {
            galley.size()
        } else {
            keycap_size(galley.size(), font_size, style)
        };
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        // Centred in a taller row, or after text of any width, the box
        // would start between pixels and blur its edge: drawn on them.
        let rect = egui::emath::GuiRounding::round_to_pixels(rect, ui.pixels_per_point());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), galley.text()));
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let painter = ui.painter();
        if self.plain {
            let position = (rect.center() - galley.size() / 2.0).round();
            painter.galley_with_override_text_color(position, galley, theme.muted_foreground);
        } else {
            paint_keycap(painter, &theme, rect, galley, theme.muted_foreground, style);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_after_text_of_any_width_draws_on_whole_pixels() {
        for ppp in [1.0, 2.0] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(ppp);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.horizontal(|ui| {
                    ui.allocate_exact_size(egui::vec2(10.3, 1.0), Sense::hover());
                    ui.add(Kbd::new("Ctrl K"));
                });
            });
            output.textures_delta.clear();
            let mut boxes = Vec::new();
            let mut stack: Vec<egui::Shape> = output
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect();
            while let Some(shape) = stack.pop() {
                match shape {
                    egui::Shape::Vec(shapes) => stack.extend(shapes),
                    egui::Shape::Rect(rect) => boxes.push(rect.rect),
                    _ => {}
                }
            }
            assert!(!boxes.is_empty());
            for rect in boxes {
                for edge in [rect.left(), rect.right(), rect.top(), rect.bottom()] {
                    let pixels = edge * ppp;
                    assert!((pixels - pixels.round()).abs() < 0.01, "{rect:?} at {ppp}x");
                }
            }
        }
    }

    fn shortcut(modifiers: Modifiers, key: Key) -> KeyboardShortcut {
        KeyboardShortcut::new(modifiers, key)
    }

    #[test]
    fn mac_shortcuts_use_symbols_in_apple_order() {
        let all = Modifiers {
            alt: true,
            ctrl: true,
            shift: true,
            mac_cmd: true,
            command: false,
        };
        assert_eq!(Kbd::format(&shortcut(all, Key::A), true), "⌃⌥⇧⌘A");
        assert_eq!(
            Kbd::format(&shortcut(Modifiers::COMMAND, Key::Enter), true),
            "⌘⏎"
        );
        assert_eq!(
            Kbd::format(&shortcut(Modifiers::COMMAND, Key::Minus), true),
            "⌘-"
        );
        assert_eq!(
            Kbd::format(&shortcut(Modifiers::SHIFT, Key::PageDown), true),
            "⇧Page Down"
        );
        assert_eq!(
            Kbd::format(&shortcut(Modifiers::NONE, Key::Escape), true),
            "⎋"
        );
    }

    #[test]
    fn other_platforms_join_names_with_plus() {
        let command_shift = Modifiers::COMMAND | Modifiers::SHIFT;
        assert_eq!(
            Kbd::format(&shortcut(command_shift, Key::P), false),
            "Ctrl+Shift+P"
        );
        assert_eq!(
            Kbd::format(&shortcut(Modifiers::ALT, Key::Tab), false),
            "Alt+Tab"
        );
        assert_eq!(
            Kbd::format(&shortcut(Modifiers::NONE, Key::Slash), false),
            "/"
        );
        assert_eq!(
            Kbd::format(&shortcut(Modifiers::CTRL, Key::F12), false),
            "Ctrl+F12"
        );
        assert_eq!(
            Kbd::format(&shortcut(Modifiers::NONE, Key::Escape), false),
            "Esc"
        );
    }

    #[test]
    fn a_keycap_is_sixteen_points_tall_and_at_least_twenty_wide() {
        let mut sizes = Vec::new();
        crate::test_ui(|ui| {
            sizes.push(ui.add(Kbd::new("/")).rect.size());
            sizes.push(ui.add(Kbd::new("/").outline()).rect.size());
        });
        assert_eq!(sizes[0], Vec2::new(20.0, 16.0));
        assert_eq!(sizes[1], Vec2::new(22.0, 18.0));
    }

    /// The shadcn look with `style` for its keycaps, light and dark.
    fn look_with(style: KeycapStyle) -> crate::Look {
        crate::Look::shadcn().with_shape(|shape| shape.keycap = style)
    }

    /// The boxes `add` paints in a frame drawn in `look`.
    fn painted_caps(
        look: crate::Look,
        mut add: impl FnMut(&mut Ui),
    ) -> (Vec<egui::epaint::RectShape>, crate::Tokens) {
        let ctx = egui::Context::default();
        crate::set_look(&ctx, look);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| add(ui));
        output.textures_delta.clear();
        let mut boxes = Vec::new();
        let mut stack: Vec<egui::Shape> = output
            .shapes
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect();
        while let Some(shape) = stack.pop() {
            match shape {
                egui::Shape::Vec(shapes) => stack.extend(shapes),
                egui::Shape::Rect(rect) => boxes.push(rect),
                _ => {}
            }
        }
        (boxes, (*tokens(&ctx)).clone())
    }

    #[test]
    fn a_keycap_is_filled_and_borderless_by_default() {
        let (caps, theme) = painted_caps(crate::Look::shadcn(), |ui| {
            ui.add(Kbd::new("/"));
        });
        let [cap] = caps.as_slice() else {
            panic!("{caps:?}");
        };
        assert_eq!(cap.rect.size(), Vec2::new(20.0, 16.0));
        assert_eq!(cap.stroke, Stroke::NONE);
        assert_eq!(cap.fill, theme.muted);
    }

    #[test]
    fn a_keycap_follows_the_looks_style() {
        let style = KeycapStyle {
            outline: true,
            ..KeycapStyle::default()
        };
        let (caps, theme) = painted_caps(look_with(style), |ui| {
            ui.add(Kbd::new("/"));
        });
        let [cap] = caps.as_slice() else {
            panic!("{caps:?}");
        };
        assert_eq!(cap.rect.size(), Vec2::new(22.0, 18.0));
        assert_eq!(cap.stroke, Stroke::new(1.0, theme.border));
        assert_eq!(cap.fill, theme.background);
    }

    /// A look's own colours, corners and padding win over the ones its
    /// tokens give, and a border colour borders a filled cap too.
    #[test]
    fn a_keycap_takes_the_looks_own_colours_corners_and_padding() {
        let fill = egui::Color32::from_rgb(1, 2, 3);
        let edge = egui::Color32::from_rgb(4, 5, 6);
        let style = KeycapStyle {
            fill: Some(fill),
            border: Some(edge),
            radius: Some(3.0),
            padding: Some(Vec2::new(6.0, 3.0)),
            ..KeycapStyle::default()
        };
        let (caps, _) = painted_caps(look_with(style), |ui| {
            ui.add(Kbd::new("/"));
            ui.add(Kbd::new("Ctrl K"));
        });
        assert_eq!(caps.len(), 2, "{caps:?}");
        for cap in &caps {
            assert_eq!(cap.fill, fill);
            assert_eq!(cap.stroke, Stroke::new(1.0, edge));
            assert_eq!(cap.corner_radius, CornerRadius::same(3));
        }
        // 12-point caption text with 3 points above and below, and a
        // point of border on each side.
        assert!(caps.iter().all(|cap| cap.rect.height() == 20.0));
        let (plain, _) = painted_caps(crate::Look::shadcn(), |ui| {
            ui.add(Kbd::new("Ctrl K"));
        });
        let wide = caps.iter().map(|cap| cap.rect.width()).fold(0.0, f32::max);
        // Two more points of padding a side, and the border.
        assert_eq!(wide, plain[0].rect.width() + 2.0 * 2.0 + 2.0);
    }

    #[test]
    fn outline_on_one_keycap_wins_over_a_filled_look() {
        let (caps, _) = painted_caps(crate::Look::shadcn(), |ui| {
            ui.add(Kbd::new("/").outline());
        });
        let [cap] = caps.as_slice() else {
            panic!("{caps:?}");
        };
        assert_eq!(cap.rect.size(), Vec2::new(22.0, 18.0));
        assert_eq!(cap.stroke.width, 1.0);
    }

    #[test]
    fn a_plain_keycap_stays_plain_in_an_outlined_look() {
        let style = KeycapStyle {
            outline: true,
            ..KeycapStyle::default()
        };
        let (caps, _) = painted_caps(look_with(style), |ui| {
            ui.add(Kbd::new("/").plain());
        });
        assert!(caps.is_empty(), "{caps:?}");
    }

    #[test]
    fn a_looks_keycap_weight_sets_its_text() {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        let regular = fonts.families[&egui::FontFamily::Proportional].clone();
        fonts
            .families
            .insert(Weight::Medium.family(), regular.clone());
        ctx.set_fonts(fonts);
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
        let theme = crate::Tokens::light();
        let caption = theme.shape.type_scale.caption;
        assert_eq!(
            KeycapStyle::default().font_id(&theme, &ctx),
            caption.font_id(&ctx)
        );
        let medium = KeycapStyle {
            weight: Some(Weight::Medium),
            ..KeycapStyle::default()
        };
        assert_eq!(
            medium.font_id(&theme, &ctx),
            egui::FontId::new(caption.size, Weight::Medium.family())
        );
    }
}
