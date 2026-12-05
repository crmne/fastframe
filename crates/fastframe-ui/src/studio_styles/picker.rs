//! Studio's pickers: a pop-up key with a solid caret, small sunken
//! radios, and a segmented strip whose chosen segment is lit.

use egui::emath::GuiRounding as _;
use egui::{CornerRadius, FontId, Rect, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use super::{edge, face, focus_ring, font, wash, wash_ink, well};
use crate::color::with_opacity;
use crate::picker::{list, menu};
use crate::typography::Weight;
use crate::{
    PickerConfiguration, PickerGroupConfiguration, PickerLayout, PickerStyle, Size, Tokens, paint,
    picker_styles, tokens,
};

/// Studio's pickers, for what the [`picker_styles`](crate::picker_styles)
/// style of the same name asks for. Tiles, cards and picture cards keep
/// their built-in drawing, in the look's colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Picker {
    /// A flat key showing the choice, a solid caret at its end and a seam
    /// between the two, as a tool's parameter pop-ups are drawn.
    #[default]
    Menu,
    /// A 12-point sunken circle with a signal-coloured dot when chosen.
    Radio,
    /// A sunken strip whose chosen segment is lit inside it with the
    /// signal wash, its label in the signal colour.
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
                CornerRadius::from(theme.shape.radius),
                Stroke::new(
                    1.0,
                    with_opacity(edge(&theme), if group.enabled { 1.0 } else { 0.5 }),
                ),
                StrokeKind::Inside,
            );
        }
    }
}

// The pop-up key -------------------------------------------------------------

fn paint_trigger(ui: &Ui, trigger: &PickerConfiguration<'_>) {
    let theme = tokens(ui.ctx());
    let rect = trigger.rect;
    let state = trigger.state;
    let size = trigger.size;
    let painter = ui.painter_at(rect.expand(4.0));
    let radius = CornerRadius::from(theme.shape.radius);
    let fade = if state.enabled { 1.0 } else { 0.4 };
    let fill = if state.enabled && (state.pressed || trigger.open) {
        theme.secondary.active
    } else if state.enabled && state.hovered {
        theme.secondary.hover
    } else {
        theme.secondary.background
    };
    face(&painter, rect, radius, with_opacity(fill, fade), &theme);
    let padding = match size {
        Size::XSmall => 6.0,
        Size::Small => 8.0,
        Size::Medium => 10.0,
        Size::Large => 12.0,
    };
    // The caret's well: as wide as the key is tall, less a little.
    let caret_width = (rect.height() * 0.8).round();
    let ink = if trigger.placeholder {
        with_opacity(theme.muted_foreground, fade)
    } else {
        with_opacity(theme.foreground, fade)
    };
    let right = rect.right() - caret_width - 4.0;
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
        let well = Rect::from_min_max(pos2(rect.right() - caret_width, rect.top()), rect.max);
        painter.vline(
            well.left() + 0.5,
            (rect.top() + 4.0)..=(rect.bottom() - 4.0),
            Stroke::new(1.0, with_opacity(edge(&theme), fade)),
        );
        let mark = with_opacity(theme.muted_foreground, fade);
        match trigger.icon {
            Some(image) => {
                let side = menu::caret_size(size) * 0.75;
                let icon = Rect::from_center_size(well.center(), Vec2::splat(side));
                image.clone().tint(mark).paint_at(ui, icon);
            }
            None => super::caret(
                &painter,
                Rect::from_center_size(well.center(), Vec2::splat(10.0)),
                mark,
            ),
        }
    }
    if state.keyboard_focused {
        focus_ring(&painter, rect, theme.shape.radius, &theme);
    }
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
    let fade = if state.enabled { 1.0 } else { 0.4 };
    let centre = indicator.center();
    let side: f32 = match option.size {
        Size::XSmall => 12.0,
        Size::Small => 14.0,
        Size::Medium => 16.0,
        Size::Large => 18.0,
    };
    let radius = side.min(indicator.width()) / 2.0;
    let t = option.selection.clamp(0.0, 1.0);
    let hovered = state.hovered && state.enabled;
    let rim = super::well_rim(&theme, hovered);
    let rim = super::blend(rim, accent.background, t);
    painter.circle(
        centre,
        radius - 0.5,
        with_opacity(well(&theme), fade),
        Stroke::new(1.0, with_opacity(rim, fade)),
    );
    if t > 0.0 {
        painter.circle_filled(
            centre,
            radius * 0.5 * (0.6 + 0.4 * t),
            with_opacity(accent.background, fade * t),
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
        focus_ring(
            &painter,
            Rect::from_center_size(centre, Vec2::splat(2.0 * radius)),
            radius,
            &theme,
        );
    }
}

// The segmented strip --------------------------------------------------------

/// The gap between the well's edge and the lit segment, so the well reads
/// all round the segment at Studio's tight radius.
const LIFT_INSET: f32 = 2.0;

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
    let corners = picker_styles::segment_corners(option.index, option.count, theme.shape.radius);
    // Each segment paints its slice of the well, so the slices join into
    // one strip.
    ui.painter().rect_filled(rect, corners, well(&theme));
    let t = option.selection.clamp(0.0, 1.0);
    let fade = if state.enabled { 1.0 } else { 0.4 };
    let accent = option.tint.map_or(theme.primary.background, |tint| {
        tint.fill(&theme).background
    });
    // The chosen segment is lit inside the well, the well showing all
    // round it, as the segmented tab bar's is; under the pointer the
    // others only brighten their labels.
    let lift = rect.shrink(LIFT_INSET);
    let lift_radius = (theme.shape.radius - LIFT_INSET).max(1.0);
    if t > 0.0 {
        painter.rect(
            lift,
            lift_radius,
            with_opacity(wash(&theme, accent), t * fade),
            Stroke::new(1.0, with_opacity(accent, 0.5 * t * fade)),
            StrokeKind::Inside,
        );
    }
    let rest = if state.hovered && state.enabled {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    let ink = with_opacity(super::blend(rest, wash_ink(&theme, accent), t), fade);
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
        focus_ring(&painter, lift, lift_radius, &theme);
    }
}
