//! The built-in picker styles: gpui-kit's select, radio group and
//! segmented toggle group, and the picture tiles and cards from Carmine's
//! apps.
//!
//! The styles that mark the choice in a colour read the picker's
//! [`Tint`](crate::Tint), the theme's primary colour when it names none.

use std::sync::{Arc, OnceLock};

use egui::emath::GuiRounding as _;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Galley, Rect, Stroke,
    StrokeKind, TextWrapMode, Ui, Vec2, WidgetText, pos2, vec2,
};

use super::{PickerConfiguration, PickerLayout, PickerPicture, PickerStyle, menu};
use crate::checkbox::{Mark, indicator_size, input_background, mark_size, paint_mark};
use crate::color::with_opacity;
use crate::{Size, Tokens, paint, tokens};

/// gpui-kit's select, and the default: a trigger showing the chosen option,
/// which drops down a list of them all with search, groups and keyboard
/// control.
#[derive(Clone, Copy, Debug, Default)]
pub struct Menu;

/// gpui-kit's radio group: a small circle before each label that fills
/// with the accent and shows a check mark, with the option's description
/// under its label. Options stack twelve points apart, or sit in a row
/// with [`Picker::horizontal`](super::Picker::horizontal).
#[derive(Clone, Copy, Debug, Default)]
pub struct Radio;

/// shadcn's tabs list as a segmented control: the options on one muted
/// track, the chosen one a raised surface in the page's colour (with a
/// faint shadow in light themes, the input's outline in dark ones) and
/// its text in the foreground, the others muted. (gpui-kit's outlined
/// toggle group washed only the chosen option, which read as cramped and
/// barely marked.)
#[derive(Clone, Copy, Debug, Default)]
pub struct Segmented;

/// Solco's picture tiles: a row of pictures at
/// [`Picker::picture_size`](super::Picker::picture_size), each as wide as
/// its name needs, the name under it, the chosen one ringed in the accent
/// and a hover ring on the rest.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tiles;

/// Solco's choice cards: a card with a radio, a title and a wrapping
/// description, side by side while two fit at 224 points each, the cards
/// in a row sharing the tallest one's height, stacked when narrower.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cards;

/// Spotifast's picture cards: a grid of cards at least 148 points wide,
/// each a picture over its name, the chosen one ringed with its name
/// inverted in a pill. A picture not ready yet shows a placeholder, and a
/// card with no picture shows its name in the middle.
#[derive(Clone, Copy, Debug, Default)]
pub struct PictureCards;

impl PickerStyle for Menu {
    fn layout(&self, _horizontal: bool) -> PickerLayout {
        PickerLayout::Menu
    }

    fn paint(&self, ui: &Ui, trigger: &PickerConfiguration<'_>) {
        menu::paint_trigger(ui, trigger);
    }
}

/// `a` moved `t` of the way to `b`, channel by channel, as Solco mixes its
/// palette roles.
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
        channel(a.a(), b.a()),
    )
}

/// A font in one of Inter's heavier weights when the app registered it,
/// else the regular face.
fn weighted(ui: &Ui, family: &'static OnceLock<FontFamily>, name: &str, size: f32) -> FontId {
    let family = family.get_or_init(|| FontFamily::Name(name.into()));
    let registered = ui
        .ctx()
        .fonts(|fonts| fonts.definitions().families.contains_key(family));
    if registered {
        FontId::new(size, family.clone())
    } else {
        FontId::proportional(size)
    }
}

fn semibold(ui: &Ui, size: f32) -> FontId {
    static FAMILY: OnceLock<FontFamily> = OnceLock::new();
    weighted(ui, &FAMILY, "inter-semibold", size)
}

fn medium(ui: &Ui, size: f32) -> FontId {
    static FAMILY: OnceLock<FontFamily> = OnceLock::new();
    weighted(ui, &FAMILY, "inter-medium", size)
}

// Radio ------------------------------------------------------------------

/// The gap between a radio's circle and its label.
const RADIO_GAP: f32 = 8.0;

/// A radio option laid out: its size and, relative to its top left, where
/// the circle and text go.
pub(crate) struct RadioRow {
    pub(crate) size: Vec2,
    pub(crate) indicator: Rect,
    pub(crate) label: Option<(Vec2, Arc<Galley>)>,
    pub(crate) description: Option<(Vec2, Arc<Galley>)>,
}

/// Lays a radio option out as a checkbox's row: the circle beside the
/// label's first line, the description under the label, wrapping at the
/// width the picker allows.
pub(crate) fn radio_row(ui: &Ui, option: &PickerConfiguration<'_>) -> RadioRow {
    let side = indicator_size(option.size);
    let width = (option.available_width - side - RADIO_GAP).max(0.0);
    let wrap = if width.is_finite() {
        TextWrapMode::Wrap
    } else {
        TextWrapMode::Extend
    };
    let galley = |text: &WidgetText, size: f32| {
        crate::bidi::reorder(text.clone().into_galley(
            ui,
            Some(wrap),
            width,
            FontId::proportional(size),
        ))
    };
    let label = (!option.label.is_empty()).then(|| {
        galley(
            option.label,
            tokens(ui.ctx()).shape.controls.text_sizes[option.size],
        )
    });
    // gpui-kit's stories set descriptions in `text_xs`.
    let description = option.description.map(|text| galley(text, 12.0));
    let has_text = label.is_some() || description.is_some();
    let label_size = label.as_ref().map_or(Vec2::ZERO, |galley| galley.size());
    let description_gap = if label.is_some() && description.is_some() {
        4.0
    } else {
        0.0
    };
    let description_size = description
        .as_ref()
        .map_or(Vec2::ZERO, |galley| galley.size());
    let text_width = label_size.x.max(description_size.x);
    let first_line = label
        .as_ref()
        .and_then(|galley| galley.rows.first().map(|row| row.height()))
        .unwrap_or(side);
    let line = first_line.max(side);
    // Centre the label's first line and the circle on one line.
    let label_top = (line - first_line) / 2.0;
    let text_height = label_top + label_size.y + description_gap + description_size.y;
    let size = vec2(
        side + if has_text {
            RADIO_GAP + text_width
        } else {
            0.0
        },
        line.max(text_height),
    );
    let text_left = side + RADIO_GAP;
    RadioRow {
        size,
        indicator: Rect::from_min_size(pos2(0.0, (line - side) / 2.0), Vec2::splat(side)),
        label: label.map(|galley| (vec2(text_left, label_top), galley)),
        description: description.map(|galley| {
            (
                vec2(text_left, label_top + label_size.y + description_gap),
                galley,
            )
        }),
    }
}

/// The colours of a radio option.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RadioLook {
    pub(crate) background: Color32,
    pub(crate) border: Color32,
    pub(crate) mark: Color32,
    pub(crate) label: Color32,
}

/// The colours of a radio option, following gpui-kit's `Radio`: filled
/// with the accent when chosen, faded by half when disabled.
pub(crate) fn radio_look(
    theme: &Tokens,
    accent: (Color32, Color32),
    checked: bool,
    disabled: bool,
) -> RadioLook {
    let (fill, mark) = accent;
    let (border, background) = if checked {
        (fill, fill)
    } else {
        (theme.input, input_background(theme))
    };
    if disabled {
        RadioLook {
            background: if checked {
                with_opacity(fill, 0.5)
            } else {
                background
            },
            border: with_opacity(border, 0.5),
            mark: with_opacity(mark, 0.5),
            label: theme.muted_foreground,
        }
    } else {
        RadioLook {
            background,
            border,
            mark,
            label: theme.foreground,
        }
    }
}

impl PickerStyle for Radio {
    fn layout(&self, horizontal: bool) -> PickerLayout {
        if horizontal {
            PickerLayout::Row {
                spacing: 12.0,
                wrap: true,
            }
        } else {
            PickerLayout::Column { spacing: 12.0 }
        }
    }

    fn size(&self, ui: &Ui, option: &PickerConfiguration<'_>) -> Vec2 {
        radio_row(ui, option).size
    }

    fn paint(&self, ui: &Ui, option: &PickerConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let rect = option.rect;
        let row = radio_row(ui, option);
        let side = row.indicator.width();
        let accent = option.tint.map_or(theme.primary, |tint| tint.fill(&theme));
        let look = radio_look(
            &theme,
            (accent.background, accent.foreground),
            option.state.selected,
            !option.state.enabled,
        );
        let painter = ui.painter_at(rect.expand(4.0));
        let indicator = row
            .indicator
            .translate(rect.min.to_vec2())
            .round_to_pixels(ui.pixels_per_point());
        // Round unless the theme squares every corner, as gpui-kit's
        // `rounded_full_style`.
        let radius = if theme.shape.radius > 0.0 {
            side / 2.0
        } else {
            0.0
        };
        painter.rect(
            indicator,
            CornerRadius::from(radius),
            look.background,
            Stroke::new(1.0, look.border),
            StrokeKind::Inside,
        );
        if option.selection > 0.0 {
            let mark =
                Rect::from_center_size(indicator.center(), Vec2::splat(mark_size(option.size)));
            paint_mark(
                &painter,
                mark,
                Mark::Check,
                with_opacity(look.mark, option.selection),
            );
        }
        if let Some((at, galley)) = row.label {
            crate::rich_text::paint(&painter, rect.min + at, galley, look.label, option.label);
        }
        if let (Some((at, galley)), Some(text)) = (row.description, option.description) {
            let color = theme.muted_foreground;
            crate::rich_text::paint(&painter, rect.min + at, galley, color, text);
        }
        if option.state.keyboard_focused {
            paint::focus_ring(&painter, rect, theme.shape.radius * 0.5, &theme);
        }
    }
}

// Segmented --------------------------------------------------------------

/// A segment's measurements: as tall as a control of its size (and at
/// least as wide), the track's inset plus shadcn's trigger padding
/// across, and the look's text and icon sizes and the gap between them.
struct SegmentMetrics {
    height: f32,
    padding: f32,
    text_size: f32,
    icon: f32,
    gap: f32,
}

fn segment_metrics(theme: &Tokens, size: Size) -> SegmentMetrics {
    let controls = theme.shape.controls;
    SegmentMetrics {
        height: controls.heights[size],
        padding: SEGMENT_INSET + controls.paddings[size].max(8.0),
        text_size: controls.text_sizes[size],
        icon: controls.icon_sizes[size],
        gap: controls.gaps[size],
    }
}

/// The gap between the track's edge and the raised chosen segment
/// (shadcn's `p-[3px]`).
const SEGMENT_INSET: f32 = 3.0;

/// The text colour of a segment: the foreground when chosen or hovered,
/// muted otherwise. Disabled, it fades by half and the hover goes away.
fn segment_ink(theme: &Tokens, on: bool, hovered: bool, disabled: bool) -> Color32 {
    let ink = if on || (hovered && !disabled) {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    if disabled {
        with_opacity(ink, 0.5)
    } else {
        ink
    }
}

/// Which corners of segment `index` of `count` are rounded: the bar's
/// outer ones only.
pub(crate) fn segment_corners(index: usize, count: usize, radius: f32) -> CornerRadius {
    let radius = radius.round().clamp(0.0, 255.0) as u8;
    let first = index == 0;
    let last = index + 1 == count;
    CornerRadius {
        nw: if first { radius } else { 0 },
        sw: if first { radius } else { 0 },
        ne: if last { radius } else { 0 },
        se: if last { radius } else { 0 },
    }
}

impl PickerStyle for Segmented {
    fn layout(&self, _horizontal: bool) -> PickerLayout {
        PickerLayout::Row {
            spacing: 0.0,
            wrap: false,
        }
    }

    fn size(&self, ui: &Ui, option: &PickerConfiguration<'_>) -> Vec2 {
        let SegmentMetrics {
            height,
            padding,
            text_size,
            icon,
            gap,
        } = segment_metrics(&tokens(ui.ctx()), option.size);
        let has_label = !option.label.is_empty();
        let text = if has_label {
            option
                .label_galley(ui, FontId::proportional(text_size))
                .size()
                .x
        } else {
            0.0
        };
        let icon = if option.icon.is_some() { icon } else { 0.0 };
        let gap = if has_label && option.icon.is_some() {
            gap
        } else {
            0.0
        };
        vec2(
            (text + icon + gap + 2.0 * padding).ceil().max(height),
            height,
        )
    }

    fn paint(&self, ui: &Ui, option: &PickerConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let rect = option.rect;
        let metrics = segment_metrics(&theme, option.size);
        let state = option.state;
        let foreground = segment_ink(&theme, state.selected, state.hovered, !state.enabled);
        let painter = ui.painter();
        // Each segment paints its slice of the track, so the slices join
        // into one bar under the raised segment.
        let track_radius = theme.shape.radius_lg;
        painter.rect_filled(
            rect,
            segment_corners(option.index, option.count, track_radius),
            theme.muted,
        );
        let lift = rect.shrink(SEGMENT_INSET);
        let lift_radius = CornerRadius::from((track_radius - SEGMENT_INSET).max(0.0));
        let t = option.selection.clamp(0.0, 1.0);
        if t > 0.0 {
            let fade = if state.enabled { t } else { t * 0.5 };
            if theme.shape.segment_fill == crate::SegmentFill::Accent {
                painter.rect_filled(
                    lift,
                    lift_radius,
                    with_opacity(crate::SegmentFill::accent_wash(&theme), fade),
                );
            } else if theme.dark {
                painter.rect(
                    lift,
                    lift_radius,
                    with_opacity(theme.input, 0.3 * fade),
                    Stroke::new(1.0, with_opacity(theme.input, fade)),
                    StrokeKind::Inside,
                );
            } else {
                if theme.shape.elevation.casts_shadows() {
                    let shadow = egui::Shadow {
                        offset: [0, 1],
                        blur: 3,
                        spread: 0,
                        color: Color32::from_black_alpha((26.0 * fade) as u8),
                    };
                    painter.add(shadow.as_shape(lift, lift_radius));
                }
                painter.rect_filled(lift, lift_radius, with_opacity(theme.background, fade));
            }
        }
        let label = (!option.label.is_empty())
            .then(|| option.label_galley(ui, FontId::proportional(metrics.text_size)));
        let content = label.as_ref().map_or(0.0, |galley| galley.size().x)
            + option.icon.map_or(0.0, |_| {
                metrics.icon + if label.is_some() { metrics.gap } else { 0.0 }
            });
        let mut x = rect.center().x - content / 2.0;
        if let Some(icon) = option.icon {
            let icon_rect = Rect::from_min_size(
                pos2(x, rect.center().y - metrics.icon / 2.0),
                Vec2::splat(metrics.icon),
            )
            .round_to_pixels(ui.pixels_per_point());
            icon.clone().tint(foreground).paint_at(ui, icon_rect);
            x += metrics.icon + metrics.gap;
        }
        if let Some(galley) = label {
            let at = pos2(x, paint::text_top(ui.ctx(), rect.center().y, &galley));
            crate::rich_text::paint(painter, at, galley, foreground, option.label);
        }
        if state.keyboard_focused {
            paint::focus_ring(painter, lift, f32::from(lift_radius.nw), &theme);
        }
    }
}

// Tiles ------------------------------------------------------------------

/// The height of a tile's name under its picture.
const TILE_LABEL: f32 = 24.0;

fn tile_font(ui: &Ui, selected: bool) -> FontId {
    if selected {
        semibold(ui, 12.5)
    } else {
        FontId::proportional(12.5)
    }
}

impl PickerStyle for Tiles {
    fn layout(&self, _horizontal: bool) -> PickerLayout {
        PickerLayout::Row {
            spacing: 12.0,
            wrap: false,
        }
    }

    fn size(&self, ui: &Ui, option: &PickerConfiguration<'_>) -> Vec2 {
        let name = crate::rich_text::no_wrap(
            ui,
            option.label.clone(),
            tile_font(ui, option.state.selected),
            Color32::PLACEHOLDER,
        )
        .size()
        .x;
        vec2(
            option.picture_size.x.max((name + 6.0).ceil()),
            option.picture_size.y + TILE_LABEL,
        )
    }

    fn paint(&self, ui: &Ui, option: &PickerConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let selected = option.state.selected;
        let preview = Rect::from_min_size(
            option.rect.min,
            vec2(option.rect.width(), option.picture_size.y),
        );
        option.paint_picture(ui, preview);
        // The ring sits outside the picture, so every picture keeps its
        // own edge.
        let ring = if selected {
            Some(Stroke::new(2.0, option.accent(&theme)))
        } else if option.state.hovered || option.state.keyboard_focused {
            Some(Stroke::new(1.0, mix(theme.border, theme.foreground, 0.22)))
        } else {
            None
        };
        if let Some(ring) = ring {
            ui.painter().rect_stroke(
                preview.expand(3.0),
                CornerRadius::same(9),
                ring,
                StrokeKind::Inside,
            );
        }
        let color = if selected && option.state.enabled {
            theme.foreground
        } else {
            theme.muted_foreground
        };
        crate::rich_text::text(
            ui,
            pos2(
                preview.center().x,
                preview.bottom() + TILE_LABEL / 2.0 + 2.0,
            ),
            Align2::CENTER_CENTER,
            option.label,
            tile_font(ui, selected),
            color,
        );
    }

    fn cursor(&self) -> Option<CursorIcon> {
        Some(CursorIcon::PointingHand)
    }
}

// Cards ------------------------------------------------------------------

/// A card's description, wrapped to the card's width.
fn card_description(
    ui: &Ui,
    option: &PickerConfiguration<'_>,
    color: Color32,
) -> Option<Arc<Galley>> {
    option.description.map(|text| {
        crate::bidi::reorder(crate::rich_text::wrapped(
            ui,
            text.clone(),
            FontId::proportional(12.5),
            color,
            option.available_width - 64.0,
        ))
    })
}

impl PickerStyle for Cards {
    fn layout(&self, _horizontal: bool) -> PickerLayout {
        PickerLayout::Grid {
            min_width: 224.0,
            spacing: 12.0,
        }
    }

    fn size(&self, ui: &Ui, option: &PickerConfiguration<'_>) -> Vec2 {
        let description = card_description(ui, option, Color32::PLACEHOLDER)
            .map_or(0.0, |galley| galley.size().y);
        vec2(
            option.available_width,
            (44.0 + description + 18.0).max(86.0),
        )
    }

    fn paint(&self, ui: &Ui, option: &PickerConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let rect = option.rect;
        let selected = option.state.selected;
        let accent = option.accent(&theme);
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(9),
            if selected {
                accent.gamma_multiply(0.10)
            } else if option.state.hovered && option.state.enabled {
                theme.list.hover
            } else {
                theme.sidebar.background
            },
            Stroke::new(
                if selected { 1.5 } else { 1.0 },
                if selected {
                    accent
                } else {
                    mix(theme.border, theme.background, 0.45)
                },
            ),
            StrokeKind::Inside,
        );
        let radio = pos2(rect.left() + 24.0, rect.top() + 24.0);
        if selected {
            painter.circle_stroke(radio, 6.0, Stroke::new(1.5, accent));
            painter.circle_filled(radio, 3.5, accent);
        } else {
            painter.circle_stroke(
                radio,
                7.0,
                Stroke::new(1.2, mix(theme.muted_foreground, theme.background, 0.3)),
            );
        }
        let (title, detail) = if option.state.enabled {
            (theme.foreground, theme.muted_foreground)
        } else {
            (
                theme.muted_foreground,
                with_opacity(theme.muted_foreground, 0.5),
            )
        };
        crate::rich_text::text(
            ui,
            pos2(rect.left() + 44.0, rect.top() + 24.0),
            Align2::LEFT_CENTER,
            option.label,
            semibold(ui, 13.5),
            title,
        );
        if let Some(galley) = card_description(ui, option, detail) {
            painter.galley(pos2(rect.left() + 44.0, rect.top() + 36.0), galley, detail);
        }
        option.paint_focus_ring(ui, 9.0);
    }
}

// Picture cards ----------------------------------------------------------

/// The inset round a picture card's content.
const CARD_PADDING: f32 = 8.0;

/// The height of a picture card's name.
const CARD_LABEL: f32 = 26.0;

/// How round a picture card is.
const CARD_ROUNDING: u8 = 8;

/// A picture card's name on one line, cut short with an ellipsis, in a
/// pill of the text colour when chosen.
fn paint_card_label(ui: &Ui, theme: &Tokens, rect: Rect, label: &WidgetText, selected: bool) {
    let color = if selected {
        theme.background
    } else {
        theme.foreground
    };
    let room = rect.shrink2(vec2(8.0, 0.0));
    let mut job = crate::rich_text::job(
        ui.style(),
        label.clone(),
        egui::TextFormat::simple(medium(ui, 13.0), color),
    );
    job.wrap.max_width = room.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = false;
    job.wrap.overflow_character = Some('\u{2026}');
    let galley = crate::bidi::reorder(ui.painter().layout_job(job));
    if selected {
        ui.painter()
            .rect_filled(rect, rect.height() / 2.0, theme.foreground);
    }
    let at = pos2(
        room.center().x - galley.size().x / 2.0,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(at, galley, color);
}

impl PickerStyle for PictureCards {
    fn layout(&self, _horizontal: bool) -> PickerLayout {
        PickerLayout::Grid {
            min_width: 148.0,
            spacing: 10.0,
        }
    }

    fn size(&self, _ui: &Ui, option: &PickerConfiguration<'_>) -> Vec2 {
        let width = option.available_width;
        vec2(width, width * 0.5 + CARD_LABEL + 2.0 * CARD_PADDING)
    }

    fn paint(&self, ui: &Ui, option: &PickerConfiguration<'_>) {
        let theme = tokens(ui.ctx());
        let rect = option.rect;
        let selected = option.state.selected;
        let fill = if option.state.hovered && option.state.enabled {
            theme.secondary.hover
        } else {
            theme.background
        };
        let rounding = CornerRadius::same(CARD_ROUNDING);
        ui.painter().rect_filled(rect, rounding, fill);
        let inner = rect.shrink(CARD_PADDING);
        let (picture, label) = inner.split_top_bottom_at_y(inner.bottom() - CARD_LABEL);
        match option.paint_picture(ui, picture) {
            PickerPicture::Shown => {
                paint_card_label(ui, &theme, label, option.label, selected);
            }
            PickerPicture::Loading => {
                ui.painter().rect_filled(
                    picture,
                    CornerRadius::same(CARD_ROUNDING / 2),
                    theme.secondary.hover,
                );
                paint_card_label(ui, &theme, label, option.label, selected);
            }
            PickerPicture::Missing => {
                let middle =
                    Rect::from_center_size(inner.center(), vec2(inner.width(), CARD_LABEL));
                paint_card_label(ui, &theme, middle, option.label, selected);
            }
        }
        if selected {
            ui.painter().rect_stroke(
                rect,
                rounding,
                Stroke::new(2.0, theme.foreground),
                StrokeKind::Inside,
            );
        }
        if option.state.keyboard_focused {
            ui.painter().rect_stroke(
                rect.expand(2.0),
                4.0,
                Stroke::new(2.0, theme.ring),
                StrokeKind::Outside,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checked_radio_fills_with_its_accent() {
        let theme = Tokens::light();
        let accent = (theme.primary.background, theme.primary.foreground);
        let checked = radio_look(&theme, accent, true, false);
        assert_eq!(checked.background, theme.primary.background);
        assert_eq!(checked.border, theme.primary.background);
        let unchecked = radio_look(&theme, accent, false, false);
        assert_eq!(unchecked.border, theme.input);
        assert_eq!(unchecked.background, theme.background);
    }

    #[test]
    fn a_disabled_radio_fades_by_half() {
        let theme = Tokens::dark();
        let accent = (theme.primary.background, theme.primary.foreground);
        let checked = radio_look(&theme, accent, true, true);
        assert_eq!(
            checked.background,
            with_opacity(theme.primary.background, 0.5)
        );
        assert_eq!(checked.label, theme.muted_foreground);
        let unchecked = radio_look(&theme, accent, false, true);
        assert_eq!(unchecked.background, input_background(&theme));
        assert_eq!(unchecked.border, with_opacity(theme.input, 0.5));
    }

    /// A look asking for the accent wash gets it on the chosen segment, in
    /// shadcn's segmented style and in fastframe's.
    #[test]
    fn a_look_can_wash_the_chosen_segment_in_the_accent() {
        for (name, look) in [
            ("shadcn", crate::Look::shadcn()),
            ("fastframe", crate::Look::fastframe()),
        ] {
            for fill in [crate::SegmentFill::Raised, crate::SegmentFill::Accent] {
                let look = look.clone().with_shape(|shape| shape.segment_fill = fill);
                let ctx = egui::Context::default();
                crate::set_look(&ctx, look);
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    let mut period = 0;
                    ui.add(
                        crate::Picker::new("period", &mut period)
                            .items([(0, "Day"), (1, "Week")])
                            .style(&Segmented),
                    );
                });
                output.textures_delta.clear();
                let wash = crate::SegmentFill::accent_wash(&crate::tokens(&ctx));
                let washed = output.shapes.iter().any(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Rect(rect) if rect.fill == wash)
                });
                assert_eq!(
                    washed,
                    fill == crate::SegmentFill::Accent,
                    "{name} {fill:?}"
                );
            }
        }
    }

    #[test]
    fn a_chosen_or_hovered_segment_reads_in_the_foreground() {
        let theme = Tokens::light();
        assert_eq!(
            segment_ink(&theme, false, false, false),
            theme.muted_foreground
        );
        for (on, hovered) in [(true, false), (false, true), (true, true)] {
            assert_eq!(segment_ink(&theme, on, hovered, false), theme.foreground);
        }
        assert_eq!(
            segment_ink(&theme, false, true, true),
            with_opacity(theme.muted_foreground, 0.5)
        );
    }

    #[test]
    fn a_segment_has_room_round_its_label() {
        let theme = Tokens::light();
        let metrics = segment_metrics(&theme, Size::Small);
        assert!(
            metrics.padding >= SEGMENT_INSET + 8.0,
            "{}",
            metrics.padding
        );
    }

    #[test]
    fn a_segmented_bar_rounds_only_its_outer_corners() {
        let first = segment_corners(0, 3, 6.0);
        assert_eq!((first.nw, first.sw, first.ne, first.se), (6, 6, 0, 0));
        assert_eq!(segment_corners(1, 3, 6.0), CornerRadius::ZERO);
        let last = segment_corners(2, 3, 6.0);
        assert_eq!((last.nw, last.sw, last.ne, last.se), (0, 0, 6, 6));
        assert_eq!(segment_corners(0, 1, 6.0), CornerRadius::same(6));
    }

    #[test]
    fn a_radio_is_as_tall_as_its_label_line() {
        let mut height = 0.0;
        crate::test_ui(|ui| {
            let mut value = 0;
            height = ui
                .add(
                    super::super::Picker::new("radio", &mut value)
                        .item(0, "Monthly")
                        .xsmall()
                        .style(&Radio),
                )
                .rect
                .height();
        });
        assert!((12.0..20.0).contains(&height), "{height}");
    }
}
