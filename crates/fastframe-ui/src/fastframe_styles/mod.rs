//! The Fastframe look: fastframe-ui's own, distilled from the desktop look
//! ZapFast, Spotifast, TonePush and Solco share.
//!
//! Set it once with `fastframe_ui::set_look(ctx, Look::fastframe())`. It
//! gives the theme its neutrals (warm paper in light, graphite in dark)
//! with ink as the primary and the logo's orange only on focus, the caret
//! and selected text ([`Palette::neutral`] with
//! [`Palette::with_focus_from`] [`Palette::orange`]; any other palette with
//! [`Look::with_palette`]),
//! desktop density (28-point controls), Inter at 13 points
//! with captions in tracked capitals, calm motion and real depth, and
//! replaces every built-in shadcn style with one of the styles here.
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

use std::sync::{Arc, OnceLock};

use egui::{Color32, CornerRadius, Painter, Rect, Shadow, Stroke, StrokeKind, Vec2, vec2};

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
    CalendarMetrics, Corner, RowMetrics, SliderMetrics, SurfaceMetrics, TableMetrics,
};
use crate::motion::{Curve, Motion};
use crate::typography::{TextStyle, TextStyles, Weight};
use crate::{
    ControlSizes, Elevation, Look, Metrics, Palette, Theme, alert_styles, badge_styles,
    button_styles, date_picker_styles, disclosure_styles, drag_styles, editable_text_styles,
    group_box_styles, input_styles, menu_styles, picker_styles, progress_styles, tab_bar_styles,
    tag_styles, toggle_styles,
};

/// The Fastframe themes as a gpui-kit theme file: light, then dark. Its
/// accent is the logo's orange ([`Palette::orange`]); the look draws in
/// [`Palette::neutral`].
const THEMES: &str = include_str!("../../themes/fastframe.json");

/// The control heights, `[XSmall, Small, Medium, Large]`: 28 at the
/// default size, as tall as a menu row in all four apps, so a toolbar
/// button, a field and a sidebar row line up on one 4-point grid.
pub(crate) const HEIGHTS: [f32; 4] = [20.0, 24.0, 28.0, 32.0];

/// The Fastframe themes, light and dark, parsed once.
fn themes() -> &'static (Theme, Theme) {
    static THEMES_PARSED: OnceLock<(Theme, Theme)> = OnceLock::new();
    THEMES_PARSED.get_or_init(|| {
        let mut themes = Theme::parse_file(THEMES)
            .unwrap_or_else(|error| panic!("the Fastframe theme parses: {error}"))
            .into_iter();
        let (Some(light), Some(dark)) = (themes.next(), themes.next()) else {
            unreachable!("the Fastframe theme file holds a light and a dark theme")
        };
        (dress(light), dress(dark))
    })
}

/// Gives a theme the Fastframe sizes, type scale, motion and depth, which
/// a gpui-kit theme file cannot hold.
fn dress(mut theme: Theme) -> Theme {
    theme.controls = ControlSizes {
        heights: HEIGHTS,
        paddings: [8.0, 10.0, 14.0, 16.0],
        text_sizes: [11.0, 12.0, 13.0, 14.0],
        icon_sizes: [12.0, 14.0, 15.0, 16.0],
        field_heights: HEIGHTS,
    };
    theme.text_styles = text_styles();
    theme.metrics = metrics();
    theme.motion = Motion {
        quick: 0.12,
        standard: 0.2,
        slow: 0.32,
        curve: Curve::EaseOut,
    };
    let ink = |alpha: u8| Color32::from_black_alpha(alpha);
    let (raised, popover, dialog) = if theme.dark {
        (ink(110), ink(140), ink(170))
    } else {
        (ink(26), ink(36), ink(48))
    };
    theme.elevation = Some(Elevation {
        raised: Shadow {
            offset: [0, 1],
            blur: 3,
            spread: 0,
            color: raised,
        },
        popover: Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: popover,
        },
        dialog: Shadow {
            offset: [0, 16],
            blur: 48,
            spread: 0,
            color: dialog,
        },
    });
    theme
}

/// The geometry of the components without a style of their own, on the
/// same 4-point grid as the controls: 28-point rows whose fill sits 4
/// points in from the list's sides with 6-point corners (a menu row's),
/// popovers and cards at the large radius, round calendar days and a
/// slider whose bar is as thick as a progress bar.
fn metrics() -> Metrics {
    let row = |padding: Vec2, inset: f32| RowMetrics {
        height: HEIGHTS[2],
        padding,
        radius: Corner::Points(6.0),
        inset,
    };
    Metrics {
        field_paddings: [6.0, 8.0, 10.0, 12.0],
        description_cell_paddings: [
            vec2(6.0, 2.0),
            vec2(6.0, 3.0),
            vec2(10.0, 5.0),
            vec2(12.0, 6.0),
        ],
        list_row: row(vec2(8.0, 4.0), 4.0),
        tree_row: row(vec2(6.0, 4.0), 4.0),
        tree_indent: 16.0,
        sidebar_row: row(vec2(8.0, 0.0), 10.0),
        // The palette's corners are a card's; its rows, 4 points in, take
        // 6, a menu row's.
        command_row: RowMetrics {
            radius: Corner::LargeRadius(1.0),
            ..row(vec2(10.0, 0.0), 0.0)
        },
        table: TableMetrics {
            row_heights: HEIGHTS,
            cell_paddings: [
                vec2(6.0, 2.0),
                vec2(8.0, 3.0),
                vec2(10.0, 4.0),
                vec2(12.0, 6.0),
            ],
            radius: Corner::LargeRadius(1.0),
        },
        tooltip: SurfaceMetrics {
            padding: vec2(8.0, 4.0),
            radius: Corner::Points(6.0),
        },
        popover: SurfaceMetrics {
            padding: vec2(12.0, 12.0),
            radius: Corner::LargeRadius(1.0),
        },
        dialog: SurfaceMetrics {
            padding: vec2(20.0, 20.0),
            radius: Corner::Points(12.0),
        },
        sheet: SurfaceMetrics {
            padding: vec2(16.0, 12.0),
            radius: Corner::NONE,
        },
        notification: SurfaceMetrics {
            padding: vec2(14.0, 12.0),
            radius: Corner::LargeRadius(1.0),
        },
        settings: SurfaceMetrics {
            padding: vec2(16.0, 16.0),
            radius: Corner::Radius(1.0),
        },
        empty: SurfaceMetrics {
            padding: vec2(24.0, 24.0),
            radius: Corner::LargeRadius(1.0),
        },
        calendar: CalendarMetrics {
            cells: [24.0, 24.0, 28.0, 32.0],
            radii: [Corner::Pill; 4],
        },
        slider: SliderMetrics {
            bar: 4.0,
            thumb: 16.0,
            track: 24.0,
        },
    }
}

/// The type scale: Inter at 13 points for body text, titles a step apart,
/// and the section caption in tracked capitals (Solco's and TonePush's
/// 11-point semibold, +0.8 points).
fn text_styles() -> TextStyles {
    let style =
        |size: f32, weight: Weight, line: f32| TextStyle::new(size, weight).with_line_height(line);
    TextStyles {
        large_title: style(24.0, Weight::SemiBold, 30.0),
        title: style(20.0, Weight::SemiBold, 26.0),
        title2: style(17.0, Weight::SemiBold, 22.0),
        title3: style(15.0, Weight::SemiBold, 20.0),
        headline: style(13.0, Weight::SemiBold, 18.0),
        body: style(13.0, Weight::Regular, 18.0),
        callout: style(12.0, Weight::Regular, 16.0),
        subheadline: style(12.0, Weight::Regular, 16.0),
        caption: style(11.0, Weight::Regular, 14.0),
        section: style(11.0, Weight::SemiBold, 14.0).caps(0.8),
    }
}

impl Look {
    /// The Fastframe look: fastframe-ui's own, from the desktop look the
    /// four apps share: ink as the primary ([`Palette::neutral`]) with the
    /// logo's orange kept for the focus ring, the caret and text
    /// selection ([`Palette::with_focus_from`]). See
    /// [`fastframe_styles`](crate::fastframe_styles).
    #[must_use]
    pub fn fastframe() -> Self {
        let (light, dark) = themes().clone();
        Self::new("Fastframe", light, dark)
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
            .style::<GroupBoxStyleKey>(Arc::new(GroupBox::Card))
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
            .with_palette(Palette::neutral().with_focus_from(&Palette::orange()))
    }
}

// Drawing every style shares -------------------------------------------------

/// The look's elevation, which every Fastframe theme has.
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

/// The keyboard focus ring: two points of the accent one point clear of
/// the control, so it reads against an accent fill and on both themes.
pub(crate) fn focus_ring(painter: &Painter, rect: Rect, radius: f32, theme: &Theme) {
    painter.rect_stroke(
        rect.expand(1.0),
        CornerRadius::from(radius + 1.0),
        Stroke::new(2.0, with_opacity(theme.ring, 0.9)),
        StrokeKind::Outside,
    );
}

/// A surface raised off what is under it: its shadow, its fill and, in
/// dark themes, a lit top edge (ZapFast's raised recipe); in light ones a
/// hairline edge instead, since a white surface on paper needs one.
pub(crate) fn raised(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    fill: Color32,
    theme: &Theme,
) {
    let shadow = elevation(theme).raised;
    painter.add(shadow.as_shape(rect, radius));
    if theme.dark {
        // The lit edge: a copy of the fill one point up, lightened, under
        // the fill, so only its top shows.
        let lit = blend(fill, Color32::WHITE, 0.09);
        painter.rect_filled(rect.translate(egui::vec2(0.0, -1.0)), radius, lit);
        painter.rect_filled(rect, radius, fill);
    } else {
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
pub(crate) fn edge(theme: &Theme) -> Color32 {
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
pub(crate) fn selection_wash(theme: &Theme, accent: Color32) -> Color32 {
    with_opacity(accent, if theme.dark { 0.2 } else { 0.12 })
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
    fn orange_is_the_logos_palette_and_neutral_the_default() {
        let (light, dark) = themes();
        // The theme file holds the logo's orange, as `Palette::orange`
        // does; only the dark pressed fill is lighter, so its text reads.
        assert_eq!(light.clone().with_palette(&Palette::orange()), *light);
        let mut pressed = dark.clone();
        pressed.primary.active = Palette::orange().dark.primary.active;
        pressed.button.primary.active = pressed.primary.active;
        assert_eq!(dark.clone().with_palette(&Palette::orange()), pressed);
        let look = Look::fastframe();
        assert_eq!(
            look.palette,
            Palette::neutral().with_focus_from(&Palette::orange())
        );
        assert_eq!(look.light.ring, light.ring);
        assert_eq!(look.light.primary, Palette::neutral().light.primary);
        assert_eq!(look.light.background, light.background);
    }

    #[test]
    fn the_look_is_dense_and_has_both_appearances() {
        let look = Look::fastframe();
        assert!(!look.light.dark);
        assert!(look.dark.dark);
        assert_eq!(look.light.controls.height(Size::Medium), 28.0);
        assert_eq!(look.dark.text_styles.body.size, 13.0);
        assert!(look.light.text_styles.section.uppercase);
        assert!(look.dark.elevation.is_some());
        // Rows, tables and calendars on the same grid as the controls.
        assert_eq!(look.light.metrics.list_row.height, 28.0);
        assert_eq!(look.light.metrics.table.at(Size::Medium).0, 28.0);
        assert_eq!(
            look.dark.metrics.calendar.cells[Size::Medium as usize],
            28.0
        );
    }

    #[test]
    fn it_replaces_the_built_in_styles_a_component_names() {
        let ctx = egui::Context::default();
        set_look(&ctx, Look::fastframe());
        let style = crate::environment::style::<ToggleStyleKey>(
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
        let style = crate::environment::style::<ToggleStyleKey>(
            &ctx,
            Some(&toggle_styles::Checkbox),
            &toggle_styles::Switch,
        );
        assert!(matches!(style, Styled::Borrowed(_)));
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
