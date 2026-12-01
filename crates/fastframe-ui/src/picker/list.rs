//! The dropdown list that the Menu picker, Combobox, Command and Breadcrumb share:
//! the popover surface and its placement, option rows with a check, group
//! headings, matched text in the highlight colour, keyboard movement and
//! type-ahead.

use std::ops::Range;
use std::sync::Arc;

use egui::emath::TSTransform;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Color32, CornerRadius, FontId, Frame, Galley, Id, Image, Key, LayerId, Margin, Order, Painter,
    Rect, RectAlign, Response, Role, Sense, Shadow, Shape, Stroke, Ui, Vec2, WidgetInfo, pos2,
    vec2,
};

use crate::color::with_opacity;
use crate::keys::{consume_plain_key, count_and_consume_plain_key};
use crate::{Size, Tokens};

/// The inset between a dropdown surface and its rows (gpui-kit's
/// `DROPDOWN_LIST_PADDING`).
pub(crate) const PADDING: f32 = 4.0;

/// How far below its trigger a dropdown opens.
pub(crate) const OFFSET: f32 = 6.0;

/// How far a dropdown slides as it appears (shadcn's `slide-in-from-top-2`).
const ENTER_SLIDE: f32 = 8.0;

/// The height of an input-like trigger: the look's control height (20,
/// 24, 32 and 32 points in gpui-kit's).
pub(crate) fn input_height(ctx: &egui::Context, size: Size) -> f32 {
    crate::theme(ctx).shape.controls.height(size)
}

/// The horizontal padding inside an input-like trigger: the theme's
/// [`field_paddings`](crate::Metrics::field_paddings) (4, 8, 10 and 12
/// points in gpui-kit's).
pub(crate) fn input_padding(ctx: &egui::Context, size: Size) -> f32 {
    crate::theme(ctx).shape.metrics.field_paddings[size as usize]
}

/// The text size of an input and its rows: the look's control text size
/// (12, 14, 14 and 16 points in gpui-kit's).
pub(crate) fn text_size(ctx: &egui::Context, size: Size) -> f32 {
    crate::theme(ctx).shape.controls.text_size(size)
}

/// Tailwind's line height for a text size: 16 for 12, 20 for 14, 24 for 16.
pub(crate) fn line_height(text_size: f32) -> f32 {
    if text_size <= 12.0 {
        16.0
    } else if text_size <= 14.0 {
        20.0
    } else {
        24.0
    }
}

/// How a list's rows are laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Metrics {
    pub(crate) height: f32,
    pub(crate) padding_x: f32,
    pub(crate) gap: f32,
    pub(crate) text_size: f32,
    pub(crate) radius: f32,
    /// A hovered row that is not highlighted gets a faint accent wash.
    pub(crate) hover_fill: bool,
    /// A group heading's text size, height and weight.
    pub(crate) heading_text: f32,
    pub(crate) heading_height: f32,
    pub(crate) heading_medium: bool,
}

impl Metrics {
    /// The rows of an input's dropdown, whose text lines up with the
    /// trigger's: both sit a 1-point border plus the input's padding in
    /// from their edge, the surface's padding taking its share.
    pub(crate) fn dropdown(theme: &Tokens, size: Size) -> Self {
        // shadcn's select item, `py-1.5` round a 20-point line at the
        // default size.
        let padding_y = match size {
            Size::Large => 8.0,
            Size::Medium => 6.0,
            Size::Small | Size::XSmall => 4.0,
        };
        let text_size = theme.shape.controls.text_size(size);
        Self {
            height: line_height(text_size) + 2.0 * padding_y,
            padding_x: theme.shape.metrics.field_paddings[size as usize] - PADDING,
            gap: 4.0,
            text_size,
            radius: theme.shape.radius,
            hover_fill: true,
            // gpui-kit's section header: the rows' own size and padding.
            heading_text: text_size,
            heading_height: line_height(text_size) + 2.0 * padding_y,
            heading_medium: false,
        }
    }
}

/// The popover surface: popover fill, shadcn's hairline ring (the
/// foreground at 10 %), the look's radius and a medium shadow.
pub(crate) fn surface(theme: &Tokens, radius: f32, padding: f32) -> Frame {
    Frame::new()
        .fill(theme.popover)
        .stroke(Stroke::new(1.0, ring(theme)))
        .corner_radius(CornerRadius::from(radius))
        .inner_margin(Margin::same(padding as i8))
        .shadow(theme.popover_shadow(Shadow {
            offset: [0, 4],
            blur: 8,
            spread: 0,
            color: Color32::from_black_alpha(24),
        }))
}

/// The hairline that stands in for a popover's border: black in light
/// themes and white in dark ones, at 10 %.
pub(crate) fn ring(theme: &Tokens) -> Color32 {
    with_opacity(theme.foreground, 0.1)
}

/// What a dropdown needs from the frame it opens in.
pub(crate) struct Dropdown {
    /// The popup's id, which is also its area's.
    pub(crate) id: Id,
    /// The trigger it hangs from.
    pub(crate) anchor: Rect,
    /// The surface's width.
    pub(crate) width: f32,
    /// The surface's inner padding.
    pub(crate) padding: f32,
}

/// Whether the pointer went down this frame outside the dropdown `id` and
/// outside `keep` (its trigger), which closes it, as gpui-kit's
/// `on_mouse_down_out`.
pub(crate) fn pressed_outside(ctx: &egui::Context, id: Id, keep: Rect) -> bool {
    let popup = ctx.memory(|memory| memory.area_rect(id));
    ctx.input(|input| {
        input.pointer.any_pressed()
            && input.pointer.interact_pos().is_some_and(|pos| {
                !keep.contains(pos) && popup.is_none_or(|popup| !popup.contains(pos))
            })
    })
}

/// Shows an open dropdown under its trigger, or above it when it does not
/// fit below, sliding and fading in over 150 ms unless the app asked for
/// reduced motion. The caller decides when it is open and closes it.
pub(crate) fn show<R>(ui: &Ui, dropdown: &Dropdown, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let theme = crate::theme(ui.ctx());
    let ctx = ui.ctx().clone();
    let enter_id = dropdown.id.with("enter");
    // Quick, gpui-kit's 150 ms.
    let animation_time = crate::Speed::Quick.seconds(ui);
    let progress = ctx.animate_bool_with_time(enter_id, true, animation_time);
    let eased = 1.0 - (1.0 - progress).powi(3);
    let popup = egui::Popup::new(dropdown.id, ctx.clone(), dropdown.anchor, ui.layer_id())
        .kind(egui::PopupKind::Popup)
        .open(true)
        .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
        .align(RectAlign::BOTTOM_START)
        .align_alternatives(&[RectAlign::BOTTOM_START, RectAlign::TOP_START])
        .gap(OFFSET)
        .width(dropdown.width)
        .frame(surface(&theme, theme.shape.radius, dropdown.padding));
    let above = popup.get_best_align() == RectAlign::TOP_START;
    let width = dropdown.width - 2.0 * dropdown.padding - 2.0;
    let inner = popup.show(|ui| {
        ui.set_width(width);
        ui.multiply_opacity(eased);
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        add(ui)
    });
    let slide = ENTER_SLIDE * (1.0 - eased) * if above { 1.0 } else { -1.0 };
    ctx.set_transform_layer(
        LayerId::new(Order::Foreground, dropdown.id),
        TSTransform::from_translation(vec2(0.0, slide)),
    );
    if progress < 1.0 {
        ctx.request_repaint();
    }
    inner.map(|inner| inner.inner)
}

/// Resets a dropdown's entrance, so it slides in again the next time it
/// opens. Call it every frame the dropdown is closed.
pub(crate) fn closed(ctx: &egui::Context, id: Id) {
    ctx.animate_bool_with_time(id.with("enter"), false, 0.0);
}

/// Which mark a row shows at its end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mark {
    /// Nothing, but the room for a check stays, so labels line up.
    #[default]
    None,
    /// A check: the row is chosen.
    Check,
    /// A dash: the row is chosen for some of several things (Spotifast's
    /// third state).
    Mixed,
}

/// What a row shows at its end.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Trailing {
    /// Nothing at all.
    #[default]
    Nothing,
    /// A check, a dash or the room for them.
    Mark(Mark),
    /// A keyboard shortcut in a keycap.
    Shortcut(String),
}

/// One option row.
pub(crate) struct Row<'r> {
    /// Keeps the row's id stable while a filter changes what is shown.
    pub(crate) key: usize,
    pub(crate) label: &'r str,
    pub(crate) icon: Option<Image<'r>>,
    pub(crate) disabled: bool,
    pub(crate) trailing: Trailing,
    /// The byte ranges of `label` that matched the search.
    pub(crate) matches: Vec<Range<usize>>,
    /// Whether the row reads as selected to assistive technology.
    pub(crate) selected: bool,
}

/// An entry of a list: a row, a group's heading or a dividing line.
#[allow(
    clippy::large_enum_variant,
    reason = "short-lived, built once per frame for the rows shown"
)]
pub(crate) enum Entry<'r> {
    Heading(&'r str),
    Separator,
    Row(Row<'r>),
}

/// What happened in a list this frame. Indices count rows only, in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ListOutput {
    pub(crate) clicked: Option<usize>,
    pub(crate) hovered: Option<usize>,
}

/// The id of the row with `key` in the list `list`, for focus and
/// assistive technology.
pub(crate) fn row_id(list: Id, key: usize) -> Id {
    list.with(("row", key))
}

/// Shows `entries` in a scrolling column at most `max_height` tall, the
/// `highlighted` row filled with the accent. `reveal` scrolls the
/// highlighted row into view, after the keyboard moved it.
pub(crate) fn rows(
    ui: &mut Ui,
    list: Id,
    entries: Vec<Entry<'_>>,
    metrics: Metrics,
    highlighted: Option<usize>,
    reveal: bool,
    max_height: f32,
) -> ListOutput {
    let mut output = ListOutput::default();
    // When any row has an icon, the rows without one keep its column, so
    // every label starts in one line (a palette's "Go to" commands under
    // its "Issues" ones).
    let icon_column = entries
        .iter()
        .any(|entry| matches!(entry, Entry::Row(row) if row.icon.is_some()));
    // Top to bottom whatever the caller's layout, so rows stack even when the
    // list sits in a horizontal row.
    ui.vertical(|ui| {
        egui::ScrollArea::vertical()
            .id_salt(list.with("scroll"))
            .max_height(max_height)
            .min_scrolled_height(max_height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let mut index = 0;
                for entry in entries {
                    match entry {
                        Entry::Heading(text) => heading(ui, text, metrics),
                        Entry::Separator => separator(ui),
                        Entry::Row(row) => {
                            let lit = highlighted == Some(index);
                            let response = paint_row(ui, list, &row, metrics, lit, icon_column);
                            if lit && reveal {
                                response.scroll_to_me(None);
                            }
                            if response.clicked() && !row.disabled {
                                output.clicked = Some(index);
                            }
                            if response.hovered() && !row.disabled {
                                output.hovered = Some(index);
                            }
                            index += 1;
                        }
                    }
                }
            })
    });
    output
}

/// A group's heading: small muted text, as gpui-kit's section header.
fn heading(ui: &mut Ui, text: &str, metrics: Metrics) {
    let theme = crate::theme(ui.ctx());
    let font = if metrics.heading_medium {
        crate::alert::weighted_font(ui.ctx(), metrics.heading_text, "inter-medium")
    } else {
        FontId::proportional(metrics.heading_text)
    };
    // A look that sets its section captions in capitals sets a group's
    // heading so too.
    let section = theme.shape.text_styles.section;
    let galley = if section.uppercase {
        section.layout(ui.ctx(), text, theme.muted_foreground)
    } else {
        crate::bidi::reorder(ui.painter().layout_no_wrap(
            text.to_owned(),
            font,
            theme.muted_foreground,
        ))
    };
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), metrics.heading_height),
        Sense::hover(),
    );
    let position = pos2(
        rect.left() + metrics.padding_x,
        crate::paint::text_top(ui.ctx(), rect.center().y, &galley),
    );
    ui.painter().galley(
        egui::emath::GuiRounding::round_to_pixels(position, ui.painter().pixels_per_point()),
        galley,
        theme.muted_foreground,
    );
}

/// A dividing line with 4 points above and below it.
fn separator(ui: &mut Ui) {
    let theme = crate::theme(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    let y = rect.center().y.round() - 0.5;
    ui.painter()
        .hline(rect.x_range(), y, Stroke::new(1.0, theme.border));
}

/// The colours of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RowLook {
    pub(crate) background: Color32,
    pub(crate) foreground: Color32,
    pub(crate) icon: Color32,
}

/// The colours of a row, as gpui-kit's list items: the accent when
/// highlighted, a faint accent when only hovered, and muted text when
/// disabled.
pub(crate) fn row_look(
    theme: &Tokens,
    highlighted: bool,
    hovered: bool,
    disabled: bool,
) -> RowLook {
    if disabled {
        return RowLook {
            background: Color32::TRANSPARENT,
            foreground: theme.muted_foreground,
            icon: theme.muted_foreground,
        };
    }
    if highlighted {
        RowLook {
            background: theme.accent,
            foreground: theme.accent_foreground,
            icon: theme.accent_foreground,
        }
    } else if hovered {
        RowLook {
            background: with_opacity(theme.accent, 0.7),
            foreground: theme.accent_foreground,
            icon: theme.accent_foreground,
        }
    } else {
        RowLook {
            background: Color32::TRANSPARENT,
            foreground: theme.foreground,
            icon: theme.muted_foreground,
        }
    }
}

fn paint_row(
    ui: &mut Ui,
    list: Id,
    row: &Row<'_>,
    metrics: Metrics,
    lit: bool,
    icon_column: bool,
) -> Response {
    let theme = crate::theme(ui.ctx());
    let width = ui.available_width();
    let id = row_id(list, row.key);
    // Not focusable: the trigger or the search field keeps focus and the
    // arrows move the highlight, as a listbox's active descendant.
    let rect = ui
        .allocate_exact_size(vec2(width, metrics.height), Sense::hover())
        .0;
    let sense = if row.disabled {
        Sense::hover()
    } else {
        Sense::CLICK
    };
    let response = ui.interact(rect, id, sense);
    let enabled = ui.is_enabled() && !row.disabled;
    let label = row.label.to_owned();
    let selected = row.selected;
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ListBoxOption, enabled, &label);
        info.selected = Some(selected);
        info
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let look = row_look(
        &theme,
        lit,
        response.hovered() && metrics.hover_fill,
        row.disabled,
    );
    let painter = ui.painter();
    if look.background != Color32::TRANSPARENT {
        painter.rect_filled(rect, CornerRadius::from(metrics.radius), look.background);
    }
    let mut left = rect.left() + metrics.padding_x;
    let mut right = rect.right() - metrics.padding_x;
    let icon_side = (metrics.text_size + 2.0).min(16.0);
    if let Some(icon) = &row.icon {
        let icon_rect = Rect::from_center_size(
            pos2(left + icon_side / 2.0, rect.center().y),
            Vec2::splat(icon_side),
        );
        icon.clone().tint(look.icon).paint_at(ui, icon_rect);
        left += icon_side + 8.0;
    } else if icon_column {
        left += icon_side + 8.0;
    }
    match &row.trailing {
        Trailing::Nothing => {}
        Trailing::Mark(mark) => {
            let side = 12.0;
            let mark_rect = Rect::from_center_size(
                pos2(right - side / 2.0, rect.center().y),
                Vec2::splat(side),
            );
            match mark {
                Mark::None => {}
                Mark::Check => crate::alert::icons::check(painter, mark_rect, look.foreground),
                Mark::Mixed => crate::checkbox::paint_mark(
                    painter,
                    mark_rect,
                    crate::checkbox::Mark::Dash,
                    look.foreground,
                ),
            }
            right -= side + metrics.gap;
        }
        Trailing::Shortcut(text) => {
            let galley = keycap_galley(painter, text, &theme);
            let size = keycap_size(&galley);
            let cap =
                Rect::from_min_size(pos2(right - size.x, rect.center().y - size.y / 2.0), size);
            paint_keycap(painter, cap, galley, &theme);
            right -= size.x + metrics.gap * 2.0;
        }
    }
    let galley = label_galley(
        ui,
        row.label,
        metrics.text_size,
        look.foreground,
        &row.matches,
        if row.disabled {
            look.foreground
        } else {
            theme.list_highlight_foreground
        },
        (right - left).max(0.0),
    );
    let position = pos2(
        left,
        crate::paint::text_top(ui.ctx(), rect.center().y, &galley),
    );
    painter.galley(
        egui::emath::GuiRounding::round_to_pixels(position, painter.pixels_per_point()),
        galley,
        look.foreground,
    );
    response
}

/// The keycap text of a shortcut in a row, as `Kbd` draws it.
fn keycap_galley(painter: &Painter, text: &str, theme: &Tokens) -> Arc<Galley> {
    painter.layout_no_wrap(
        text.to_owned(),
        theme.shape.text_styles.caption.font_id(painter.ctx()),
        theme.muted_foreground,
    )
}

/// `Kbd`'s keycap: 16 points tall, 4 points of padding, at least 20 wide.
fn keycap_size(galley: &Galley) -> Vec2 {
    vec2((galley.size().x + 8.0).max(20.0).ceil(), 16.0)
}

fn paint_keycap(painter: &Painter, rect: Rect, galley: Arc<Galley>, theme: &Tokens) {
    painter.rect_filled(
        rect,
        CornerRadius::from(theme.shape.radius / 2.0),
        theme.muted,
    );
    let position = (rect.center() - galley.size() / 2.0).round();
    painter.galley_with_override_text_color(position, galley, theme.muted_foreground);
}

/// `text` on one line, cut with an ellipsis at `max_width`, with the
/// `matches` byte ranges in `highlight`.
pub(crate) fn label_galley(
    ui: &Ui,
    text: &str,
    size: f32,
    color: Color32,
    matches: &[Range<usize>],
    highlight: Color32,
    max_width: f32,
) -> Arc<Galley> {
    let font = FontId::proportional(size);
    let mut job = LayoutJob {
        wrap: TextWrapping::truncate_at_width(max_width),
        ..LayoutJob::default()
    };
    let mut at = 0;
    for range in matches {
        if range.start < at || range.end > text.len() {
            continue;
        }
        if range.start > at {
            job.append(
                &text[at..range.start],
                0.0,
                TextFormat::simple(font.clone(), color),
            );
        }
        job.append(
            &text[range.clone()],
            0.0,
            TextFormat::simple(font.clone(), highlight),
        );
        at = range.end;
    }
    if at < text.len() || text.is_empty() {
        job.append(&text[at..], 0.0, TextFormat::simple(font, color));
    }
    crate::bidi::reorder(ui.fonts_mut(|fonts| fonts.layout_job(job)))
}

/// The empty state: Lucide's inbox, 28 points, in the muted colour at
/// 60 %, with 24 points above and below, as gpui-kit's searchable list.
pub(crate) fn empty(ui: &mut Ui, text: Option<&str>) {
    let theme = crate::theme(ui.ctx());
    let color = with_opacity(theme.muted_foreground, 0.6);
    let galley = text.map(|text| {
        crate::bidi::reorder(ui.painter().layout(
            text.to_owned(),
            theme.shape.text_styles.body.font_id(ui.ctx()),
            theme.muted_foreground,
            ui.available_width(),
        ))
    });
    let height = 48.0 + galley.as_ref().map_or(28.0, |galley| galley.size().y);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter();
    match galley {
        Some(galley) => {
            let position = rect.center() - galley.size() / 2.0;
            painter.galley_with_override_text_color(
                egui::emath::GuiRounding::round_to_pixels(position, painter.pixels_per_point()),
                galley,
                theme.muted_foreground,
            );
        }
        None => {
            inbox(
                painter,
                Rect::from_center_size(rect.center(), Vec2::splat(28.0)),
                color,
            );
        }
    }
}

fn at(rect: Rect, x: f32, y: f32) -> egui::Pos2 {
    pos2(
        rect.left() + x / 24.0 * rect.width(),
        rect.top() + y / 24.0 * rect.height(),
    )
}

fn stroke(rect: Rect, color: Color32) -> Stroke {
    Stroke::new((rect.width() / 12.0).max(1.0), color)
}

fn polyline(painter: &Painter, rect: Rect, color: Color32, points: &[(f32, f32)]) {
    let points = points.iter().map(|&(x, y)| at(rect, x, y)).collect();
    painter.add(Shape::line(points, stroke(rect, color)));
}

/// Lucide's inbox.
pub(crate) fn inbox(painter: &Painter, rect: Rect, color: Color32) {
    polyline(
        painter,
        rect,
        color,
        &[
            (22.0, 12.0),
            (16.0, 12.0),
            (14.0, 15.0),
            (10.0, 15.0),
            (8.0, 12.0),
            (2.0, 12.0),
        ],
    );
    polyline(
        painter,
        rect,
        color,
        &[
            (5.5, 5.0),
            (2.0, 12.0),
            (2.0, 18.0),
            (4.0, 20.0),
            (20.0, 20.0),
            (22.0, 18.0),
            (22.0, 12.0),
            (18.5, 5.0),
            (5.5, 5.0),
        ],
    );
}

/// Lucide's search: a lens and its handle.
pub(crate) fn search(painter: &Painter, rect: Rect, color: Color32) {
    painter.circle_stroke(
        at(rect, 11.0, 11.0),
        rect.width() * 7.0 / 24.0,
        stroke(rect, color),
    );
    polyline(painter, rect, color, &[(21.0, 21.0), (16.65, 16.65)]);
}

// Movement and type-ahead.

/// The row `delta` steps from `from` among the `enabled` ones, wrapping
/// at the ends, or the first (going down) or last (going up) enabled row
/// when nothing is highlighted yet. None when no row is enabled.
pub(crate) fn step(enabled: &[bool], from: Option<usize>, delta: isize) -> Option<usize> {
    let count = enabled.len();
    if !enabled.iter().any(|on| *on) {
        return None;
    }
    let mut at = match from {
        Some(from) if from < count => from,
        _ => {
            return if delta >= 0 {
                first(enabled)
            } else {
                last(enabled)
            };
        }
    };
    for _ in 0..delta.unsigned_abs() {
        loop {
            at = if delta >= 0 {
                (at + 1) % count
            } else {
                (at + count - 1) % count
            };
            if enabled[at] {
                break;
            }
        }
    }
    Some(at)
}

/// The first enabled row.
pub(crate) fn first(enabled: &[bool]) -> Option<usize> {
    enabled.iter().position(|on| *on)
}

/// The last enabled row.
pub(crate) fn last(enabled: &[bool]) -> Option<usize> {
    enabled.iter().rposition(|on| *on)
}

/// Keeps focus where it is this frame, after a widget used the arrows or
/// Escape that egui would otherwise move or drop focus with.
pub(crate) fn hold_focus(ui: &Ui) {
    ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
}

/// What the keyboard asked of an open list this frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Keys {
    /// Rows to move down (positive) or up (negative).
    pub(crate) step: isize,
    pub(crate) home: bool,
    pub(crate) end: bool,
    pub(crate) enter: bool,
    pub(crate) escape: bool,
    pub(crate) tab: bool,
}

/// Takes the list keys from this frame's input, before a text field or
/// egui's focus movement sees them. With `edges`, Home and End go to the
/// list's ends; a search field leaves them to its text instead.
pub(crate) fn take_keys(input: &mut egui::InputState, edges: bool) -> Keys {
    let mut count = |key| count_and_consume_plain_key(input, key) as isize;
    let down = count(Key::ArrowDown);
    let up = count(Key::ArrowUp);
    let page_down = count(Key::PageDown);
    let page_up = count(Key::PageUp);
    Keys {
        step: down - up + 8 * (page_down - page_up),
        home: edges && consume_plain_key(input, Key::Home),
        end: edges && consume_plain_key(input, Key::End),
        enter: consume_plain_key(input, Key::Enter),
        escape: consume_plain_key(input, Key::Escape),
        tab: input.key_pressed(Key::Tab),
    }
}

/// A letter as type-ahead compares it: in lower case, and an alef with a
/// hamza or madda as the plain alef, the key most layouts type it with
/// (ZapFast's menu letters).
pub(crate) fn fold_letter(letter: char) -> char {
    match letter {
        '\u{623}' | '\u{625}' | '\u{622}' | '\u{671}' => '\u{627}',
        _ => letter.to_lowercase().next().unwrap_or(letter),
    }
}

/// The folded first letter of a label, for type-ahead.
pub(crate) fn initial(label: &str) -> Option<char> {
    label.trim_start().chars().next().map(fold_letter)
}

/// Takes this frame's typed text, apart from spaces, and with it the
/// presses that typed it, so a letter reaches no shortcut.
pub(crate) fn take_typed(input: &mut egui::InputState) -> Vec<char> {
    let mut typed = Vec::new();
    input.events.retain(|event| match event {
        egui::Event::Text(text) if !text.trim().is_empty() => {
            typed.extend(text.chars().filter(|letter| !letter.is_whitespace()));
            false
        }
        _ => true,
    });
    if !typed.is_empty() {
        input.events.retain(|event| {
            !matches!(
                event,
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if types_a_character(*key)
                    && !(modifiers.ctrl || modifiers.command || modifiers.mac_cmd || modifiers.alt)
            )
        });
    }
    typed
}

/// Whether `key` stands for a character: a letter, a digit or a sign, not
/// an arrow, Space, Enter or a function key.
fn types_a_character(key: Key) -> bool {
    !matches!(
        key,
        Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::Space
    ) && key.symbol_or_name().chars().count() == 1
}

/// The next row after `from` (from the start when None) whose initial is
/// `typed`, wrapping; `from` itself when it is the only one. None when no
/// row starts with it. Rows whose initial is None (disabled ones) are
/// skipped.
pub(crate) fn next_with_letter(
    initials: &[Option<char>],
    from: Option<usize>,
    typed: char,
) -> Option<usize> {
    let typed = fold_letter(typed);
    let count = initials.len();
    let start = from.map_or(0, |from| from + 1);
    (0..count)
        .map(|offset| (start + offset) % count)
        .find(|&at| initials[at] == Some(typed))
}

// Matching.

/// The byte ranges of `text` that equal `query`, ignoring case, without
/// overlaps; None when there are none. An empty query matches with no
/// ranges. This is how gpui-kit's searchable lists filter.
pub(crate) fn substring_matches(text: &str, query: &str) -> Option<Vec<Range<usize>>> {
    let query: Vec<char> = query.trim().chars().flat_map(char::to_lowercase).collect();
    if query.is_empty() {
        return Some(Vec::new());
    }
    let mut ranges = Vec::new();
    let mut next = 0;
    for (start, _) in text.char_indices() {
        if start < next {
            continue;
        }
        if let Some(len) = match_len(&text[start..], &query) {
            ranges.push(start..start + len);
            next = start + len;
        }
    }
    (!ranges.is_empty()).then_some(ranges)
}

/// The byte length of the start of `text` whose lower case is `query`.
fn match_len(text: &str, query: &[char]) -> Option<usize> {
    let mut rest = query;
    for (offset, ch) in text.char_indices() {
        for lower in ch.to_lowercase() {
            let (first, tail) = rest.split_first()?;
            if *first != lower {
                return None;
            }
            rest = tail;
        }
        if rest.is_empty() {
            return Some(offset + ch.len_utf8());
        }
    }
    None
}

/// How well `query` matches `text`, lower being better, and which bytes
/// of `text` matched: a prefix (0), the start of a word (1), anywhere
/// (2), or its letters in order (3), as Solco's query field ranks
/// suggestions. None when the letters are not all there in order.
pub(crate) fn fuzzy_match(text: &str, query: &str) -> Option<(u8, Vec<Range<usize>>)> {
    let query = query.trim();
    if query.is_empty() {
        return Some((0, Vec::new()));
    }
    let wanted: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    let mut best: Option<(u8, usize)> = None;
    let mut word_start = true;
    for (start, ch) in text.char_indices() {
        if match_len(&text[start..], &wanted).is_some() {
            let score = if start == 0 {
                0
            } else if word_start {
                1
            } else {
                2
            };
            if best.is_none_or(|(best, _)| score < best) {
                best = Some((score, start));
            }
        }
        word_start = !ch.is_alphanumeric();
    }
    if let Some((score, start)) = best {
        let len = match_len(&text[start..], &wanted).unwrap_or(0);
        let range = start..start + len;
        return Some((score, std::iter::once(range).collect()));
    }
    // The letters in order, each as early as it comes.
    let mut ranges: Vec<Range<usize>> = Vec::new();
    let mut letters = wanted.iter().peekable();
    for (start, ch) in text.char_indices() {
        let Some(&&next) = letters.peek() else {
            break;
        };
        if ch.to_lowercase().next() == Some(next) {
            letters.next();
            let end = start + ch.len_utf8();
            match ranges.last_mut() {
                Some(last) if last.end == start => last.end = end,
                _ => ranges.push(start..end),
            }
        }
    }
    letters.peek().is_none().then_some((3, ranges))
}

#[cfg(test)]
#[allow(
    clippy::single_range_in_vec_init,
    reason = "expected match lists that hold one range"
)]
mod tests {
    use super::*;

    #[test]
    fn stepping_skips_disabled_rows_and_wraps() {
        let enabled = [true, false, true, true];
        assert_eq!(step(&enabled, Some(0), 1), Some(2));
        assert_eq!(step(&enabled, Some(3), 1), Some(0));
        assert_eq!(step(&enabled, Some(0), -1), Some(3));
        assert_eq!(step(&enabled, Some(2), -1), Some(0));
        assert_eq!(step(&enabled, None, 1), Some(0));
        assert_eq!(step(&enabled, None, -1), Some(3));
        assert_eq!(step(&[false, false], None, 1), None);
        assert_eq!(first(&[false, true, true]), Some(1));
        assert_eq!(last(&[true, true, false]), Some(1));
    }

    #[test]
    fn type_ahead_moves_to_the_next_row_with_the_letter() {
        let initials = [Some('a'), Some('b'), Some('a'), None, Some('c')];
        assert_eq!(next_with_letter(&initials, None, 'a'), Some(0));
        assert_eq!(next_with_letter(&initials, Some(0), 'A'), Some(2));
        assert_eq!(next_with_letter(&initials, Some(2), 'a'), Some(0));
        assert_eq!(next_with_letter(&initials, Some(1), 'b'), Some(1));
        assert_eq!(next_with_letter(&initials, Some(0), 'z'), None);
        assert_eq!(initial("  Élan"), Some('é'));
        assert_eq!(fold_letter('\u{623}'), '\u{627}');
    }

    #[test]
    fn substring_matching_ignores_case_and_finds_every_occurrence() {
        assert_eq!(substring_matches("Banana", "an"), Some(vec![1..3, 3..5]));
        assert_eq!(substring_matches("Rust", "RU"), Some(vec![0..2]));
        assert_eq!(substring_matches("Rust", ""), Some(vec![]));
        assert_eq!(substring_matches("Rust", "go"), None);
        assert_eq!(substring_matches("Straße", "SSE"), None);
    }

    #[test]
    fn fuzzy_matching_ranks_prefixes_words_substrings_then_letters() {
        assert_eq!(fuzzy_match("Calendar", "cal"), Some((0, vec![0..3])));
        assert_eq!(fuzzy_match("Search Emoji", "emo"), Some((1, vec![7..10])));
        assert_eq!(fuzzy_match("Calculator", "cul"), Some((2, vec![3..6])));
        assert_eq!(
            fuzzy_match("Search Emoji", "srj"),
            Some((3, vec![0..1, 3..4, 10..11]))
        );
        assert_eq!(fuzzy_match("Profile", "xyz"), None);
        assert_eq!(fuzzy_match("Profile", "  "), Some((0, vec![])));
    }

    #[test]
    fn dropdown_rows_line_up_with_the_trigger_text() {
        let theme = Tokens::light();
        let medium = Metrics::dropdown(&theme, Size::Medium);
        assert_eq!(medium.height, 32.0);
        assert_eq!(
            1.0 + PADDING + medium.padding_x,
            1.0 + theme.shape.metrics.field_paddings[Size::Medium as usize]
        );
        assert_eq!(Metrics::dropdown(&theme, Size::Small).height, 28.0);
        assert_eq!(Metrics::dropdown(&theme, Size::Large).height, 36.0);
        assert_eq!(input_height(&egui::Context::default(), Size::Large), 40.0);
    }

    #[test]
    fn rows_fill_with_the_accent_when_highlighted() {
        let theme = Tokens::dark();
        let lit = row_look(&theme, true, false, false);
        assert_eq!(lit.background, theme.accent);
        assert_eq!(lit.foreground, theme.accent_foreground);
        let hovered = row_look(&theme, false, true, false);
        assert_eq!(hovered.background, with_opacity(theme.accent, 0.7));
        let disabled = row_look(&theme, true, true, true);
        assert_eq!(disabled.background, Color32::TRANSPARENT);
        assert_eq!(disabled.foreground, theme.muted_foreground);
    }

    #[test]
    fn list_keys_are_plain_presses() {
        let ctx = egui::Context::default();
        let take = |modifiers| {
            let mut keys = None;
            let events = [
                Key::ArrowDown,
                Key::ArrowDown,
                Key::PageUp,
                Key::Home,
                Key::End,
                Key::Enter,
                Key::Escape,
            ]
            .into_iter()
            .map(|key| crate::keys::press(key, modifiers))
            .collect();
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                keys = Some(ui.input_mut(|input| take_keys(input, true)));
            });
            output.textures_delta.clear();
            keys.expect("keys were read")
        };
        let plain = take(egui::Modifiers::NONE);
        assert_eq!(plain.step, 2 - 8);
        assert!(plain.home && plain.end && plain.enter && plain.escape);
        for modifiers in [egui::Modifiers::SHIFT, egui::Modifiers::ALT] {
            let held = take(modifiers);
            assert_eq!(held.step, 0, "{modifiers:?}");
            assert!(
                !(held.home || held.end || held.enter || held.escape),
                "{modifiers:?}"
            );
        }
    }
}
