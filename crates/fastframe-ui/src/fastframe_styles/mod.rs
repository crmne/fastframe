//! The fastframe look: fastframe-ui's own, distilled from the desktop look
//! ZapFast, Spotifast, TonePush and Solco share.
//!
//! Set it once with `fastframe_ui::set_look(ctx, Look::fastframe())`. It
//! is drawn in the [`Theme::fastframe`] theme (stone greys in light,
//! graphite in dark, ink as the primary and the logo's orange only on
//! focus, the caret and selected text; any other theme with
//! [`Look::with_theme`]), with
//! shadcn's control sizes (36 points at the default size), Inter at 14
//! points with captions in tracked capitals, calm motion and real depth, and
//! replaces every built-in shadcn style with one of the styles here, but
//! one: [`progress_styles::Circular`] names gpui-kit's spinner, so an app
//! that asks for it gets it (with a value, it draws this look's ring).
//! This look's spinner is what an indicator draws by default.
//! The design note in `docs/research/2026-11-25-fastframe-look.md` lists
//! the tokens and what each style does.
//!
//! Each style is an enum whose variants stand for the built-in styles it
//! replaces, so `fastframe_styles::Button::Outline` is what a button that
//! asks for [`button_styles::Outline`] draws
//! in this look. Use them directly too, in any look.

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

use egui::{Color32, CornerRadius, Painter, Rect, Stroke, StrokeKind, Vec2, vec2};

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
    CalendarMetrics, Corner, MenuMetrics, RowMetrics, SettingsMetrics, SliderMetrics,
    SurfaceMetrics, TableMetrics, bar,
};
use crate::motion::{Curve, Motion};
use crate::typography::{TypeScale, TypeStyle, Weight};
use crate::{
    ControlSizes, Elevation, Look, Metrics, Shape, Theme, Tokens, alert_styles, badge_styles,
    button_styles, date_picker_styles, disclosure_styles, drag_styles, editable_text_styles,
    group_box_styles, input_styles, menu_styles, picker_styles, progress_styles, tab_bar_styles,
    tag_styles, toggle_styles,
};

/// The control heights, smallest first: shadcn's 24,
/// 32, 36 and 40, about macOS's 20 to 32 scaled by 1.25, so the look
/// reads at shadcn's size off a Retina Mac.
pub(crate) const HEIGHTS: PerSize<f32> = PerSize::new(24.0, 32.0, 36.0, 40.0);

/// The fastframe shape: 8 and 12
/// point corners, shadcn's control sizes, Inter at 14, calm motion and
/// real depth, deeper in dark.
fn shape() -> Shape {
    Shape {
        radius: 8.0,
        radius_lg: 12.0,
        type_scale: type_scale(),
        motion: Motion {
            quick: 0.12,
            standard: 0.2,
            slow: 0.32,
            curve: Curve::EaseOut,
        },
        // Real depth, deeper in dark: the theme's shadow colours.
        elevation: Elevation::uniform(
            ShadowShape::down(1, 3),
            ShadowShape::down(8, 24),
            ShadowShape::down(16, 48),
        ),
        controls: ControlSizes {
            heights: HEIGHTS,
            paddings: PerSize::new(8.0, 12.0, 16.0, 20.0),
            text_sizes: PerSize::new(12.0, 14.0, 14.0, 15.0),
            icon_sizes: PerSize::new(14.0, 16.0, 16.0, 18.0),
            gaps: PerSize::new(4.0, 6.0, 8.0, 8.0),
        },
        metrics: metrics(),
        // shadcn's steps: the 4-point grid the controls sit on.
        spacing: crate::Spacing::default(),
        // The accent at 90%, so it reads against an accent fill.
        focus_ring: crate::FocusRing {
            opacity: 0.9,
            ..crate::FocusRing::default()
        },
        segment_fill: crate::SegmentFill::Raised,
        keycap: crate::KeycapStyle::default(),
    }
}

/// The geometry of the components without a style of their own: macOS's
/// layout (fills inset from a pane's edges with the text further in,
/// rows back to back, settings rows split by hairlines) at macOS's sizes
/// scaled by 1.25 onto shadcn's 4-point grid. Rows are 32 tall with
/// 8-point corners, popovers and cards take the large radius, calendar
/// days are round and a slider's bar is as thick as a progress bar.
pub(crate) fn metrics() -> Metrics {
    let row = |padding: Vec2, inset: f32| RowMetrics {
        height: 32.0,
        padding,
        radius: Corner::Points(8.0),
        inset,
    };
    Metrics {
        // macOS's three lines scaled by 1.25: selection fills 12 in, text
        // and icons 20 (the row's padding on the fill), pages 24; bar
        // ends 16.
        content_inset: 20.0,
        bar_inset: 16.0,
        page_inset: 24.0,
        // Each size's controls with 4 or 8 round them, items 8 apart as
        // macOS spaces them.
        toolbars: PerSize::new(
            bar(32.0, 4.0, 8.0),
            bar(40.0, 4.0, 8.0),
            bar(52.0, 8.0, 8.0),
            bar(56.0, 8.0, 8.0),
        ),
        // macOS's 38-point compact window toolbar, scaled.
        title_bar: bar(48.0, 0.0, 8.0),
        status_bar: bar(28.0, 4.0, 8.0),
        // macOS's menu scaled: 28-point rows back to back, 6 of padding,
        // labels 18 from its edge, 9-point separators.
        menu: MenuMetrics {
            row_height: 28.0,
            small_row_height: 24.0,
            label_height: 28.0,
            row_gap: 0.0,
            padding: 6.0,
            inset: 12.0,
            icon: 16.0,
            icon_gap: 8.0,
            separator: 9.0,
        },
        popover_offset: 4.0,
        form_row_gaps: PerSize::new(8.0, 8.0, 12.0, 16.0),
        field_paddings: PerSize::new(8.0, 12.0, 12.0, 16.0),
        description_cell_paddings: PerSize::new(
            vec2(8.0, 2.0),
            vec2(8.0, 4.0),
            vec2(12.0, 6.0),
            vec2(16.0, 8.0),
        ),
        list_row: row(vec2(8.0, 6.0), 12.0),
        tree_row: row(vec2(8.0, 6.0), 12.0),
        tree_indent: 20.0,
        // Source-list rows back to back; a group's label row is the
        // space between groups.
        sidebar_row: row(vec2(8.0, 0.0), 12.0),
        sidebar_row_gap: 0.0,
        sidebar_group_gap: 0.0,
        // The palette's corners are a card's; its rows, 4 points in, take
        // 8, a menu row's.
        command_row: RowMetrics {
            radius: Corner::LargeRadius(1.0),
            ..row(vec2(12.0, 0.0), 0.0)
        },
        table: TableMetrics {
            // macOS's table rows (20, 20, 24, 28) under its 28-point
            // header, scaled.
            row_heights: PerSize::new(28.0, 28.0, 32.0, 36.0),
            header_heights: PerSize::all(36.0),
            cell_paddings: PerSize::new(
                vec2(8.0, 4.0),
                vec2(8.0, 4.0),
                vec2(10.0, 6.0),
                vec2(12.0, 8.0),
            ),
            radius: Corner::LargeRadius(1.0),
        },
        tooltip: SurfaceMetrics {
            padding: vec2(10.0, 6.0),
            radius: Corner::Points(8.0),
        },
        popover: SurfaceMetrics {
            padding: vec2(16.0, 16.0),
            radius: Corner::LargeRadius(1.0),
        },
        dialog: SurfaceMetrics {
            padding: vec2(24.0, 24.0),
            radius: Corner::Points(16.0),
        },
        sheet: SurfaceMetrics {
            padding: vec2(24.0, 20.0),
            radius: Corner::NONE,
        },
        notification: SurfaceMetrics {
            padding: vec2(16.0, 16.0),
            radius: Corner::LargeRadius(1.0),
        },
        // System Settings' forms scaled: rows 44 (about 58 with a subtitle)
        // split by hairlines, 12 across, groups 12 apart, pages 24 in.
        settings: SettingsMetrics {
            page: vec2(24.0, 24.0),
            group_gap: 12.0,
            group: SurfaceMetrics {
                padding: vec2(12.0, 0.0),
                radius: Corner::Radius(1.0),
            },
            row_height: 44.0,
            row_padding: 12.0,
            row_gap: 0.0,
        },
        empty: SurfaceMetrics {
            padding: vec2(32.0, 32.0),
            radius: Corner::LargeRadius(1.0),
        },
        calendar: CalendarMetrics {
            cells: PerSize::new(28.0, 32.0, 36.0, 40.0),
            radii: PerSize::all(Corner::Pill),
        },
        slider: SliderMetrics {
            bar: 4.0,
            thumb: 18.0,
            track: 24.0,
        },
        badge_height: 14.0,
    }
}

/// The type scale: Inter at 14 points for body text (shadcn's size, a
/// step over macOS's 13), titles a step apart, and the section caption in
/// tracked capitals (Solco's and TonePush's semibold, +0.8 points).
fn type_scale() -> TypeScale {
    let style =
        |size: f32, weight: Weight, line: f32| TypeStyle::new(size, weight).with_line_height(line);
    TypeScale {
        large_title: style(28.0, Weight::SemiBold, 34.0),
        title: style(22.0, Weight::SemiBold, 28.0),
        title2: style(18.0, Weight::SemiBold, 24.0),
        title3: style(16.0, Weight::SemiBold, 22.0),
        // macOS's 13 on 16, a step up: Inter at 14 on an 18-point line.
        headline: style(14.0, Weight::SemiBold, 18.0),
        body: style(14.0, Weight::Regular, 18.0),
        callout: style(13.0, Weight::Regular, 17.0),
        subheadline: style(12.0, Weight::Regular, 16.0),
        caption: style(12.0, Weight::Regular, 16.0),
        section: style(12.0, Weight::SemiBold, 16.0).caps(0.8),
    }
}

impl Look {
    /// The fastframe look: fastframe-ui's own, from the desktop look the
    /// four apps share, in its own [`Theme::fastframe`] theme: ink as the
    /// primary with the logo's orange kept for the focus ring, the caret
    /// and text selection. See
    /// [`fastframe_styles`](crate::fastframe_styles).
    #[must_use]
    pub fn fastframe() -> Self {
        Self::new("fastframe", shape())
            .with_theme(Theme::fastframe())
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
            .style::<GroupBoxStyleKey>(Arc::new(GroupBox::Card))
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

/// The keyboard focus ring: two points of the accent one point clear of
/// the control, so it reads against an accent fill and on both themes.
/// The look's [`FocusRing`](crate::FocusRing) carries it.
pub(crate) fn focus_ring(painter: &Painter, rect: Rect, radius: f32, theme: &Tokens) {
    crate::paint::focus_ring(painter, rect, radius, theme);
}

/// A surface raised off what is under it: its shadow, its fill and, in
/// dark themes, a lit top edge (ZapFast's raised recipe); in light ones a
/// hairline edge instead, since a white surface on paper needs one.
pub(crate) fn raised(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    fill: Color32,
    theme: &Tokens,
) {
    let shadow = elevation(theme).raised;
    if theme.dark {
        // The lit edge: the fill lightened, one point up and under it, so
        // only its top shows.
        let lit = blend(fill, Color32::WHITE, 0.09);
        crate::paint::raised_rect(painter, rect, radius, fill, shadow, lit);
    } else {
        painter.add(shadow.as_shape(rect, radius));
        painter.rect(
            rect,
            radius,
            fill,
            Stroke::new(hairline(painter), edge(theme)),
            StrokeKind::Inside,
        );
    }
}

/// The hairline round a raised surface in a light theme: the ink at 14 %,
/// which reads as an edge on paper and on white alike.
pub(crate) fn edge(theme: &Tokens) -> Color32 {
    with_opacity(theme.foreground, if theme.dark { 0.12 } else { 0.14 })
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

/// The accent wash that marks a selection (ZapFast, Spotifast and Solco
/// all wash the chosen thing with their accent).
pub(crate) fn selection_wash(theme: &Tokens, accent: Color32) -> Color32 {
    with_opacity(accent, if theme.dark { 0.2 } else { 0.12 })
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

    #[test]
    fn its_own_theme_is_main_branch_neutral_with_orange_focus() {
        let look = Look::fastframe();
        assert_eq!(look.theme().name, "fastframe");
        let light = look.tokens(false);
        assert_eq!(light.background, crate::color::from_rgb(0xfbfbfb));
        assert_eq!(light.primary, Theme::neutral().light.primary);
        assert_eq!(light.ring, crate::color::from_rgb(0xcf3e28));
        assert_eq!(look.tokens(true).ring, crate::color::from_rgb(0xf4683a));
    }

    #[test]
    fn the_look_is_at_shadcns_size_and_has_both_appearances() {
        let look = Look::fastframe();
        assert!(!look.tokens(false).dark);
        assert!(look.tokens(true).dark);
        // shadcn's controls and body text, as every look's.
        assert_eq!(
            look.shape().controls.heights,
            Shape::default().controls.heights
        );
        assert_eq!(look.shape().type_scale.body.size, 14.0);
        assert!(look.shape().type_scale.section.uppercase);
        assert!(look.shape().elevation.casts_shadows());
        assert_eq!(look.shape().metrics.list_row.height, 32.0);
        // macOS's table rows scaled, shorter than its controls.
        assert_eq!(look.shape().metrics.table.row_heights[Size::Medium], 32.0);
        assert_eq!(look.shape().metrics.calendar.cells[Size::Medium], 36.0);
    }

    #[test]
    fn it_replaces_the_built_in_styles_a_component_names() {
        let ctx = egui::Context::default();
        set_look(&ctx, Look::fastframe());
        let style = crate::environment::style::<crate::environment::ToggleStyleKey>(
            &ctx,
            Some(&toggle_styles::Checkbox),
            &toggle_styles::Switch,
        );
        assert!(matches!(style, Styled::Shared(_)));
        let style: &dyn crate::ToggleStyle = &*style;
        let style: &dyn std::any::Any = style;
        assert_eq!(style.downcast_ref::<Toggle>(), Some(&Toggle::Checkbox));
        // Setting shadcn's look again takes every replacement away.
        set_look(&ctx, Look::shadcn());
        let style = crate::environment::style::<crate::environment::ToggleStyleKey>(
            &ctx,
            Some(&toggle_styles::Checkbox),
            &toggle_styles::Switch,
        );
        assert!(matches!(style, Styled::Borrowed(_)));
    }

    /// An app that names gpui-kit's `Circular` gets its spinner in this
    /// look too, not the look's arc, and with a value the look's ring;
    /// an indicator that names nothing gets the arc.
    #[test]
    fn an_app_that_names_the_circular_spinner_gets_it() {
        use crate::{Progress as Indicator, ProgressStyle};
        /// The shapes `progress` paints in `look`, in red.
        fn painted(look: Look, progress: impl Fn() -> Indicator<'static>) -> Vec<egui::Shape> {
            let ctx = egui::Context::default();
            set_look(&ctx, look);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let rect = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), Vec2::splat(16.0));
                progress().color(Color32::RED).paint_at(ui, rect);
            });
            output.textures_delta.clear();
            output
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect()
        }
        let circular = || Indicator::new().style(&progress_styles::Circular);
        let spinner = painted(Look::shadcn(), circular);
        assert!(!spinner.is_empty());
        assert_eq!(painted(Look::fastframe(), circular), spinner);
        // With a value, the look's ring, as `Ring` draws it.
        let ring = || Indicator::new().value(40.0).style(&progress_styles::Ring);
        let circle = || {
            Indicator::new()
                .value(40.0)
                .style(&progress_styles::Circular)
        };
        assert_eq!(
            painted(Look::fastframe(), circle),
            painted(Look::fastframe(), ring)
        );
        assert_ne!(
            painted(Look::fastframe(), circle),
            painted(Look::shadcn(), circle)
        );
        // Naming nothing, the look's arc.
        let ctx = egui::Context::default();
        set_look(&ctx, Look::fastframe());
        let kind = |own: Option<&'static dyn ProgressStyle>| {
            let style = crate::environment::style::<crate::environment::ProgressStyleKey>(
                &ctx,
                own,
                &progress_styles::Automatic,
            );
            let style: &dyn ProgressStyle = &*style;
            let style: &dyn std::any::Any = style;
            (
                style.downcast_ref::<Progress>().copied(),
                style.is::<progress_styles::Circular>(),
            )
        };
        assert_eq!(kind(None), (Some(Progress::Automatic), false));
        assert_eq!(kind(Some(&progress_styles::Circular)), (None, true));
    }

    #[test]
    fn a_group_box_takes_the_card_by_default_and_plain_when_asked() {
        let ctx = egui::Context::default();
        set_look(&ctx, Look::fastframe());
        let kind = |own: Option<&'static dyn crate::GroupBoxStyle>| {
            let style =
                crate::environment::style::<GroupBoxStyleKey>(&ctx, own, &group_box_styles::Plain);
            let style: &dyn crate::GroupBoxStyle = &*style;
            let style: &dyn std::any::Any = style;
            style.downcast_ref::<GroupBox>().copied()
        };
        assert_eq!(kind(None), Some(GroupBox::Card));
        assert_eq!(kind(Some(&group_box_styles::Plain)), Some(GroupBox::Plain));
    }
}
