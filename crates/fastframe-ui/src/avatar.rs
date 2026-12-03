//! User pictures, with initials or an icon in their place, as gpui-kit's
//! `Avatar` and `AvatarGroup` draw them.

use std::borrow::Cow;

use egui::{
    Align2, Color32, CornerRadius, FontId, Image, Painter, Pos2, Rect, Response, Role, Sense,
    Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, vec2,
};

use crate::{Size, Tokens, tokens};

/// How many hues the initials' colours are picked from.
const HUES: u64 = 12;

/// A round picture of a person: their image, or else the initials of
/// their name on a colour picked from it, or else a person icon.
///
/// The same name always gets the same colour. Twelve hues at one
/// lightness keep every avatar at the same weight and its initials
/// legible in light and dark themes. The initials stand in for the image
/// while it loads, and for good if it fails to.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, photo: egui::Image<'static>) {
/// use fastframe_ui::{Avatar, Size};
///
/// ui.add(Avatar::new().name("Jason Lee"));
/// ui.add(Avatar::new().name("Jason Lee").image(photo).size(Size::Large));
/// ui.add(Avatar::new().size(Size::Small));
///
/// // A colour that follows an id rather than a name that can change, and
/// // a click that opens the person's profile.
/// let hue = 210.0;
/// if ui.add(Avatar::new().name("Jason Lee").hue(hue).sense(egui::Sense::click())).clicked() {
///     // ...
/// }
///
/// // The app's own palette colour, with initials that read on it.
/// ui.add(Avatar::new().name("Jason Lee").color(egui::Color32::from_rgb(0x1f, 0x8a, 0x8a)));
/// # }
/// ```
#[must_use = "add it with `ui.add(avatar)`"]
#[derive(Debug)]
pub struct Avatar<'a> {
    name: Option<Cow<'a, str>>,
    initials: String,
    image: Option<Image<'a>>,
    placeholder: Option<Image<'a>>,
    size: Size,
    diameter: Option<f32>,
    radius: Option<f32>,
    stroke: Option<Stroke>,
    hue: Option<f32>,
    color: Option<Color32>,
    sense: Sense,
    overflow: bool,
}

impl Default for Avatar<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> Avatar<'a> {
    /// A medium avatar showing a person icon.
    pub fn new() -> Self {
        Self {
            name: None,
            initials: String::new(),
            image: None,
            placeholder: None,
            size: Size::Medium,
            diameter: None,
            radius: None,
            stroke: None,
            hue: None,
            color: None,
            sense: Sense::hover(),
            overflow: false,
        }
    }

    /// The person's name: shown as initials when there is no image, and
    /// announced to screen readers.
    pub fn name(mut self, name: impl Into<Cow<'a, str>>) -> Self {
        let name = name.into();
        self.initials = initials(&name);
        self.name = Some(name);
        self
    }

    /// The person's picture, clipped to the avatar's shape.
    pub fn image(mut self, image: impl Into<Image<'a>>) -> Self {
        self.image = Some(image.into());
        self
    }

    /// The icon shown with neither an image nor a name, instead of a
    /// person: a building for a company, say.
    pub fn placeholder(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.placeholder = Some(icon.into());
        self
    }

    /// The size: 16, 24, 32 or 40 points across.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Shorthand for [`Size::XSmall`].
    pub fn xsmall(self) -> Self {
        self.size(Size::XSmall)
    }

    /// Shorthand for [`Size::Small`].
    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    /// Shorthand for [`Size::Large`].
    pub fn large(self) -> Self {
        self.size(Size::Large)
    }

    /// Exactly this many points across, instead of a [`Size`].
    pub fn diameter(mut self, points: f32) -> Self {
        self.diameter = Some(points);
        self
    }

    /// The corner radius, in points, for a rounded square instead of a
    /// circle.
    pub fn rounded(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// The border, instead of the one-point border in the avatar's colour.
    pub fn stroke(mut self, stroke: impl Into<Stroke>) -> Self {
        self.stroke = Some(stroke.into());
        self
    }

    /// The hue of the avatar's colours, in degrees, instead of one picked
    /// from the name: for a colour that follows an id rather than a name
    /// that can change. Without a name, the placeholder icon sits on that
    /// colour too. Lightness and chroma stay the avatar's own, so the
    /// initials stay legible on any hue.
    pub fn hue(mut self, degrees: f32) -> Self {
        self.hue = Some(degrees.rem_euclid(360.0));
        self
    }

    /// Fills the avatar with exactly `color`, an opaque colour, instead of
    /// one from the hue ring: for an app with its own palette. The initials
    /// (or the placeholder icon) are white where white meets WCAG AA's
    /// 4.5:1 on `color`, and black where it does not, which always does.
    /// The border takes `color` too. Takes the place of [`Avatar::hue`].
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// How it responds to the pointer: [`Sense::hover`] by default. With
    /// [`Sense::click`] it is a button: it takes the keyboard focus, shows
    /// the focus ring and is announced as a button named after the person.
    pub fn sense(mut self, sense: Sense) -> Self {
        self.sense = sense;
        self
    }

    fn side(&self) -> f32 {
        self.diameter
            .unwrap_or_else(|| avatar_size(self.size))
            .round()
    }

    /// The colours of a named avatar's initials, from the hue it was
    /// given or else picked from the whole name, so two people with the
    /// same initials still tell apart.
    fn identity(&self, dark: bool) -> Option<Identity> {
        if self.overflow {
            return None;
        }
        if let Some(color) = self.color {
            return Some(identity_for_color(color));
        }
        match (self.hue, &self.name) {
            (Some(hue), _) => Some(identity_for_hue(hue, dark)),
            (None, Some(name)) => Some(identity_colors(name, dark)),
            (None, None) => None,
        }
    }

    fn spoken(&self) -> String {
        self.name.as_deref().unwrap_or_default().to_owned()
    }

    /// How wide the initials (or "+N") run when the avatar is drawn at
    /// `size`, `side` points across, or `None` when it shows a picture or
    /// an icon instead.
    fn letters_width(&self, ui: &Ui, dark: bool, size: Size, side: f32) -> Option<f32> {
        if self
            .image
            .as_ref()
            .is_some_and(|image| image_ready(ui.ctx(), image, Vec2::splat(side)))
        {
            return None;
        }
        let text = if self.overflow {
            self.initials.clone()
        } else if self.identity(dark).is_some() && !self.initials.is_empty() {
            shown_initials(&self.initials, size, None)
        } else {
            return None;
        };
        let font = initials_font(ui, size, None, side);
        Some(ui.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap(text, font, Color32::PLACEHOLDER)
                .size()
                .x
        }))
    }

    /// Draws the avatar filling `rect`.
    fn paint(&self, ui: &Ui, theme: &Tokens, rect: Rect) {
        let side = rect.width();
        let radius = self.radius.unwrap_or(side / 2.0).min(side / 2.0);
        let painter = ui.painter();
        let identity = self.identity(theme.dark);
        // Until the image has loaded (or when it cannot), the initials or
        // the icon stand in for it, rather than a spinner or an error.
        let image = self
            .image
            .as_ref()
            .filter(|image| image_ready(ui.ctx(), image, rect.size()));
        let background = match identity {
            Some(identity) if image.is_none() => identity.background,
            _ => theme.secondary.background,
        };
        // The tinted border belongs to the initials (or an icon on a
        // hue); an image keeps the neutral one.
        let border = match identity {
            Some(identity) if image.is_none() => identity.border,
            _ => theme.border,
        };
        painter.rect_filled(rect, CornerRadius::from(radius), background);

        if let Some(image) = image {
            image
                .clone()
                .corner_radius(CornerRadius::from(radius))
                .paint_at(ui, rect);
        } else if self.overflow || (identity.is_some() && !self.initials.is_empty()) {
            let color = identity.map_or(theme.muted_foreground, |identity| identity.foreground);
            let font = initials_font(ui, self.size, self.diameter, side);
            let text = if self.overflow {
                self.initials.clone()
            } else {
                shown_initials(&self.initials, self.size, self.diameter)
            };
            let galley = crate::bidi::reorder(painter.layout_no_wrap(text, font, color));
            let position = (rect.center() - galley.size() / 2.0).round();
            painter.galley_with_override_text_color(position, galley, color);
        } else {
            let icon = Rect::from_center_size(rect.center(), Vec2::splat(side * 0.6));
            let ink = identity.map_or(theme.background, |identity| identity.foreground);
            match &self.placeholder {
                Some(placeholder) => placeholder.clone().tint(ink).paint_at(ui, icon),
                None => paint_person(painter, icon, ink),
            }
        }

        let stroke = self.stroke.unwrap_or(Stroke::new(1.0, border));
        painter.rect_stroke(rect, CornerRadius::from(radius), stroke, StrokeKind::Inside);
    }
}

/// Whether `image` has its texture at `size`, asking for it if not.
fn image_ready(ctx: &egui::Context, image: &Image<'_>, size: Vec2) -> bool {
    matches!(
        image.load_for_size(ctx, size),
        Ok(egui::load::TexturePoll::Ready { .. })
    )
}

/// An avatar's diameter for `size`, in points.
fn avatar_size(size: Size) -> f32 {
    match size {
        Size::XSmall => 16.0,
        Size::Small => 24.0,
        Size::Medium => 32.0,
        Size::Large => 40.0,
    }
}

/// The initials an avatar shows: both, or the first alone on an extra
/// small avatar, where two letters at a readable size would fill it to
/// the edge.
fn shown_initials(initials: &str, size: Size, diameter: Option<f32>) -> String {
    if size == Size::XSmall && diameter.is_none() {
        initials.chars().take(1).collect()
    } else {
        initials.to_owned()
    }
}

/// A large avatar's initials, `side` points across: three eighths of it,
/// as gpui-kit sets 30 points on its 80-point large avatar, and never
/// smaller than a medium avatar's, in the weight the look gives its
/// titles (semibold in the built-in looks).
fn large_initials_style(ctx: &egui::Context, side: f32) -> crate::TypeStyle {
    let styles = &crate::tokens(ctx).shape.type_scale;
    let size = (side * 0.375).round().max(styles.body.size);
    crate::TypeStyle::new(size, styles.title.weight)
}

/// The initials' font: in proportion and in the look's title weight when large, the body
/// size when medium, and in proportion below that (two letters at four
/// tenths of a small avatar, the one letter at half an extra small one),
/// so they keep a margin inside the circle. At most the look's caption
/// size. In proportion for a set diameter, and at least as large as a
/// small avatar's would be, so an avatar sized to a control beside it
/// keeps legible initials.
fn initials_font(ui: &Ui, size: Size, diameter: Option<f32>, side: f32) -> FontId {
    let caption = crate::tokens(ui.ctx()).shape.type_scale.caption.size;
    if diameter.is_some() {
        let small = (side * 0.4).round().min(caption);
        return FontId::proportional((side * 0.3).round().max(small));
    }
    match size {
        Size::Large => large_initials_style(ui.ctx(), side).font_id(ui.ctx()),
        Size::Medium => FontId::proportional(crate::tokens(ui.ctx()).shape.type_scale.body.size),
        Size::Small => FontId::proportional((side * 0.4).round().min(caption)),
        Size::XSmall => FontId::proportional((side * 0.5).round().min(caption)),
    }
}

/// Lucide's `user` glyph filling `rect`: a head over shoulders.
fn paint_person(painter: &Painter, rect: Rect, color: Color32) {
    let scale = rect.width() / 24.0;
    let at = |x: f32, y: f32| rect.min + vec2(x, y) * scale;
    let stroke = Stroke::new(2.0 * scale, color);
    painter.circle_stroke(at(12.0, 7.0), 4.0 * scale, stroke);
    // M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2
    let corner = |center: Pos2, from: f32, to: f32| -> Vec<Pos2> {
        (0..=8)
            .map(|i| {
                let angle = (from + (to - from) * i as f32 / 8.0).to_radians();
                center + vec2(angle.cos(), angle.sin()) * 4.0 * scale
            })
            .collect()
    };
    let mut points = vec![at(19.0, 21.0)];
    points.extend(corner(at(15.0, 19.0), 0.0, -90.0));
    points.extend(corner(at(9.0, 19.0), -90.0, -180.0));
    points.push(at(5.0, 21.0));
    painter.add(Shape::line(points, stroke));
}

/// The first letters of the first two words of `name`, or its first two
/// letters when it is one word, in capitals (gpui-kit's rule).
#[must_use]
pub(crate) fn initials(name: &str) -> String {
    // Upper-cased as they are collected, into the one string: an app names
    // its avatars every frame.
    let mut firsts = name.split(' ').filter_map(|word| word.chars().next());
    match (firsts.next(), firsts.next()) {
        (Some(_), None) => name.chars().take(2).flat_map(char::to_uppercase).collect(),
        (first, second) => first
            .into_iter()
            .chain(second)
            .flat_map(char::to_uppercase)
            .collect(),
    }
}

/// The colours of a name's initials.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Identity {
    pub(crate) background: Color32,
    pub(crate) foreground: Color32,
    pub(crate) border: Color32,
}

/// Which of the twelve hues `name` gets, in degrees. FNV-1a with a
/// SplitMix64 finish, so it is the same on every platform and every run and
/// short strings still spread over the ring.
pub(crate) fn hue_for(name: &str) -> f32 {
    let mut hash = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    hash = (hash ^ (hash >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    hash = (hash ^ (hash >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    hash ^= hash >> 31;
    (hash % HUES) as f32 * (360.0 / HUES as f32)
}

/// The colours for `name`'s initials: gpui-kit's OkLCH ring, which holds
/// WCAG AA contrast between the initials and their background on every hue.
pub(crate) fn identity_colors(name: &str, dark: bool) -> Identity {
    identity_for_hue(hue_for(name), dark)
}

fn identity_for_hue(hue: f32, dark: bool) -> Identity {
    if dark {
        Identity {
            background: oklch(0.30, 0.05, hue),
            foreground: oklch(0.82, 0.11, hue),
            border: oklch(0.36, 0.06, hue),
        }
    } else {
        Identity {
            background: oklch(0.97, 0.032, hue),
            foreground: oklch(0.50, 0.145, hue),
            border: oklch(0.89, 0.05, hue),
        }
    }
}

/// The colours for initials on `background`: white where it reads at
/// WCAG AA, else black, which then does (the two ratios multiply to 21).
fn identity_for_color(background: Color32) -> Identity {
    let foreground = crate::color::ink_on(
        background,
        Color32::WHITE,
        [Color32::WHITE, Color32::BLACK],
        crate::ContrastIssue::TEXT,
    );
    Identity {
        background,
        foreground,
        border: background,
    }
}

/// An OkLCH colour (lightness 0 to 1, chroma, hue in degrees) in sRGB,
/// clipped to the gamut.
pub(crate) fn oklch(lightness: f32, chroma: f32, hue: f32) -> Color32 {
    let (sin, cos) = hue.to_radians().sin_cos();
    let (a, b) = (chroma * cos, chroma * sin);
    let l = (lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let linear = [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ];
    let [r, g, b] = linear.map(|channel| {
        let channel = channel.clamp(0.0, 1.0);
        let gamma = if channel <= 0.003_130_8 {
            12.92 * channel
        } else {
            1.055 * channel.powf(1.0 / 2.4) - 0.055
        };
        (gamma * 255.0).round() as u8
    });
    Color32::from_rgb(r, g, b)
}

impl egui::Widget for Avatar<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let side = self.side();
        // Allocated with its sense, not given one later: a second
        // registration under the same id would take a clickable avatar's
        // keyboard focus away every frame.
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), self.sense);
        // Centred in a taller row, the circle would sit between pixels and
        // blur its edge: drawn on them.
        let rect = egui::emath::GuiRounding::round_to_pixels(rect, ui.pixels_per_point());
        let spoken = self.spoken();
        let role = if self.sense.senses_click() {
            Role::Button
        } else {
            Role::Image
        };
        response.widget_info(|| WidgetInfo::labeled(role, ui.is_enabled(), &spoken));
        if ui.is_rect_visible(rect) {
            let theme = tokens(ui.ctx());
            self.paint(ui, &theme, rect);
            if crate::keyboard_focused(&response) {
                let radius = self.radius.unwrap_or(side / 2.0).min(side / 2.0);
                crate::paint::focus_ring(ui.painter(), rect, radius, &theme);
            }
        }
        response
    }
}

/// Avatars overlapping in a row, the first on top, each ringed in the
/// background colour (shadcn's `ring-2 ring-background`) so the one below
/// shows a clean cut, with an optional "+N" avatar for those past the
/// limit. Pictures overlap by 30 percent; an avatar showing initials is
/// overlapped only as far as leaves its letters whole.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Avatar, AvatarGroup};
///
/// ui.add(
///     AvatarGroup::new()
///         .children(["Alex Morgan", "Taylor Lee", "Sam Chen", "Kim Park"].map(|name| Avatar::new().name(name)))
///         .limit(3)
///         .ellipsis(),
/// );
/// # }
/// ```
#[must_use = "add it with `ui.add(group)`"]
#[derive(Debug)]
pub struct AvatarGroup<'a> {
    avatars: Vec<Avatar<'a>>,
    size: Size,
    limit: usize,
    ellipsis: bool,
}

impl Default for AvatarGroup<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> AvatarGroup<'a> {
    /// An empty group showing at most three avatars.
    pub fn new() -> Self {
        Self {
            avatars: Vec::new(),
            size: Size::Medium,
            limit: 3,
            ellipsis: false,
        }
    }

    /// Adds an avatar.
    pub fn child(mut self, avatar: Avatar<'a>) -> Self {
        self.avatars.push(avatar);
        self
    }

    /// Adds several avatars.
    pub fn children(mut self, avatars: impl IntoIterator<Item = Avatar<'a>>) -> Self {
        self.avatars.extend(avatars);
        self
    }

    /// How many avatars show before the rest are left out. Three by
    /// default.
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }

    /// Ends the row with a "+N" avatar counting those left out.
    pub fn ellipsis(mut self) -> Self {
        self.ellipsis = true;
        self
    }

    /// The size of every avatar in the group.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Shorthand for [`Size::Small`].
    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    /// Shorthand for [`Size::Large`].
    pub fn large(self) -> Self {
        self.size(Size::Large)
    }
}

/// The ring round each avatar in a group, in the background colour, in
/// points.
const GROUP_RING: f32 = 2.0;

/// How far the avatar before one `side` points across may overlap it: 30
/// percent, or, when it shows letters `letters` points wide, only as far
/// as leaves a point between the ring round the one above and its
/// letters.
pub(crate) fn group_overlap(side: f32, letters: Option<f32>) -> f32 {
    let most = (side * 0.3).round();
    match letters {
        Some(width) => ((side - width) / 2.0 - GROUP_RING - 1.0)
            .floor()
            .clamp(0.0, most),
        None => most,
    }
}

/// The left edges of avatars `side` points across, each after the first
/// overlapped by its entry in `overlaps` (one per avatar after the first),
/// then of the "+N" avatar if there is one, and the row's width.
pub(crate) fn group_layout(
    side: f32,
    overlaps: &[f32],
    shown: usize,
    overflow: bool,
) -> (Vec<f32>, f32) {
    let mut lefts: Vec<f32> = Vec::with_capacity(shown + 1);
    let mut width: f32 = 0.0;
    for i in 0..shown {
        let left = if i == 0 {
            0.0
        } else {
            width - overlaps.get(i - 1).copied().unwrap_or(0.0)
        };
        lefts.push(left);
        width = left + side;
    }
    if overflow {
        let left = if shown == 0 { 0.0 } else { width + 4.0 };
        lefts.push(left);
        width = left + side;
    }
    (lefts, width)
}

impl egui::Widget for AvatarGroup<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        let side = avatar_size(self.size);
        let shown = self.avatars.len().min(self.limit);
        let hidden = self.avatars.len() - shown;
        let overflow = self.ellipsis && hidden > 0;
        let overlaps: Vec<f32> = self
            .avatars
            .iter()
            .take(shown)
            .skip(1)
            .map(|avatar| {
                group_overlap(side, avatar.letters_width(ui, theme.dark, self.size, side))
            })
            .collect();
        let (lefts, width) = group_layout(side, &overlaps, shown, overflow);
        let (rect, response) = ui.allocate_exact_size(vec2(width, side), Sense::hover());

        let mut names: Vec<String> = self
            .avatars
            .iter()
            .take(shown)
            .map(Avatar::spoken)
            .collect();
        if hidden > 0 {
            names.push(format!("+{hidden}"));
        }
        let spoken = names.join(", ");
        response.widget_info(|| WidgetInfo::labeled(Role::Group, ui.is_enabled(), &spoken));
        if !ui.is_rect_visible(rect) {
            return response;
        }

        let at = |left: f32| {
            Align2::LEFT_TOP
                .align_size_within_rect(Vec2::splat(side), rect)
                .translate(vec2(left, 0.0))
        };
        if overflow {
            let more = Avatar {
                initials: format!("+{hidden}"),
                overflow: true,
                ..Avatar::new().size(self.size)
            };
            more.paint(ui, &theme, at(lefts[shown]));
        }
        // The first avatar sits on top, so the row paints from the end,
        // each ringed in the colour behind the group (a status bar's, a
        // popover's) so it cuts cleanly into the next.
        let backdrop = crate::environment::backdrop(ui.ctx());
        for (avatar, left) in self.avatars.into_iter().take(shown).zip(lefts).rev() {
            let avatar = Avatar {
                size: self.size,
                diameter: None,
                ..avatar
            };
            let rect = at(left);
            let radius = avatar.radius.unwrap_or(side / 2.0).min(side / 2.0);
            ui.painter().rect_filled(
                rect.expand(GROUP_RING),
                CornerRadius::from(radius + GROUP_RING),
                backdrop,
            );
            avatar.paint(ui, &theme, rect);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A group's rings are the colour of what it sits on (here a status
    /// bar's), not the page's, so no halo shows round its avatars.
    #[test]
    fn a_groups_rings_match_the_surface_behind_it() {
        let ctx = egui::Context::default();
        let theme = crate::tokens(&ctx);
        let bar = egui::Color32::from_rgb(1, 2, 3);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            crate::environment::with::<crate::environment::BackdropKey, _>(ui, bar, |ui| {
                ui.add(AvatarGroup::new().children(
                    ["Ada Lovelace", "Alan Turing"].map(|name| Avatar::new().name(name)),
                ));
            });
        });
        output.textures_delta.clear();
        let mut fills = Vec::new();
        let mut stack: Vec<egui::Shape> = output
            .shapes
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect();
        while let Some(shape) = stack.pop() {
            match shape {
                egui::Shape::Vec(shapes) => stack.extend(shapes),
                egui::Shape::Rect(rect) => fills.push(rect.fill),
                _ => {}
            }
        }
        assert_eq!(fills.iter().filter(|fill| **fill == bar).count(), 2);
        assert!(!fills.contains(&theme.background));
    }

    #[test]
    fn an_avatar_after_text_of_any_width_draws_on_whole_pixels() {
        for ppp in [1.0, 2.0] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(ppp);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.horizontal(|ui| {
                    ui.allocate_exact_size(egui::vec2(10.3, 33.0), Sense::hover());
                    ui.add(Avatar::new().name("Ada Lovelace"));
                });
            });
            output.textures_delta.clear();
            let mut centres = Vec::new();
            let mut stack: Vec<egui::Shape> = output
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect();
            while let Some(shape) = stack.pop() {
                match shape {
                    egui::Shape::Vec(shapes) => stack.extend(shapes),
                    egui::Shape::Circle(circle) => {
                        centres.push(circle.center - Vec2::splat(circle.radius))
                    }
                    egui::Shape::Rect(rect) => centres.push(rect.rect.min),
                    _ => {}
                }
            }
            assert!(!centres.is_empty());
            for corner in centres {
                for value in [corner.x, corner.y] {
                    let pixels = value * ppp;
                    assert!(
                        (pixels - pixels.round()).abs() < 0.01,
                        "{corner:?} at {ppp}x"
                    );
                }
            }
        }
    }

    /// WCAG 2.1 relative luminance.
    fn luminance(color: Color32) -> f32 {
        let channel = |c: u8| {
            let c = f32::from(c) / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn initials_come_from_the_first_two_words() {
        assert_eq!(initials("Jason Lee"), "JL");
        assert_eq!(initials("Foo Bar Dar"), "FB");
        assert_eq!(initials("huacnlee"), "HU");
        assert_eq!(initials("Émile Zola"), "ÉZ");
        assert_eq!(initials(""), "");
    }

    #[test]
    fn the_same_name_always_gets_the_same_hue() {
        assert_eq!(hue_for("JL"), hue_for("JL"));
        let hues: std::collections::BTreeSet<u32> =
            ["AB", "CD", "EF", "GH", "IJ", "KL", "MN", "OP", "QR", "ST"]
                .iter()
                .map(|i| hue_for(i) as u32)
                .collect();
        assert!(
            hues.len() >= 6,
            "names should spread over the ring: {hues:?}"
        );
        assert!(hues.iter().all(|hue| hue % 30 == 0 && *hue < 360));
    }

    /// Everyone called "JL" used to share a colour: it comes from the
    /// whole name, and stays the same for that name.
    #[test]
    fn people_with_the_same_initials_get_their_own_colours() {
        let names = ["Jason Lee", "Julia Lopez", "Jamie Lin", "John Lennon"];
        let hues: std::collections::BTreeSet<u32> =
            names.iter().map(|name| hue_for(name) as u32).collect();
        assert_eq!(hues.len(), names.len(), "{hues:?}");
        for name in names {
            let avatar = Avatar::new().name(name);
            assert_eq!(avatar.initials, "JL");
            assert_eq!(avatar.identity(false), Some(identity_colors(name, false)));
            assert_eq!(
                Avatar::new().name(name).identity(true),
                avatar.identity(true)
            );
        }
        assert_eq!(Avatar::new().identity(false), None);
    }

    #[test]
    fn initials_stay_legible_on_every_hue() {
        for dark in [false, true] {
            for step in 0..HUES {
                let hue = step as f32 * 30.0;
                let identity = identity_for_hue(hue, dark);
                let ratio = contrast(identity.foreground, identity.background);
                assert!(
                    ratio >= 4.5,
                    "hue {hue} (dark: {dark}) has contrast {ratio:.2}"
                );
            }
        }
    }

    #[test]
    fn oklch_matches_known_colours() {
        assert_eq!(oklch(1.0, 0.0, 0.0), Color32::WHITE);
        assert_eq!(oklch(0.0, 0.0, 0.0), Color32::BLACK);
        // Tailwind's red-500 is oklch(0.637 0.237 25.331): #fb2c36.
        let red = oklch(0.637, 0.237, 25.331);
        assert!(red.r() > 240 && red.g() < 60 && red.b() < 70, "{red:?}");
    }

    /// Initials keep a margin inside small avatars (at most three
    /// quarters of the circle across), and an extra small avatar shows
    /// one.
    #[test]
    fn small_avatars_keep_their_initials_inside() {
        crate::test_ui(|ui| {
            for size in [Size::XSmall, Size::Small] {
                let side = avatar_size(size);
                let font = initials_font(ui, size, None, side);
                let text = shown_initials("MQ", size, None);
                let galley = ui.painter().layout_no_wrap(text, font, Color32::WHITE);
                assert!(
                    galley.size().x <= side * 0.75,
                    "{size:?}: {} across a {side}-point avatar",
                    galley.size().x
                );
            }
        });
        assert_eq!(shown_initials("MQ", Size::XSmall, None), "M");
        assert_eq!(shown_initials("MQ", Size::Small, None), "MQ");
        assert_eq!(shown_initials("MQ", Size::XSmall, Some(16.0)), "MQ");
    }

    /// An avatar sized to the controls beside it keeps initials as large
    /// as a small avatar's, and a large one keeps them in proportion.
    #[test]
    fn a_set_diameter_keeps_legible_initials() {
        crate::test_ui(|ui| {
            let caption = crate::tokens(ui.ctx()).shape.type_scale.caption.size;
            let size = |side: f32| initials_font(ui, Size::Medium, Some(side), side).size;
            assert_eq!(size(32.0), 13.0_f32.min(caption).max(10.0));
            assert_eq!(size(100.0), 30.0);
        });
    }

    /// Initials, and the "+N" of a group, fit inside the circle at every
    /// size in every look: a large avatar's letters once stood 30 points
    /// tall in a 40-point circle and spilled past it.
    #[test]
    fn initials_fit_inside_the_avatar_at_every_size() {
        for look in [
            crate::Look::shadcn(),
            crate::Look::fastframe(),
            crate::Look::signal(),
            crate::Look::studio(),
        ] {
            let ctx = egui::Context::default();
            crate::look::set_look_in(&ctx, look, false);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                    let side = avatar_size(size);
                    let font = initials_font(ui, size, None, side);
                    for text in [shown_initials("MQ", size, None), "+5".to_owned()] {
                        let galley = ui.fonts_mut(|fonts| {
                            fonts.layout_no_wrap(text.clone(), font.clone(), Color32::WHITE)
                        });
                        let measured = galley.size();
                        assert!(
                            measured.x <= side - 4.0 && font.size <= side * 0.5,
                            "{text:?} at {size:?} is {measured:?} in a {side}-point avatar"
                        );
                    }
                }
            });
            output.textures_delta.clear();
        }
    }

    /// Large initials take the look's title weight, not a family named in
    /// the code: a look with regular titles draws them regular.
    #[test]
    fn large_initials_follow_the_looks_title_weight() {
        // Register the semibold family, as an app with fastframe-fonts does.
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        let regular = fonts.families[&egui::FontFamily::Proportional].clone();
        let semibold = egui::FontFamily::Name(crate::Weight::SemiBold.name().into());
        fonts.families.insert(semibold.clone(), regular);
        ctx.set_fonts(fonts);
        for _ in 0..2 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
            output.textures_delta.clear();
        }
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let ctx = ui.ctx().clone();
            let mut tokens = (*crate::tokens(&ctx)).clone();
            tokens.shape.type_scale.title.weight = crate::Weight::Regular;
            crate::theme::set_tokens(&ctx, tokens.clone());
            let large = (40.0_f32 * 0.375)
                .round()
                .max(tokens.shape.type_scale.body.size);
            let font = initials_font(ui, Size::Large, None, 40.0);
            assert_eq!(font, FontId::proportional(large));

            tokens.shape.type_scale.title.weight = crate::Weight::SemiBold;
            crate::theme::set_tokens(&ctx, tokens);
            let font = initials_font(ui, Size::Large, None, 40.0);
            assert_eq!(font, FontId::new(large, semibold.clone()));
        });
        output.textures_delta.clear();
    }

    /// The shapes `add` painted in the light theme, flattened.
    fn painted(mut add: impl FnMut(&mut Ui)) -> Vec<egui::Shape> {
        let ctx = egui::Context::default();
        crate::theme::set_tokens(&ctx, Tokens::light());
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| add(ui));
        output.textures_delta.clear();
        let mut shapes = Vec::new();
        let mut stack: Vec<egui::Shape> = output
            .shapes
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect();
        while let Some(shape) = stack.pop() {
            match shape {
                egui::Shape::Vec(inner) => stack.extend(inner),
                shape => shapes.push(shape),
            }
        }
        shapes
    }

    fn texts(shapes: &[egui::Shape]) -> Vec<String> {
        shapes
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    fn filled_with(shapes: &[egui::Shape], fill: Color32) -> bool {
        shapes
            .iter()
            .any(|shape| matches!(shape, egui::Shape::Rect(rect) if rect.fill == fill))
    }

    /// ZapFast shows a person's initials until their picture has loaded,
    /// and keeps them when it cannot: never a spinner or an error mark.
    #[test]
    fn an_image_that_has_not_loaded_shows_the_initials() {
        let shapes = painted(|ui| {
            ui.add(
                Avatar::new()
                    .name("Jason Lee")
                    .image(Image::new("file://no/such/picture.png")),
            );
        });
        assert_eq!(texts(&shapes), ["JL"]);
        let identity = identity_colors("Jason Lee", false);
        assert!(filled_with(&shapes, identity.background));
    }

    #[test]
    fn a_given_hue_colours_the_avatar_whatever_its_name() {
        for name in ["Jason Lee", "Julia Lopez"] {
            let avatar = Avatar::new().name(name).hue(210.0);
            assert_eq!(avatar.identity(true), Some(identity_for_hue(210.0, true)));
        }
        // Any angle lands on the ring.
        assert_eq!(Avatar::new().hue(-150.0).hue, Some(210.0));
        assert_eq!(Avatar::new().hue(570.0).hue, Some(210.0));
        // With no name, the icon sits on the hue.
        let shapes = painted(|ui| {
            ui.add(Avatar::new().hue(30.0));
        });
        let identity = identity_for_hue(30.0, false);
        assert!(filled_with(&shapes, identity.background));
        assert!(texts(&shapes).is_empty());
    }

    /// An app with its own palette keeps its exact colour, in light and
    /// dark themes and whatever the name or hue.
    #[test]
    fn a_given_colour_fills_the_avatar_exactly() {
        let teal = Color32::from_rgb(0x0f, 0x5e, 0x5e);
        let avatar = Avatar::new().name("Jason Lee").hue(210.0).color(teal);
        for dark in [false, true] {
            let identity = avatar.identity(dark).expect("named");
            assert_eq!(identity.background, teal);
            assert_eq!(identity.border, teal);
        }
        let shapes = painted(|ui| {
            ui.add(Avatar::new().name("Jason Lee").color(teal));
        });
        assert!(filled_with(&shapes, teal));
        let ink: Vec<Color32> = shapes
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Text(text) => text.override_text_color,
                _ => None,
            })
            .collect();
        assert_eq!(ink, [Color32::WHITE]);
        // With no name, the icon sits on the colour too.
        assert_eq!(
            Avatar::new()
                .color(teal)
                .identity(false)
                .map(|i| i.background),
            Some(teal)
        );
    }

    /// White initials where they read, black where white would not: AA on
    /// every colour, from black to white and round the hue circle.
    #[test]
    fn initials_meet_aa_on_any_given_colour() {
        assert_eq!(
            identity_for_color(Color32::BLACK).foreground,
            Color32::WHITE
        );
        assert_eq!(
            identity_for_color(Color32::WHITE).foreground,
            Color32::BLACK
        );
        // Yellow is too light for white.
        let yellow = Color32::from_rgb(0xf5, 0xc5, 0x18);
        assert_eq!(identity_for_color(yellow).foreground, Color32::BLACK);
        // So is a mid teal, at 4.0:1.
        let teal = Color32::from_rgb(0x1f, 0x8a, 0x8a);
        assert_eq!(identity_for_color(teal).foreground, Color32::BLACK);
        for r in (0..=255).step_by(17) {
            for g in (0..=255).step_by(17) {
                for b in (0..=255).step_by(17) {
                    let fill = Color32::from_rgb(r, g, b);
                    let ink = identity_for_color(fill).foreground;
                    let ratio = contrast(ink, fill);
                    assert!(ratio >= 4.5, "{fill:?} gets {ink:?} at {ratio:.2}");
                }
            }
        }
    }

    /// A clickable avatar is allocated with its sense, so it keeps the
    /// keyboard focus from frame to frame, clicks from the keyboard, and
    /// is announced as a button.
    #[test]
    fn a_clickable_avatar_keeps_the_keyboard_focus() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let id = std::cell::Cell::new(egui::Id::NULL);
        let clicks = std::cell::Cell::new(0);
        let frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let response = ui.add(Avatar::new().name("Jason Lee").sense(Sense::click()));
                id.set(response.id);
                if response.clicked() {
                    clicks.set(clicks.get() + 1);
                }
            });
            output.textures_delta.clear();
            output
        };
        frame(Vec::new());
        let id = id.get();
        ctx.memory_mut(|memory| memory.request_focus(id));
        for _ in 0..3 {
            frame(Vec::new());
        }
        assert!(ctx.memory(|memory| memory.has_focus(id)));
        let press = |pressed| egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![press(true), press(false)]);
        let output = frame(Vec::new());
        assert_eq!(clicks.get(), 1);
        let update = output
            .platform_output
            .accesskit_update
            .expect("accesskit is on");
        let role = update
            .nodes
            .iter()
            .find(|(node, _)| *node == id.accesskit_id())
            .map(|(_, node)| node.role());
        assert_eq!(role, Some(egui::accesskit::Role::Button));
    }

    #[test]
    fn a_plain_avatar_takes_no_clicks() {
        let mut sense = None;
        crate::test_ui(|ui| {
            sense = Some(ui.add(Avatar::new().name("Jason Lee")).sense);
        });
        assert_eq!(sense, Some(Sense::hover()));
    }

    #[test]
    fn pictures_in_a_group_overlap_by_thirty_percent() {
        assert_eq!(group_overlap(48.0, None), 14.0);
        assert_eq!(
            group_layout(48.0, &[14.0, 14.0], 3, false),
            (vec![0.0, 34.0, 68.0], 116.0)
        );
        assert_eq!(
            group_layout(48.0, &[14.0], 2, true),
            (vec![0.0, 34.0, 86.0], 134.0)
        );
        assert_eq!(group_layout(48.0, &[], 0, false), (vec![], 0.0));
    }

    #[test]
    fn initials_in_a_group_are_overlapped_only_short_of_their_letters() {
        // Sixteen points of letters on a 24-point avatar leave 4 each side:
        // the ring takes 2 and a point stays clear, so 1 overlaps.
        assert_eq!(group_overlap(24.0, Some(16.0)), 1.0);
        // Letters as wide as the avatar are never overlapped...
        assert_eq!(group_overlap(24.0, Some(23.0)), 0.0);
        // ...and narrow ones no further than a picture is.
        assert_eq!(group_overlap(48.0, Some(10.0)), 14.0);
        assert_eq!(
            group_layout(24.0, &[1.0, 3.0], 3, false),
            (vec![0.0, 23.0, 44.0], 68.0)
        );
    }

    #[test]
    fn a_group_of_initials_leaves_every_letter_showing() {
        let names = ["Mara Quint", "Ben Ito", "Cleo Marsh", "Dev Patel"];
        for size in [Size::Small, Size::Medium, Size::Large] {
            let side = avatar_size(size);
            let mut room = Vec::new();
            let mut width = 0.0;
            crate::test_ui(|ui| {
                let dark = tokens(ui.ctx()).dark;
                room = names
                    .iter()
                    .skip(1)
                    .map(|name| {
                        let letters = Avatar::new()
                            .name(*name)
                            .letters_width(ui, dark, size, side);
                        (side - letters.expect("initials")) / 2.0
                    })
                    .collect();
                width = ui
                    .add(
                        AvatarGroup::new()
                            .size(size)
                            .limit(4)
                            .children(names.map(|name| Avatar::new().name(name))),
                    )
                    .rect
                    .width();
            });
            let overlapped = 4.0 * side - width;
            // A large avatar's letters can reach its edge, leaving no room.
            let clear: f32 = room.iter().map(|room| (room - GROUP_RING).max(0.0)).sum();
            assert!(overlapped <= clear, "{size:?}: {overlapped} over {clear}");
        }
    }

    #[test]
    fn avatars_follow_gpui_kit_sizes() {
        let mut sides = Vec::new();
        crate::test_ui(|ui| {
            for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                sides.push(
                    ui.add(Avatar::new().name("Jason Lee").size(size))
                        .rect
                        .width(),
                );
            }
            sides.push(
                ui.add(Avatar::new().diameter(100.0).rounded(20.0))
                    .rect
                    .height(),
            );
            let group = AvatarGroup::new()
                .children(["A B", "C D", "E F", "G H", "I J"].map(|name| Avatar::new().name(name)))
                .ellipsis();
            sides.push(ui.add(group).rect.width());
        });
        // The group: three medium avatars, each after the first overlapped
        // 4 points short of its two letters, then "+2" after a 4-point gap.
        assert_eq!(sides, vec![16.0, 24.0, 32.0, 40.0, 100.0, 124.0]);
    }
}
