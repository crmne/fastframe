//! A select: a trigger showing the chosen value, and a popup list of the
//! options, as gpui-kit's `Select`.

use egui::{
    Color32, CornerRadius, FontId, Id, Image, Key, Modifiers, Rect, Response, Role, Sense, Stroke,
    StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use crate::color::with_opacity;
use crate::{Size, Theme, paint, theme};

pub(crate) mod list;

use list::{Entry, Mark, Metrics, Row, Trailing};

/// An option of a [`Select`] or a [`Combobox`](crate::Combobox): the value
/// it stands for, the label it shows and, optionally, an icon.
#[must_use = "add it to a select with `.entry(item)` or `.group(...)`"]
pub struct SelectItem<'a, T> {
    pub(crate) value: T,
    pub(crate) label: String,
    pub(crate) icon: Option<Image<'a>>,
    pub(crate) disabled: bool,
    pub(crate) group: Option<usize>,
}

impl<'a, T> SelectItem<'a, T> {
    /// An option for `value`, labelled `label`.
    pub fn new(value: T, label: impl Into<String>) -> Self {
        Self {
            value,
            label: label.into(),
            icon: None,
            disabled: false,
            group: None,
        }
    }

    /// An icon before the label, tinted with the text.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Shows the option dimmed and keeps it from being chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// The options of a select or combobox and the groups they fall in.
pub(crate) struct Options<'a, T> {
    pub(crate) items: Vec<SelectItem<'a, T>>,
    pub(crate) groups: Vec<String>,
}

impl<T> Default for Options<'_, T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            groups: Vec::new(),
        }
    }
}

impl<'a, T> Options<'a, T> {
    pub(crate) fn push(&mut self, item: SelectItem<'a, T>) {
        self.items.push(item);
    }

    pub(crate) fn group(
        &mut self,
        heading: impl Into<String>,
        items: impl IntoIterator<Item = SelectItem<'a, T>>,
    ) {
        let group = self.groups.len();
        self.groups.push(heading.into());
        for mut item in items {
            item.group = Some(group);
            self.items.push(item);
        }
    }

    /// The options `query` matches, by case-insensitive substring, with
    /// the byte ranges of each label that matched.
    pub(crate) fn filter(&self, query: &str) -> Vec<(usize, Vec<std::ops::Range<usize>>)> {
        filter_labels(self.items.iter().map(|item| item.label.as_str()), query)
    }

    /// The list entries for the `visible` options: a heading where a group
    /// starts, then its rows.
    pub(crate) fn entries<'r>(
        &'r self,
        visible: &'r [(usize, Vec<std::ops::Range<usize>>)],
        highlight_matches: bool,
        mut mark: impl FnMut(usize) -> (Trailing, bool),
        mut disabled: impl FnMut(usize) -> bool,
    ) -> Vec<Entry<'r>> {
        let mut entries = Vec::new();
        let mut group = None;
        for (index, ranges) in visible {
            let item = &self.items[*index];
            if item.group != group {
                group = item.group;
                if let Some(heading) = group.and_then(|group| self.groups.get(group)) {
                    entries.push(Entry::Heading(heading));
                }
            }
            let (trailing, selected) = mark(*index);
            entries.push(Entry::Row(Row {
                key: *index,
                label: &item.label,
                icon: item.icon.clone(),
                disabled: item.disabled || disabled(*index),
                trailing,
                matches: if highlight_matches {
                    ranges.clone()
                } else {
                    Vec::new()
                },
                selected,
            }));
        }
        entries
    }
}

/// The labels `query` matches, as indices and matched byte ranges.
pub(crate) fn filter_labels<'l>(
    labels: impl Iterator<Item = &'l str>,
    query: &str,
) -> Vec<(usize, Vec<std::ops::Range<usize>>)> {
    labels
        .enumerate()
        .filter_map(|(index, label)| {
            list::substring_matches(label, query).map(|ranges| (index, ranges))
        })
        .collect()
}

/// What a select remembers between frames.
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

/// A select: a trigger showing the chosen value, and a popup list of the
/// options with groups, disabled options, an optional search field and
/// keyboard control. Bound to a value of any type that compares and
/// clones; the select changes it when an option is chosen.
///
/// The keyboard opens it with Space, Enter or the arrows, moves through
/// the options with the arrows, Home and End, jumps to an option by its
/// first letter, chooses with Enter or Space and closes with Escape,
/// handing focus back to the trigger. Typing on a closed select chooses
/// the next option starting with that letter, as a native select does.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, language: &mut Option<&'static str>) {
/// use fastframe_ui::{Select, SelectItem};
///
/// ui.add(
///     Select::new("language", language)
///         .placeholder("Language")
///         .item(Some("rust"), "Rust")
///         .item(Some("go"), "Go")
///         .entry(SelectItem::new(Some("cobol"), "COBOL").disabled(true))
///         .searchable()
///         .cleanable(),
/// );
/// # }
/// ```
#[must_use = "add it with `ui.add(select)`"]
pub struct Select<'a, T> {
    id_salt: egui::IdSalt,
    value: &'a mut T,
    options: Options<'a, T>,
    placeholder: Option<String>,
    label: Option<String>,
    searchable: bool,
    search_placeholder: Option<String>,
    highlight_matches: bool,
    empty: Option<String>,
    size: Size,
    width: Option<f32>,
    menu_width: Option<f32>,
    menu_max_height: f32,
    clear_to: Option<T>,
    disabled: bool,
    title_prefix: Option<String>,
    icon: Option<Image<'a>>,
}

impl<'a, T: PartialEq + Clone> Select<'a, T> {
    /// A select bound to `value`, with no options yet. `id_salt` tells it
    /// apart from other selects in the same `Ui`.
    pub fn new(id_salt: impl egui::AsIdSalt, value: &'a mut T) -> Self {
        Self {
            id_salt: egui::IdSalt::new(id_salt),
            value,
            options: Options::default(),
            placeholder: None,
            label: None,
            searchable: false,
            search_placeholder: None,
            highlight_matches: false,
            empty: None,
            size: Size::Medium,
            width: None,
            menu_width: None,
            menu_max_height: 320.0,
            clear_to: None,
            disabled: false,
            title_prefix: None,
            icon: None,
        }
    }

    /// Adds an option for `value`, labelled `label`.
    pub fn item(mut self, value: T, label: impl Into<String>) -> Self {
        self.options.push(SelectItem::new(value, label));
        self
    }

    /// Adds an option for each value and label.
    pub fn items<L: Into<String>>(mut self, items: impl IntoIterator<Item = (T, L)>) -> Self {
        for (value, label) in items {
            self.options.push(SelectItem::new(value, label));
        }
        self
    }

    /// Adds an option built with [`SelectItem`], for an icon or a disabled
    /// option.
    pub fn entry(mut self, item: SelectItem<'a, T>) -> Self {
        self.options.push(item);
        self
    }

    /// Adds a group of options under a heading.
    pub fn group(
        mut self,
        heading: impl Into<String>,
        items: impl IntoIterator<Item = SelectItem<'a, T>>,
    ) -> Self {
        self.options.group(heading, items);
        self
    }

    /// What the trigger says while no option holds the value, instead of
    /// "Please select".
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// The name assistive technology reads for the select, instead of the
    /// placeholder.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Puts a search field at the top of the popup that filters the
    /// options as you type.
    pub fn searchable(mut self) -> Self {
        self.searchable = true;
        self
    }

    /// What the search field says while empty, instead of "Search...".
    pub fn search_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.search_placeholder = Some(placeholder.into());
        self
    }

    /// Draws the part of each option that matches the search in the
    /// theme's highlight colour.
    pub fn highlight_matches(mut self) -> Self {
        self.highlight_matches = true;
        self
    }

    /// What the popup says when no option matches, instead of an empty
    /// inbox.
    pub fn empty_text(mut self, text: impl Into<String>) -> Self {
        self.empty = Some(text.into());
        self
    }

    /// How large it draws. Medium by default.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// The small size.
    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    /// The trigger's width, instead of its widest option's.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// The popup's width, instead of the trigger's.
    pub fn menu_width(mut self, width: f32) -> Self {
        self.menu_width = Some(width);
        self
    }

    /// The popup list's greatest height before it scrolls, instead of 320
    /// points.
    pub fn menu_max_height(mut self, height: f32) -> Self {
        self.menu_max_height = height;
        self
    }

    /// Shows the select dimmed and keeps it from opening.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Text before the chosen option's label in the trigger, such as
    /// "Language: ".
    pub fn title_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.title_prefix = Some(prefix.into());
        self
    }

    /// An icon at the trigger's end in place of the chevron.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

impl<T: PartialEq + Clone + Default> Select<'_, T> {
    /// Shows a clear button in place of the chevron while an option is
    /// chosen, which sets the value back to its default (`None` for an
    /// `Option`).
    pub fn cleanable(mut self) -> Self {
        self.clear_to = Some(T::default());
        self
    }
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
pub(crate) fn trigger_look(theme: &Theme, active: bool, disabled: bool) -> TriggerLook {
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
    theme: &Theme,
) {
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::from(theme.radius),
        look.background,
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    if focused {
        paint::focus_ring(painter, rect, theme.radius, theme);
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
    let rect = Rect::from_center_size(center, Vec2::splat(20.0));
    let response = ui.interact(rect, id, Sense::CLICK);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), "Clear"));
    let color = if response.hovered() { hover } else { color };
    crate::alert::icons::x(
        ui.painter(),
        Rect::from_center_size(center, Vec2::splat(12.0)),
        color,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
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
    let height = list::input_height(size);
    let padding = if size == Size::Small { 6.0 } else { 8.0 };
    let text_size = list::text_size(size);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let icon_side = caret_size(size);
    let icon = Rect::from_center_size(
        pos2(rect.left() + padding + icon_side / 2.0, rect.center().y),
        Vec2::splat(icon_side),
    );
    list::search(ui.painter(), icon, theme.muted_foreground);
    let left = icon.right() + 6.0;
    let line = list::line_height(text_size);
    let field = Rect::from_min_max(
        pos2(left, rect.center().y - line / 2.0),
        pos2(rect.right() - padding, rect.center().y + line / 2.0),
    );
    // Centred on the capitals, not egui's text box (`paint::cap_offset`).
    let field = field.translate(vec2(
        0.0,
        -crate::paint::cap_lift(ui.ctx(), &FontId::proportional(text_size)),
    ));
    // A child that takes no room in the row it sits in, one line tall rather
    // than egui's 20-point control height, with the text in its middle.
    let mut field_ui = ui.new_child(egui::UiBuilder::new().max_rect(field).layout(
        egui::Layout::centered_and_justified(egui::Direction::TopDown),
    ));
    field_ui.spacing_mut().interact_size.y = field.height();
    let response = field_ui.add(
        egui::TextEdit::singleline(query)
            .id(id)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .font(FontId::proportional(text_size))
            .text_color(theme.foreground)
            .hint_text(egui::RichText::new(placeholder).color(theme.muted_foreground))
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

impl<T: PartialEq + Clone> egui::Widget for Select<'_, T> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = theme(ui.ctx());
        let id = ui.make_persistent_id(self.id_salt);
        let popup_id = id.with("popup");
        let search_id = id.with("search");
        let list_id = id.with("list");
        let size = self.size;
        let enabled = ui.is_enabled() && !self.disabled;
        let mut memory: Memory = ui.data(|data| data.get_temp(id)).unwrap_or_default();
        if !enabled {
            memory.open = false;
        }
        let chosen = self
            .options
            .items
            .iter()
            .position(|item| item.value == *self.value);
        let title = chosen.map(|index| {
            let label = &self.options.items[index].label;
            match &self.title_prefix {
                Some(prefix) => format!("{prefix}{label}"),
                None => label.clone(),
            }
        });
        let placeholder = self
            .placeholder
            .clone()
            .unwrap_or_else(|| "Please select".to_owned());
        let font = FontId::proportional(list::text_size(size));
        let padding = list::input_padding(size);
        let caret = caret_size(size);
        let height = list::input_height(size);
        let width = self.width.unwrap_or_else(|| {
            let widest = self
                .options
                .items
                .iter()
                .map(|item| {
                    let text = match &self.title_prefix {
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
        let visible = self.options.filter(&memory.query);
        let enabled_rows: Vec<bool> = visible
            .iter()
            .map(|(index, _)| !self.options.items[*index].disabled)
            .collect();
        let mut changed = false;
        let mut confirm: Option<usize> = None;
        let mut close = false;
        let mut open = false;
        if enabled && trigger_focused {
            lock_keys(ui, id);
        }
        if enabled && memory.open && (trigger_focused || search_focused) {
            let keys = ui.input_mut(|input| list::take_keys(input, !self.searchable));
            if keys.step != 0 || keys.escape {
                list::hold_focus(ui);
            }
            let space = trigger_focused
                && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Space));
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
            if trigger_focused && !self.searchable {
                let typed = ui.input_mut(list::take_typed);
                let initials: Vec<Option<char>> = visible
                    .iter()
                    .map(|(index, _)| {
                        let item = &self.options.items[*index];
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
                input.consume_key(Modifiers::NONE, Key::ArrowDown)
                    || input.consume_key(Modifiers::NONE, Key::ArrowUp)
            });
            if arrows {
                list::hold_focus(ui);
                open = true;
            }
            // A closed select chooses by letter, as a native one does.
            let typed = ui.input_mut(list::take_typed);
            let initials: Vec<Option<char>> = self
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
                *self.value = self.options.items[at].value.clone();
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
        let show_clear = self.clear_to.is_some() && chosen.is_some();
        let trailing_center = pos2(rect.right() - padding - caret / 2.0, rect.center().y);
        let look = trigger_look(&theme, memory.open || response.has_focus(), !enabled);
        if show_clear && enabled {
            let clear = clear_button(
                ui,
                id.with("clear"),
                trailing_center,
                look.icon,
                theme.foreground,
            );
            if clear.clicked()
                && let Some(empty) = &self.clear_to
            {
                *self.value = empty.clone();
                changed = true;
                close = true;
            }
        }

        if let Some((index, _)) = confirm.and_then(|row| visible.get(row))
            && !self.options.items[*index].disabled
        {
            let item = &self.options.items[*index];
            if *self.value != item.value {
                *self.value = item.value.clone();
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
                .filter(|index| !self.options.items[*index].disabled)
                .or_else(|| self.options.items.iter().position(|item| !item.disabled));
            memory.reveal = true;
            memory.focus_search = self.searchable;
        }

        // Accessibility: a combo box named by its label or placeholder,
        // whose value is the chosen option.
        let name = self.label.clone().unwrap_or_else(|| placeholder.clone());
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
            let look = trigger_look(&theme, memory.open || response.has_focus(), !enabled);
            paint_trigger_box(ui, rect, &look, response.has_focus(), &theme);
            let right = rect.right() - padding - caret - 4.0;
            let (text, color) = match &title {
                Some(title) => (title.clone(), look.foreground),
                None => (placeholder.clone(), look.placeholder),
            };
            let galley = list::label_galley(
                ui,
                &text,
                list::text_size(size),
                color,
                &[],
                color,
                (right - rect.left() - padding - 1.0).max(0.0),
            );
            let position = pos2(
                rect.left() + 1.0 + padding,
                crate::paint::text_top(ui.ctx(), rect.center().y, &galley),
            );
            ui.painter().galley(position.round(), galley, color);
            if !(show_clear && enabled) {
                let icon_rect = Rect::from_center_size(trailing_center, Vec2::splat(caret));
                match &self.icon {
                    Some(icon) => {
                        icon.clone()
                            .tint(look.icon)
                            .paint_at(ui, icon_rect.shrink(caret / 8.0));
                    }
                    None => crate::alert::icons::chevron_down(ui.painter(), icon_rect, look.icon),
                }
            }
        }

        if memory.open {
            let dropdown = list::Dropdown {
                id: popup_id,
                anchor: rect,
                width: self.menu_width.unwrap_or(rect.width()),
                padding: list::PADDING,
            };
            let searchable = self.searchable;
            let search_placeholder = self
                .search_placeholder
                .clone()
                .unwrap_or_else(|| "Search...".to_owned());
            let metrics = Metrics::dropdown(&theme, size);
            let highlight_matches = self.highlight_matches;
            let empty = self.empty.clone();
            let max_height = self.menu_max_height;
            let options = &self.options;
            let value = &*self.value;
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
                let item = &self.options.items[*index];
                if *self.value != item.value {
                    *self.value = item.value.clone();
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
    use super::*;
    use egui::Widget as _;

    #[test]
    fn a_focused_or_open_trigger_borders_with_the_ring() {
        let theme = Theme::light();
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
    fn options_filter_by_substring_and_keep_their_groups() {
        let mut options = Options::default();
        options.group(
            "Fruit",
            [SelectItem::new(1, "Apple"), SelectItem::new(2, "Banana")],
        );
        options.group("Vegetables", [SelectItem::new(3, "Aubergine")]);
        let visible = options.filter("an");
        assert_eq!(visible, vec![(1, vec![1..3, 3..5])]);
        let all = options.filter("");
        let entries = options.entries(&all, false, |_| (Trailing::Nothing, false), |_| false);
        let headings: Vec<&str> = entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Heading(text) => Some(*text),
                _ => None,
            })
            .collect();
        assert_eq!(headings, vec!["Fruit", "Vegetables"]);
        assert_eq!(entries.len(), 5);
    }

    #[test]
    fn a_select_is_as_tall_as_an_input() {
        let mut heights = Vec::new();
        crate::test_ui(|ui| {
            let mut value = 1;
            for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                let response = Select::new(("size", size as u8), &mut value)
                    .item(1, "One")
                    .size(size)
                    .ui(ui);
                heights.push(response.rect.height());
            }
        });
        assert_eq!(heights, vec![20.0, 24.0, 32.0, 44.0]);
    }

    #[test]
    fn a_select_fits_its_widest_option_unless_given_a_width() {
        let mut widths = Vec::new();
        crate::test_ui(|ui| {
            let mut value = 1;
            widths.push(
                Select::new("narrow", &mut value)
                    .item(1, "A")
                    .placeholder("A")
                    .ui(ui)
                    .rect
                    .width(),
            );
            widths.push(
                Select::new("wide", &mut value)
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
                let response = Select::new("keys", value)
                    .item(1, "One")
                    .entry(SelectItem::new(2, "Two").disabled(true))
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
            modifiers: Modifiers::NONE,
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
}
