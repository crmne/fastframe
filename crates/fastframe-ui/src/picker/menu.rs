//! The [`Menu`](super::picker_styles::Menu) picker: a trigger showing the
//! chosen value, and a popup list of the options, as gpui-kit's `Select`.
//! The trigger's look and list are shared with the
//! [`Combobox`](crate::Combobox).

use egui::{
    Color32, CornerRadius, FontId, Id, Image, Key, Rect, Response, Role, Sense, Stroke, StrokeKind,
    Ui, Vec2, WidgetInfo, pos2, vec2,
};

use super::list::{self, Mark, Metrics, Trailing};
use super::{Picker, PickerConfiguration, PickerState, PickerStyle};
use crate::color::with_opacity;
use crate::keys::consume_plain_key;
use crate::{Size, Tokens, paint, theme};

/// What only a menu needs: the settings for its trigger and list.
pub(super) struct Settings<'a, T> {
    pub(super) placeholder: Option<String>,
    pub(super) label: Option<String>,
    pub(super) searchable: bool,
    pub(super) search_placeholder: Option<String>,
    pub(super) highlight_matches: bool,
    pub(super) empty: Option<String>,
    pub(super) width: Option<f32>,
    pub(super) menu_width: Option<f32>,
    pub(super) menu_max_height: f32,
    pub(super) clear_to: Option<T>,
    pub(super) title_prefix: Option<String>,
    pub(super) icon: Option<Image<'a>>,
}

impl<T> Default for Settings<'_, T> {
    fn default() -> Self {
        Self {
            placeholder: None,
            label: None,
            searchable: false,
            search_placeholder: None,
            highlight_matches: false,
            empty: None,
            width: None,
            menu_width: None,
            menu_max_height: 320.0,
            clear_to: None,
            title_prefix: None,
            icon: None,
        }
    }
}

/// What a menu remembers between frames.
#[derive(Clone, Debug, Default)]
struct Memory {
    open: bool,
    /// The highlighted row, among the shown ones.
    highlighted: Option<usize>,
    query: String,
    /// Scroll the highlighted row into view.
    reveal: bool,
    /// Focus the search field on the next frame.
    focus_search: bool,
}

/// The colours of an input-like trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TriggerLook {
    pub(crate) background: Color32,
    pub(crate) border: Color32,
    pub(crate) foreground: Color32,
    pub(crate) placeholder: Color32,
    pub(crate) icon: Color32,
}

/// The colours of a select or combobox trigger, as gpui-kit's
/// `input_style`: the input background with the input border, the ring's
/// colour while open or focused, and everything at half strength when
/// disabled.
pub(crate) fn trigger_look(theme: &Tokens, active: bool, disabled: bool) -> TriggerLook {
    let look = TriggerLook {
        background: crate::checkbox::input_background(theme),
        border: if active && !disabled {
            theme.ring
        } else {
            theme.input
        },
        foreground: if disabled {
            theme.muted_foreground
        } else {
            theme.foreground
        },
        placeholder: theme.muted_foreground,
        icon: theme.muted_foreground,
    };
    if disabled {
        TriggerLook {
            background: with_opacity(look.background, 0.5),
            border: with_opacity(look.border, 0.5),
            foreground: with_opacity(look.foreground, 0.5),
            placeholder: with_opacity(look.placeholder, 0.5),
            icon: with_opacity(look.icon, 0.5),
        }
    } else {
        look
    }
}

/// Paints a trigger's box and, while it is open or focused, the ring.
pub(crate) fn paint_trigger_box(
    ui: &Ui,
    rect: Rect,
    look: &TriggerLook,
    focused: bool,
    theme: &Tokens,
) {
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::from(theme.shape.radius),
        look.background,
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    if focused {
        paint::focus_ring(painter, rect, theme.shape.radius, theme);
    }
}

/// The side of the chevron at a trigger's end: 12, 14 or 16 points.
pub(crate) fn caret_size(size: Size) -> f32 {
    match size {
        Size::XSmall => 12.0,
        Size::Small => 14.0,
        Size::Medium | Size::Large => 16.0,
    }
}

/// The clear button's hit area and the cross drawn in it: 20 points with
/// a 12-point cross, gpui-kit's extra-small text button.
pub(crate) fn clear_button(
    ui: &mut Ui,
    id: Id,
    center: egui::Pos2,
    color: Color32,
    hover: Color32,
) -> Response {
    let response = clear_hit(ui, id, center);
    paint_clear(ui, &response, center, color, hover);
    response
}

/// The clear button's 20-point hit area, centred on `center`.
fn clear_hit(ui: &mut Ui, id: Id, center: egui::Pos2) -> Response {
    let rect = Rect::from_center_size(center, Vec2::splat(20.0));
    let response = ui.interact(rect, id, Sense::CLICK);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), "Clear"));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The clear button's 12-point cross, in `hover` while hovered.
fn paint_clear(ui: &Ui, response: &Response, center: egui::Pos2, color: Color32, hover: Color32) {
    let color = if response.hovered() { hover } else { color };
    crate::alert::icons::x(
        ui.painter(),
        Rect::from_center_size(center, Vec2::splat(12.0)),
        color,
    );
}

/// Paints a menu's trigger as gpui-kit's select: the input box, the chosen
/// option or the placeholder, and the chevron (or the icon given in its
/// place) unless the clear button shows.
pub(crate) fn paint_trigger(ui: &Ui, trigger: &PickerConfiguration<'_>) {
    let theme = theme(ui.ctx());
    let rect = trigger.rect;
    let size = trigger.size;
    let state = trigger.state;
    let padding = list::input_padding(ui.ctx(), size);
    let caret = caret_size(size);
    let look = trigger_look(&theme, state.open || state.focused, !state.enabled);
    paint_trigger_box(ui, rect, &look, state.keyboard_focused, &theme);
    let right = rect.right() - padding - caret - 4.0;
    let color = if trigger.placeholder {
        look.placeholder
    } else {
        look.foreground
    };
    let galley = list::label_galley(
        ui,
        trigger.label,
        list::text_size(ui.ctx(), size),
        color,
        &[],
        color,
        (right - rect.left() - padding - 1.0).max(0.0),
    );
    let position = pos2(
        rect.left() + 1.0 + padding,
        paint::text_top(ui.ctx(), rect.center().y, &galley),
    );
    ui.painter().galley(
        egui::emath::GuiRounding::round_to_pixels(position, ui.painter().pixels_per_point()),
        galley,
        color,
    );
    if !trigger.clear {
        let icon_rect =
            Rect::from_center_size(trailing_center(ui.ctx(), rect, size), Vec2::splat(caret));
        match trigger.icon {
            Some(icon) => {
                icon.clone()
                    .tint(look.icon)
                    .paint_at(ui, icon_rect.shrink(caret / 8.0));
            }
            None => crate::alert::icons::chevron_down(ui.painter(), icon_rect, look.icon),
        }
    }
}

/// The middle of a trigger's chevron or clear button.
fn trailing_center(ctx: &egui::Context, rect: Rect, size: Size) -> egui::Pos2 {
    pos2(
        rect.right() - list::input_padding(ctx, size) - caret_size(size) / 2.0,
        rect.center().y,
    )
}

/// Locks the arrows and Escape to a focused trigger, so egui does not move
/// focus with them.
pub(crate) fn lock_keys(ui: &Ui, id: Id) {
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            id,
            egui::EventFilter {
                tab: false,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            },
        );
    });
}

/// The search field at the top of a popup: Lucide's search, then the text,
/// over a hairline, as gpui-kit's list search.
pub(crate) fn search_field(
    ui: &mut Ui,
    id: Id,
    query: &mut String,
    placeholder: &str,
    size: Size,
    focus: bool,
) -> Response {
    let theme = theme(ui.ctx());
    let height = list::input_height(ui.ctx(), size);
    let padding = if size == Size::Small { 6.0 } else { 8.0 };
    let text_size = list::text_size(ui.ctx(), size);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let icon_side = caret_size(size);
    let icon = Rect::from_center_size(
        pos2(rect.left() + padding + icon_side / 2.0, rect.center().y),
        Vec2::splat(icon_side),
    );
    list::search(ui.painter(), icon, theme.muted_foreground);
    let left = icon.right() + 6.0;
    // One line of the font, its capitals centred (`paint::line_rect`).
    let field = crate::paint::line_rect(
        ui.ctx(),
        rect.center().y,
        &FontId::proportional(text_size),
        egui::Rangef::new(left, rect.right() - padding),
    );
    // A child that takes no room in the row it sits in, one line tall rather
    // than egui's 20-point control height, with the text in its middle.
    let mut field_ui = ui.new_child(egui::UiBuilder::new().max_rect(field).layout(
        egui::Layout::centered_and_justified(egui::Direction::TopDown),
    ));
    field_ui.spacing_mut().interact_size.y = field.height();
    // Laid out as the text typed into it and `paint::line_rect` are,
    // on the line's baseline, not centred in egui's rounded row.
    field_ui.style_mut().override_text_valign = Some(egui::Align::BOTTOM);
    let response = field_ui.add(
        egui::TextEdit::singleline(query)
            .id(id)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .font(FontId::proportional(text_size))
            .text_color(theme.foreground)
            .hint_text(
                egui::RichText::new(placeholder)
                    .color(theme.muted_foreground)
                    .font(FontId::proportional(text_size)),
            )
            .desired_width(field.width())
            .event_filter(egui::EventFilter {
                tab: false,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            })
            .align(egui::Align2::LEFT_CENTER),
    );
    if focus {
        response.request_focus();
    }
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, theme.border),
    );
    ui.add_space(list::PADDING);
    response
}

/// Draws `picker` as a menu: its trigger, painted by `style`, and while
/// open the list of its options.
#[expect(
    clippy::too_many_lines,
    reason = "one pass of keys, trigger and list, as the Select it was"
)]
pub(super) fn show<T: PartialEq + Clone>(
    picker: Picker<'_, T>,
    ui: &mut Ui,
    style: &dyn PickerStyle,
) -> Response {
    {
        let theme = theme(ui.ctx());
        let id = ui.make_persistent_id(picker.id_salt);
        let popup_id = id.with("popup");
        let search_id = id.with("search");
        let list_id = id.with("list");
        let size = picker.resolved_size(ui.ctx());
        let enabled = ui.is_enabled() && !picker.disabled;
        let mut memory: Memory = ui.data(|data| data.get_temp(id)).unwrap_or_default();
        if !enabled {
            memory.open = false;
        }
        let chosen = picker
            .options
            .items
            .iter()
            .position(|item| item.value == *picker.value);
        let title = chosen.map(|index| {
            let label = &picker.options.items[index].label;
            match &picker.menu.title_prefix {
                Some(prefix) => format!("{prefix}{label}"),
                None => label.clone(),
            }
        });
        let placeholder = picker
            .menu
            .placeholder
            .clone()
            .unwrap_or_else(|| "Please select".to_owned());
        let font = FontId::proportional(list::text_size(ui.ctx(), size));
        let padding = list::input_padding(ui.ctx(), size);
        let caret = caret_size(size);
        let height = list::input_height(ui.ctx(), size);
        let width = picker.menu.width.unwrap_or_else(|| {
            let widest = picker
                .options
                .items
                .iter()
                .map(|item| {
                    let text = match &picker.menu.title_prefix {
                        Some(prefix) => format!("{prefix}{}", item.label),
                        None => item.label.clone(),
                    };
                    ui.painter()
                        .layout_no_wrap(text, font.clone(), theme.foreground)
                        .size()
                        .x
                })
                .chain(std::iter::once(
                    ui.painter()
                        .layout_no_wrap(placeholder.clone(), font.clone(), theme.foreground)
                        .size()
                        .x,
                ))
                .fold(0.0, f32::max);
            (widest + 2.0 * padding + 2.0 + 4.0 + caret)
                .ceil()
                .max(120.0)
        });
        let rect = ui
            .allocate_exact_size(vec2(width, height), Sense::hover())
            .0;

        // The keys, before the trigger turns Enter and Space into clicks
        // and before egui moves focus with the arrows.
        let trigger_focused = ui.memory(|memory| memory.has_focus(id));
        let search_focused = ui.memory(|memory| memory.has_focus(search_id));
        let visible = picker.options.filter(&memory.query);
        let enabled_rows: Vec<bool> = visible
            .iter()
            .map(|(index, _)| !picker.options.items[*index].disabled)
            .collect();
        let mut changed = false;
        let mut confirm: Option<usize> = None;
        let mut close = false;
        let mut open = false;
        if enabled && trigger_focused {
            lock_keys(ui, id);
        }
        if enabled && memory.open && (trigger_focused || search_focused) {
            let keys = ui.input_mut(|input| list::take_keys(input, !picker.menu.searchable));
            if keys.step != 0 || keys.escape {
                list::hold_focus(ui);
            }
            let space =
                trigger_focused && ui.input_mut(|input| consume_plain_key(input, Key::Space));
            if keys.step != 0 {
                memory.highlighted = list::step(&enabled_rows, memory.highlighted, keys.step);
                memory.reveal = true;
            }
            if keys.home {
                memory.highlighted = list::first(&enabled_rows);
                memory.reveal = true;
            }
            if keys.end {
                memory.highlighted = list::last(&enabled_rows);
                memory.reveal = true;
            }
            if (keys.enter || space) && memory.highlighted.is_some() {
                confirm = memory.highlighted;
            }
            if keys.escape {
                close = true;
                ui.memory_mut(|memory| memory.request_focus(id));
            }
            if keys.tab {
                close = true;
            }
            if trigger_focused && !picker.menu.searchable {
                let typed = ui.input_mut(list::take_typed);
                let initials: Vec<Option<char>> = visible
                    .iter()
                    .map(|(index, _)| {
                        let item = &picker.options.items[*index];
                        (!item.disabled)
                            .then(|| list::initial(&item.label))
                            .flatten()
                    })
                    .collect();
                for letter in typed {
                    if let Some(found) =
                        list::next_with_letter(&initials, memory.highlighted, letter)
                    {
                        memory.highlighted = Some(found);
                        memory.reveal = true;
                    }
                }
            }
        } else if enabled && !memory.open && trigger_focused {
            let arrows = ui.input_mut(|input| {
                consume_plain_key(input, Key::ArrowDown) || consume_plain_key(input, Key::ArrowUp)
            });
            if arrows {
                list::hold_focus(ui);
                open = true;
            }
            // A closed select chooses by letter, as a native one does.
            let typed = ui.input_mut(list::take_typed);
            let initials: Vec<Option<char>> = picker
                .options
                .items
                .iter()
                .map(|item| {
                    (!item.disabled)
                        .then(|| list::initial(&item.label))
                        .flatten()
                })
                .collect();
            let mut at = chosen;
            for letter in typed {
                if let Some(found) = list::next_with_letter(&initials, at, letter) {
                    at = Some(found);
                }
            }
            if at != chosen
                && let Some(at) = at
            {
                *picker.value = picker.options.items[at].value.clone();
                changed = true;
            }
        }

        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let mut response = ui.interact(rect, id, sense);
        if response.clicked() {
            if memory.open {
                close = true;
            } else {
                open = true;
            }
        }
        let show_clear = picker.menu.clear_to.is_some() && chosen.is_some();
        let trailing = trailing_center(ui.ctx(), rect, size);
        let clear = (show_clear && enabled).then(|| clear_hit(ui, id.with("clear"), trailing));
        if let Some(clear) = &clear
            && clear.clicked()
            && let Some(empty) = &picker.menu.clear_to
        {
            *picker.value = empty.clone();
            changed = true;
            close = true;
        }

        if let Some((index, _)) = confirm.and_then(|row| visible.get(row))
            && !picker.options.items[*index].disabled
        {
            let item = &picker.options.items[*index];
            if *picker.value != item.value {
                *picker.value = item.value.clone();
                changed = true;
            }
            close = true;
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        if memory.open && list::pressed_outside(ui.ctx(), popup_id, rect) {
            close = true;
        }
        if memory.open
            && let Some(focused) = ui.memory(|memory| memory.focused())
            && focused != id
            && focused != search_id
        {
            close = true;
        }
        if close {
            memory.open = false;
            memory.query.clear();
            memory.highlighted = None;
        } else if open {
            memory.open = true;
            memory.query.clear();
            memory.highlighted = chosen
                .filter(|index| !picker.options.items[*index].disabled)
                .or_else(|| picker.options.items.iter().position(|item| !item.disabled));
            memory.reveal = true;
            memory.focus_search = picker.menu.searchable;
        }

        // Accessibility: a combo box named by its label or placeholder,
        // whose value is the chosen option.
        let name = picker
            .menu
            .label
            .clone()
            .unwrap_or_else(|| placeholder.clone());
        let value = title.clone().unwrap_or_default();
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ComboBox, enabled, &name);
            info.current_text_value = Some(value.clone());
            info
        });
        let expanded = memory.open;
        let active = memory
            .highlighted
            .and_then(|row| visible.get(row))
            .map(|(index, _)| list::row_id(list_id, *index));
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_expanded(expanded);
            if let Some(active) = active {
                node.set_active_descendant(active.accesskit_id());
            }
        });

        if ui.is_rect_visible(rect) {
            let trigger = PickerConfiguration {
                rect,
                id: response.id,
                size,
                tint: picker.tint,
                state: PickerState {
                    hovered: response.hovered(),
                    pressed: response.is_pointer_button_down_on(),
                    selected: false,
                    enabled,
                    focused: response.has_focus(),
                    keyboard_focused: crate::keyboard_focused(&response),
                    open: memory.open,
                },
                selection: 0.0,
                index: chosen.unwrap_or(0),
                count: picker.options.items.len(),
                label: title.as_deref().unwrap_or(&placeholder),
                description: None,
                icon: picker.menu.icon.as_ref(),
                available_width: rect.width(),
                picture_size: picker.picture_size,
                placeholder: title.is_none(),
                clear: clear.is_some(),
                picture: None,
                pictures: None,
            };
            style.paint(ui, &trigger);
            if let Some(clear) = &clear {
                let look = trigger_look(&theme, memory.open || response.has_focus(), !enabled);
                paint_clear(ui, clear, trailing, look.icon, theme.foreground);
            }
        }

        if memory.open {
            let dropdown = list::Dropdown {
                id: popup_id,
                anchor: rect,
                width: picker.menu.menu_width.unwrap_or(rect.width()),
                padding: list::PADDING,
            };
            let searchable = picker.menu.searchable;
            let search_placeholder = picker
                .menu
                .search_placeholder
                .clone()
                .unwrap_or_else(|| "Search...".to_owned());
            let metrics = Metrics::dropdown(&theme, size);
            let highlight_matches = picker.menu.highlight_matches;
            let empty = picker.menu.empty.clone();
            let max_height = picker.menu.menu_max_height;
            let options = &picker.options;
            let value = &*picker.value;
            let output = list::show(ui, &dropdown, |ui| {
                let mut query_changed = false;
                if searchable {
                    let before = memory.query.clone();
                    search_field(
                        ui,
                        search_id,
                        &mut memory.query,
                        &search_placeholder,
                        size,
                        memory.focus_search,
                    );
                    memory.focus_search = false;
                    query_changed = memory.query != before;
                }
                let visible = options.filter(&memory.query);
                if query_changed {
                    memory.highlighted = visible
                        .iter()
                        .position(|(index, _)| !options.items[*index].disabled);
                    memory.reveal = true;
                }
                if visible.is_empty() {
                    list::empty(ui, empty.as_deref());
                    return (None, visible);
                }
                let entries = options.entries(
                    &visible,
                    highlight_matches,
                    |index| {
                        let on = options.items[index].value == *value;
                        (
                            Trailing::Mark(if on { Mark::Check } else { Mark::None }),
                            on,
                        )
                    },
                    |_| false,
                );
                let output = list::rows(
                    ui,
                    list_id,
                    entries,
                    metrics,
                    memory.highlighted,
                    memory.reveal,
                    max_height,
                );
                memory.reveal = false;
                (output.clicked, visible)
            });
            if let Some((Some(row), visible)) = output
                && let Some((index, _)) = visible.get(row)
            {
                let item = &picker.options.items[*index];
                if *picker.value != item.value {
                    *picker.value = item.value.clone();
                    changed = true;
                }
                memory.open = false;
                memory.query.clear();
                memory.highlighted = None;
                ui.memory_mut(|memory| memory.request_focus(id));
            }
        } else {
            list::closed(ui.ctx(), popup_id);
        }

        ui.data_mut(|data| data.insert_temp(id, memory));
        if changed {
            response.mark_changed();
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use egui::Widget as _;

    use super::super::PickerOption;
    use super::*;

    #[test]
    fn a_focused_or_open_trigger_borders_with_the_ring() {
        let theme = Tokens::light();
        assert_eq!(trigger_look(&theme, false, false).border, theme.input);
        assert_eq!(trigger_look(&theme, true, false).border, theme.ring);
        let disabled = trigger_look(&theme, true, true);
        assert_eq!(disabled.border, with_opacity(theme.input, 0.5));
        assert_eq!(
            disabled.foreground,
            with_opacity(theme.muted_foreground, 0.5)
        );
    }

    #[test]
    fn a_menu_is_as_tall_as_an_input() {
        let mut heights = Vec::new();
        crate::test_ui(|ui| {
            let mut value = 1;
            for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                let response = Picker::new(("size", size as u8), &mut value)
                    .item(1, "One")
                    .size(size)
                    .ui(ui);
                heights.push(response.rect.height());
            }
        });
        assert_eq!(heights, vec![24.0, 32.0, 36.0, 40.0]);
    }

    #[test]
    fn a_menu_fits_its_widest_option_unless_given_a_width() {
        let mut widths = Vec::new();
        crate::test_ui(|ui| {
            let mut value = 1;
            widths.push(
                Picker::new("narrow", &mut value)
                    .item(1, "A")
                    .placeholder("A")
                    .ui(ui)
                    .rect
                    .width(),
            );
            widths.push(
                Picker::new("wide", &mut value)
                    .item(1, "A")
                    .width(300.0)
                    .ui(ui)
                    .rect
                    .width(),
            );
        });
        assert_eq!(widths, vec![120.0, 300.0]);
    }

    #[test]
    fn the_keyboard_opens_moves_and_chooses() {
        let ctx = egui::Context::default();
        let mut value = 1;
        let run = |events: Vec<egui::Event>, value: &mut i32| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let response = Picker::new("keys", value)
                    .item(1, "One")
                    .entry(PickerOption::new(2, "Two").disabled(true))
                    .item(3, "Three")
                    .ui(ui);
                response.request_focus();
            });
            output.textures_delta.clear();
        };
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        run(vec![], &mut value);
        run(vec![key(Key::ArrowDown)], &mut value);
        run(vec![key(Key::ArrowDown)], &mut value);
        run(vec![key(Key::Enter)], &mut value);
        assert_eq!(value, 3, "Down skips the disabled option");
        // Typing on the closed select chooses by letter.
        run(vec![egui::Event::Text("o".into())], &mut value);
        assert_eq!(value, 1);
    }

    #[test]
    fn a_select_opens_and_moves_on_plain_arrows_only() {
        let ctx = egui::Context::default();
        let mut value = 1;
        let run = |events: Vec<egui::Event>, value: &mut i32| {
            let mut open = false;
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let response = Picker::new("strict", value)
                    .item(1, "One")
                    .item(3, "Three")
                    .ui(ui);
                if !response.has_focus() {
                    response.request_focus();
                }
                let id = ui.make_persistent_id(egui::IdSalt::new("strict"));
                open = ui
                    .data(|data| data.get_temp::<Memory>(id))
                    .is_some_and(|memory| memory.open);
            });
            output.textures_delta.clear();
            open
        };
        let press = crate::keys::press;
        run(vec![], &mut value);
        run(vec![], &mut value);
        for modifiers in [egui::Modifiers::SHIFT, egui::Modifiers::ALT] {
            run(vec![press(Key::ArrowDown, modifiers)], &mut value);
            assert!(!run(vec![], &mut value), "{modifiers:?}");
        }
        run(
            vec![press(Key::ArrowDown, egui::Modifiers::NONE)],
            &mut value,
        );
        assert!(run(vec![], &mut value));
        // Shift or Alt and an arrow leave the highlight on One.
        run(
            vec![press(Key::ArrowDown, egui::Modifiers::SHIFT)],
            &mut value,
        );
        run(
            vec![press(Key::ArrowDown, egui::Modifiers::ALT)],
            &mut value,
        );
        run(vec![press(Key::Enter, egui::Modifiers::NONE)], &mut value);
        assert_eq!(value, 1);
    }
}
