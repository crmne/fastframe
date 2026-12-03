//! A combobox: a text field that filters a list of options as you type,
//! for one value or several shown as tags, as gpui-kit's `Combobox`.
//!
//! It stays apart from the [`Picker`](crate::Picker), as SwiftUI keeps a
//! text field with suggestions apart from its picker, but looks like a
//! picker drawn with [`picker_styles::Menu`](crate::picker_styles::Menu):
//! it paints its field and list with that style's code.

use std::borrow::Cow;

use egui::{
    CornerRadius, FontId, Key, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, WidgetText, pos2, vec2,
};

use crate::keys::consume_plain_key;
use crate::picker::list::{self, Entry, Mark, Metrics, Row, Trailing};
use crate::picker::{Options, PickerOption};
use crate::{Size, tokens};

/// Turns typed text into a new value.
type Create<'a, T> = Box<dyn FnMut(&str) -> T + 'a>;

/// The shown options, by index, with the byte ranges of each label that
/// matched.
type Visible = Vec<(usize, Vec<std::ops::Range<usize>>)>;

/// What a combobox is bound to.
enum Binding<'a, T> {
    One(&'a mut Option<T>),
    Many(&'a mut Vec<T>),
}

/// What a combobox remembers between frames.
#[derive(Clone, Debug, Default)]
struct Memory {
    open: bool,
    highlighted: Option<usize>,
    query: String,
    reveal: bool,
}

/// A text field over a list of options that narrows as you type, choosing
/// one value or several. Several show as removable tags in the field, with
/// "+N" for those that do not fit; Backspace in an empty field removes the
/// last. With [`Combobox::create`], typing something that is not an option
/// offers to create it.
///
/// The arrows move through the matches (the field keeps focus and its
/// text), Enter chooses or toggles the highlighted one, Escape closes the
/// list and then clears the text.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, framework: &mut Option<String>, tags: &mut Vec<String>) {
/// use fastframe_ui::Combobox;
///
/// let frameworks = ["Next.js", "SvelteKit", "Nuxt.js", "Remix", "Astro"];
/// ui.add(
///     Combobox::new("framework", framework)
///         .placeholder("Select framework...")
///         .items(frameworks.map(|name| (name.to_owned(), name))),
/// );
/// ui.add(
///     Combobox::multiple("tags", tags)
///         .placeholder("Add tags...")
///         .items(frameworks.map(|name| (name.to_owned(), name)))
///         .create(|text| text.to_owned()),
/// );
/// # }
/// ```
#[must_use = "add it with `ui.add(combobox)`"]
pub struct Combobox<'a, T> {
    id_salt: egui::IdSalt,
    binding: Binding<'a, T>,
    options: Options<'a, T>,
    placeholder: Option<WidgetText>,
    label: Option<Cow<'a, str>>,
    size: Size,
    width: f32,
    menu_max_height: f32,
    cleanable: bool,
    disabled: bool,
    highlight_matches: bool,
    empty: Option<WidgetText>,
    create: Option<Create<'a, T>>,
    max_selected: Option<usize>,
    mixed: Option<&'a mut Vec<T>>,
}

impl<'a, T> std::fmt::Debug for Combobox<'a, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Combobox").finish_non_exhaustive()
    }
}

impl<'a, T: PartialEq + Clone> Combobox<'a, T> {
    /// A combobox choosing one value, `None` until one is chosen.
    pub fn new(id_salt: impl egui::AsIdSalt, value: &'a mut Option<T>) -> Self {
        Self::with_binding(egui::IdSalt::new(id_salt), Binding::One(value))
    }

    /// A combobox choosing any number of values, shown as tags.
    pub fn multiple(id_salt: impl egui::AsIdSalt, values: &'a mut Vec<T>) -> Self {
        Self::with_binding(egui::IdSalt::new(id_salt), Binding::Many(values))
    }

    fn with_binding(id_salt: egui::IdSalt, binding: Binding<'a, T>) -> Self {
        Self {
            id_salt,
            binding,
            options: Options::default(),
            placeholder: None,
            label: None,
            size: Size::Medium,
            width: 240.0,
            menu_max_height: 320.0,
            cleanable: false,
            disabled: false,
            highlight_matches: false,
            empty: None,
            create: None,
            max_selected: None,
            mixed: None,
        }
    }

    /// Adds an option for `value`, labelled `label`.
    pub fn item(mut self, value: T, label: impl Into<WidgetText>) -> Self {
        self.options.push(PickerOption::new(value, label));
        self
    }

    /// Adds an option for each value and label.
    pub fn items<L: Into<WidgetText>>(mut self, items: impl IntoIterator<Item = (T, L)>) -> Self {
        for (value, label) in items {
            self.options.push(PickerOption::new(value, label));
        }
        self
    }

    /// Adds an option built with [`PickerOption`], for an icon or a disabled
    /// option.
    pub fn entry(mut self, item: PickerOption<'a, T>) -> Self {
        self.options.push(item);
        self
    }

    /// Adds a group of options under a heading.
    pub fn group(
        mut self,
        heading: impl Into<WidgetText>,
        items: impl IntoIterator<Item = PickerOption<'a, T>>,
    ) -> Self {
        self.options.group(heading, items);
        self
    }

    /// What the field says while empty, instead of "Please select".
    pub fn placeholder(mut self, placeholder: impl Into<WidgetText>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// The name assistive technology reads, instead of the placeholder.
    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// How large it draws. Medium by default.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// The field's width, 240 points by default. The list is as wide.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// The list's greatest height before it scrolls, instead of 320 points.
    pub fn menu_max_height(mut self, height: f32) -> Self {
        self.menu_max_height = height;
        self
    }

    /// Shows a clear button at the end while something is chosen.
    pub fn cleanable(mut self, cleanable: bool) -> Self {
        self.cleanable = cleanable;
        self
    }

    /// Shows it dimmed and keeps it from opening.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draws the typed text inside each option in the highlight colour.
    pub fn highlight_matches(mut self, highlight: bool) -> Self {
        self.highlight_matches = highlight;
        self
    }

    /// What the list says when nothing matches, instead of an empty inbox.
    pub fn empty_text(mut self, text: impl Into<WidgetText>) -> Self {
        self.empty = Some(text.into());
        self
    }

    /// Offers to create what was typed when it is not an option: `create`
    /// turns the text into a value, which is chosen. Add it to the options
    /// you pass next frame.
    pub fn create(mut self, create: impl FnMut(&str) -> T + 'a) -> Self {
        self.create = Some(Box::new(create));
        self
    }

    /// The most values a multiple combobox takes; past it, the other
    /// options are disabled.
    pub fn max_selected(mut self, max: usize) -> Self {
        self.max_selected = Some(max);
        self
    }

    /// Values chosen for only some of several things (a playlist holding
    /// some of the selected songs): they show a dash, and choosing one
    /// moves it from `mixed` into the values.
    pub fn mixed(mut self, mixed: &'a mut Vec<T>) -> Self {
        self.mixed = Some(mixed);
        self
    }
}

/// A chosen value's tag: its geometry for a size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TagMetrics {
    pub(crate) height: f32,
    pub(crate) text_size: f32,
    pub(crate) padding: f32,
    pub(crate) close: f32,
}

/// A tag's geometry: gpui-kit's badge of a selected item, extra-small text
/// in a bordered chip with a small close button.
pub(crate) fn tag_metrics(size: Size) -> TagMetrics {
    match size {
        Size::XSmall => TagMetrics {
            height: 16.0,
            text_size: 10.0,
            padding: 4.0,
            close: 12.0,
        },
        Size::Small => TagMetrics {
            height: 18.0,
            text_size: 12.0,
            padding: 4.0,
            close: 14.0,
        },
        Size::Medium => TagMetrics {
            height: 22.0,
            text_size: 12.0,
            padding: 6.0,
            close: 16.0,
        },
        Size::Large => TagMetrics {
            height: 28.0,
            text_size: 14.0,
            padding: 8.0,
            close: 18.0,
        },
    }
}

/// How many tags of `widths` fit in `room`, `gap` apart, leaving `rest`
/// for the "+N" count when some do not fit. At least one shows.
pub(crate) fn tags_that_fit(widths: &[f32], gap: f32, room: f32, rest: f32) -> usize {
    let total: f32 = widths.iter().sum::<f32>() + gap * widths.len() as f32;
    if total <= room {
        return widths.len();
    }
    let mut used = 0.0;
    let mut count = 0;
    for width in widths {
        if used + width + gap + rest > room {
            break;
        }
        used += width + gap;
        count += 1;
    }
    count.max(1).min(widths.len())
}

/// Toggles `value` among `values`: removes it if there, otherwise adds it
/// when fewer than `max` are chosen. Returns whether anything changed.
pub(crate) fn toggle<T: PartialEq>(values: &mut Vec<T>, value: T, max: Option<usize>) -> bool {
    if let Some(at) = values.iter().position(|chosen| *chosen == value) {
        values.remove(at);
        true
    } else if max.is_none_or(|max| values.len() < max) {
        values.push(value);
        true
    } else {
        false
    }
}

/// The options `query` matches, and whether to offer creating it: when
/// creating is on and the text is not already an option's label.
fn rows<T>(options: &Options<'_, T>, query: &str, can_create: bool) -> (Visible, bool) {
    let visible = options.filter(query);
    let typed = query.trim();
    let offer = can_create
        && !typed.is_empty()
        && !options
            .items
            .iter()
            .any(|item| item.label.text().to_lowercase() == typed.to_lowercase());
    (visible, offer)
}

/// Chooses the `row`th shown row: sets the value of a single combobox and
/// closes it, toggles one of several (moving a mixed one into the values),
/// or creates what was typed. Returns whether the values changed.
fn apply<T: PartialEq + Clone>(
    this: &mut Combobox<'_, T>,
    row: usize,
    memory: &mut Memory,
) -> bool {
    let (visible, offer) = rows(&this.options, &memory.query, this.create.is_some());
    let mut created = false;
    let value = if let Some((index, _)) = visible.get(row) {
        let item = &this.options.items[*index];
        if item.disabled {
            return false;
        }
        item.value.clone()
    } else if offer && row == visible.len() {
        let text = memory.query.trim().to_owned();
        let Some(create) = this.create.as_mut() else {
            return false;
        };
        created = true;
        create(&text)
    } else {
        return false;
    };
    match &mut this.binding {
        Binding::One(chosen) => {
            **chosen = Some(value);
            memory.query.clear();
            memory.open = false;
            memory.highlighted = None;
            true
        }
        Binding::Many(values) => {
            let changed = if let Some(mixed) = this.mixed.as_mut()
                && let Some(at) = mixed.iter().position(|item| *item == value)
            {
                mixed.remove(at);
                if !values.contains(&value) {
                    values.push(value);
                }
                true
            } else {
                toggle(values, value, this.max_selected)
            };
            if created {
                memory.query.clear();
                memory.highlighted = None;
            }
            changed
        }
    }
}

impl<T: PartialEq + Clone> egui::Widget for Combobox<'_, T> {
    fn ui(mut self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        let id = ui.make_persistent_id(self.id_salt);
        let field_id = id.with("field");
        let popup_id = id.with("popup");
        let list_id = id.with("list");
        let size = self.size;
        let enabled = ui.is_enabled() && !self.disabled;
        let multiple = matches!(self.binding, Binding::Many(_));
        let mut memory: Memory = ui.data(|data| data.get_temp(id)).unwrap_or_default();
        if !enabled {
            memory.open = false;
        }
        let height = list::input_height(ui.ctx(), size);
        let padding = list::input_padding(ui.ctx(), size);
        let caret = crate::picker::menu::caret_size(size);
        let text_size = list::text_size(ui.ctx(), size);
        let rect = ui
            .allocate_exact_size(vec2(self.width, height), Sense::hover())
            .0;
        let placeholder = self
            .placeholder
            .clone()
            .unwrap_or_else(|| "Please select".into());
        let mut changed = false;

        let is_chosen = |binding: &Binding<'_, T>, value: &T| match binding {
            Binding::One(chosen) => chosen.as_ref() == Some(value),
            Binding::Many(values) => values.contains(value),
        };
        let chosen_count = match &self.binding {
            Binding::One(chosen) => usize::from(chosen.is_some()),
            Binding::Many(values) => values.len(),
        };
        let max_selected = self.max_selected;
        let full = move |count: usize| multiple && max_selected.is_some_and(|max| count >= max);
        let can_create = self.create.is_some();
        let (visible, offer) = rows(&self.options, &memory.query, can_create);
        let enabled_rows: Vec<bool> = visible
            .iter()
            .map(|(index, _)| {
                let item = &self.options.items[*index];
                !item.disabled && (!full(chosen_count) || is_chosen(&self.binding, &item.value))
            })
            .chain(offer.then_some(true))
            .collect();

        // Keys, before the text field sees them.
        let field_focused = ui.memory(|memory| memory.has_focus(field_id));
        let mut choose: Option<usize> = None;
        let mut close = false;
        let mut open = false;
        let mut remove_last = false;
        if enabled && field_focused {
            let keys = ui.input_mut(|input| list::take_keys(input, false));
            if keys.step != 0 {
                if memory.open {
                    memory.highlighted = list::step(&enabled_rows, memory.highlighted, keys.step);
                    memory.reveal = true;
                } else {
                    open = true;
                }
            }
            if keys.enter && memory.open {
                choose = memory.highlighted;
            }
            if keys.escape {
                if memory.open {
                    close = true;
                } else {
                    memory.query.clear();
                }
            }
            if keys.tab {
                close = true;
            }
            if multiple && memory.query.is_empty() && chosen_count > 0 {
                remove_last = ui.input_mut(|input| consume_plain_key(input, Key::Backspace));
            }
        }

        // The box behind everything: a click anywhere focuses the field.
        let background = ui.interact(
            rect,
            id,
            if enabled {
                Sense::CLICK
            } else {
                Sense::hover()
            },
        );
        if background.clicked() {
            ui.memory_mut(|memory| memory.request_focus(field_id));
            open = !memory.open;
            close = memory.open;
        }
        let look =
            crate::picker::menu::trigger_look(&theme, memory.open || field_focused, !enabled);
        if ui.is_rect_visible(rect) {
            crate::picker::menu::paint_trigger_box(ui, rect, &look, field_focused, &theme);
        }

        // The end: a clear button while something is chosen, else a chevron.
        let trailing_center = pos2(rect.right() - padding - caret / 2.0, rect.center().y);
        let show_clear = self.cleanable && chosen_count > 0 && enabled;
        if show_clear {
            let clear = crate::picker::menu::clear_button(
                ui,
                id.with("clear"),
                trailing_center,
                look.icon,
                theme.foreground,
            );
            if clear.clicked() {
                match &mut self.binding {
                    Binding::One(chosen) => **chosen = None,
                    Binding::Many(values) => values.clear(),
                }
                memory.query.clear();
                changed = true;
            }
        } else {
            let chevron = ui.interact(
                Rect::from_center_size(trailing_center, Vec2::splat(caret + 4.0)),
                id.with("chevron"),
                if enabled {
                    Sense::CLICK
                } else {
                    Sense::hover()
                },
            );
            if chevron.clicked() {
                ui.memory_mut(|memory| memory.request_focus(field_id));
                open = !memory.open;
                close = memory.open;
            }
            crate::alert::icons::chevron_down(
                ui.painter(),
                Rect::from_center_size(trailing_center, Vec2::splat(caret)),
                look.icon,
            );
        }

        // Tags, for several values.
        let mut left = rect.left() + 1.0 + padding;
        let right = rect.right() - padding - caret - 4.0;
        if let Binding::Many(values) = &mut self.binding {
            let metrics = tag_metrics(size);
            let tag_look = crate::tag::colors(&theme, crate::tag::Colors::Tint(None), false);
            let label_of = |value: &T| {
                self.options
                    .items
                    .iter()
                    .find(|item| item.value == *value)
                    .map(|item| item.label.clone())
                    .unwrap_or_default()
            };
            let galleys: Vec<_> = values
                .iter()
                .map(|value| {
                    crate::bidi::reorder(crate::rich_text::no_wrap(
                        ui,
                        label_of(value),
                        FontId::proportional(metrics.text_size),
                        tag_look.foreground,
                    ))
                })
                .collect();
            let widths: Vec<f32> = galleys
                .iter()
                .map(|galley| (galley.size().x + metrics.padding + 2.0 + metrics.close).ceil())
                .collect();
            let gap = 4.0;
            let count_room = 28.0;
            let shown = tags_that_fit(&widths, gap, (right - left - 48.0).max(0.0), count_room);
            let mut removed = None;
            for (index, galley) in galleys.into_iter().enumerate().take(shown) {
                let width = widths[index].min((right - left).max(0.0));
                let tag = Rect::from_min_size(
                    pos2(left, rect.center().y - metrics.height / 2.0),
                    vec2(width, metrics.height),
                );
                let painter = ui.painter_at(rect);
                painter.rect(
                    tag,
                    CornerRadius::from(theme.shape.radius / 2.0),
                    tag_look.fill,
                    Stroke::new(1.0, theme.border),
                    StrokeKind::Inside,
                );
                let text_pos = pos2(
                    tag.left() + metrics.padding,
                    crate::paint::text_top(ui.ctx(), tag.center().y, &galley),
                );
                painter.with_clip_rect(tag.shrink(1.0)).galley(
                    text_pos.round(),
                    galley,
                    tag_look.foreground,
                );
                let close_rect = Rect::from_min_size(
                    pos2(
                        tag.right() - metrics.close - 1.0,
                        tag.center().y - metrics.close / 2.0,
                    ),
                    Vec2::splat(metrics.close),
                );
                let close_response = ui.interact(
                    close_rect,
                    id.with(("remove", index)),
                    if enabled {
                        Sense::CLICK
                    } else {
                        Sense::hover()
                    },
                );
                if close_response.hovered() {
                    painter.rect_filled(
                        close_rect.shrink(1.0),
                        CornerRadius::from(theme.shape.radius / 2.0),
                        theme.accent,
                    );
                }
                crate::alert::icons::x(
                    &painter,
                    close_rect.shrink(metrics.close * 0.2),
                    tag_look.foreground,
                );
                if close_response.clicked() {
                    removed = Some(index);
                }
                left = tag.right() + gap;
            }
            if shown < values.len() {
                let more = ui.painter().layout_no_wrap(
                    format!("+{}", values.len() - shown),
                    theme.shape.type_scale.caption.font_id(ui.ctx()),
                    theme.muted_foreground,
                );
                let position = pos2(left, rect.center().y - more.size().y / 2.0);
                left += more.size().x + gap;
                ui.painter().galley(
                    egui::emath::GuiRounding::round_to_pixels(
                        position,
                        ui.painter().pixels_per_point(),
                    ),
                    more,
                    theme.muted_foreground,
                );
            }
            if remove_last {
                removed = Some(values.len() - 1);
            }
            if let Some(index) = removed {
                values.remove(index);
                changed = true;
                ui.memory_mut(|memory| memory.request_focus(field_id));
            }
        }

        // The text field.
        let (hint, hint_color) = match &self.binding {
            Binding::One(Some(value)) => (
                self.options
                    .items
                    .iter()
                    .find(|item| item.value == *value)
                    .map_or_else(|| placeholder.clone(), |item| item.label.clone()),
                if memory.open {
                    look.placeholder
                } else {
                    look.foreground
                },
            ),
            Binding::Many(values) if !values.is_empty() => {
                (WidgetText::default(), look.placeholder)
            }
            _ => (placeholder.clone(), look.placeholder),
        };
        // One line of the font, its capitals centred (`paint::line_rect`).
        let field_rect = crate::paint::line_rect(
            ui.ctx(),
            rect.center().y,
            &FontId::proportional(text_size),
            egui::Rangef::new(left, right.max(left)),
        );
        let line = field_rect.height();
        let before = memory.query.clone();
        // A child that takes no room in the row it sits in: a scope here
        // would move the row's cursor and step every later widget down.
        let mut field_ui = ui.new_child(egui::UiBuilder::new().max_rect(field_rect).layout(
            egui::Layout::centered_and_justified(egui::Direction::TopDown),
        ));
        if !enabled {
            field_ui.disable();
        }
        // One line tall, not egui's 20-point control height, so the field
        // stays inside the trigger, with the text in the middle of it.
        field_ui.spacing_mut().interact_size.y = line;
        // Laid out as the text typed into it and `paint::line_rect` are,
        // on the line's baseline, not centred in egui's rounded row.
        field_ui.style_mut().override_text_valign = Some(egui::Align::BOTTOM);
        let field = field_ui.add(
            egui::TextEdit::singleline(&mut memory.query)
                .id(field_id)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .font(FontId::proportional(text_size))
                .text_color(look.foreground)
                .hint_text(crate::rich_text::widget_text(
                    &field_ui,
                    hint,
                    FontId::proportional(text_size),
                    hint_color,
                ))
                .desired_width(field_rect.width())
                .event_filter(egui::EventFilter {
                    tab: false,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                })
                .align(egui::Align2::LEFT_CENTER),
        );
        if memory.query != before {
            open = true;
            memory.highlighted = None;
        }
        if field.clicked() && !memory.open {
            open = true;
        }

        // Choosing, from the keyboard or a click in the list.
        if let Some(row) = choose
            && apply(&mut self, row, &mut memory)
        {
            changed = true;
        }

        if memory.open && list::pressed_outside(ui.ctx(), popup_id, rect) {
            close = true;
        }
        if memory.open
            && let Some(focused) = ui.memory(|memory| memory.focused())
            && focused != field_id
        {
            close = true;
        }
        if close {
            memory.open = false;
            memory.highlighted = None;
        } else if open && enabled {
            memory.open = true;
        }
        if memory.open && memory.highlighted.is_none() {
            let (visible, offer) = rows(&self.options, &memory.query, can_create);
            let count = chosen_count;
            let binding = &self.binding;
            memory.highlighted = visible
                .iter()
                .position(|(index, _)| {
                    let item = &self.options.items[*index];
                    !item.disabled && (!full(count) || is_chosen(binding, &item.value))
                })
                .or((offer && visible.is_empty()).then_some(0));
            memory.reveal = true;
        }

        // Accessibility: an editable combo box, its value the choice.
        let name = self
            .label
            .clone()
            .unwrap_or_else(|| Cow::Owned(placeholder.text().to_owned()));
        let expanded = memory.open;
        let (visible, offer) = rows(&self.options, &memory.query, can_create);
        let active = memory
            .highlighted
            .and_then(|row| visible.get(row))
            .map(|(index, _)| list::row_id(list_id, *index));
        ui.ctx().accesskit_node_builder(field_id, |node| {
            node.set_role(Role::EditableComboBox);
            node.set_label(&*name);
            node.set_expanded(expanded);
            if let Some(active) = active {
                node.set_active_descendant(active.accesskit_id());
            }
        });

        if memory.open {
            let dropdown = list::Dropdown {
                id: popup_id,
                anchor: rect,
                width: rect.width(),
                padding: list::PADDING,
            };
            let metrics = Metrics::dropdown(&theme, size);
            let query = memory.query.trim().to_owned();
            let create_label = WidgetText::from(format!("Create \"{query}\""));
            let options = &self.options;
            let binding = &self.binding;
            let mixed = self.mixed.as_deref();
            let count = chosen_count;
            let max = self.max_selected;
            let highlight_matches = self.highlight_matches;
            let empty = self.empty.clone();
            let output = list::show(ui, &dropdown, |ui| {
                if visible.is_empty() && !offer {
                    list::empty(ui, empty.as_ref());
                    return None;
                }
                let mut entries = options.entries(
                    &visible,
                    highlight_matches,
                    |index| {
                        let value = &options.items[index].value;
                        let on = is_chosen(binding, value);
                        let mark = if on {
                            Mark::Check
                        } else if mixed.is_some_and(|mixed| mixed.contains(value)) {
                            Mark::Mixed
                        } else {
                            Mark::None
                        };
                        (Trailing::Mark(mark), on)
                    },
                    |index| {
                        let full = multiple && max.is_some_and(|max| count >= max);
                        full && !is_chosen(binding, &options.items[index].value)
                    },
                );
                if offer {
                    entries.push(Entry::Row(Row {
                        key: usize::MAX,
                        label: &create_label,
                        icon: None,
                        disabled: false,
                        trailing: Trailing::Nothing,
                        matches: Vec::new(),
                        selected: false,
                    }));
                }
                let output = list::rows(
                    ui,
                    list_id,
                    entries,
                    metrics,
                    memory.highlighted,
                    memory.reveal,
                    self.menu_max_height,
                );
                memory.reveal = false;
                if let Some(hovered) = output.hovered
                    && ui.input(|input| input.pointer.is_moving())
                {
                    memory.highlighted = Some(hovered);
                }
                output.clicked
            });
            if let Some(Some(row)) = output {
                if apply(&mut self, row, &mut memory) {
                    changed = true;
                }
                if multiple {
                    ui.memory_mut(|memory| memory.request_focus(field_id));
                }
            }
        } else {
            list::closed(ui.ctx(), popup_id);
        }

        ui.data_mut(|data| data.insert_temp(id, memory));
        let mut response = field.union(background);
        // The trigger is the space it took; the text inside may sit a half
        // point higher to centre its capitals.
        response.rect = rect;
        response.widget_info(|| WidgetInfo::labeled(Role::EditableComboBox, enabled, &name));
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
    fn tags_fit_until_the_room_runs_out_and_one_always_shows() {
        assert_eq!(tags_that_fit(&[40.0, 40.0], 4.0, 100.0, 28.0), 2);
        assert_eq!(tags_that_fit(&[40.0, 40.0, 40.0], 4.0, 100.0, 28.0), 1);
        assert_eq!(tags_that_fit(&[200.0], 4.0, 100.0, 28.0), 1);
        assert_eq!(tags_that_fit(&[], 4.0, 100.0, 28.0), 0);
    }

    #[test]
    fn toggling_adds_and_removes_up_to_the_maximum() {
        let mut values = vec![1];
        assert!(toggle(&mut values, 2, Some(2)));
        assert_eq!(values, vec![1, 2]);
        assert!(!toggle(&mut values, 3, Some(2)));
        assert!(toggle(&mut values, 1, Some(2)));
        assert_eq!(values, vec![2]);
        assert!(toggle(&mut values, 3, None));
        assert_eq!(values, vec![2, 3]);
    }

    #[test]
    fn a_combobox_is_as_tall_as_an_input() {
        let mut heights = Vec::new();
        crate::test_ui(|ui| {
            let mut value: Option<i32> = None;
            let mut values: Vec<i32> = vec![1, 2];
            heights.push(
                Combobox::new("one", &mut value)
                    .item(1, "One")
                    .ui(ui)
                    .rect
                    .height(),
            );
            heights.push(
                Combobox::multiple("many", &mut values)
                    .item(1, "One")
                    .item(2, "Two")
                    .size(Size::Small)
                    .ui(ui)
                    .rect
                    .height(),
            );
        });
        assert_eq!(heights, vec![36.0, 32.0]);
    }

    #[test]
    fn typing_then_enter_chooses_and_backspace_removes_the_last_tag() {
        let ctx = egui::Context::default();
        let mut values: Vec<&str> = vec!["svelte"];
        let run = |events: Vec<egui::Event>, values: &mut Vec<&'static str>| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                ui.add(
                    Combobox::multiple("frameworks", values)
                        .item("next", "Next.js")
                        .item("svelte", "SvelteKit")
                        .item("nuxt", "Nuxt.js"),
                );
                let field = ui
                    .make_persistent_id(egui::IdSalt::new("frameworks"))
                    .with("field");
                ui.memory_mut(|memory| memory.request_focus(field));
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
        run(vec![], &mut values);
        run(vec![egui::Event::Text("nu".into())], &mut values);
        run(vec![key(Key::Enter)], &mut values);
        assert_eq!(values, vec!["svelte", "nuxt"]);
        // Clear the text, then Backspace in the empty field takes a tag.
        for _ in 0..2 {
            run(vec![key(Key::Backspace)], &mut values);
        }
        run(vec![key(Key::Backspace)], &mut values);
        assert_eq!(values, vec!["svelte"]);
    }

    #[test]
    fn comboboxes_in_a_row_leave_the_row_where_it_was() {
        let mut values: [Option<&str>; 4] = [None; 4];
        let mut tops = Vec::new();
        crate::test_ui(|ui| {
            ui.horizontal_wrapped(|ui| {
                for (index, size) in [Size::XSmall, Size::Small, Size::Medium, Size::Large]
                    .into_iter()
                    .enumerate()
                {
                    let combobox = Combobox::new(("size", index), &mut values[index])
                        .placeholder("Fruit")
                        .items([("apple", "Apple")])
                        .size(size)
                        .width(140.0);
                    tops.push(ui.add(combobox).rect.top());
                }
            });
        });
        // A combobox that moved the row's cursor would start each next one
        // lower, like a staircase.
        assert!(tops.iter().all(|top| *top == tops[0]), "one row: {tops:?}");
    }

    #[test]
    fn shift_backspace_in_the_empty_field_keeps_the_tags() {
        let ctx = egui::Context::default();
        let mut values: Vec<&str> = vec!["svelte", "nuxt"];
        let run = |events: Vec<egui::Event>, values: &mut Vec<&'static str>| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                ui.add(
                    Combobox::multiple("strict", values)
                        .item("next", "Next.js")
                        .item("svelte", "SvelteKit")
                        .item("nuxt", "Nuxt.js"),
                );
                let field = ui
                    .make_persistent_id(egui::IdSalt::new("strict"))
                    .with("field");
                ui.memory_mut(|memory| memory.request_focus(field));
            });
            output.textures_delta.clear();
        };
        let press = crate::keys::press;
        run(vec![], &mut values);
        run(vec![], &mut values);
        run(
            vec![press(Key::Backspace, egui::Modifiers::SHIFT)],
            &mut values,
        );
        run(
            vec![press(Key::Backspace, egui::Modifiers::ALT)],
            &mut values,
        );
        assert_eq!(values, vec!["svelte", "nuxt"]);
        run(
            vec![press(Key::Backspace, egui::Modifiers::NONE)],
            &mut values,
        );
        assert_eq!(values, vec!["svelte"]);
    }
}
