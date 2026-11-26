//! The Studio look: dense and flat, for tools people work in all day, as
//! audio, video and design tools are drawn.
//!
//! Set it once with `fastframe_ui::set_look(ctx, Look::studio())`. It is
//! dark first, with a real light variant: flat panels split by seams
//! rather than cards, 22-point controls, Inter at 12 points, square-ish
//! corners (3 points, 4 on panels and menus), controls that read as
//! instruments (sunken wells, lit buttons, a power-symbol switch, a gauge
//! for progress), and one signal cyan used only for state: what is on,
//! chosen, focused or running. Shadows only under what floats. Motion is
//! quick. The design note in `docs/research/2026-11-25-fastframe-look.md`
//! lists the tokens and what each style does.
//!
//! Each style is an enum whose variants stand for the built-in styles it
//! replaces, so `studio_styles::Button::Outline` is what a button that
//! asks for [`button_styles::Outline`] draws in this look. Use them
//! directly too, in any look.

mod alert;
mod badge;
mod button;
mod date_picker;
mod disclosure;
mod drag;
mod editable_text;
mod group_box;
mod input;
mod menu;
mod picker;
mod progress;
mod tabs;
mod tag;
mod toggle;

use std::sync::{Arc, OnceLock};

use egui::{Color32, CornerRadius, Painter, Rect, Shadow, Stroke, StrokeKind, Vec2, pos2, vec2};

pub use alert::Alert;
pub use badge::Badge;
pub use button::Button;
pub use date_picker::DatePicker;
pub use disclosure::Disclosure;
pub use drag::Drag;
pub use editable_text::EditableText;
pub use group_box::GroupBox;
pub use input::Input;
pub use menu::Menu;
pub use picker::Picker;
pub use progress::Progress;
pub use tabs::TabBar;
pub use tag::Tag;
pub use toggle::Toggle;

use crate::color::with_opacity;
use crate::environment::{
    AlertStyleKey, BadgeStyleKey, ButtonStyleKey, DatePickerStyleKey, DisclosureStyleKey,
    DragStyleKey, EditableTextStyleKey, GroupBoxStyleKey, InputStyleKey, MenuStyleKey,
    PickerStyleKey, ProgressStyleKey, TabBarStyleKey, TagStyleKey, ToggleStyleKey,
};
use crate::metrics::{
    CalendarMetrics, Corner, Metrics, RowMetrics, SliderMetrics, SurfaceMetrics, TableMetrics,
};
use crate::motion::{Curve, Motion};
use crate::typography::{TextStyle, TextStyles, Weight};
use crate::{
    ControlSizes, Elevation, Look, Palette, Theme, alert_styles, badge_styles, button_styles,
    date_picker_styles, disclosure_styles, drag_styles, editable_text_styles, group_box_styles,
    input_styles, menu_styles, picker_styles, progress_styles, tab_bar_styles, tag_styles,
    toggle_styles,
};

/// The Studio palette as a gpui-kit theme file: light, then dark.
const THEMES: &str = include_str!("../../themes/studio.json");

/// The control heights, `[XSmall, Small, Medium, Large]`: 22 at the
/// default size, so a toolbar, an inspector row, a field and a menu row
/// line up on one 2-point grid and a panel holds a third more than at 28.
pub(crate) const HEIGHTS: [f32; 4] = [18.0, 20.0, 22.0, 26.0];

/// The Studio themes, light and dark, parsed once.
pub(crate) fn themes() -> &'static (Theme, Theme) {
    static THEMES_PARSED: OnceLock<(Theme, Theme)> = OnceLock::new();
    THEMES_PARSED.get_or_init(|| {
        let mut themes = Theme::parse_file(THEMES)
            .unwrap_or_else(|error| panic!("the Studio theme parses: {error}"))
            .into_iter();
        let (Some(light), Some(dark)) = (themes.next(), themes.next()) else {
            unreachable!("the Studio theme file holds a light and a dark theme")
        };
        (dress(light), dress(dark))
    })
}

/// Gives a theme the Studio sizes, type scale, motion and depth, which a
/// gpui-kit theme file cannot hold.
fn dress(mut theme: Theme) -> Theme {
    theme.controls = ControlSizes {
        heights: HEIGHTS,
        paddings: [5.0, 6.0, 8.0, 10.0],
        text_sizes: [10.0, 11.0, 12.0, 13.0],
        icon_sizes: [11.0, 12.0, 13.0, 14.0],
        field_heights: HEIGHTS,
    };
    theme.text_styles = text_styles();
    theme.metrics = metrics();
    theme.motion = Motion {
        quick: 0.08,
        standard: 0.14,
        slow: 0.22,
        curve: Curve::EaseOut,
    };
    let ink = |alpha: u8| Color32::from_black_alpha(alpha);
    let (popover, dialog) = if theme.dark {
        (ink(150), ink(180))
    } else {
        (ink(40), ink(56))
    };
    theme.elevation = Some(Elevation {
        // Nothing on the page is raised: depth is only for what floats.
        raised: Shadow::NONE,
        popover: Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: popover,
        },
        dialog: Shadow {
            offset: [0, 12],
            blur: 36,
            spread: 0,
            color: dialog,
        },
    });
    theme
}

/// Studio's rows and surfaces: rows as tall as its controls, filling the
/// width square as a tool's lists do, small paddings, square-ish corners.
fn metrics() -> Metrics {
    let row = |padding: Vec2, inset: f32, radius: Corner| RowMetrics {
        height: HEIGHTS[2],
        padding,
        radius,
        inset,
    };
    let surface = |x: f32, y: f32, radius: Corner| SurfaceMetrics {
        padding: vec2(x, y),
        radius,
    };
    Metrics {
        field_paddings: [5.0, 6.0, 8.0, 10.0],
        description_cell_paddings: [
            vec2(5.0, 1.0),
            vec2(6.0, 2.0),
            vec2(8.0, 3.0),
            vec2(10.0, 4.0),
        ],
        list_row: row(vec2(6.0, 2.0), 0.0, Corner::NONE),
        tree_row: row(vec2(4.0, 2.0), 0.0, Corner::NONE),
        tree_indent: 14.0,
        sidebar_row: row(vec2(6.0, 0.0), 4.0, Corner::Radius(1.0)),
        command_row: row(vec2(8.0, 0.0), 0.0, Corner::Radius(1.0)),
        table: TableMetrics {
            row_heights: HEIGHTS,
            cell_paddings: [
                vec2(4.0, 1.0),
                vec2(5.0, 2.0),
                vec2(6.0, 3.0),
                vec2(8.0, 4.0),
            ],
            radius: Corner::LargeRadius(1.0),
        },
        tooltip: surface(6.0, 3.0, Corner::Radius(1.0)),
        popover: surface(8.0, 8.0, Corner::LargeRadius(1.0)),
        dialog: surface(16.0, 16.0, Corner::LargeRadius(1.0)),
        sheet: surface(12.0, 10.0, Corner::NONE),
        notification: surface(10.0, 8.0, Corner::LargeRadius(1.0)),
        settings: surface(12.0, 12.0, Corner::Radius(1.0)),
        empty: surface(16.0, 16.0, Corner::LargeRadius(1.0)),
        calendar: CalendarMetrics {
            cells: HEIGHTS,
            radii: [Corner::Radius(1.0); 4],
        },
        slider: SliderMetrics {
            bar: 3.0,
            thumb: 12.0,
            track: 18.0,
        },
    }
}

/// The type scale: Inter at 12 points for body text, titles close
/// together (a tool's titles label panels, they do not announce pages),
/// and the section caption at 10 points in tracked capitals.
fn text_styles() -> TextStyles {
    let style =
        |size: f32, weight: Weight, line: f32| TextStyle::new(size, weight).with_line_height(line);
    TextStyles {
        large_title: style(20.0, Weight::SemiBold, 26.0),
        title: style(16.0, Weight::SemiBold, 22.0),
        title2: style(14.0, Weight::SemiBold, 20.0),
        title3: style(13.0, Weight::SemiBold, 18.0),
        headline: style(12.0, Weight::SemiBold, 16.0),
        body: style(12.0, Weight::Regular, 16.0),
        callout: style(11.0, Weight::Regular, 15.0),
        subheadline: style(11.0, Weight::Regular, 15.0),
        caption: style(10.0, Weight::Regular, 13.0),
        section: style(10.0, Weight::SemiBold, 13.0).caps(0.7),
    }
}

impl Look {
    /// The Studio look: dense and flat, for tools people work in all day.
    /// See [`studio_styles`](crate::studio_styles).
    #[must_use]
    pub fn studio() -> Self {
        let (light, dark) = themes().clone();
        Self::new("Studio", light, dark)
            .replace::<ButtonStyleKey, button_styles::Standard>(Arc::new(Button::Standard))
            .replace::<ButtonStyleKey, button_styles::Outline>(Arc::new(Button::Outline))
            .replace::<ButtonStyleKey, button_styles::Ghost>(Arc::new(Button::Ghost))
            .replace::<ButtonStyleKey, button_styles::Link>(Arc::new(Button::Link))
            .replace::<ButtonStyleKey, button_styles::Plain>(Arc::new(Button::Plain))
            .replace::<ToggleStyleKey, toggle_styles::Switch>(Arc::new(Toggle::Switch))
            .replace::<ToggleStyleKey, toggle_styles::Checkbox>(Arc::new(Toggle::Checkbox))
            .replace::<ToggleStyleKey, toggle_styles::Button>(Arc::new(Toggle::Button))
            .replace::<ToggleStyleKey, toggle_styles::OutlineButton>(Arc::new(
                Toggle::OutlineButton,
            ))
            .replace::<InputStyleKey, input_styles::Bordered>(Arc::new(Input::Bordered))
            .replace::<PickerStyleKey, picker_styles::Menu>(Arc::new(Picker::Menu))
            .replace::<PickerStyleKey, picker_styles::Radio>(Arc::new(Picker::Radio))
            .replace::<PickerStyleKey, picker_styles::Segmented>(Arc::new(Picker::Segmented))
            .replace::<ProgressStyleKey, progress_styles::Automatic>(Arc::new(Progress::Automatic))
            .replace::<ProgressStyleKey, progress_styles::Linear>(Arc::new(Progress::Linear))
            .replace::<ProgressStyleKey, progress_styles::Circular>(Arc::new(Progress::Circular))
            .replace::<ProgressStyleKey, progress_styles::Ring>(Arc::new(Progress::Ring))
            .replace::<DatePickerStyleKey, date_picker_styles::Field>(Arc::new(DatePicker::Field))
            .replace::<DatePickerStyleKey, date_picker_styles::Graphical>(Arc::new(
                DatePicker::Graphical,
            ))
            .replace::<DisclosureStyleKey, disclosure_styles::Row>(Arc::new(Disclosure::Row))
            .replace::<DisclosureStyleKey, disclosure_styles::Accordion>(Arc::new(
                Disclosure::Accordion,
            ))
            .replace::<AlertStyleKey, alert_styles::Standard>(Arc::new(Alert::Standard))
            .replace::<AlertStyleKey, alert_styles::Banner>(Arc::new(Alert::Banner))
            .replace::<AlertStyleKey, alert_styles::Callout>(Arc::new(Alert::Callout))
            .style::<GroupBoxStyleKey>(Arc::new(GroupBox::Panel))
            .replace::<GroupBoxStyleKey, group_box_styles::Plain>(Arc::new(GroupBox::Plain))
            .replace::<GroupBoxStyleKey, group_box_styles::Fill>(Arc::new(GroupBox::Fill))
            .replace::<GroupBoxStyleKey, group_box_styles::Outline>(Arc::new(GroupBox::Outline))
            .replace::<TabBarStyleKey, tab_bar_styles::Standard>(Arc::new(TabBar::Standard))
            .replace::<TabBarStyleKey, tab_bar_styles::Outline>(Arc::new(TabBar::Outline))
            .replace::<TabBarStyleKey, tab_bar_styles::Pill>(Arc::new(TabBar::Pill))
            .replace::<TabBarStyleKey, tab_bar_styles::Segmented>(Arc::new(TabBar::Segmented))
            .replace::<TabBarStyleKey, tab_bar_styles::Underline>(Arc::new(TabBar::Underline))
            .replace::<MenuStyleKey, menu_styles::Standard>(Arc::new(Menu))
            .replace::<TagStyleKey, tag_styles::Filled>(Arc::new(Tag::Filled))
            .replace::<TagStyleKey, tag_styles::Outline>(Arc::new(Tag::Outline))
            .replace::<BadgeStyleKey, badge_styles::Standard>(Arc::new(Badge))
            .replace::<DragStyleKey, drag_styles::Standard>(Arc::new(Drag::Standard))
            .replace::<DragStyleKey, drag_styles::Outline>(Arc::new(Drag::Outline))
            .replace::<EditableTextStyleKey, editable_text_styles::Field>(Arc::new(
                EditableText::Field,
            ))
            .replace::<EditableTextStyleKey, editable_text_styles::Underline>(Arc::new(
                EditableText::Underline,
            ))
            .with_palette(Palette::cyan())
    }
}

// Drawing every style shares -------------------------------------------------

/// The look's elevation, which every Studio theme has.
pub(crate) fn elevation(theme: &Theme) -> Elevation {
    theme.elevation.unwrap_or(Elevation {
        raised: Shadow::NONE,
        popover: Shadow::NONE,
        dialog: Shadow::NONE,
    })
}

/// The width of a hairline: one physical pixel.
pub(crate) fn hairline(painter: &Painter) -> f32 {
    1.0 / painter.pixels_per_point()
}

/// `rect` with its edges on physical pixels, so a hairline inside it
/// lands on one row of pixels and stays crisp.
pub(crate) fn snap(painter: &Painter, rect: Rect) -> Rect {
    use egui::emath::GuiRounding as _;
    rect.round_to_pixels(painter.pixels_per_point())
}

/// The keyboard focus ring: two points of the signal colour one point
/// clear of the control, square-ish like the control.
pub(crate) fn focus_ring(painter: &Painter, rect: Rect, radius: f32, theme: &Theme) {
    painter.rect_stroke(
        rect.expand(1.0),
        CornerRadius::from(radius + 1.0),
        Stroke::new(2.0, with_opacity(theme.ring, 0.85)),
        StrokeKind::Outside,
    );
}

/// The edge round a control: in dark themes a seam darker than both the
/// control and the panel, so a control reads as cut into the panel; in
/// light ones a grey line.
pub(crate) fn edge(theme: &Theme) -> Color32 {
    theme.input
}

/// The sunken well under fields, tracks and checkboxes: darker than the
/// panel in dark themes, white in light ones.
pub(crate) fn well(theme: &Theme) -> Color32 {
    theme.tab_bar_segmented
}

/// The rim round a sunken well: in dark themes a little lighter than the
/// well, like light catching the lip of a recess, so an empty well reads
/// on a dark panel; in light ones a grey line. Brighter under the
/// pointer.
pub(crate) fn well_rim(theme: &Theme, hovered: bool) -> Color32 {
    let base = if theme.dark { well(theme) } else { edge(theme) };
    let lift = match (theme.dark, hovered) {
        (true, false) => 0.2,
        (true, true) => 0.34,
        (false, false) => 0.1,
        (false, true) => 0.32,
    };
    blend(base, theme.foreground, lift)
}

/// A control's face: flat, edged by a seam, with (in dark themes) a faint
/// lit line along its top so it reads as a key standing out of the panel
/// rather than a painted rectangle. No shadow.
pub(crate) fn face(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    fill: Color32,
    theme: &Theme,
) {
    painter.rect(
        rect,
        radius,
        fill,
        Stroke::new(1.0, edge(theme)),
        StrokeKind::Inside,
    );
    if theme.dark && fill.a() > 0 {
        let inset = f32::from(radius.nw.max(radius.ne)) + 1.0;
        let y = rect.top() + 1.5;
        painter.hline(
            (rect.left() + inset)..=(rect.right() - inset),
            y,
            Stroke::new(
                1.0,
                with_opacity(Color32::WHITE, 0.05 * f32::from(fill.a()) / 255.0),
            ),
        );
    }
}

/// `a` moved `t` of the way to `b`.
pub(crate) fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
        channel(a.a(), b.a()),
    )
}

/// The signal wash that marks what is chosen: strong enough to read at a
/// glance across a dense panel.
pub(crate) fn wash(theme: &Theme, accent: Color32) -> Color32 {
    with_opacity(accent, if theme.dark { 0.24 } else { 0.16 })
}

/// The ink for text on a wash of `accent`: the accent itself in dark
/// themes, a darker step of it in light ones, so it keeps its contrast.
pub(crate) fn wash_ink(theme: &Theme, accent: Color32) -> Color32 {
    if theme.dark {
        blend(accent, Color32::WHITE, 0.15)
    } else {
        blend(accent, theme.foreground, 0.3)
    }
}

/// Black or white, whichever reads on `fill`.
pub(crate) fn ink_on(fill: Color32) -> Color32 {
    let [r, g, b, _] = fill.to_srgba_unmultiplied();
    let luma = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
    if luma > 150.0 {
        Color32::from_rgb(12, 14, 16)
    } else {
        Color32::WHITE
    }
}

/// A small filled triangle in `rect` pointing right, turned by `angle`
/// radians clockwise: the disclosure mark tools draw, smaller than a
/// chevron and solid so it reads at 10 points.
pub(crate) fn triangle(painter: &Painter, rect: Rect, color: Color32, angle: f32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let rot = egui::emath::Rot2::from_angle(angle);
    let points = [(-0.26, -0.38), (0.36, 0.0), (-0.26, 0.38)]
        .map(|(x, y)| c + rot * egui::vec2(x * s, y * s))
        .to_vec();
    painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

/// A small filled triangle pointing down, centred in `rect`: the mark of
/// a pop-up.
pub(crate) fn caret(painter: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let w = rect.width() * 0.3;
    let h = rect.height() * 0.2;
    painter.add(egui::Shape::convex_polygon(
        vec![
            pos2(c.x - w, c.y - h),
            pos2(c.x + w, c.y - h),
            pos2(c.x, c.y + h),
        ],
        color,
        Stroke::NONE,
    ));
}

/// Inter at `size` points in `weight`, or regular when the app did not
/// register that weight.
pub(crate) fn font(ctx: &egui::Context, size: f32, weight: Weight) -> egui::FontId {
    TextStyle::new(size, weight).font_id(ctx)
}

/// The control height for `size`.
pub(crate) fn height(size: crate::Size) -> f32 {
    HEIGHTS[size as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment::Styled;
    use crate::{Size, set_look};

    #[test]
    fn cyan_is_studios_own_palette() {
        let (light, dark) = themes();
        assert_eq!(Look::studio().light, *light);
        assert_eq!(Look::studio().dark, *dark);
    }

    #[test]
    fn the_look_is_dense_and_has_both_appearances() {
        let look = Look::studio();
        assert!(!look.light.dark);
        assert!(look.dark.dark);
        assert_eq!(look.light.controls.height(Size::Medium), 22.0);
        assert_eq!(look.dark.text_styles.body.size, 12.0);
        assert!(look.light.text_styles.section.uppercase);
        assert!(
            look.dark
                .elevation
                .is_some_and(|e| e.raised == Shadow::NONE)
        );
        assert!(look.dark.radius <= 4.0);
    }

    #[test]
    fn it_replaces_the_built_in_styles_a_component_names() {
        let ctx = egui::Context::default();
        set_look(&ctx, Look::studio());
        let style = crate::environment::style::<ToggleStyleKey>(
            &ctx,
            Some(&toggle_styles::Checkbox),
            &toggle_styles::Switch,
        );
        assert!(matches!(style, Styled::Shared(_)));
        let style: &dyn crate::ToggleStyle = &*style;
        let style: &dyn std::any::Any = style;
        assert_eq!(style.downcast_ref::<Toggle>(), Some(&Toggle::Checkbox));
    }

    #[test]
    fn a_group_box_takes_the_panel_by_default_and_plain_when_asked() {
        let ctx = egui::Context::default();
        set_look(&ctx, Look::studio());
        let kind = |own: Option<&'static dyn crate::GroupBoxStyle>| {
            let style =
                crate::environment::style::<GroupBoxStyleKey>(&ctx, own, &group_box_styles::Plain);
            let style: &dyn crate::GroupBoxStyle = &*style;
            let style: &dyn std::any::Any = style;
            style.downcast_ref::<GroupBox>().copied()
        };
        assert_eq!(kind(None), Some(GroupBox::Panel));
        assert_eq!(kind(Some(&group_box_styles::Plain)), Some(GroupBox::Plain));
    }

    #[test]
    fn text_on_a_fill_reads() {
        assert_eq!(ink_on(Color32::WHITE), Color32::from_rgb(12, 14, 16));
        assert_eq!(ink_on(Color32::from_rgb(20, 20, 20)), Color32::WHITE);
    }
}
