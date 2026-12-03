//! Images placed the way CSS's `object-fit` places them, with rounded
//! corners, a pulsing placeholder while they load and an icon if they
//! fail, wrapping [`egui::Image`] as gpui-kit's `img` element.

use std::borrow::Cow;

use egui::emath::GuiRounding as _;
use egui::load::{SizedTexture, TexturePoll};
use egui::{
    Color32, CornerRadius, Id, ImageSource, Rect, Response, Role, Sense, TextureOptions, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};

use crate::color::with_opacity;
use crate::skeleton::pulse_opacity;
use crate::spinner::{reduced_motion, request_frame};
use crate::{Icon, tokens};

/// The box an unsized image takes while it loads or after it fails, in
/// points.
const UNSIZED: f32 = 64.0;

/// How an image fills its box, as CSS's `object-fit`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ObjectFit {
    /// Fills the box and keeps its proportions, cropping what overflows,
    /// centred. The default.
    #[default]
    Cover,
    /// Fits inside the box and keeps its proportions, leaving bands where
    /// the proportions differ.
    Contain,
    /// Stretches to the box, ignoring its proportions.
    Fill,
    /// As [`ObjectFit::Contain`], but never larger than its natural size.
    ScaleDown,
}

/// Where an image of `natural` size goes in `rect` under `fit`: the rect it
/// is drawn into and the part of the texture drawn there, in UV units.
pub(crate) fn place(fit: ObjectFit, natural: Vec2, rect: Rect) -> (Rect, Rect) {
    let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    if natural.x <= 0.0 || natural.y <= 0.0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return (rect, full);
    }
    let fits = (rect.width() / natural.x).min(rect.height() / natural.y);
    match fit {
        ObjectFit::Fill => (rect, full),
        ObjectFit::Contain => (Rect::from_center_size(rect.center(), natural * fits), full),
        ObjectFit::ScaleDown => (
            Rect::from_center_size(rect.center(), natural * fits.min(1.0)),
            full,
        ),
        ObjectFit::Cover => {
            let covers = (rect.width() / natural.x).max(rect.height() / natural.y);
            // The share of the texture the box shows, centred.
            let shown = vec2(
                rect.width() / (natural.x * covers),
                rect.height() / (natural.y * covers),
            );
            let min = pos2((1.0 - shown.x) / 2.0, (1.0 - shown.y) / 2.0);
            (rect, Rect::from_min_size(min, shown))
        }
    }
}

/// What an image's own source is doing this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Ready,
    Pending,
    Failed,
}

/// What to draw in an image's box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    /// The image itself.
    Current,
    /// The last image a sticky image showed, while the new one loads.
    Previous,
    /// The loading placeholder.
    Placeholder,
    /// The fallback icon.
    Fallback,
}

/// Spotifast's sticky cover: an image that has shown something keeps it
/// in place while the next one loads, and never passes through the
/// placeholder. A failure shows the fallback.
pub(crate) fn pick(status: Status, previous_ready: bool) -> Pick {
    match status {
        Status::Ready => Pick::Current,
        Status::Pending if previous_ready => Pick::Previous,
        Status::Pending => Pick::Placeholder,
        Status::Failed => Pick::Fallback,
    }
}

/// An image from any [`egui::ImageSource`] (a URI, bytes or a texture),
/// fitted to its box with [`ObjectFit`], with rounded corners.
///
/// While it loads, its box pulses as a [`crate::Skeleton`] does; if it
/// fails, the box shows a fallback icon on a muted fill. A
/// [`Image::sticky`] image keeps the last image it showed until the next
/// one is ready, as album art changes without flashing.
///
/// Without a [`Image::size`] it takes its natural size, scaled down to the
/// available width, and a 64-point square while it loads.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Icon, Image, ObjectFit};
///
/// ui.add(
///     Image::new("https://example.com/cover.png")
///         .size([160.0, 160.0])
///         .fit(ObjectFit::Cover)
///         .rounded(8.0)
///         .fallback(Icon::Image)
///         .sticky(true)
///         .id_salt("now-playing")
///         .alt("Album cover"),
/// );
/// # }
/// ```
#[must_use = "add it with `ui.add(image)`"]
#[derive(Debug)]
pub struct Image<'a> {
    source: ImageSource<'a>,
    size: Option<Vec2>,
    fit: ObjectFit,
    radius: f32,
    tint: Color32,
    skeleton: bool,
    fallback: Icon,
    sticky: bool,
    id_salt: Option<Id>,
    alt: Option<Cow<'a, str>>,
    texture_options: TextureOptions,
}

impl<'a> Image<'a> {
    /// An image from a URI, bytes or a texture.
    pub fn new(source: impl Into<ImageSource<'a>>) -> Self {
        Self {
            source: source.into(),
            size: None,
            fit: ObjectFit::Cover,
            radius: 0.0,
            tint: Color32::WHITE,
            skeleton: true,
            fallback: Icon::Image,
            sticky: false,
            id_salt: None,
            alt: None,
            texture_options: TextureOptions::LINEAR,
        }
    }

    /// The box's size, in points.
    pub fn size(mut self, size: impl Into<Vec2>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// How the image fills its box. [`ObjectFit::Cover`] unless set.
    pub fn fit(mut self, fit: ObjectFit) -> Self {
        self.fit = fit;
        self
    }

    /// The corner radius, in points.
    pub fn rounded(mut self, radius: f32) -> Self {
        self.radius = radius.max(0.0);
        self
    }

    /// Multiplies the image's colours, as [`egui::Image::tint`].
    pub fn tint(mut self, tint: Color32) -> Self {
        self.tint = tint;
        self
    }

    /// Whether the box pulses while the image loads. On by default; off,
    /// it stays empty.
    pub fn skeleton(mut self, skeleton: bool) -> Self {
        self.skeleton = skeleton;
        self
    }

    /// The icon shown when the image fails to load. [`Icon::Image`] unless
    /// set.
    pub fn fallback(mut self, icon: Icon) -> Self {
        self.fallback = icon;
        self
    }

    /// Keeps the last image shown in place while a new source loads,
    /// instead of the placeholder, when `sticky`. Give each place that
    /// shows a changing image its own [`Image::id_salt`]; without one it
    /// remembers the image under the parent [`Ui`]'s id.
    pub fn sticky(mut self, sticky: bool) -> Self {
        self.sticky = sticky;
        self
    }

    /// The salt a [`Image::sticky`] image remembers its last image under.
    pub fn id_salt(mut self, id_salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(Id::unique("fastframe-sticky-image").with(id_salt));
        self
    }

    /// What the image shows, for assistive technology. Without it the image
    /// is decorative.
    pub fn alt(mut self, alt: impl Into<Cow<'a, str>>) -> Self {
        self.alt = Some(alt.into());
        self
    }

    /// How the texture is sampled, as [`egui::Image::texture_options`].
    pub fn texture_options(mut self, options: TextureOptions) -> Self {
        self.texture_options = options;
        self
    }

    fn load(&self, ui: &Ui, source: ImageSource<'_>, size: Vec2) -> Result<TexturePoll, ()> {
        egui::Image::new(source)
            .texture_options(self.texture_options)
            .show_loading_spinner(false)
            .load_for_size(ui.ctx(), size)
            .map_err(|_| ())
    }

    fn paint_texture(&self, ui: &Ui, texture: SizedTexture, rect: Rect) {
        let (dest, uv) = place(self.fit, texture.size, rect);
        egui::Image::from_texture(texture)
            .uv(uv)
            .tint(self.tint)
            .corner_radius(corner(self.radius, dest))
            .paint_at(ui, dest);
    }
}

fn corner(radius: f32, rect: Rect) -> CornerRadius {
    CornerRadius::from(radius.min(rect.width().min(rect.height()) / 2.0))
}

impl egui::Widget for Image<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let available = vec2(ui.available_width(), ui.available_height().max(1.0));
        let hint = self.size.unwrap_or(available);
        let poll = self.load(ui, self.source.clone(), hint);
        let natural = match &poll {
            Ok(TexturePoll::Ready { texture }) => Some(texture.size),
            Ok(TexturePoll::Pending { size }) => *size,
            Err(()) => None,
        };
        let size = self.size.unwrap_or_else(|| match natural {
            Some(natural) if natural.x > 0.0 => natural * (available.x / natural.x).min(1.0),
            _ => Vec2::splat(UNSIZED),
        });
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let alt = self.alt.clone();
        let enabled = ui.is_enabled();
        response.widget_info(|| match &alt {
            Some(alt) => WidgetInfo::labeled(Role::Image, enabled, alt),
            None => WidgetInfo::new(Role::Image),
        });
        if !ui.is_rect_visible(rect) {
            return response;
        }

        let status = match &poll {
            Ok(TexturePoll::Ready { .. }) => Status::Ready,
            Ok(TexturePoll::Pending { .. }) => Status::Pending,
            Err(()) => Status::Failed,
        };
        let current_uri = self.source.uri().map(str::to_owned);
        let sticky = self.sticky.then(|| {
            self.id_salt
                .unwrap_or_else(|| ui.scope_id().with("fastframe-sticky-image"))
        });
        let previous: Option<String> = sticky.and_then(|id| {
            ui.ctx()
                .data(|data| data.get_temp::<String>(id))
                .filter(|previous| Some(previous) != current_uri.as_ref())
        });
        let previous_texture = previous.as_ref().and_then(|uri| {
            match self.load(ui, ImageSource::Uri(uri.clone().into()), rect.size()) {
                Ok(TexturePoll::Ready { texture }) => Some(texture),
                _ => None,
            }
        });

        let theme = tokens(ui.ctx());
        let corner_radius = corner(self.radius, rect);
        match pick(status, previous_texture.is_some()) {
            Pick::Current => {
                if let Ok(TexturePoll::Ready { texture }) = poll {
                    self.paint_texture(ui, texture, rect);
                }
                if let (Some(id), Some(uri)) = (sticky, current_uri) {
                    ui.ctx().data_mut(|data| data.insert_temp(id, uri));
                }
            }
            Pick::Previous => {
                if let Some(texture) = previous_texture {
                    self.paint_texture(ui, texture, rect);
                }
            }
            Pick::Placeholder => {
                if self.skeleton {
                    let opacity = if reduced_motion(ui) {
                        1.0
                    } else {
                        request_frame(ui);
                        pulse_opacity(ui.input(|input| input.time))
                    };
                    ui.painter().rect_filled(
                        rect,
                        corner_radius,
                        with_opacity(theme.controls.skeleton, opacity),
                    );
                }
            }
            Pick::Fallback => {
                ui.painter().rect_filled(rect, corner_radius, theme.muted);
                let side = (rect.width().min(rect.height()) * 0.42).clamp(12.0, 64.0);
                let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(side))
                    .round_to_pixels(ui.pixels_per_point());
                self.fallback
                    .paint(ui.painter(), icon_rect, theme.muted_foreground);
            }
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h))
    }

    #[test]
    fn cover_fills_the_box_and_crops_the_overflow() {
        // A wide image in a square box shows its middle half.
        let (dest, uv) = place(ObjectFit::Cover, vec2(200.0, 100.0), rect(50.0, 50.0));
        assert_eq!(dest, rect(50.0, 50.0));
        assert_eq!(uv, Rect::from_min_max(pos2(0.25, 0.0), pos2(0.75, 1.0)));
        // A tall one shows its middle third.
        let (_, uv) = place(ObjectFit::Cover, vec2(100.0, 300.0), rect(100.0, 100.0));
        assert!((uv.min.y - 1.0 / 3.0).abs() < 1e-5 && (uv.max.y - 2.0 / 3.0).abs() < 1e-5);
        assert_eq!((uv.min.x, uv.max.x), (0.0, 1.0));
    }

    #[test]
    fn contain_letterboxes_and_scale_down_never_grows() {
        let (dest, uv) = place(ObjectFit::Contain, vec2(200.0, 100.0), rect(100.0, 100.0));
        assert_eq!(dest, Rect::from_min_max(pos2(0.0, 25.0), pos2(100.0, 75.0)));
        assert_eq!(uv, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)));
        let (dest, _) = place(ObjectFit::Contain, vec2(20.0, 10.0), rect(100.0, 100.0));
        assert_eq!(dest.size(), vec2(100.0, 50.0));
        let (dest, _) = place(ObjectFit::ScaleDown, vec2(20.0, 10.0), rect(100.0, 100.0));
        assert_eq!(
            dest,
            Rect::from_center_size(pos2(50.0, 50.0), vec2(20.0, 10.0))
        );
        let (dest, _) = place(ObjectFit::Fill, vec2(20.0, 10.0), rect(100.0, 100.0));
        assert_eq!(dest, rect(100.0, 100.0));
    }

    #[test]
    fn an_empty_image_or_box_draws_the_whole_texture_into_the_box() {
        let (dest, uv) = place(ObjectFit::Cover, Vec2::ZERO, rect(10.0, 10.0));
        assert_eq!(dest, rect(10.0, 10.0));
        assert_eq!(uv.size(), vec2(1.0, 1.0));
    }

    #[test]
    fn a_sticky_image_never_shows_the_placeholder_once_it_has_shown_one() {
        assert_eq!(pick(Status::Ready, true), Pick::Current);
        assert_eq!(pick(Status::Pending, true), Pick::Previous);
        assert_eq!(pick(Status::Pending, false), Pick::Placeholder);
        assert_eq!(pick(Status::Failed, true), Pick::Fallback);
    }

    #[test]
    fn a_texture_takes_its_size_or_the_one_given() {
        let texture = SizedTexture::new(egui::TextureId::Managed(0), vec2(40.0, 20.0));
        let mut sizes = Vec::new();
        crate::test_ui(|ui| {
            sizes.push(ui.add(Image::new(texture)).rect.size());
            sizes.push(ui.add(Image::new(texture).size([10.0, 10.0])).rect.size());
            // Nothing can load a URI here, so it fails into the fallback box.
            sizes.push(ui.add(Image::new("missing://cover.png")).rect.size());
        });
        assert_eq!(
            sizes,
            vec![vec2(40.0, 20.0), vec2(10.0, 10.0), Vec2::splat(UNSIZED)]
        );
    }

    #[test]
    fn an_unsized_image_shrinks_to_the_available_width() {
        let texture = SizedTexture::new(egui::TextureId::Managed(0), vec2(4000.0, 2000.0));
        let mut size = Vec2::ZERO;
        crate::test_ui(|ui| {
            ui.set_max_width(200.0);
            size = ui.add(Image::new(texture)).rect.size();
        });
        assert_eq!(size, vec2(200.0, 100.0));
    }
}
