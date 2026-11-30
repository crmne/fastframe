//! User pictures, with initials or an icon in their place, as gpui-kit's
//! `Avatar` and `AvatarGroup` draw them.

use egui::{
    Align2, Color32, CornerRadius, FontId, Image, Painter, Pos2, Rect, Response, Role, Sense,
    Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, vec2,
};

use crate::{Size, Tokens, theme};

/// How many hues the initials' colours are picked from.
const HUES: u64 = 12;

/// A round picture of a person: their image, or else the initials of
/// their name on a colour picked from it, or else a person icon.
///
/// The same name always gets the same colour. Twelve hues at one
/// lightness keep every avatar at the same weight and its initials
/// legible in light and dark themes.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, photo: egui::Image<'static>) {
/// use fastframe_ui::{Avatar, Size};
///
/// ui.add(Avatar::new().name("Jason Lee"));
/// ui.add(Avatar::new().name("Jason Lee").image(photo).size(Size::Large));
/// ui.add(Avatar::new().size(Size::Small));
/// # }
/// ```
#[must_use = "add it with `ui.add(avatar)`"]
pub struct Avatar<'a> {
    name: Option<String>,
    initials: String,
    image: Option<Image<'a>>,
    placeholder: Option<Image<'a>>,
    size: Size,
    diameter: Option<f32>,
    radius: Option<f32>,
    stroke: Option<Stroke>,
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
            overflow: false,
        }
    }

    /// The person's name: shown as initials when there is no image, and
    /// announced to screen readers.
    pub fn name(mut self, name: impl Into<String>) -> Self {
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

    fn side(&self) -> f32 {
        self.diameter
            .unwrap_or_else(|| avatar_size(self.size))
            .round()
    }

    /// The colours of a named avatar's initials, picked from the whole
    /// name, so two people with the same initials still tell apart.
    fn identity(&self, dark: bool) -> Option<Identity> {
        match &self.name {
            Some(name) if !self.overflow => Some(identity_colors(name, dark)),
            _ => None,
        }
    }

    fn spoken(&self) -> String {
        self.name.clone().unwrap_or_default()
    }

    /// Draws the avatar filling `rect`.
    fn paint(&self, ui: &Ui, theme: &Tokens, rect: Rect) {
        let side = rect.width();
        let radius = self.radius.unwrap_or(side / 2.0).min(side / 2.0);
        let painter = ui.painter();
        let identity = self.identity(theme.dark);
        let background = match (identity, self.overflow) {
            (_, true) => theme.secondary.background,
            (Some(identity), false) if self.image.is_none() => identity.background,
            _ => theme.secondary.background,
        };
        // The tinted border belongs to the initials; an image or the icon
        // keeps the neutral one.
        let border = match identity {
            Some(identity) if self.image.is_none() => identity.border,
            _ => theme.border,
        };
        painter.rect_filled(rect, CornerRadius::from(radius), background);

        if let Some(image) = &self.image {
            image
                .clone()
                .corner_radius(CornerRadius::from(radius))
                .paint_at(ui, rect);
        } else if self.overflow || identity.is_some() {
            let color = identity.map_or(theme.muted_foreground, |identity| identity.foreground);
            let font = initials_font(ui, self.size, self.diameter, side);
            let text = if self.overflow {
                self.initials.clone()
            } else {
                shown_initials(&self.initials, self.size, self.diameter)
            };
            let galley = painter.layout_no_wrap(text, font, color);
            let position = (rect.center() - galley.size() / 2.0).round();
            painter.galley_with_override_text_color(position, galley, color);
        } else {
            let icon = Rect::from_center_size(rect.center(), Vec2::splat(side * 0.6));
            match &self.placeholder {
                Some(placeholder) => placeholder
                    .clone()
                    .tint(theme.background)
                    .paint_at(ui, icon),
                None => paint_person(painter, icon, theme.background),
            }
        }

        let stroke = self.stroke.unwrap_or(Stroke::new(1.0, border));
        painter.rect_stroke(rect, CornerRadius::from(radius), stroke, StrokeKind::Inside);
    }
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

/// A large avatar's initials: gpui-kit's 30 points, in the weight the
/// look gives its titles (semibold in the built-in looks).
fn large_initials_style(ctx: &egui::Context) -> crate::TextStyle {
    crate::TextStyle::new(30.0, crate::theme(ctx).shape.text_styles.title.weight)
}

/// The initials' font: 30 points in the look's title weight when large, the body
/// size when medium, and in proportion below that (two letters at four
/// tenths of a small avatar, the one letter at half an extra small one),
/// so they keep a margin inside the circle. At most the look's caption
/// size. In proportion for a set diameter, and at least as large as a
/// small avatar's would be, so an avatar sized to a control beside it
/// keeps legible initials.
fn initials_font(ui: &Ui, size: Size, diameter: Option<f32>, side: f32) -> FontId {
    let caption = crate::theme(ui.ctx()).shape.text_styles.caption.size;
    if diameter.is_some() {
        let small = (side * 0.4).round().min(caption);
        return FontId::proportional((side * 0.3).round().max(small));
    }
    match size {
        Size::Large => large_initials_style(ui.ctx()).font_id(ui.ctx()),
        Size::Medium => FontId::proportional(crate::theme(ui.ctx()).shape.text_styles.body.size),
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
    let mut letters: String = name
        .split(' ')
        .filter_map(|word| word.chars().next())
        .take(2)
        .collect();
    if letters.chars().count() == 1 {
        letters = name.chars().take(2).collect();
    }
    letters.to_uppercase()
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
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
        // Centred in a taller row, the circle would sit between pixels and
        // blur its edge: drawn on them.
        let rect = egui::emath::GuiRounding::round_to_pixels(rect, ui.pixels_per_point());
        let spoken = self.spoken();
        response.widget_info(|| WidgetInfo::labeled(Role::Image, ui.is_enabled(), &spoken));
        if ui.is_rect_visible(rect) {
            self.paint(ui, &theme(ui.ctx()), rect);
        }
        response
    }
}

/// Avatars overlapping in a row, the first on top, each ringed in the
/// background colour (shadcn's `ring-2 ring-background`) so the one below
/// shows a clean cut rather than letters running under the edge, with an
/// optional "+N" avatar for those past the limit.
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

/// The left edges of `shown` avatars `side` points across, overlapping by
/// 30 percent, then of the "+N" avatar if there is one, and the row's
/// width.
pub(crate) fn group_layout(side: f32, shown: usize, overflow: bool) -> (Vec<f32>, f32) {
    let step = (side * 0.7).round();
    let mut lefts: Vec<f32> = (0..shown).map(|i| i as f32 * step).collect();
    let mut width = if shown == 0 {
        0.0
    } else {
        side + (shown - 1) as f32 * step
    };
    if overflow {
        let left = if shown == 0 { 0.0 } else { width + 4.0 };
        lefts.push(left);
        width = left + side;
    }
    (lefts, width)
}

impl egui::Widget for AvatarGroup<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let side = avatar_size(self.size);
        let shown = self.avatars.len().min(self.limit);
        let hidden = self.avatars.len() - shown;
        let overflow = self.ellipsis && hidden > 0;
        let (lefts, width) = group_layout(side, shown, overflow);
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
        // each ringed in the background so it cuts cleanly into the next.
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
                theme.background,
            );
            avatar.paint(ui, &theme, rect);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            let caption = crate::theme(ui.ctx()).shape.text_styles.caption.size;
            let size = |side: f32| initials_font(ui, Size::Medium, Some(side), side).size;
            assert_eq!(size(32.0), 13.0_f32.min(caption).max(10.0));
            assert_eq!(size(100.0), 30.0);
        });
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
            let mut tokens = (*crate::theme(&ctx)).clone();
            tokens.shape.text_styles.title.weight = crate::Weight::Regular;
            crate::set_tokens(&ctx, tokens.clone());
            let font = initials_font(ui, Size::Large, None, 40.0);
            assert_eq!(font, FontId::proportional(30.0));

            tokens.shape.text_styles.title.weight = crate::Weight::SemiBold;
            crate::set_tokens(&ctx, tokens);
            let font = initials_font(ui, Size::Large, None, 40.0);
            assert_eq!(font, FontId::new(30.0, semibold.clone()));
        });
        output.textures_delta.clear();
    }

    #[test]
    fn groups_overlap_by_thirty_percent() {
        assert_eq!(group_layout(48.0, 3, false), (vec![0.0, 34.0, 68.0], 116.0));
        assert_eq!(group_layout(48.0, 2, true), (vec![0.0, 34.0, 86.0], 134.0));
        assert_eq!(group_layout(48.0, 0, false), (vec![], 0.0));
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
        assert_eq!(sides, vec![16.0, 24.0, 32.0, 40.0, 100.0, 112.0]);
    }
}
