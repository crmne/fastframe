//! The Signal look: fastframe-ui's bold candidate, an instrument panel for
//! everyday apps.
//!
//! Everything you press is a key: a face standing on a visible lip that
//! sinks when pressed, the way TonePush's footswitches and Solco's
//! hardware do. Everything you type or slide in is a well, shaded along
//! its top. And one hot signal colour lights only what is on, chosen or
//! live, as a lit bar or an LED that glows in the dark (TonePush's LEDs,
//! Spotifast's accent bar), on warm bone in light and near-black in dark,
//! under captions set in tracked capitals like silkscreen labels.
//!
//! Set it once with `fastframe_ui::set_look(ctx, Look::signal())`. It is
//! drawn in the [`Theme::signal`] theme, its warm greys with ink as the
//! signal colour, so keys and LEDs light in ink; [`Theme::signal_orange`]
//! gives it its hot orange back. The
//! design note in `docs/research/2026-11-25-fastframe-look.md` lists the
//! tokens and what each style does. Each style is an enum whose variants
//! stand for the built-in styles it replaces, as in
//! [`fastframe_styles`](crate::fastframe_styles).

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

use egui::{
    Color32, CornerRadius, Painter, Pos2, Rect, Shadow, Shape, Stroke, StrokeKind, Vec2, vec2,
};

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

pub(crate) use crate::fastframe_styles::{blend, font, hairline, snap};

use crate::color::with_opacity;
use crate::environment::{
    AlertStyleKey, BadgeStyleKey, ButtonStyleKey, DatePickerStyleKey, DisclosureStyleKey,
    DragStyleKey, EditableTextStyleKey, GroupBoxStyleKey, InputStyleKey, MenuStyleKey,
    PickerStyleKey, ProgressStyleKey, TabBarStyleKey, TagStyleKey, ToggleStyleKey,
};
use crate::metrics::{
    CalendarMetrics, Corner, MenuMetrics, Metrics, RowMetrics, SettingsMetrics, SliderMetrics,
    SurfaceMetrics, TableMetrics, bar,
};
use crate::motion::{Curve, Motion};
use crate::typography::{TextStyle, TextStyles, Weight};
use crate::{
    ControlSizes, Elevation, Look, Size, Theme, Tokens, alert_styles, badge_styles, button_styles,
    date_picker_styles, disclosure_styles, drag_styles, editable_text_styles, group_box_styles,
    input_styles, menu_styles, picker_styles, progress_styles, tab_bar_styles, tag_styles,
    toggle_styles,
};

/// The control heights, `[XSmall, Small, Medium, Large]`: desktop
/// density, 28 points at the default size, the lip included.
pub(crate) const HEIGHTS: [f32; 4] = [20.0, 24.0, 28.0, 32.0];

/// The Signal shape for a dark (`true`) or light appearance: its
/// corners, sizes, type, motion and depth.
fn shape(dark: bool) -> crate::Shape {
    let mut shape = crate::Shape {
        radius: 5.0,
        radius_lg: 8.0,
        shadow: true,
        font_size: 13.0,
        ..crate::Shape::default()
    };
    shape.controls = ControlSizes {
        heights: HEIGHTS,
        paddings: [7.0, 9.0, 12.0, 14.0],
        text_sizes: [11.0, 12.0, 13.0, 14.0],
        icon_sizes: [12.0, 14.0, 15.0, 16.0],
        gaps: [4.0, 6.0, 6.0, 6.0],
    };
    shape.text_styles = text_styles();
    shape.metrics = metrics();
    // shadcn's steps: the 4-point grid the keys sit on.
    shape.spacing = crate::Spacing::default();
    // Mechanical: quick and decisive, no settle.
    shape.motion = Motion {
        quick: 0.08,
        standard: 0.15,
        slow: 0.26,
        curve: Curve::EaseOut,
    };
    let ink = |alpha: u8| Color32::from_black_alpha(alpha);
    let (raised, popover, dialog) = if dark {
        (ink(150), ink(150), ink(180))
    } else {
        (ink(40), ink(40), ink(56))
    };
    // Tight shadows: depth comes from the keys' lips, so what floats only
    // needs to clear the page.
    shape.elevation = Some(Elevation {
        raised: Shadow {
            offset: [0, 1],
            blur: 2,
            spread: 0,
            color: raised,
        },
        popover: Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: popover,
        },
        dialog: Shadow {
            offset: [0, 14],
            blur: 36,
            spread: 0,
            color: dialog,
        },
    });
    shape
}

/// Signal's rows and surfaces: fastframe's density with Signal's corners,
/// 5 points on rows and keys, 8 on panels, never round.
fn metrics() -> Metrics {
    let row = |padding: Vec2, inset: f32| RowMetrics {
        height: HEIGHTS[2],
        padding,
        radius: Corner::Radius(1.0),
        inset,
    };
    let surface = |x: f32, y: f32, radius: Corner| SurfaceMetrics {
        padding: vec2(x, y),
        radius,
    };
    Metrics {
        // macOS's three lines: selection fills 10 in, text and icons
        // 16 (the row's padding on the fill), pages 20; bar ends 12.
        content_inset: 16.0,
        bar_inset: 12.0,
        page_inset: 20.0,
        // Toolbar items 8 apart, as macOS spaces them.
        toolbars: [
            bar(28.0, 4.0, 8.0),
            bar(32.0, 4.0, 8.0),
            bar(44.0, 8.0, 8.0),
            bar(48.0, 8.0, 8.0),
        ],
        // A compact window toolbar.
        title_bar: bar(38.0, 0.0, 8.0),
        status_bar: bar(24.0, 4.0, 8.0),
        // macOS's menu: 22-point rows back to back, 5 of padding, labels
        // 15 from its edge, 9-point separators.
        menu: MenuMetrics {
            row_height: 22.0,
            small_row_height: 20.0,
            label_height: 22.0,
            row_gap: 0.0,
            padding: 5.0,
            inset: 10.0,
            icon: 12.0,
            icon_gap: 6.0,
            separator: 9.0,
        },
        popover_offset: 4.0,
        form_row_gaps: [6.0, 6.0, 8.0, 12.0],
        field_paddings: [6.0, 8.0, 10.0, 12.0],
        description_cell_paddings: [
            vec2(6.0, 2.0),
            vec2(6.0, 3.0),
            vec2(10.0, 5.0),
            vec2(12.0, 6.0),
        ],
        list_row: row(vec2(6.0, 4.0), 10.0),
        tree_row: row(vec2(6.0, 4.0), 10.0),
        tree_indent: 16.0,
        // Source-list rows back to back; a group's 32-point label row
        // is the space between groups.
        sidebar_row: row(vec2(6.0, 0.0), 10.0),
        sidebar_row_gap: 0.0,
        sidebar_group_gap: 0.0,
        command_row: row(vec2(10.0, 0.0), 4.0),
        table: TableMetrics {
            // macOS's table rows, under a 28-point header.
            row_heights: [20.0, 20.0, 24.0, 28.0],
            header_heights: [28.0; 4],
            cell_paddings: [
                vec2(6.0, 1.0),
                vec2(6.0, 1.0),
                vec2(8.0, 3.0),
                vec2(10.0, 5.0),
            ],
            radius: Corner::LargeRadius(1.0),
        },
        tooltip: surface(8.0, 4.0, Corner::Radius(1.0)),
        popover: surface(12.0, 12.0, Corner::LargeRadius(1.0)),
        dialog: surface(20.0, 20.0, Corner::LargeRadius(1.0)),
        sheet: surface(20.0, 16.0, Corner::NONE),
        notification: surface(14.0, 12.0, Corner::LargeRadius(1.0)),
        // System Settings' forms: rows 36 (50 with a subtitle) split by
        // hairlines, 10 across, groups 10 apart, pages 20 in.
        settings: SettingsMetrics {
            page: vec2(20.0, 20.0),
            group_gap: 10.0,
            group: SurfaceMetrics {
                padding: vec2(10.0, 0.0),
                radius: Corner::LargeRadius(1.0),
            },
            row_height: 36.0,
            row_padding: 6.0,
            row_gap: 0.0,
        },
        empty: surface(24.0, 24.0, Corner::LargeRadius(1.0)),
        calendar: CalendarMetrics {
            cells: [24.0, 24.0, 28.0, 32.0],
            radii: [Corner::Radius(1.0); 4],
        },
        slider: SliderMetrics {
            bar: 4.0,
            thumb: 16.0,
            track: 24.0,
        },
    }
}

/// The type scale: Inter at 13 points; titles bold and set tight, a
/// confident voice (ZapFast's and Spotifast's bold titles); captions in
/// widely tracked capitals, like the silkscreen labels on a panel.
fn text_styles() -> TextStyles {
    let style =
        |size: f32, weight: Weight, line: f32| TextStyle::new(size, weight).with_line_height(line);
    let tight = |size: f32, line: f32, tracking: f32| TextStyle {
        tracking,
        ..style(size, Weight::Bold, line)
    };
    TextStyles {
        large_title: tight(26.0, 32.0, -0.6),
        title: tight(21.0, 26.0, -0.45),
        title2: tight(17.0, 22.0, -0.3),
        title3: tight(15.0, 20.0, -0.2),
        headline: style(13.0, Weight::SemiBold, 17.0),
        body: style(13.0, Weight::Regular, 17.0),
        callout: style(12.0, Weight::Regular, 16.0),
        subheadline: style(11.0, Weight::Regular, 14.0),
        caption: style(11.0, Weight::Regular, 14.0),
        section: style(10.5, Weight::Bold, 14.0).caps(1.3),
    }
}

impl Look {
    /// The Signal look: keys, wells and one lit signal colour. See
    /// [`signal_styles`](crate::signal_styles).
    #[must_use]
    pub fn signal() -> Self {
        Self::new("Signal", shape(false), shape(true))
            .with_theme(Theme::signal())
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
            .style::<GroupBoxStyleKey>(Arc::new(GroupBox::Plate))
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
    }
}

// Drawing every style shares -------------------------------------------------

/// The look's elevation, which every Signal theme has.
pub(crate) fn elevation(theme: &Tokens) -> Elevation {
    crate::fastframe_styles::elevation(theme)
}

/// How tall a key's lip is at `size`: the depth a press travels.
pub(crate) fn lip(size: Size) -> f32 {
    match size {
        Size::XSmall => 1.5,
        Size::Small | Size::Medium => 2.0,
        Size::Large => 2.5,
    }
}

/// The control height for `size`.
pub(crate) fn height(size: Size) -> f32 {
    HEIGHTS[size as usize]
}

/// How a key is coloured: its face and the lip under it.
#[derive(Clone, Copy)]
pub(crate) struct KeyColors {
    pub(crate) face: Color32,
    pub(crate) lip: Color32,
    /// A hairline round the whole key, for a light face on a light page.
    pub(crate) edge: Option<Color32>,
}

/// A neutral key's colours: a white face on a grey lip in light, a
/// graphite face on a black lip in dark.
pub(crate) fn neutral_key(theme: &Tokens, hovered: bool) -> KeyColors {
    if theme.dark {
        let face = if hovered {
            theme.secondary.hover
        } else {
            theme.secondary.background
        };
        // A lip a step under the face, not black, so it still shows
        // against a near-black page.
        KeyColors {
            face,
            lip: blend(face, Color32::BLACK, 0.5),
            edge: None,
        }
    } else {
        KeyColors {
            face: if hovered {
                Color32::from_rgb(251, 250, 248)
            } else {
                theme.popover
            },
            lip: Color32::from_rgb(196, 193, 186),
            edge: Some(with_opacity(theme.foreground, 0.16)),
        }
    }
}

/// A key filled with `fill`, on a lip of the same colour darkened.
pub(crate) fn tinted_key(theme: &Tokens, fill: Color32) -> KeyColors {
    KeyColors {
        face: fill,
        lip: blend(fill, Color32::BLACK, if theme.dark { 0.5 } else { 0.28 }),
        edge: None,
    }
}

/// Paints a key in `rect`: the face standing `lip` points above the
/// bottom on its lip, sunk `pressed` of the way down (0 up, 1 down).
/// Returns the face's rect, so the caller can centre content on it.
pub(crate) fn key(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    colors: KeyColors,
    lip: f32,
    pressed: f32,
    theme: &Tokens,
) -> Rect {
    let drop = lip * pressed.clamp(0.0, 1.0);
    let face = Rect::from_min_max(rect.min + vec2(0.0, drop), rect.max - vec2(0.0, lip - drop));
    // The lip: the whole key's shape in the lip colour, so the face's
    // round corners sit on a round base.
    painter.rect_filled(rect, radius, colors.lip);
    painter.rect_filled(face, radius, colors.face);
    if theme.dark && pressed < 1.0 {
        // Light from above: a faint lit line just inside the face's top,
        // round its corners.
        crate::paint::top_light(
            painter,
            face,
            f32::from(radius.nw),
            Color32::from_white_alpha(22),
        );
    }
    if let Some(edge) = colors.edge {
        painter.rect_stroke(rect, radius, Stroke::new(1.0, edge), StrokeKind::Inside);
    }
    face
}

/// Paints a well in `rect`: a sunken surface with a shade along its top,
/// for fields, tracks and trays. `edge` outlines it.
pub(crate) fn well(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    fill: Color32,
    edge: Color32,
    theme: &Tokens,
) {
    painter.add(Shape::Vec(
        well_shapes(rect, radius, fill, edge, theme).to_vec(),
    ));
}

/// The shapes of a [`well`], for a component that paints behind its
/// content in one shape.
pub(crate) fn well_shapes(
    rect: Rect,
    radius: CornerRadius,
    fill: Color32,
    edge: Color32,
    theme: &Tokens,
) -> [Shape; 3] {
    // The shade: the well in a darker fill, its face one point lower over
    // it, so the shade shows only along the top, curving into the corners.
    let shade = blend(fill, Color32::BLACK, if theme.dark { 0.55 } else { 0.09 });
    let face = Rect::from_min_max(rect.min + vec2(0.0, 1.0), rect.max);
    [
        Shape::rect_filled(rect, radius, shade),
        Shape::rect_filled(face, radius, fill),
        Shape::rect_stroke(rect, radius, Stroke::new(1.0, edge), StrokeKind::Inside),
    ]
}

/// The fill of a well: white on bone in light, darker than the page in
/// dark.
pub(crate) fn well_fill(theme: &Tokens) -> Color32 {
    if theme.dark {
        blend(theme.background, Color32::BLACK, 0.45)
    } else {
        Color32::from_rgb(253, 253, 252)
    }
}

/// The signal's glow round `rect`: a soft halo of `color`, strong in
/// dark themes where a lit thing should glow, faint in light ones.
pub(crate) fn glow(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    color: Color32,
    theme: &Tokens,
) {
    painter.add(glow_shape(rect, radius, color, theme));
}

/// The shape of a [`glow`].
pub(crate) fn glow_shape(
    rect: Rect,
    radius: CornerRadius,
    color: Color32,
    theme: &Tokens,
) -> Shape {
    let strength = if theme.dark { 0.55 } else { 0.3 };
    let shadow = Shadow {
        offset: [0, 0],
        blur: if theme.dark { 10 } else { 6 },
        spread: 0,
        color: with_opacity(color, strength),
    };
    Shape::Rect(shadow.as_shape(rect, radius))
}

/// How much of its glow a lit control in `color` casts: none for a grey,
/// all of it from a modest saturation up. A theme whose primary is near
/// white or grey would otherwise wrap every switch that is on in a grey
/// fog.
pub(crate) fn glow_share(color: Color32) -> f32 {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    let chroma = f32::from(r.max(g).max(b) - r.min(g).min(b)) / 255.0;
    (chroma * 3.0).min(1.0)
}

/// An LED: a lit dot of `color` with its glow, or a dark socket when
/// off.
pub(crate) fn led(
    painter: &Painter,
    centre: Pos2,
    radius: f32,
    color: Option<Color32>,
    theme: &Tokens,
) {
    match color {
        Some(color) => {
            let halo = if theme.dark {
                [0.14, 0.26]
            } else {
                [0.08, 0.16]
            };
            painter.circle_filled(centre, radius + 3.5, with_opacity(color, halo[0]));
            painter.circle_filled(centre, radius + 1.75, with_opacity(color, halo[1]));
            painter.circle_filled(centre, radius, color);
        }
        None => {
            painter.circle_filled(
                centre,
                radius,
                with_opacity(theme.foreground, if theme.dark { 0.16 } else { 0.14 }),
            );
        }
    }
}

/// The lit bar that marks the current thing: a short bar of the signal
/// with rounded ends, glowing in dark themes.
pub(crate) fn lit_bar(painter: &Painter, rect: Rect, color: Color32, theme: &Tokens) {
    let radius = CornerRadius::from(rect.width().min(rect.height()) / 2.0);
    if theme.dark {
        glow(painter, rect, radius, color, theme);
    }
    painter.rect_filled(rect, radius, color);
}

/// The keyboard focus ring: two points of the signal hugging the control
/// one point clear, with its glow, so the focused thing reads as lit.
pub(crate) fn focus_ring(painter: &Painter, rect: Rect, radius: f32, theme: &Tokens) {
    let ring = rect.expand(1.0);
    let corners = CornerRadius::from(radius + 1.0);
    if theme.dark {
        // The glow as a wide faint stroke outside the ring, so it never
        // covers the control.
        painter.rect_stroke(
            ring.expand(2.0),
            CornerRadius::from(radius + 3.0),
            Stroke::new(3.0, with_opacity(theme.ring, 0.25)),
            StrokeKind::Outside,
        );
    }
    painter.rect_stroke(
        ring,
        corners,
        Stroke::new(2.0, theme.ring),
        StrokeKind::Outside,
    );
}

/// The hairline round a light surface: the ink at 14 %.
pub(crate) fn edge(theme: &Tokens) -> Color32 {
    with_opacity(theme.foreground, if theme.dark { 0.1 } else { 0.14 })
}

/// The wash that marks a selection: the signal at 14 % in light, 18 % in
/// dark.
pub(crate) fn selection_wash(theme: &Tokens, accent: Color32) -> Color32 {
    with_opacity(accent, if theme.dark { 0.18 } else { 0.14 })
}

/// Text in the signal colour that reads on the page: the signal itself
/// in dark, the link colour (a deeper orange) in light.
pub(crate) fn signal_ink(theme: &Tokens, accent: Color32) -> Color32 {
    if theme.dark || accent != theme.primary.background {
        accent
    } else {
        theme.link
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment::Styled;
    use crate::set_look;

    #[test]
    fn only_a_coloured_signal_glows() {
        assert!(glow_share(Color32::from_rgb(240, 240, 238)) < 0.05);
        assert!(glow_share(Color32::from_gray(128)) < f32::EPSILON);
        assert_eq!(glow_share(Color32::from_rgb(255, 106, 0)), 1.0);
        assert_eq!(glow_share(Color32::from_rgb(37, 99, 235)), 1.0);
    }

    #[test]
    fn the_look_is_dense_and_has_both_appearances() {
        let look = Look::signal();
        assert!(!look.tokens(false).dark);
        assert!(look.tokens(true).dark);
        assert_eq!(look.light.controls.height(Size::Medium), 28.0);
        assert!(look.light.text_styles.section.uppercase);
        assert!(look.dark.text_styles.title.tracking < 0.0);
        assert!(look.dark.elevation.is_some());
    }

    #[test]
    fn it_replaces_the_built_in_styles_a_component_names() {
        let ctx = egui::Context::default();
        set_look(&ctx, Look::signal());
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
    fn a_pressed_key_sinks_by_its_lip() {
        let ctx = egui::Context::default();
        let painter = Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
        let theme = Look::signal().tokens(false);
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(80.0, 28.0));
        let colors = neutral_key(&theme, false);
        let up = key(&painter, rect, CornerRadius::ZERO, colors, 2.0, 0.0, &theme);
        let down = key(&painter, rect, CornerRadius::ZERO, colors, 2.0, 1.0, &theme);
        assert_eq!(up.top(), 0.0);
        assert_eq!(up.bottom(), 26.0);
        assert_eq!(down.top(), 2.0);
        assert_eq!(down.bottom(), 28.0);
    }
}
