//! fastframe's pickers: a raised pop-up button, round radios, and a
//! segmented control whose chosen segment lifts off a sunken track.

use egui::emath::GuiRounding as _;
use egui::{Color32, CornerRadius, FontId, Rect, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::{edge, focus_ring, font, raised};
use crate::color::with_opacity;
use crate::picker::{list, menu};
use crate::typography::Weight;
use crate::{
    PickerConfiguration, PickerGroupConfiguration, PickerLayout, PickerStyle, Size, Tokens, paint,
    picker_styles, tokens,
};

/// fastframe's pickers, for what the
/// [`picker_styles`](crate::picker_styles) style of the same name asks
/// for. Tiles, cards and picture cards came from the apps already and keep
/// their built-in drawing, in the look's colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Picker {
    /// A raised pop-up button with soft corners showing the choice, a
    /// pair of chevrons at its end.
    #[default]
    Menu,
    /// A 16-point circle that fills with the accent around a white dot.
    Radio,
    /// A sunken track whose chosen segment is a raised surface lifted off
    /// it (TonePush's segmented control), its label in the ink and the
    /// rest in the secondary text colour.
    Segmented,
}

impl PickerStyle for Picker {
    fn layout(&self, horizontal: bool) -> PickerLayout {
        match self {
            Self::Menu => PickerLayout::Menu,
            Self::Radio => picker_styles::Radio.layout(horizontal),
            Self::Segmented => PickerLayout::Row {
                spacing: 0.0,
                wrap: false,
            },
        }
    }

    fn size(&self, ui: &Ui, option: &PickerConfiguration<'_>) -> Vec2 {
        match self {
            Self::Menu => Vec2::ZERO,
            Self::Radio => picker_styles::radio_row(ui, option).size,
            Self::Segmented => segment_size(ui, option),
        }
    }

    fn paint(&self, ui: &Ui, option: &PickerConfiguration<'_>) {
        match self {
            Self::Menu => paint_trigger(ui, option),
            Self::Radio => paint_radio(ui, option),
            Self::Segmented => paint_segment(ui, option),
        }
    }

    fn paint_group(&self, ui: &Ui, group: &PickerGroupConfiguration<'_>) {
        if *self == Self::Segmented {
            let theme = tokens(ui.ctx());
            ui.painter().rect_stroke(
                group.rect,
                CornerRadius::from(TRACK_RADIUS),
                Stroke::new(
                    1.0,
                    with_opacity(track_edge(&theme), if group.enabled { 1.0 } else { 0.5 }),
                ),
                StrokeKind::Inside,
            );
        }
    }
}

// The pop-up button ----------------------------------------------------------

fn paint_trigger(ui: &Ui, trigger: &PickerConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let rect = trigger.rect;
    let state = trigger.state;
    let size = trigger.size;
    let painter = ui.painter_at(rect.expand(4.0));
    let radius = CornerRadius::from(theme.shape.radius);
    let surface = if theme.dark {
        theme.secondary.background
    } else {
        theme.popover
    };
    let fill = if state.enabled && state.pressed {
        theme.secondary.active
    } else if state.enabled && state.hovered && !trigger.open {
        if theme.dark {
            theme.secondary.hover
        } else {
            theme.secondary.background
        }
    } else {
        surface
    };
    if state.enabled && !state.pressed {
        raised(&painter, rect, radius, fill, &theme);
    } else {
        painter.rect(
            rect,
            radius,
            with_opacity(fill, if state.enabled { 1.0 } else { 0.6 }),
            Stroke::new(1.0, edge(&theme)),
            StrokeKind::Inside,
        );
    }
    let padding = match size {
        Size::XSmall => 6.0,
        Size::Small => 8.0,
        Size::Medium | Size::Large => 10.0,
    };
    let caret = menu::caret_size(size);
    let fade = if state.enabled { 1.0 } else { 0.45 };
    let ink = if trigger.placeholder {
        with_opacity(theme.muted_foreground, fade)
    } else {
        with_opacity(theme.foreground, fade)
    };
    let right = rect.right() - padding - caret - 6.0;
    let galley = list::label_galley(
        ui,
        trigger.label,
        theme.shape.controls.text_sizes[size],
        ink,
        &[],
        ink,
        (right - rect.left() - padding).max(0.0),
    );
    let at = pos2(
        rect.left() + padding,
        paint::text_top(ui.ctx(), rect.center().y, &galley),
    );
    painter.galley(
        egui::emath::GuiRounding::round_to_pixels(at, painter.pixels_per_point()),
        galley,
        ink,
    );
    if !trigger.clear {
        let centre = pos2(rect.right() - padding - caret / 2.0, rect.center().y);
        let icon = Rect::from_center_size(centre, Vec2::splat(caret));
        let mark = with_opacity(theme.muted_foreground, fade);
        match trigger.icon {
            Some(image) => {
                image
                    .clone()
                    .tint(mark)
                    .paint_at(ui, icon.shrink(caret / 8.0));
            }
            None => chevrons(&painter, icon, mark),
        }
    }
    if state.keyboard_focused {
        focus_ring(&painter, rect, theme.shape.radius, &theme);
    }
}

/// Two small chevrons, one up and one down: a pop-up that opens over the
/// button rather than a disclosure that drops below.
fn chevrons(painter: &egui::Painter, rect: Rect, color: Color32) {
    let w = rect.width() * 0.28;
    let h = rect.height() * 0.16;
    let c = rect.center();
    let stroke = Stroke::new(1.5, color);
    let gap = rect.height() * 0.1;
    painter.line(
        vec![
            pos2(c.x - w, c.y - gap),
            pos2(c.x, c.y - gap - h),
            pos2(c.x + w, c.y - gap),
        ],
        stroke,
    );
    painter.line(
        vec![
            pos2(c.x - w, c.y + gap),
            pos2(c.x, c.y + gap + h),
            pos2(c.x + w, c.y + gap),
        ],
        stroke,
    );
}

// Radios ---------------------------------------------------------------------

fn paint_radio(ui: &Ui, option: &PickerConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let rect = option.rect;
    let row = picker_styles::radio_row(ui, option);
    let painter = ui.painter_at(rect.expand(4.0));
    let indicator = row
        .indicator
        .translate(rect.min.to_vec2())
        .round_to_pixels(ui.pixels_per_point());
    let accent = option.tint.map_or(theme.primary, |tint| tint.fill(&theme));
    let state = option.state;
    let fade = if state.enabled { 1.0 } else { 0.45 };
    let centre = indicator.center();
    let radius = indicator.width() / 2.0;
    let t = option.selection.clamp(0.0, 1.0);
    let well = if theme.dark {
        with_opacity(Color32::BLACK, 0.2)
    } else {
        theme.popover
    };
    let border = if state.hovered && state.enabled {
        super::blend(theme.input, theme.foreground, 0.25)
    } else {
        super::blend(theme.input, theme.foreground, 0.1)
    };
    painter.circle(
        centre,
        radius - 0.75,
        with_opacity(well, fade),
        Stroke::new(1.5, with_opacity(border, fade * (1.0 - t))),
    );
    if t > 0.0 {
        painter.circle_filled(centre, radius, with_opacity(accent.background, fade * t));
        painter.circle_filled(
            centre,
            radius * 0.36 * (0.6 + 0.4 * t),
            with_opacity(accent.foreground, fade * t),
        );
    }
    let ink = with_opacity(theme.foreground, fade);
    if let Some((at, galley)) = row.label {
        crate::rich_text::paint(&painter, rect.min + at, galley, ink, option.label);
    }
    if let (Some((at, galley)), Some(text)) = (row.description, option.description) {
        let color = with_opacity(theme.muted_foreground, fade);
        crate::rich_text::paint(&painter, rect.min + at, galley, color, text);
    }
    if state.keyboard_focused {
        focus_ring(&painter, indicator, radius, &theme);
    }
}

// The segmented control ------------------------------------------------------

/// The track's corner radius; the lifted segment's is the inset less, so
/// the gap round it stays even.
const TRACK_RADIUS: f32 = 8.0;

/// The gap between the track's edge and the lifted segment, as shadcn's
/// tabs leave (`p-[3px]`): the chosen segment sits inside the track with
/// the track showing all round it.
const LIFT_INSET: f32 = 3.0;

fn segment_padding(size: Size) -> f32 {
    match size {
        Size::XSmall => 8.0,
        Size::Small => 10.0,
        Size::Medium => 12.0,
        Size::Large => 14.0,
    }
}

fn segment_font(ui: &Ui, theme: &Tokens, size: Size) -> FontId {
    font(
        ui.ctx(),
        theme.shape.controls.text_sizes[size],
        Weight::Medium,
    )
}

/// The sunken track: darker than the page in dark themes, a step under
/// paper in light ones.
fn track(theme: &Tokens) -> Color32 {
    theme.tab.bar_segmented
}

fn track_edge(theme: &Tokens) -> Color32 {
    with_opacity(theme.foreground, if theme.dark { 0.08 } else { 0.07 })
}

fn segment_size(ui: &Ui, option: &PickerConfiguration<'_>) -> Vec2 {
    let theme = tokens(ui.ctx());
    let (icon_side, icon_gap) = (
        theme.shape.controls.icon_sizes[option.size],
        theme.shape.controls.gaps[option.size],
    );
    let height = super::height(option.size);
    let has_label = !option.label.is_empty();
    let text = if has_label {
        option
            .label_galley(ui, segment_font(ui, &theme, option.size))
            .size()
            .x
    } else {
        0.0
    };
    let icon = if option.icon.is_some() {
        icon_side
    } else {
        0.0
    };
    let gap = if has_label && option.icon.is_some() {
        icon_gap
    } else {
        0.0
    };
    vec2(
        (text + icon + gap + 2.0 * segment_padding(option.size))
            .ceil()
            .max(height),
        height,
    )
}

fn paint_segment(ui: &Ui, option: &PickerConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let (icon_side, icon_gap) = (
        theme.shape.controls.icon_sizes[option.size],
        theme.shape.controls.gaps[option.size],
    );
    let rect = option.rect;
    let state = option.state;
    let painter = ui.painter_at(rect.expand(4.0));
    // Each segment paints its slice of the track, so the slices join into
    // one bar under the lifted segment.
    ui.painter().rect_filled(
        rect,
        picker_styles::segment_corners(option.index, option.count, TRACK_RADIUS),
        track(&theme),
    );
    let t = option.selection.clamp(0.0, 1.0);
    let fade = if state.enabled { 1.0 } else { 0.45 };
    let lift = rect.shrink(LIFT_INSET);
    let lift_radius = CornerRadius::from(TRACK_RADIUS - LIFT_INSET);
    if t > 0.0 && theme.shape.segment_fill == crate::SegmentFill::Accent {
        painter.rect_filled(
            lift,
            lift_radius,
            with_opacity(crate::SegmentFill::accent_wash(&theme), t * fade),
        );
    } else if t > 0.0 {
        let surface = if theme.dark {
            theme.tab.active
        } else {
            theme.popover
        };
        raised(
            &painter,
            lift,
            lift_radius,
            with_opacity(surface, t * fade),
            &theme,
        );
    }
    // Under the pointer an unchosen segment only brightens its label, so
    // nothing but the chosen segment ever stands on the track.
    let ink = super::blend(
        theme.muted_foreground,
        theme.foreground,
        t.max(if state.hovered && state.enabled {
            0.6
        } else {
            0.0
        }),
    );
    let ink = with_opacity(ink, fade);
    let label = (!option.label.is_empty())
        .then(|| option.label_galley(ui, segment_font(ui, &theme, option.size)));
    let content = label.as_ref().map_or(0.0, |galley| galley.size().x)
        + option.icon.map_or(0.0, |_| {
            icon_side + if label.is_some() { icon_gap } else { 0.0 }
        });
    let mut x = rect.center().x - content / 2.0;
    if let Some(icon) = option.icon {
        let icon_rect = Rect::from_min_size(
            pos2(x, rect.center().y - icon_side / 2.0),
            Vec2::splat(icon_side),
        )
        .round_to_pixels(ui.pixels_per_point());
        icon.clone().tint(ink).paint_at(ui, icon_rect);
        x += icon_side + icon_gap;
    }
    if let Some(galley) = label {
        let at = pos2(x, paint::text_top(ui.ctx(), rect.center().y, &galley));
        crate::rich_text::paint(
            &painter,
            egui::emath::GuiRounding::round_to_pixels(at, painter.pixels_per_point()),
            galley,
            ink,
            option.label,
        );
    }
    if state.keyboard_focused {
        focus_ring(&painter, lift, TRACK_RADIUS - LIFT_INSET, &theme);
    }
}
