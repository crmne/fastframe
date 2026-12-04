//! The Studio look: dense and flat, for tools people work in all day, as
//! audio, video and design tools are drawn.
//!
//! Set it once with `fastframe_ui::set_look(ctx, Look::studio())`. It is
//! dark first, with a real light variant: flat panels split by seams
//! rather than cards, controls a step under shadcn's (32 points at the
//! default size), Inter at 13 points, square-ish corners (4 points, 6 on
//! panels and menus), controls that read as instruments (sunken wells,
//! lit buttons, a power-symbol switch, a gauge for progress), and one
//! signal colour, cyan, for state: what is on, chosen, focused or
//! running, and the primary action. It is drawn in the [`Theme::studio`]
//! theme. The window's chrome (title bar, sidebar, pane toolbars, status
//! bar) is one shade off the content, with lines only for the seams
//! between panes and the hairlines between rows; settings groups are
//! flat, spaced apart under their titles. Shadows only under what floats.
//! Motion is quick. The design note in `docs/research/2026-11-25-fastframe-look.md`
//! lists the tokens and what each style does.
//!
//! Each style is an enum whose variants stand for the built-in styles it
//! replaces, so `studio_styles::Button::Outline` is what a button that
//! asks for [`button_styles::Outline`] draws in this look. Use them
//! directly too, in any look. It leaves [`progress_styles::Circular`]
//! alone, so an app that names it gets gpui-kit's spinner (with a value,
//! this look's gauge); this look's arc is what an indicator draws by
//! default.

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

use std::sync::Arc;

use egui::{Color32, CornerRadius, Painter, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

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
pub(crate) use toggle::indicator_colors;

use crate::PerSize;
use crate::ShadowShape;
use crate::color::with_opacity;
use crate::environment::GroupBoxStyleKey;
use crate::metrics::{
    CalendarMetrics, Corner, MenuMetrics, Metrics, RowMetrics, SettingsMetrics, SliderMetrics,
    SurfaceMetrics, TableMetrics, bar,
};
use crate::motion::{Curve, Motion};
use crate::typography::{TypeScale, TypeStyle, Weight};
use crate::{
    ControlSizes, Elevation, Look, Shape, Theme, Tokens, alert_styles, badge_styles, button_styles,
    date_picker_styles, disclosure_styles, drag_styles, editable_text_styles, group_box_styles,
    input_styles, menu_styles, picker_styles, progress_styles, tab_bar_styles, tag_styles,
    toggle_styles,
};

/// The control heights, smallest first: a step under
/// shadcn's 24, 32, 36 and 40, so Studio stays the dense one of the looks
/// without going tiny.
pub(crate) const HEIGHTS: PerSize<f32> = PerSize::new(22.0, 28.0, 32.0, 36.0);

/// The Studio shape: its
/// corners, sizes, type, motion and depth.
fn shape() -> Shape {
    let mut shape = Shape {
        radius: 4.0,
        radius_lg: 6.0,
        // The signal colour at 85%.
        focus_ring: crate::FocusRing {
            opacity: 0.85,
            ..crate::FocusRing::default()
        },
        ..Shape::default()
    };
    shape.controls = ControlSizes {
        heights: HEIGHTS,
        paddings: PerSize::new(8.0, 10.0, 12.0, 16.0),
        text_sizes: PerSize::new(12.0, 12.0, 13.0, 14.0),
        icon_sizes: PerSize::new(12.0, 14.0, 16.0, 16.0),
        gaps: PerSize::new(4.0, 6.0, 6.0, 8.0),
    };
    shape.type_scale = type_scale();
    shape.metrics = metrics();
    // A 4-point grid with 6 as its half step: 1-point seams, 4 and 6
    // insets, 8 between bar items, 12 bar edges, 20 between sections.
    shape.spacing = crate::Spacing {
        xxsmall: 2.0,
        xsmall: 4.0,
        small: 6.0,
        medium: 8.0,
        large: 12.0,
        xlarge: 20.0,
    };
    shape.motion = Motion {
        quick: 0.08,
        standard: 0.14,
        slow: 0.22,
        curve: Curve::EaseOut,
    };
    // Nothing on the page is raised: depth is only for what floats.
    shape.elevation = Elevation::uniform(
        ShadowShape::NONE,
        ShadowShape::down(4, 14),
        ShadowShape::down(12, 36),
    );
    shape
}

/// Studio's rows and surfaces: the other looks' layout a step denser, with
/// rows a little taller than the controls in them, rows that touch, flat
/// settings groups split by hairlines and square-ish corners.
fn metrics() -> Metrics {
    let row = |height: f32, padding: Vec2, inset: f32, radius: Corner| RowMetrics {
        height,
        padding,
        radius,
        inset,
    };
    let surface = |x: f32, y: f32, radius: Corner| SurfaceMetrics {
        padding: vec2(x, y),
        radius,
    };
    Metrics {
        // Bar items and list text 12 in from a pane's edge, pages 16.
        content_inset: 12.0,
        bar_inset: 12.0,
        page_inset: 16.0,
        // Each size's controls with 4 or 6 round them, items 8 apart.
        toolbars: PerSize::new(
            bar(30.0, 4.0, 6.0),
            bar(36.0, 4.0, 8.0),
            bar(44.0, 6.0, 8.0),
            bar(48.0, 6.0, 8.0),
        ),
        title_bar: bar(44.0, 0.0, 8.0),
        // A pane footer round its line of text.
        status_bar: bar(28.0, 4.0, 8.0),
        menu: MenuMetrics {
            row_height: 28.0,
            small_row_height: 24.0,
            label_height: 28.0,
            row_gap: 0.0,
            padding: 4.0,
            inset: 8.0,
            icon: 14.0,
            icon_gap: 6.0,
            separator: 9.0,
        },
        popover_offset: 4.0,
        form_row_gaps: PerSize::new(6.0, 8.0, 12.0, 16.0),
        field_paddings: PerSize::new(8.0, 10.0, 12.0, 12.0),
        description_cell_paddings: PerSize::new(
            vec2(6.0, 2.0),
            vec2(8.0, 4.0),
            vec2(10.0, 6.0),
            vec2(12.0, 8.0),
        ),
        // Rows 28 tall, filling the width.
        list_row: row(28.0, vec2(12.0, 4.0), 0.0, Corner::NONE),
        tree_row: row(28.0, vec2(12.0, 4.0), 0.0, Corner::NONE),
        tree_indent: 16.0,
        sidebar_row: row(28.0, vec2(6.0, 0.0), 6.0, Corner::Radius(1.0)),
        sidebar_row_gap: 0.0,
        sidebar_group_gap: 8.0,
        command_row: row(28.0, vec2(8.0, 0.0), 0.0, Corner::Radius(1.0)),
        table: TableMetrics {
            row_heights: PerSize::new(24.0, 24.0, 28.0, 32.0),
            header_heights: PerSize::new(24.0, 28.0, 28.0, 32.0),
            cell_paddings: PerSize::new(
                vec2(6.0, 2.0),
                vec2(8.0, 3.0),
                vec2(10.0, 5.0),
                vec2(12.0, 7.0),
            ),
            radius: Corner::LargeRadius(1.0),
        },
        tooltip: surface(8.0, 4.0, Corner::Radius(1.0)),
        popover: surface(12.0, 12.0, Corner::LargeRadius(1.0)),
        dialog: surface(20.0, 20.0, Corner::LargeRadius(1.0)),
        sheet: surface(16.0, 12.0, Corner::NONE),
        notification: surface(12.0, 12.0, Corner::LargeRadius(1.0)),
        // Flat groups under their titles, as the other looks draw them:
        // rows touching with hairlines between, 32 for one line and
        // about 48 with a description, groups 20 apart, pages 16 in.
        settings: SettingsMetrics {
            page: vec2(16.0, 16.0),
            group_gap: 20.0,
            group: surface(0.0, 0.0, Corner::Radius(1.0)),
            row_height: 32.0,
            row_padding: 8.0,
            row_gap: 0.0,
        },
        empty: surface(20.0, 20.0, Corner::LargeRadius(1.0)),
        calendar: CalendarMetrics {
            cells: PerSize::new(24.0, 28.0, 32.0, 36.0),
            radii: PerSize::all(Corner::Radius(1.0)),
        },
        // A thin track and a small thumb.
        slider: SliderMetrics {
            bar: 3.0,
            thumb: 14.0,
            track: 22.0,
        },
        badge_height: 14.0,
    }
}

/// The type scale: Inter at 13 points for body text and 12 for secondary
/// text, a step under the other looks, and titles close together (a
/// tool's titles label panels, they do not announce pages); the section
/// caption is 12-point semibold in mixed case.
fn type_scale() -> TypeScale {
    let style =
        |size: f32, weight: Weight, line: f32| TypeStyle::new(size, weight).with_line_height(line);
    TypeScale {
        large_title: style(22.0, Weight::SemiBold, 28.0),
        title: style(18.0, Weight::SemiBold, 24.0),
        title2: style(15.0, Weight::SemiBold, 20.0),
        title3: style(14.0, Weight::SemiBold, 18.0),
        headline: style(13.0, Weight::SemiBold, 17.0),
        body: style(13.0, Weight::Regular, 17.0),
        callout: style(12.0, Weight::Regular, 16.0),
        subheadline: style(12.0, Weight::Regular, 16.0),
        caption: style(11.0, Weight::Regular, 14.0),
        section: style(12.0, Weight::SemiBold, 16.0),
    }
}

impl Look {
    /// The Studio look: dense and flat, for tools people work in all day.
    /// See [`studio_styles`](crate::studio_styles).
    #[must_use]
    pub fn studio() -> Self {
        Self::new("Studio", shape())
            .with_theme(Theme::studio())
            .replace(button_styles::Standard, Button::Standard)
            .replace(button_styles::Outline, Button::Outline)
            .replace(button_styles::Ghost, Button::Ghost)
            .replace(button_styles::Link, Button::Link)
            .replace(button_styles::Plain, Button::Plain)
            .replace(toggle_styles::Switch, Toggle::Switch)
            .replace(toggle_styles::Checkbox, Toggle::Checkbox)
            .replace(toggle_styles::Button, Toggle::Button)
            .replace(toggle_styles::OutlineButton, Toggle::OutlineButton)
            .replace(input_styles::Bordered, Input::Bordered)
            .replace(picker_styles::Menu, Picker::Menu)
            .replace(picker_styles::Radio, Picker::Radio)
            .replace(picker_styles::Segmented, Picker::Segmented)
            .replace(progress_styles::Automatic, Progress::Automatic)
            .replace(progress_styles::Linear, Progress::Linear)
            .replace(progress_styles::Ring, Progress::Ring)
            .replace(date_picker_styles::Field, DatePicker::Field)
            .replace(date_picker_styles::Graphical, DatePicker::Graphical)
            .replace(disclosure_styles::Row, Disclosure::Row)
            .replace(disclosure_styles::Accordion, Disclosure::Accordion)
            .replace(alert_styles::Standard, Alert::Standard)
            .replace(alert_styles::Banner, Alert::Banner)
            .replace(alert_styles::Callout, Alert::Callout)
            .style::<GroupBoxStyleKey>(Arc::new(GroupBox::Plain))
            .replace(group_box_styles::Plain, GroupBox::Plain)
            .replace(group_box_styles::Fill, GroupBox::Fill)
            .replace(group_box_styles::Outline, GroupBox::Outline)
            .replace(tab_bar_styles::Standard, TabBar::Standard)
            .replace(tab_bar_styles::Outline, TabBar::Outline)
            .replace(tab_bar_styles::Pill, TabBar::Pill)
            .replace(tab_bar_styles::Segmented, TabBar::Segmented)
            .replace(tab_bar_styles::Underline, TabBar::Underline)
            .replace(menu_styles::Standard, Menu)
            .replace(tag_styles::Filled, Tag::Filled)
            .replace(tag_styles::Outline, Tag::Outline)
            .replace(badge_styles::Standard, Badge)
            .replace(drag_styles::Standard, Drag::Standard)
            .replace(drag_styles::Outline, Drag::Outline)
            .replace(editable_text_styles::Field, EditableText::Field)
            .replace(editable_text_styles::Underline, EditableText::Underline)
    }
}

// Drawing every style shares -------------------------------------------------

/// The look's shadows in the theme's colours.
pub(crate) fn elevation(theme: &Tokens) -> crate::Shadows {
    theme.shadows()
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
/// The look's [`FocusRing`](crate::FocusRing) carries it.
pub(crate) fn focus_ring(painter: &Painter, rect: Rect, radius: f32, theme: &Tokens) {
    crate::paint::focus_ring(painter, rect, radius, theme);
}

/// The edge round a control: in dark themes a seam darker than both the
/// control and the panel, so a control reads as cut into the panel; in
/// light ones a grey line.
pub(crate) fn edge(theme: &Tokens) -> Color32 {
    theme.input
}

/// The sunken well under fields, tracks and checkboxes: darker than the
/// panel in dark themes, white in light ones.
pub(crate) fn well(theme: &Tokens) -> Color32 {
    theme.tab.bar_segmented
}

/// The rim round a sunken well: the field edge, a little lighter in dark
/// themes like light catching the lip of a recess, so an empty well, box
/// or track stands 3:1 off the panel wherever the field edge does
/// (WCAG 1.4.11). Brighter under the pointer.
pub(crate) fn well_rim(theme: &Tokens, hovered: bool) -> Color32 {
    let base = edge(theme);
    let lift = match (theme.dark, hovered) {
        (true, false) => 0.05,
        (true, true) => 0.2,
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
    theme: &Tokens,
) {
    painter.rect(
        rect,
        radius,
        fill,
        Stroke::new(1.0, edge(theme)),
        StrokeKind::Inside,
    );
    if theme.dark && fill.a() > 0 {
        // Light from above, just inside the outline, round its corners.
        crate::paint::top_light(
            painter,
            rect,
            f32::from(radius.nw.max(radius.ne)),
            with_opacity(Color32::WHITE, 0.05 * f32::from(fill.a()) / 255.0),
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
pub(crate) fn wash(theme: &Tokens, accent: Color32) -> Color32 {
    with_opacity(accent, if theme.dark { 0.24 } else { 0.16 })
}

/// The ink for text on a wash of `accent`: the accent itself in dark
/// themes, a darker step of it in light ones, so it keeps its contrast.
pub(crate) fn wash_ink(theme: &Tokens, accent: Color32) -> Color32 {
    if theme.dark {
        blend(accent, Color32::WHITE, 0.15)
    } else {
        blend(accent, theme.foreground, 0.3)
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
    TypeStyle::new(size, weight).font_id(ctx)
}

/// The control height for `size`.
pub(crate) fn height(size: crate::Size) -> f32 {
    HEIGHTS[size]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment::Styled;
    use crate::{Size, set_look};

    /// Studio's own theme lights state in its cyan, not in grey: the
    /// primary, the focus ring and the selection all take it.
    /// An app that names gpui-kit's `Circular` gets its spinner in this
    /// look too, not the look's arc, and with a value the look's ring;
    /// an indicator that names nothing gets the arc.
    #[test]
    fn an_app_that_names_the_circular_spinner_gets_it() {
        crate::progress::assert_a_look_keeps_a_named_circular(Look::studio, Progress::Automatic);
    }

    #[test]
    fn its_own_theme_lights_state_in_cyan() {
        let look = Look::studio();
        assert_eq!(*look.theme(), Theme::studio());
        for dark in [false, true] {
            let tokens = look.tokens(dark);
            let cyan = Theme::studio();
            let theirs = if dark { &cyan.dark } else { &cyan.light };
            assert_eq!(tokens.primary, theirs.primary);
            assert_eq!(tokens.ring, theirs.ring);
            let p = tokens.primary.background;
            // Saturated: its blue and green well clear of its red.
            assert!(i32::from(p.b()) - i32::from(p.r()) > 80, "{p:?}");
        }
    }

    #[test]
    fn the_look_is_a_step_denser_than_shadcns() {
        let look = Look::studio();
        assert!(!look.tokens(false).dark);
        assert!(look.tokens(true).dark);
        assert_eq!(look.shape().controls.heights[Size::Medium], 32.0);
        assert!(
            look.shape().controls.heights[Size::Medium]
                < crate::ControlSizes::default().heights[Size::Medium],
            "a step under shadcn's controls"
        );
        assert_eq!(look.shape().type_scale.body.size, 13.0);
        assert_eq!(look.shape().type_scale.subheadline.size, 12.0);
        // Mixed-case section titles.
        assert!(!look.shape().type_scale.section.uppercase);
        // Rows a little taller than the small controls in them.
        assert_eq!(look.shape().metrics.list_row.height, 28.0);
        assert_eq!(look.shape().metrics.table.row_heights[Size::Medium], 28.0);
        assert_eq!(look.shape().metrics.toolbars[Size::Small].height, 36.0);
        assert_eq!(look.shape().metrics.settings.row_gap, 0.0);
        assert!(look.shape().elevation.raised == ShadowShape::NONE);
        assert!(look.shape().radius <= 4.0);
    }

    /// The window's chrome (title bar, sidebar, pane toolbars, status
    /// bar) is one tone, a single shade off the content, so regions are
    /// told apart without boxes; seams are darker than both in dark.
    #[test]
    fn its_chrome_is_one_shade_off_the_content() {
        let luma = |c: Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
        for dark in [false, true] {
            let tokens = Look::studio().tokens(dark);
            let chrome = tokens.sidebar.background;
            for tone in [tokens.bars.title, tokens.bars.toolbar, tokens.bars.status] {
                assert_eq!(tone, chrome, "dark: {dark}");
            }
            let step = luma(tokens.background).abs_diff(luma(chrome));
            assert!((3 * 4..=3 * 12).contains(&step), "dark: {dark}, {step}");
        }
        let dark = Look::studio().tokens(true);
        assert!(luma(dark.border) < luma(dark.bars.toolbar));
        assert_eq!(crate::Tokens::light().bars.toolbar, Color32::TRANSPARENT);
    }

    #[test]
    fn it_replaces_the_built_in_styles_a_component_names() {
        let ctx = egui::Context::default();
        set_look(&ctx, Look::studio());
        let style = crate::environment::style::<crate::environment::ToggleStyleKey>(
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
    fn a_group_box_is_plain_by_default_and_filled_when_asked() {
        let ctx = egui::Context::default();
        set_look(&ctx, Look::studio());
        let kind = |own: Option<&'static dyn crate::GroupBoxStyle>| {
            let style =
                crate::environment::style::<GroupBoxStyleKey>(&ctx, own, &group_box_styles::Plain);
            let style: &dyn crate::GroupBoxStyle = &*style;
            let style: &dyn std::any::Any = style;
            style.downcast_ref::<GroupBox>().copied()
        };
        // Flat by default, as the other looks' settings groups.
        assert_eq!(kind(None), Some(GroupBox::Plain));
        assert_eq!(kind(Some(&group_box_styles::Fill)), Some(GroupBox::Fill));
    }
}
