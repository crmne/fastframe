//! Lucide icons, drawn with egui's painter rather than an SVG renderer, as
//! gpui-kit's `Icon` draws its `IconName`s.
//!
//! The icons' SVG sources are embedded from `src/icon/lucide` (Lucide
//! 1.43.0, ISC, see NOTICE) and read by a small path reader for the subset
//! Lucide uses: 2-unit round strokes on a 24-unit grid.

mod svg;

use std::borrow::Cow;
use std::sync::OnceLock;

use egui::emath::GuiRounding as _;
use egui::{
    Color32, Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo, pos2,
};

use crate::Size;

macro_rules! icons {
    ($($(#[$meta:meta])* $variant:ident => $file:literal,)*) => {
        /// A Lucide icon. Add it as a widget, sized and coloured, or paint it
        /// into a rect:
        ///
        /// ```
        /// # fn ui(ui: &mut egui::Ui) {
        /// use fastframe_ui::Icon;
        ///
        /// ui.add(Icon::Search);
        /// ui.add(Icon::Star.size(24.0).color(egui::Color32::GOLD));
        /// let rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(16.0, 16.0));
        /// Icon::Check.paint(ui.painter(), rect, ui.visuals().text_color());
        /// # }
        /// ```
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Icon {
            $(
                $(#[$meta])*
                #[doc = concat!("Lucide's `", $file, "`.")]
                $variant,
            )*
        }

        impl Icon {
            /// Every icon, in alphabetical order of its Lucide name.
            pub const ALL: &'static [Icon] = &[$(Icon::$variant,)*];

            /// Lucide's name for the icon, such as `chevron-down`.
            #[must_use]
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $file,)*
                }
            }

            /// The icon's SVG source.
            #[must_use]
            pub fn svg(self) -> &'static str {
                match self {
                    $(Self::$variant => include_str!(concat!("icon/lucide/", $file, ".svg")),)*
                }
            }
        }
    };
}

icons! {
    ArrowDown => "arrow-down",
    ArrowLeft => "arrow-left",
    ArrowRight => "arrow-right",
    ArrowUp => "arrow-up",
    /// Two opposed arrows, for sorting.
    Sort => "arrow-up-down",
    Bell => "bell",
    Calendar => "calendar",
    Check => "check",
    ChevronDown => "chevron-down",
    ChevronLeft => "chevron-left",
    ChevronRight => "chevron-right",
    ChevronUp => "chevron-up",
    ChevronsLeft => "chevrons-left",
    ChevronsRight => "chevrons-right",
    ChevronsUpDown => "chevrons-up-down",
    Circle => "circle",
    CircleAlert => "circle-alert",
    CircleCheck => "circle-check",
    CircleX => "circle-x",
    Clock => "clock",
    Copy => "copy",
    Download => "download",
    Ellipsis => "ellipsis",
    EllipsisVertical => "ellipsis-vertical",
    ExternalLink => "external-link",
    Eye => "eye",
    EyeOff => "eye-off",
    File => "file",
    Folder => "folder",
    /// A funnel, for filtering.
    Filter => "funnel",
    Globe => "globe",
    Heart => "heart",
    House => "house",
    Image => "image",
    Inbox => "inbox",
    Info => "info",
    Link => "link",
    Loader => "loader",
    LoaderCircle => "loader-circle",
    Lock => "lock",
    LogOut => "log-out",
    Maximize => "maximize-2",
    Menu => "menu",
    Mic => "mic",
    Minimize => "minimize-2",
    Minus => "minus",
    Monitor => "monitor",
    Moon => "moon",
    Palette => "palette",
    PanelLeft => "panel-left",
    Pause => "pause",
    Pencil => "pencil",
    Pin => "pin",
    Play => "play",
    Plus => "plus",
    RefreshCw => "refresh-cw",
    Search => "search",
    Settings => "settings",
    Square => "square",
    Star => "star",
    Sun => "sun",
    Trash => "trash",
    Trash2 => "trash-2",
    TriangleAlert => "triangle-alert",
    Upload => "upload",
    User => "user",
    Users => "users",
    Volume => "volume-2",
    VolumeOff => "volume-x",
    X => "x",
}

/// Every icon's polylines, read once.
fn parsed() -> &'static [Vec<svg::Polyline>] {
    static PARSED: OnceLock<Vec<Vec<svg::Polyline>>> = OnceLock::new();
    PARSED.get_or_init(|| {
        Icon::ALL
            .iter()
            .map(|icon| match svg::parse(icon.svg()) {
                Ok(lines) => lines,
                Err(error) => {
                    log::warn!("icon `{}` did not parse: {error:?}", icon.name());
                    Vec::new()
                }
            })
            .collect()
    })
}

impl Icon {
    /// The icon as a widget this many points square.
    pub fn size(self, size: f32) -> IconWidget<'static> {
        IconWidget::new(self).size(size)
    }

    /// The icon as a widget in this colour.
    pub fn color(self, color: Color32) -> IconWidget<'static> {
        IconWidget::new(self).color(color)
    }

    /// The icon as a widget, to size, colour, turn or label.
    pub fn widget(self) -> IconWidget<'static> {
        IconWidget::new(self)
    }

    /// Paints the icon in the largest square that fits `rect`, centred, in
    /// `color`, with Lucide's 2-unit stroke scaled to fit.
    pub fn paint(self, painter: &Painter, rect: Rect, color: Color32) {
        self.paint_rotated(painter, rect, color, 0.0);
    }

    /// Paints the icon as [`Icon::paint`] does, turned clockwise by `angle`
    /// radians about its centre.
    pub fn paint_rotated(self, painter: &Painter, rect: Rect, color: Color32, angle: f32) {
        let lines = &parsed()[self as usize];
        let side = rect.width().min(rect.height());
        if side <= 0.0 || color == Color32::TRANSPARENT {
            return;
        }
        let scale = side / 24.0;
        let center = rect.center();
        let (sin, cos) = angle.sin_cos();
        let map = |p: Pos2| {
            let v = (p - pos2(12.0, 12.0)) * scale;
            center + Vec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
        };
        let width = 2.0 * scale;
        let stroke = Stroke::new(width, color);
        let mut shapes = Vec::with_capacity(lines.len() * 3);
        for line in lines {
            let points: Vec<Pos2> = line.points.iter().map(|&p| map(p)).collect();
            for_each_joint(&points, line.closed, |joint| {
                shapes.push(Shape::circle_filled(joint, width / 2.0, color));
            });
            if points.len() == 1 {
                continue;
            }
            shapes.push(if line.closed {
                Shape::closed_line(points, stroke)
            } else {
                Shape::line(points, stroke)
            });
        }
        painter.extend(shapes);
    }
}

/// [`for_each_joint`]'s dots, collected.
#[cfg(test)]
pub(crate) fn round_joints(points: &[Pos2], closed: bool) -> Vec<Pos2> {
    let mut out = Vec::new();
    for_each_joint(points, closed, |joint| out.push(joint));
    out
}

/// Where to add a dot so a stroke has Lucide's round caps and joins: both
/// ends of an open run, and every sharp corner. Gentle bends, such as the
/// steps of a flattened curve, need none. Each goes to `joint` rather than
/// into a list: an icon paints its dots every frame.
fn for_each_joint(points: &[Pos2], closed: bool, mut joint: impl FnMut(Pos2)) {
    let n = points.len();
    if n == 0 {
        return;
    }
    if !closed {
        joint(points[0]);
        joint(points[n - 1]);
    }
    for i in 0..n {
        let (prev, next) = if closed {
            (points[(i + n - 1) % n], points[(i + 1) % n])
        } else if i == 0 || i == n - 1 {
            continue;
        } else {
            (points[i - 1], points[i + 1])
        };
        let a = (points[i] - prev).normalized();
        let b = (next - points[i]).normalized();
        // Sharper than about 35 degrees.
        if a.dot(b) < 0.82 {
            joint(points[i]);
        }
    }
}

/// An [`Icon`] as a widget: the look's medium icon size (16 points in every
/// built-in look) in the text colour unless told otherwise. Decorative
/// unless labelled, so it adds nothing to what a screen reader hears.
#[must_use = "add it with `ui.add(icon)`"]
#[derive(Debug)]
pub struct IconWidget<'a> {
    icon: Icon,
    size: Option<f32>,
    color: Option<Color32>,
    rotation: f32,
    label: Option<Cow<'a, str>>,
}

impl<'a> IconWidget<'a> {
    /// The icon at the look's medium icon size
    /// ([`ControlSizes::icon_sizes`](crate::ControlSizes::icon_sizes)).
    pub fn new(icon: Icon) -> Self {
        Self {
            icon,
            size: None,
            color: None,
            rotation: 0.0,
            label: None,
        }
    }

    /// This many points square.
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size.max(0.0));
        self
    }

    /// The colour, in place of the text colour.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// Turned clockwise by `angle` radians.
    pub fn rotate(mut self, angle: f32) -> Self {
        self.rotation = angle;
        self
    }

    /// What the icon means, for an icon that stands alone and is announced
    /// as an image.
    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl egui::Widget for Icon {
    fn ui(self, ui: &mut Ui) -> Response {
        IconWidget::new(self).ui(ui)
    }
}

impl egui::Widget for IconWidget<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let side = self
            .size
            .unwrap_or_else(|| crate::tokens(ui.ctx()).shape.controls.icon_sizes[Size::Medium]);
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
        let label = self.label;
        response.widget_info(|| match &label {
            Some(label) => WidgetInfo::labeled(Role::Image, ui.is_enabled(), label),
            None => WidgetInfo::new(Role::GenericContainer),
        });
        if ui.is_rect_visible(rect) {
            let rect = rect.round_to_pixels(ui.pixels_per_point());
            let color = self.color.unwrap_or_else(|| ui.visuals().text_color());
            self.icon
                .paint_rotated(ui.painter(), rect, color, self.rotation);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_parses_inside_its_grid() {
        for &icon in Icon::ALL {
            let lines =
                svg::parse(icon.svg()).unwrap_or_else(|error| panic!("{}: {error:?}", icon.name()));
            assert!(!lines.is_empty(), "{} draws nothing", icon.name());
            for line in &lines {
                for p in &line.points {
                    assert!(
                        (-0.5..=24.5).contains(&p.x) && (-0.5..=24.5).contains(&p.y),
                        "{} strays to {p:?}",
                        icon.name()
                    );
                }
            }
        }
    }

    #[test]
    fn every_icon_is_a_round_stroked_lucide_icon() {
        for &icon in Icon::ALL {
            let svg = icon.svg();
            assert!(svg.contains("viewBox=\"0 0 24 24\""), "{}", icon.name());
            assert!(svg.contains("stroke-width=\"2\""), "{}", icon.name());
            assert!(svg.contains("stroke-linecap=\"round\""), "{}", icon.name());
        }
    }

    #[test]
    fn names_are_unique_and_sorted() {
        let names: Vec<_> = Icon::ALL.iter().map(|icon| icon.name()).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(names, sorted);
        assert_eq!(Icon::ALL.len(), parsed().len());
    }

    #[test]
    fn open_runs_get_round_caps_and_corners_round_joins() {
        let chevron = [pos2(6.0, 9.0), pos2(12.0, 15.0), pos2(18.0, 9.0)];
        assert_eq!(round_joints(&chevron, false).len(), 3);
        let straight = [pos2(0.0, 0.0), pos2(1.0, 0.0), pos2(2.0, 0.01)];
        assert_eq!(round_joints(&straight, false).len(), 2);
        let square = [
            pos2(0.0, 0.0),
            pos2(1.0, 0.0),
            pos2(1.0, 1.0),
            pos2(0.0, 1.0),
        ];
        assert_eq!(round_joints(&square, true).len(), 4);
    }

    #[test]
    fn an_icon_widget_takes_its_size() {
        let mut sizes = Vec::new();
        crate::test_ui(|ui| {
            sizes.push(ui.add(Icon::Search).rect.size());
            sizes.push(ui.add(Icon::Search.size(24.0)).rect.size());
        });
        assert_eq!(sizes, vec![Vec2::splat(16.0), Vec2::splat(24.0)]);
    }

    #[test]
    fn painting_adds_shapes() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.add(Icon::Settings.size(32.0));
        });
        output.textures_delta.clear();
        assert!(!output.shapes.is_empty());
    }
}
