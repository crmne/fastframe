//! Selectable lists with sections, search, loading and empty states.

use std::borrow::Cow;

use egui::{
    Align, Color32, CornerRadius, DragAndDrop, Event, Id, Key, Modifiers, Pos2, Rect, Response,
    Role, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, WidgetText, vec2,
};

use crate::color::with_opacity;
use crate::keys::{consume_exact_key, consume_plain_key};
use crate::{Size, Skeleton, Tokens, VirtualList, drag, tokens};

/// A row's place in a [`List`]: its section and its row in that section.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ListIndex {
    /// The section, counting from 0. Always 0 in a list without sections.
    pub section: usize,
    /// The row in its section, counting from 0.
    pub row: usize,
}

impl ListIndex {
    /// Row `row` of section `section`.
    #[must_use]
    pub fn new(section: usize, row: usize) -> Self {
        Self { section, row }
    }
}

/// A titled group of rows in a [`List`].
#[derive(Clone, Debug)]
#[must_use = "give it to `List::sectioned`"]
pub struct ListSection {
    title: WidgetText,
    count: usize,
    footer: Option<WidgetText>,
}

impl ListSection {
    /// A section of `count` rows under `title`. An empty title draws no
    /// header.
    pub fn new(title: impl Into<WidgetText>, count: usize) -> Self {
        Self {
            title: title.into(),
            count,
            footer: None,
        }
    }

    /// A line of muted text after the section's rows.
    pub fn footer(mut self, footer: impl Into<WidgetText>) -> Self {
        self.footer = Some(footer.into());
        self
    }
}

/// What a [`List`] keeps between frames: the selected row, the search
/// text and the row right-clicked last. Keep one per list, in your state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListState {
    /// The selected row.
    pub selected: Option<ListIndex>,
    /// The text in the search field.
    pub query: String,
    /// The row a context menu was opened on, drawn outlined until the
    /// next click.
    pub right_clicked: Option<ListIndex>,
    /// What has been typed for type-ahead, and when.
    typed: (String, f64),
    /// Scroll the selected row into view on the next frame.
    reveal: bool,
}

/// What happened to a [`List`] this frame.
#[derive(Clone, Debug)]
pub struct ListResponse {
    /// The list as a whole.
    pub response: Response,
    /// The row clicked this frame.
    pub clicked: Option<ListIndex>,
    /// The row chosen with Enter or a double click.
    pub activated: Option<ListIndex>,
    /// The row right-clicked this frame, to open a context menu on.
    pub secondary_clicked: Option<ListIndex>,
    /// Whether the selection moved this frame.
    pub selection_changed: bool,
    /// Whether the search text changed: filter the rows again.
    pub query_changed: bool,
    /// Whether Escape was pressed in the list.
    pub cancelled: bool,
    /// Whether the list was scrolled near its end while more rows are to
    /// come: load the next page.
    pub load_more: bool,
    /// The row a [reorderable](List::reorderable) list moved this frame:
    /// move it in your rows too, with [`ListMove::apply`].
    pub moved: Option<ListMove>,
}

/// A row a [reorderable](List::reorderable) list moved, by a drag or by
/// Alt and an arrow key. Rows move within their section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ListMove {
    /// Where the row was.
    pub from: ListIndex,
    /// Where it is now, counted after taking it out.
    pub to: ListIndex,
}

impl ListMove {
    /// Moves the row in `rows`, the rows of its section.
    pub fn apply<T>(self, rows: &mut [T]) {
        let (from, to) = (self.from.row, self.to.row);
        if from >= rows.len() || to >= rows.len() {
            return;
        }
        if from < to {
            rows[from..=to].rotate_left(1);
        } else {
            rows[to..=from].rotate_right(1);
        }
    }

    /// Where the row at `index` is after the move.
    #[must_use]
    pub fn remap(self, index: ListIndex) -> ListIndex {
        if index.section != self.from.section {
            return index;
        }
        let (from, to, row) = (self.from.row, self.to.row, index.row);
        let row = if row == from {
            to
        } else if from < row && row <= to {
            row - 1
        } else if to <= row && row < from {
            row + 1
        } else {
            row
        };
        ListIndex::new(index.section, row)
    }
}

/// The move a drop at `slot`, the gap before row `slot`, makes of row
/// `from`: none when the row lands back on its own edges.
pub(crate) fn drop_move(from: ListIndex, slot: ListIndex) -> Option<ListMove> {
    if slot.section != from.section || slot.row == from.row || slot.row == from.row + 1 {
        return None;
    }
    let to = if slot.row > from.row {
        slot.row - 1
    } else {
        slot.row
    };
    Some(ListMove {
        from,
        to: ListIndex::new(from.section, to),
    })
}

/// What a row's content closure is told about the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListRow {
    /// Which row this is.
    pub index: ListIndex,
    /// Whether it is the selected row.
    pub selected: bool,
    /// Whether the pointer is over it.
    pub hovered: bool,
    /// Whether it is disabled.
    pub disabled: bool,
}

type RowFn<'a, T> = Box<dyn Fn(ListIndex) -> T + 'a>;

/// A list of selectable rows, as gpui-kit's `List`: optional sections with
/// headers and footers, a search field, a loading placeholder, an empty
/// state and a load-more hook for paging. Only the rows in view are laid
/// out.
///
/// The list owns the selection and the search text (in a [`ListState`]);
/// you own the rows. When the search text changes, filter your rows and
/// pass the new counts on the next frame.
///
/// One Tab stop: Up and Down move the selection (wrapping at the ends),
/// Home, End, Page Up and Page Down jump, Enter activates, Escape cancels,
/// and typing jumps to the next row whose [`label`](List::label) starts
/// with the letters typed.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, state: &mut fastframe_ui::ListState) {
/// use fastframe_ui::List;
///
/// let fruits = ["Apple", "Banana", "Cherry"];
/// let response = List::new(state, fruits.len())
///     .label(|index| fruits[index.row].to_owned())
///     .show(ui, |ui, row| {
///         ui.label(fruits[row.index.row]);
///     });
/// if let Some(index) = response.activated {
///     println!("Chose {}", fruits[index.row]);
/// }
/// # }
/// ```
#[must_use = "show it with `.show(ui, |ui, row| ...)`"]
pub struct List<'a> {
    state: &'a mut ListState,
    sections: Vec<ListSection>,
    searchable: bool,
    placeholder: WidgetText,
    loading: bool,
    has_more: bool,
    threshold: usize,
    size: Size,
    selectable: bool,
    reset_on_cancel: bool,
    max_height: Option<f32>,
    reorderable: bool,
    label: Option<RowFn<'a, String>>,
    disabled: Option<RowFn<'a, bool>>,
    accessible_label: Cow<'a, str>,
    salt: egui::IdSalt,
}

impl<'a> std::fmt::Debug for List<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("List").finish_non_exhaustive()
    }
}

impl<'a> List<'a> {
    /// A list of `count` rows without sections.
    pub fn new(state: &'a mut ListState, count: usize) -> Self {
        Self::sectioned(state, vec![ListSection::new("", count)])
    }

    /// A list of rows in titled sections.
    pub fn sectioned(state: &'a mut ListState, sections: Vec<ListSection>) -> Self {
        Self {
            state,
            sections,
            searchable: false,
            placeholder: "Search...".into(),
            loading: false,
            has_more: false,
            threshold: 20,
            size: Size::Medium,
            selectable: true,
            reset_on_cancel: true,
            max_height: None,
            reorderable: false,
            label: None,
            disabled: None,
            accessible_label: Cow::Borrowed(""),
            salt: egui::IdSalt::new("fastframe_list"),
        }
    }

    /// Shows a search field above the rows. Its text is in
    /// [`ListState::query`]; filter your rows when
    /// [`ListResponse::query_changed`] says it changed.
    pub fn searchable(mut self, searchable: bool) -> Self {
        self.searchable = searchable;
        self
    }

    /// The search field's placeholder.
    pub fn search_placeholder(mut self, placeholder: impl Into<WidgetText>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Shows a placeholder of pulsing rows instead of the rows.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Whether more rows are to come. While they are, the list asks for
    /// them ([`ListResponse::load_more`]) when scrolled within
    /// [`load_more_threshold`](Self::load_more_threshold) rows of its end.
    pub fn has_more(mut self, has_more: bool) -> Self {
        self.has_more = has_more;
        self
    }

    /// How close to the end, in rows, the list asks for more (20).
    pub fn load_more_threshold(mut self, rows: usize) -> Self {
        self.threshold = rows;
        self
    }

    /// The search field's size.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Whether rows can be selected (`true`). An unselectable list still
    /// reports clicks.
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// Whether Escape clears the selection (`true`, as gpui-kit's).
    pub fn reset_on_cancel(mut self, reset: bool) -> Self {
        self.reset_on_cancel = reset;
        self
    }

    /// At most this tall, in points; the rows scroll beyond it.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self
    }

    /// Lets the person move rows within their section, like SwiftUI's
    /// `.onMove`: drag a row (the rows part around where it would land,
    /// with a line in the gap, and a ghost of it rides the pointer, as
    /// Spotifast's queue does), or press Alt and Up or Down to move the
    /// selected row. A list with a [`max_height`](Self::max_height)
    /// scrolls while a row is dragged near its edges. The list says what
    /// moved in [`ListResponse::moved`]; move your rows to match.
    pub fn reorderable(mut self, reorderable: bool) -> Self {
        self.reorderable = reorderable;
        self
    }

    /// Each row's text, for type-ahead and screen readers.
    pub fn label(mut self, label: impl Fn(ListIndex) -> String + 'a) -> Self {
        self.label = Some(Box::new(label));
        self
    }

    /// Which rows are disabled: drawn muted, never selected or activated.
    pub fn disabled(mut self, disabled: impl Fn(ListIndex) -> bool + 'a) -> Self {
        self.disabled = Some(Box::new(disabled));
        self
    }

    /// What a screen reader calls the list.
    pub fn accessibility_label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.accessible_label = label.into();
        self
    }

    /// A salt for the list's id, when several share a parent.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.salt = egui::IdSalt::new(salt);
        self
    }

    /// Shows the list, calling `row` to fill each visible row.
    #[allow(
        clippy::too_many_lines,
        reason = "one pass over the list's parts, in drawing order"
    )]
    pub fn show(self, ui: &mut Ui, row: impl FnMut(&mut Ui, ListRow)) -> ListResponse {
        // Top to bottom whatever the caller's layout: the list measures
        // itself by how far it moved the cursor down.
        ui.vertical(|ui| self.show_top_down(ui, row)).inner
    }

    fn show_top_down(self, ui: &mut Ui, mut row: impl FnMut(&mut Ui, ListRow)) -> ListResponse {
        let theme = tokens(ui.ctx());
        let id = ui.make_persistent_id(self.salt);
        let search_id = id.with("search");
        let enabled = ui.is_enabled();
        let counts: Vec<usize> = self.sections.iter().map(|s| s.count).collect();
        let entries = Entries::new(&self.sections);
        let total = entries.items();
        let mut out = Events {
            clicked: None,
            activated: None,
            secondary_clicked: None,
            selection_changed: false,
            query_changed: false,
            cancelled: false,
            load_more: false,
            moved: None,
        };
        let state = self.state;
        // A selection left past the end by a new search counts from the end.
        if let Some(selected) = state.selected
            && ordinal(&counts, selected).is_none()
        {
            state.selected = None;
        }

        // Keys, read before the search field so it does not see the arrows.
        let focused = ui.memory(|memory| memory.has_focus(id) || memory.has_focus(search_id));
        let in_search = ui.memory(|memory| memory.has_focus(search_id));
        if focused && enabled && !self.loading {
            let page = ui
                .data(|data| data.get_temp::<usize>(id.with("page")))
                .unwrap_or(10);
            if self.reorderable
                && let Some(selected) = state.selected
            {
                let (up, down) = ui.input_mut(|input| {
                    (
                        consume_exact_key(input, Modifiers::ALT, Key::ArrowUp),
                        consume_exact_key(input, Modifiers::ALT, Key::ArrowDown),
                    )
                });
                let count = counts.get(selected.section).copied().unwrap_or(0);
                let to = if up {
                    selected.row.checked_sub(1)
                } else if down {
                    Some(selected.row + 1).filter(|&row| row < count)
                } else {
                    None
                };
                if let Some(to) = to {
                    let moved = ListMove {
                        from: selected,
                        to: ListIndex::new(selected.section, to),
                    };
                    out.moved = Some(moved);
                    state.selected = Some(moved.to);
                    state.reveal = true;
                }
            }
            let key = ui.input_mut(|input| {
                [
                    (Key::ArrowUp, Step::Previous),
                    (Key::ArrowDown, Step::Next),
                    (Key::PageUp, Step::PageUp(page)),
                    (Key::PageDown, Step::PageDown(page)),
                    (Key::Home, Step::First),
                    (Key::End, Step::Last),
                ]
                .into_iter()
                .find(|(key, step)| {
                    // Home and End stay with the search field's text.
                    let in_field = matches!(step, Step::First | Step::Last) && in_search;
                    !in_field && consume_plain_key(input, *key)
                })
                .map(|(_, step)| step)
            });
            if let Some(step) = key {
                let current = state.selected.and_then(|index| ordinal(&counts, index));
                if let Some(next) = step_ordinal(current, total, step)
                    && self.selectable
                {
                    let index = from_ordinal(&counts, next);
                    out.selection_changed = state.selected != Some(index);
                    state.selected = Some(index);
                    state.reveal = true;
                }
            }
            if ui.input_mut(|input| consume_plain_key(input, Key::Enter))
                && let Some(selected) = state.selected
                && !self
                    .disabled
                    .as_ref()
                    .is_some_and(|disabled| disabled(selected))
            {
                out.activated = Some(selected);
            }
            if ui.input_mut(|input| consume_plain_key(input, Key::Escape)) {
                out.cancelled = true;
                if self.reset_on_cancel {
                    out.selection_changed = state.selected.is_some();
                    state.selected = None;
                }
            }
            let list_focused = ui.memory(|memory| memory.has_focus(id));
            if list_focused && let Some(label) = &self.label {
                let typed = ui.input(|input| {
                    input
                        .events
                        .iter()
                        .filter_map(|event| match event {
                            Event::Text(text) => Some(text.clone()),
                            _ => None,
                        })
                        .collect::<String>()
                });
                if !typed.is_empty() {
                    let now = ui.input(|input| input.time);
                    if now - state.typed.1 > 1.0 {
                        state.typed.0.clear();
                    }
                    state.typed.0.push_str(&typed);
                    state.typed.1 = now;
                    let current = state.selected.and_then(|index| ordinal(&counts, index));
                    let found = type_ahead(total, current, &state.typed.0, |ordinal| {
                        label(from_ordinal(&counts, ordinal))
                    });
                    if let Some(found) = found
                        && self.selectable
                    {
                        let index = from_ordinal(&counts, found);
                        out.selection_changed = state.selected != Some(index);
                        state.selected = Some(index);
                        state.reveal = true;
                    }
                }
            }
        }

        let top = ui.cursor().min;
        if self.searchable {
            let changed = search_field(
                ui,
                &theme,
                search_id,
                &mut state.query,
                &self.placeholder,
                self.size,
            );
            out.query_changed = changed;
        }

        if self.loading {
            loading_rows(ui);
        } else if total == 0 {
            empty_state(ui, &theme);
        } else {
            let reveal = state.reveal.then_some(()).and(state.selected);
            state.reveal = false;
            let mut list = VirtualList::new(entries.len())
                .measured(theme.shape.metrics.list_row.height)
                .id_salt(id.with("rows"));
            if let Some(height) = self.max_height {
                list = list.max_height(height);
            }
            let mut reorder = self.reorderable.then(|| Reorder::begin(ui, id));
            if reorder
                .as_ref()
                .is_some_and(|reorder| reorder.from.is_some())
            {
                list = list.scrollable(crate::Scrollable::autoscroll_while_dragging);
            }
            if let Some(selected) = reveal
                && let Some(position) = entries.position(selected)
            {
                list = list.scroll_to(position, None);
            }
            let selectable = self.selectable;
            let disabled_of = self.disabled.as_ref();
            let label_of = self.label.as_ref();
            let pointer_pressed = ui.input(|input| input.pointer.primary_pressed());
            let shown = list.show(ui, |ui, position| match entries.at(position) {
                Entry::Header(section) => {
                    section_text(ui, &theme, &self.sections[section].title, true);
                }
                Entry::Footer(section) => {
                    if let Some(footer) = &self.sections[section].footer {
                        section_text(ui, &theme, footer, false);
                    }
                }
                Entry::Item(index) => {
                    let disabled = !enabled || disabled_of.is_some_and(|disabled| disabled(index));
                    let selected = state.selected == Some(index);
                    let outlined = state.right_clicked == Some(index);
                    let shift = reorder
                        .as_mut()
                        .map_or(0.0, |reorder| reorder.shift(ui, id, index));
                    let first_shape = reorder.as_ref().map(|_| crate::paint::shape_count(ui));
                    let response = list_item(
                        ui,
                        &theme,
                        ListItemLook {
                            selected,
                            outlined,
                            disabled,
                            draggable: reorder.is_some(),
                        },
                        |ui, hovered| {
                            row(
                                ui,
                                ListRow {
                                    index,
                                    selected,
                                    hovered,
                                    disabled,
                                },
                            );
                        },
                    );
                    if let Some(first_shape) = first_shape
                        && shift != 0.0
                    {
                        translate_shapes(ui, first_shape, vec2(0.0, shift));
                    }
                    if let Some(reorder) = reorder.as_mut() {
                        reorder.track(ui, id, index, &response, counts[index.section]);
                    }
                    let label = label_of.map(|label| label(index)).unwrap_or_default();
                    response.widget_info(|| {
                        let mut info = WidgetInfo::labeled(Role::ListBoxOption, !disabled, &label);
                        info.selected = Some(selected);
                        info
                    });
                    if disabled {
                        return;
                    }
                    if response.clicked() {
                        out.clicked = Some(index);
                        if selectable {
                            out.selection_changed |= state.selected != Some(index);
                            state.selected = Some(index);
                        }
                        state.right_clicked = None;
                        ui.memory_mut(|memory| memory.request_focus(id));
                    }
                    if response.double_clicked() {
                        out.activated = Some(index);
                    }
                    if response.secondary_clicked() {
                        out.secondary_clicked = Some(index);
                        state.right_clicked = Some(index);
                    } else if pointer_pressed && !response.contains_pointer() && outlined {
                        state.right_clicked = None;
                    }
                }
            });
            ui.data_mut(|data| data.insert_temp(id.with("page"), shown.page_rows));
            if let Some(reorder) = reorder {
                let ended = reorder.end(ui, id, &theme, shown.inner_rect);
                if let Some(moved) = ended.moved {
                    out.moved = Some(moved);
                    if let Some(selected) = state.selected {
                        state.selected = Some(moved.remap(selected));
                    }
                }
                if let Some((from, width)) = ended.ghost {
                    drag::ghost_at_pointer(ui.ctx(), Some(width), |ui| {
                        list_item(ui, &theme, ListItemLook::default(), |ui, _| {
                            row(
                                ui,
                                ListRow {
                                    index: from,
                                    selected: false,
                                    hovered: false,
                                    disabled: false,
                                },
                            );
                        });
                    });
                }
            }
            out.load_more =
                self.has_more && wants_more(shown.drawn.end, entries.len(), self.threshold);
        }

        let rect = Rect::from_min_max(top, egui::pos2(ui.max_rect().right(), ui.cursor().top()));
        let sense = if enabled {
            Sense::focusable_noninteractive()
        } else {
            Sense::hover()
        };
        // Under the rows, so their clicks still reach them.
        let response = ui.interact(rect, id, sense);
        if response.has_focus() {
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    id,
                    egui::EventFilter {
                        tab: false,
                        horizontal_arrows: false,
                        vertical_arrows: true,
                        escape: true,
                    },
                );
            });
        }
        let accessible_label = self.accessible_label.clone();
        response.widget_info(|| WidgetInfo::labeled(Role::ListBox, enabled, &accessible_label));
        ListResponse {
            response,
            clicked: out.clicked,
            activated: out.activated,
            secondary_clicked: out.secondary_clicked,
            selection_changed: out.selection_changed,
            query_changed: out.query_changed,
            cancelled: out.cancelled,
            load_more: out.load_more,
            moved: out.moved,
        }
    }
}

/// Moves what was painted on the `Ui`'s layer since `start` by `offset`,
/// without moving where it was laid out, so a row can part from its
/// neighbours while it keeps its place (and its id) in the list.
fn translate_shapes(ui: &Ui, start: egui::layers::ShapeIdx, offset: Vec2) {
    let layer = ui.layer_id();
    ui.ctx().graphics_mut(|graphics| {
        let list = graphics.entry(layer);
        let end = list.next_idx();
        crate::paint::translate_range(list, start..end, offset);
    });
}

/// A row being dragged to a new place.
#[derive(Clone, Copy, Debug)]
struct ReorderPayload {
    list: Id,
    from: ListIndex,
    width: f32,
}

/// What a reorderable list follows while it draws its rows.
struct Reorder {
    /// The row being dragged, when it is from this list.
    from: Option<ListIndex>,
    width: f32,
    /// Where it would land, from the last frame, for the parting.
    slot: Option<ListIndex>,
    /// Whether the rows are parted or still closing up.
    parted: bool,
    seconds: f32,
    pointer: Option<Pos2>,
    /// The first row this frame below the pointer, and its top.
    found: Option<(ListIndex, f32)>,
    /// The last row drawn in the dragged row's section, and its bottom.
    last: Option<(ListIndex, f32, usize)>,
    /// The largest shift drawn this frame.
    moving: f32,
}

/// What a reorderable list's drag did this frame.
struct ReorderEnd {
    moved: Option<ListMove>,
    /// The dragged row and its width, to draw its ghost.
    ghost: Option<(ListIndex, f32)>,
}

impl Reorder {
    fn begin(ui: &Ui, id: Id) -> Self {
        let payload =
            DragAndDrop::payload::<ReorderPayload>(ui.ctx()).filter(|payload| payload.list == id);
        let (slot, parted) = ui
            .data(|data| data.get_temp::<(Option<ListIndex>, bool)>(id.with("reorder")))
            .unwrap_or_default();
        Self {
            from: payload.as_ref().map(|payload| payload.from),
            width: payload.as_ref().map_or(0.0, |payload| payload.width),
            slot: payload.as_ref().and(slot),
            parted: parted || payload.is_some(),
            seconds: if crate::spinner::reduced_motion(ui) {
                0.0
            } else {
                drag::PARTING_SECONDS
            },
            pointer: ui.ctx().pointer_latest_pos(),
            found: None,
            last: None,
            moving: 0.0,
        }
    }

    /// How far row `index` is drawn from its place: apart from the gap a
    /// dragged row would land in.
    fn shift(&mut self, ui: &Ui, id: Id, index: ListIndex) -> f32 {
        if !self.parted {
            return 0.0;
        }
        let target = match (self.from, self.slot) {
            (Some(from), Some(slot)) if from.section == index.section => {
                if index.row < slot.row {
                    -drag::PARTING
                } else {
                    drag::PARTING
                }
            }
            _ => 0.0,
        };
        let shift = ui.ctx().animate_value_with_time(
            id.with(("reorder-shift", index)),
            target,
            self.seconds,
        );
        self.moving = self.moving.max(shift.abs());
        shift
    }

    /// Notes row `index`, laid out at `response`'s rect, and starts a drag
    /// from it.
    fn track(&mut self, ui: &Ui, id: Id, index: ListIndex, response: &Response, count: usize) {
        if response.drag_started() {
            DragAndDrop::set_payload(
                ui.ctx(),
                ReorderPayload {
                    list: id,
                    from: index,
                    width: response.rect.width(),
                },
            );
            self.from = Some(index);
            self.width = response.rect.width();
            self.parted = true;
        }
        let (Some(from), Some(pointer)) = (self.from, self.pointer) else {
            return;
        };
        if index.section != from.section {
            return;
        }
        let rect = response.rect;
        if self.found.is_none() && pointer.y < rect.center().y {
            self.found = Some((index, rect.top()));
        }
        self.last = Some((index, rect.bottom(), count));
    }

    fn end(self, ui: &Ui, id: Id, theme: &Tokens, viewport: Rect) -> ReorderEnd {
        let mut end = ReorderEnd {
            moved: None,
            ghost: None,
        };
        let over = self
            .pointer
            .is_some_and(|pointer| viewport.contains(pointer));
        let slot = self.from.filter(|_| over).and_then(|_| {
            self.found.or_else(|| {
                self.last
                    .filter(|(index, _, count)| index.row + 1 == *count)
                    .map(|(index, bottom, count)| (ListIndex::new(index.section, count), bottom))
            })
        });
        if let (Some(from), Some((slot, y))) = (self.from, slot) {
            let painter = ui
                .painter()
                .with_clip_rect(viewport.intersect(ui.clip_rect()));
            drag::paint_drop_line(&painter, theme, viewport, y);
            let released = ui.input(|input| input.pointer.any_released());
            if released && DragAndDrop::take_payload::<ReorderPayload>(ui.ctx()).is_some() {
                end.moved = drop_move(from, slot);
            }
        }
        if let Some(from) = self.from
            && DragAndDrop::has_payload_of_type::<ReorderPayload>(ui.ctx())
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            end.ghost = Some((from, self.width));
        }
        let dragging = end.ghost.is_some();
        let parted = dragging || self.moving > 0.01;
        ui.data_mut(|data| {
            data.insert_temp(
                id.with("reorder"),
                (slot.map(|(slot, _)| slot).filter(|_| dragging), parted),
            );
        });
        if parted && !dragging {
            ui.ctx().request_repaint();
        }
        end
    }
}

/// What a list gathers while it is drawn, before it has its response.
struct Events {
    clicked: Option<ListIndex>,
    activated: Option<ListIndex>,
    secondary_clicked: Option<ListIndex>,
    selection_changed: bool,
    query_changed: bool,
    cancelled: bool,
    load_more: bool,
    moved: Option<ListMove>,
}

/// A move of the selection in a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Previous,
    Next,
    First,
    Last,
    PageUp(usize),
    PageDown(usize),
}

/// Where `step` takes the selection at `current` in a list of `len`
/// rows: Up and Down wrap at the ends, as gpui-kit's, and from no
/// selection Down starts at the first row and Up at the last.
pub(crate) fn step_ordinal(current: Option<usize>, len: usize, step: Step) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let last = len - 1;
    let Some(current) = current.map(|current| current.min(last)) else {
        return Some(match step {
            Step::Previous | Step::Last => last,
            _ => 0,
        });
    };
    Some(match step {
        Step::Previous => current.checked_sub(1).unwrap_or(last),
        Step::Next => {
            if current < last {
                current + 1
            } else {
                0
            }
        }
        Step::First => 0,
        Step::Last => last,
        Step::PageUp(rows) => current.saturating_sub(rows.max(1)),
        Step::PageDown(rows) => (current + rows.max(1)).min(last),
    })
}

/// The next row after `current` (wrapping) whose label starts with
/// `typed`, ignoring case. A repeated single letter cycles through the
/// rows starting with it.
pub(crate) fn type_ahead(
    len: usize,
    current: Option<usize>,
    typed: &str,
    label: impl Fn(usize) -> String,
) -> Option<usize> {
    if len == 0 || typed.is_empty() {
        return None;
    }
    let lower = typed.to_lowercase();
    let mut chars = lower.chars();
    let first = chars.next()?;
    let repeated = chars.all(|c| c == first);
    let needle = if repeated && lower.chars().count() > 1 {
        first.to_string()
    } else {
        lower.clone()
    };
    // A longer word keeps matching the current row; a single letter moves on.
    let start = match current {
        Some(current) if needle.chars().count() > 1 => current,
        Some(current) => current + 1,
        None => 0,
    };
    (0..len)
        .map(|offset| (start + offset) % len)
        .find(|&ordinal| label(ordinal).to_lowercase().starts_with(&needle))
}

/// Whether a list that has laid out up to `drawn_end` of `len` rows is
/// close enough to its end to load more.
pub(crate) fn wants_more(drawn_end: usize, len: usize, threshold: usize) -> bool {
    drawn_end >= len.saturating_sub(threshold)
}

/// The row's place counting across sections, or `None` if it is not in
/// the list.
pub(crate) fn ordinal(counts: &[usize], index: ListIndex) -> Option<usize> {
    let count = *counts.get(index.section)?;
    (index.row < count).then(|| counts[..index.section].iter().sum::<usize>() + index.row)
}

/// The row at place `ordinal` counting across sections.
pub(crate) fn from_ordinal(counts: &[usize], mut ordinal: usize) -> ListIndex {
    for (section, &count) in counts.iter().enumerate() {
        if ordinal < count {
            return ListIndex::new(section, ordinal);
        }
        ordinal -= count;
    }
    ListIndex::new(counts.len().saturating_sub(1), 0)
}

/// One line of a sectioned list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    Header(usize),
    Item(ListIndex),
    Footer(usize),
}

/// Where each section's lines start, so a line is found without listing
/// every row.
pub(crate) struct Entries {
    /// For each section: its first line, whether it has a header, its row
    /// count and whether it has a footer.
    sections: Vec<(usize, bool, usize, bool)>,
    len: usize,
    items: usize,
}

impl Entries {
    pub(crate) fn new(sections: &[ListSection]) -> Self {
        let mut start = 0;
        let mut items = 0;
        let sections = sections
            .iter()
            .map(|section| {
                // An empty section shows nothing, not even its header.
                let header = !section.title.is_empty() && section.count > 0;
                let footer = section.footer.is_some() && section.count > 0;
                let entry = (start, header, section.count, footer);
                start += usize::from(header) + section.count + usize::from(footer);
                items += section.count;
                entry
            })
            .collect();
        Self {
            sections,
            len: start,
            items,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }

    pub(crate) fn items(&self) -> usize {
        self.items
    }

    pub(crate) fn at(&self, position: usize) -> Entry {
        let section = self
            .sections
            .partition_point(|(start, ..)| *start <= position)
            .saturating_sub(1);
        let (start, header, count, _) = self.sections[section];
        let mut offset = position - start;
        if header {
            if offset == 0 {
                return Entry::Header(section);
            }
            offset -= 1;
        }
        if offset < count {
            Entry::Item(ListIndex::new(section, offset))
        } else {
            Entry::Footer(section)
        }
    }

    pub(crate) fn position(&self, index: ListIndex) -> Option<usize> {
        let (start, header, count, _) = *self.sections.get(index.section)?;
        (index.row < count).then_some(start + usize::from(header) + index.row)
    }
}

/// How a list row draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ListItemLook {
    pub(crate) selected: bool,
    pub(crate) outlined: bool,
    pub(crate) disabled: bool,
    /// The row can be dragged as well as clicked.
    pub(crate) draggable: bool,
}

/// A list row's background: the active colour when selected, the hover
/// colour under the pointer, else none.
pub(crate) fn row_background(theme: &crate::Colors, look: ListItemLook, hovered: bool) -> Color32 {
    if look.disabled {
        Color32::TRANSPARENT
    } else if look.selected {
        theme.list.active
    } else if hovered {
        theme.list.hover
    } else {
        Color32::TRANSPARENT
    }
}

/// gpui-kit's `ListItem`: a clickable row laid out by the theme's
/// [`list_row`](crate::Metrics::list_row) (12 points of padding at the
/// sides and 4 above and below in gpui-kit), its content laid out by `add`
/// (told whether the row is hovered). The row's background goes behind it.
pub(crate) fn list_item(
    ui: &mut Ui,
    theme: &Tokens,
    look: ListItemLook,
    add: impl FnOnce(&mut Ui, bool),
) -> Response {
    list_item_with(ui, theme, look, &theme.shape.metrics.list_row, 0.0, add)
}

/// [`list_item`] laid out by `metrics`, its content `indent` points
/// further in.
pub(crate) fn list_item_with(
    ui: &mut Ui,
    theme: &Tokens,
    look: ListItemLook,
    metrics: &crate::metrics::RowMetrics,
    indent: f32,
    add: impl FnOnce(&mut Ui, bool),
) -> Response {
    let left = metrics.inset + metrics.padding.x + indent;
    let right = metrics.inset + metrics.padding.x;
    let vertical = metrics.padding.y.round();
    let sense = if look.disabled {
        Sense::hover()
    } else if look.draggable {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let background = ui.painter().add(Shape::Noop);
    let inner = ui.scope_builder(UiBuilder::new().sense(sense), |ui| {
        let hovered = ui.response().contains_pointer();
        // The row's padding and its line of content in one child `Ui`, where
        // an `egui::Frame` (a child of its own, and a transparent rectangle
        // to tessellate) round a row's `Ui` used to take two, on every row.
        let margin = egui::Margin {
            left: left.round() as i8,
            right: right.round() as i8,
            top: vertical as i8,
            bottom: vertical as i8,
        };
        let mut room = ui.available_rect_before_wrap() - margin;
        room.max.x = room.max.x.max(room.min.x);
        room.max.y = room.max.y.max(room.min.y);
        // A row's height, not all the height on offer: a virtual list
        // measures rows in a `Ui` of unbounded height. Its content is
        // centred in the row's inner height, which `ui.horizontal` would
        // round up to egui's interact size.
        let inner = (metrics.height - 2.0 * vertical).max(0.0);
        let line = egui::Rect::from_min_size(room.min, vec2(room.width(), inner));
        let mut row = ui.new_child(
            UiBuilder::new()
                .max_rect(line)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let gap = crate::theme::spacing(row.ctx()).xsmall;
        let text = if look.disabled {
            theme.muted_foreground
        } else {
            theme.foreground
        };
        // One style for every row alike, not a copy each.
        let key = (
            "fastframe_ui::list_row",
            gap.to_bits(),
            look.draggable,
            text,
        );
        crate::derived_style::set_derived_style(&mut row, key, |style| {
            style.spacing.item_spacing.x = gap;
            if look.draggable {
                // A drag on the row moves it rather than selecting its
                // text.
                style.interaction.selectable_labels = false;
            }
            style.visuals.override_text_color = Some(text);
        });
        // The labels the row's content adds, centred on their capitals as
        // the controls' are.
        let start = crate::paint::shape_count(&row);
        add(&mut row, hovered);
        crate::paint::centre_capitals(&row, start, row.max_rect().center().y);
        // The padded row spans the width and the row's inner height, and
        // grows with content that does not fit.
        let content = row.min_rect().union(line);
        ui.allocate_rect(content + margin, Sense::hover());
    });
    let response = inner.response;
    // On whole pixels, so a row filling a pane of any width (a dock's
    // panel, split at a fraction) fills it crisply.
    let rect = {
        use egui::emath::GuiRounding as _;
        response
            .rect
            .shrink2(vec2(metrics.inset, 0.0))
            .round_to_pixels(ui.pixels_per_point())
    };
    let radius = metrics.radius.resolve(theme, rect.height());
    let fill = row_background(theme, look, response.contains_pointer());
    // Most rows are neither hovered nor selected: their background stays
    // the no-op, rather than a transparent rectangle to tessellate.
    if fill != Color32::TRANSPARENT {
        ui.painter().set(
            background,
            Shape::rect_filled(rect, CornerRadius::from(radius), fill),
        );
    }
    if look.outlined {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::from(radius),
            Stroke::new(1.0, theme.selection),
            StrokeKind::Inside,
        );
    }
    response
}

/// A section's header or footer: muted text with 8 points of padding, the
/// header in the callout size (or the look's section caption, when it sets
/// those in capitals) and the footer in the caption size.
fn section_text(ui: &mut Ui, theme: &Tokens, text: &WidgetText, header: bool) {
    let inset = theme.shape.metrics.list_row.inset;
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(
            (8.0 + inset).round() as i8,
            if header { 6 } else { 4 },
        ))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let section = theme.shape.type_scale.section;
            if header && section.uppercase {
                let galley =
                    crate::rich_text::in_type_style(ui, text, section, theme.muted_foreground);
                ui.add(egui::Label::new(galley).selectable(false));
                return;
            }
            let role = if header {
                theme.shape.type_scale.callout
            } else {
                theme.shape.type_scale.caption
            };
            let font = role.font_id(ui.ctx());
            ui.label(crate::rich_text::widget_text(
                ui,
                text.clone(),
                font,
                theme.muted_foreground,
            ));
        });
}

/// The search field at the top of a searchable list: a magnifier, the
/// text and a clear button, over a line. Returns whether the text changed.
fn search_field(
    ui: &mut Ui,
    theme: &Tokens,
    id: Id,
    query: &mut String,
    placeholder: &WidgetText,
    size: Size,
) -> bool {
    let height = theme.shape.controls.heights[size];
    let padding = if size == Size::Small { 6.0 } else { 8.0 };
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, theme.border),
    );
    let icon_size = theme.shape.controls.icon_sizes[size];
    let icon = Rect::from_center_size(
        egui::pos2(rect.left() + padding + icon_size / 2.0, rect.center().y),
        Vec2::splat(icon_size),
    );
    glyphs::search(ui.painter(), icon, theme.muted_foreground);
    let clear = Rect::from_center_size(
        egui::pos2(rect.right() - padding - icon_size / 2.0, rect.center().y),
        Vec2::splat(icon_size),
    );
    let field = Rect::from_min_max(
        egui::pos2(icon.right() + 6.0, rect.top()),
        egui::pos2(
            if query.is_empty() {
                rect.right() - padding
            } else {
                clear.left() - 4.0
            },
            rect.bottom(),
        ),
    );
    let before = query.clone();
    // One line of the font, its capitals centred (`paint::line_rect`).
    let field = crate::paint::line_rect(
        ui.ctx(),
        field.center().y,
        &egui::FontId::proportional(theme.shape.controls.text_sizes[size]),
        field.x_range(),
    );
    let mut child = ui.new_child(UiBuilder::new().max_rect(field));
    child.spacing_mut().interact_size.y = field.height();
    // Laid out as the text typed into it and `paint::line_rect` are,
    // on the line's baseline, not centred in egui's rounded row.
    child.style_mut().override_text_valign = Some(egui::Align::BOTTOM);
    child.with_layout(egui::Layout::left_to_right(Align::Center), |ui| {
        ui.add(
            egui::TextEdit::singleline(query)
                .id(id)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .font(egui::FontId::proportional(
                    theme.shape.controls.text_sizes[size],
                ))
                .hint_text({
                    // No colour of its own: the field's hint colour.
                    let font = egui::FontId::proportional(theme.shape.controls.text_sizes[size]);
                    match placeholder.clone() {
                        WidgetText::Text(text) => egui::RichText::new(text).font(font).into(),
                        text => crate::rich_text::widget_text(
                            ui,
                            text,
                            font,
                            egui::Color32::PLACEHOLDER,
                        ),
                    }
                })
                .desired_width(field.width()),
        );
    });
    if !query.is_empty() {
        let response = ui.interact(clear, id.with("clear"), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Clear search"));
        let color = if response.hovered() {
            theme.foreground
        } else {
            theme.muted_foreground
        };
        crate::alert::icons::circle_x(ui.painter(), clear, color);
        if response.clicked() {
            query.clear();
            ui.memory_mut(|memory| memory.request_focus(id));
        }
    }
    *query != before
}

/// Three pulsing placeholder rows, as gpui-kit's list shows while loading.
fn loading_rows(ui: &mut Ui) {
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let space = crate::theme::spacing(ui.ctx());
            ui.spacing_mut().item_spacing.y = space.medium;
            for _ in 0..3 {
                ui.vertical(|ui| {
                    let space = crate::theme::spacing(ui.ctx());
                    ui.spacing_mut().item_spacing.y = space.small;
                    let width = ui.available_width();
                    ui.add(Skeleton::new().size([width.min(192.0), 20.0]));
                    ui.add(Skeleton::new().secondary().size([width.min(256.0), 12.0]));
                });
            }
        });
}

/// An empty list: gpui-kit's faint inbox, centred.
fn empty_state(ui: &mut Ui, theme: &Tokens) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 120.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, "Empty"));
    let icon = Rect::from_center_size(rect.center(), Vec2::splat(48.0));
    glyphs::inbox(
        ui.painter(),
        icon,
        with_opacity(theme.muted_foreground, 0.6),
    );
}

/// Lucide glyphs the lists, trees and tables draw, painted on their
/// 24-unit grid with a 2-unit stroke, scaled to the square they are given.
pub(crate) mod glyphs {
    use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2};

    fn at(rect: Rect, x: f32, y: f32) -> Pos2 {
        pos2(
            rect.left() + x / 24.0 * rect.width(),
            rect.top() + y / 24.0 * rect.height(),
        )
    }

    fn stroke(rect: Rect, color: Color32) -> Stroke {
        Stroke::new((rect.width() / 12.0).max(1.0), color)
    }

    fn line(painter: &Painter, rect: Rect, color: Color32, points: &[(f32, f32)]) {
        let points = points.iter().map(|&(x, y)| at(rect, x, y)).collect();
        painter.add(Shape::line(points, stroke(rect, color)));
    }

    fn closed(painter: &Painter, rect: Rect, color: Color32, points: &[(f32, f32)]) {
        let points = points.iter().map(|&(x, y)| at(rect, x, y)).collect();
        painter.add(Shape::closed_line(points, stroke(rect, color)));
    }

    /// A magnifying glass.
    pub(crate) fn search(painter: &Painter, rect: Rect, color: Color32) {
        painter.circle_stroke(
            at(rect, 11.0, 11.0),
            rect.width() * 7.0 / 24.0,
            stroke(rect, color),
        );
        line(painter, rect, color, &[(20.0, 20.0), (16.0, 16.0)]);
    }

    /// An inbox tray.
    pub(crate) fn inbox(painter: &Painter, rect: Rect, color: Color32) {
        line(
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
        closed(
            painter,
            rect,
            color,
            &[
                (7.24, 4.0),
                (5.45, 5.11),
                (2.0, 12.0),
                (2.0, 18.0),
                (2.6, 19.4),
                (4.0, 20.0),
                (20.0, 20.0),
                (21.4, 19.4),
                (22.0, 18.0),
                (22.0, 12.0),
                (18.55, 5.11),
                (16.76, 4.0),
            ],
        );
    }

    /// A closed folder.
    pub(crate) fn folder(painter: &Painter, rect: Rect, color: Color32) {
        closed(
            painter,
            rect,
            color,
            &[
                (2.0, 5.0),
                (2.6, 3.6),
                (4.0, 3.0),
                (7.93, 3.0),
                (9.6, 3.9),
                (10.4, 5.1),
                (12.1, 6.0),
                (20.0, 6.0),
                (21.4, 6.6),
                (22.0, 8.0),
                (22.0, 18.0),
                (21.4, 19.4),
                (20.0, 20.0),
                (4.0, 20.0),
                (2.6, 19.4),
                (2.0, 18.0),
            ],
        );
    }

    /// An open folder.
    pub(crate) fn folder_open(painter: &Painter, rect: Rect, color: Color32) {
        line(
            painter,
            rect,
            color,
            &[
                (6.0, 14.0),
                (7.5, 11.1),
                (9.24, 10.0),
                (20.0, 10.0),
                (21.94, 12.5),
                (20.4, 18.5),
                (18.45, 20.0),
                (4.0, 20.0),
                (2.6, 19.4),
                (2.0, 18.0),
                (2.0, 5.0),
                (2.6, 3.6),
                (4.0, 3.0),
                (7.9, 3.0),
                (9.59, 3.9),
                (10.4, 5.1),
                (12.07, 6.0),
                (18.0, 6.0),
                (19.4, 6.6),
                (20.0, 8.0),
                (20.0, 10.0),
            ],
        );
    }

    /// A page with a folded corner.
    pub(crate) fn file(painter: &Painter, rect: Rect, color: Color32) {
        closed(
            painter,
            rect,
            color,
            &[
                (15.0, 2.0),
                (6.0, 2.0),
                (4.6, 2.6),
                (4.0, 4.0),
                (4.0, 20.0),
                (4.6, 21.4),
                (6.0, 22.0),
                (18.0, 22.0),
                (19.4, 21.4),
                (20.0, 20.0),
                (20.0, 7.0),
            ],
        );
        line(
            painter,
            rect,
            color,
            &[
                (14.0, 2.0),
                (14.0, 6.0),
                (14.6, 7.4),
                (16.0, 8.0),
                (20.0, 8.0),
            ],
        );
    }

    /// Two chevrons, up and down: a column that can be sorted.
    pub(crate) fn chevrons_up_down(painter: &Painter, rect: Rect, color: Color32) {
        line(
            painter,
            rect,
            color,
            &[(7.0, 15.0), (12.0, 20.0), (17.0, 15.0)],
        );
        line(
            painter,
            rect,
            color,
            &[(7.0, 9.0), (12.0, 4.0), (17.0, 9.0)],
        );
    }

    /// A clockwise arrow round a circle: do it again.
    pub(crate) fn refresh(painter: &Painter, rect: Rect, color: Color32) {
        let center = at(rect, 12.0, 12.0);
        let radius = rect.width() * 9.0 / 24.0;
        // From three o'clock round to just past twelve, clockwise.
        let steps = 24;
        let points = (0..=steps)
            .map(|step| {
                let angle = -std::f32::consts::FRAC_PI_4
                    + step as f32 / steps as f32 * std::f32::consts::PI * 1.75;
                let angle = -angle;
                crate::paint::on_circle(center, radius, angle)
            })
            .collect();
        painter.add(Shape::line(points, stroke(rect, color)));
        line(
            painter,
            rect,
            color,
            &[(21.0, 3.0), (21.0, 8.0), (16.0, 8.0)],
        );
    }

    /// A filled triangle pointing up (`up`) or down, as Spotifast draws its
    /// sort arrow: drawn, since an arrow glyph depends on the fonts loaded.
    pub(crate) fn sort_arrow(painter: &Painter, center: Pos2, up: bool, color: Color32) {
        let (wing, tip) = if up { (2.8, -3.2) } else { (-2.8, 3.2) };
        painter.add(Shape::convex_polygon(
            vec![
                center + egui::vec2(-4.0, wing),
                center + egui::vec2(4.0, wing),
                center + egui::vec2(0.0, tip),
            ],
            color,
            Stroke::NONE,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A selected row in a pane of a fractional width (a dock's panel,
    /// split at 0.72) fills its background on whole pixels.
    #[test]
    fn a_rows_background_lands_on_whole_pixels_in_any_width() {
        for ppp in [1.0, 2.0] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(ppp);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let theme = tokens(ui.ctx());
                let rect =
                    egui::Rect::from_min_size(egui::pos2(10.3, 20.0), egui::vec2(110.6, 200.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                let look = ListItemLook {
                    selected: true,
                    outlined: false,
                    disabled: false,
                    draggable: false,
                };
                list_item(&mut child, &theme, look, |ui, _| {
                    ui.label("Route");
                });
            });
            output.textures_delta.clear();
            let mut fills = Vec::new();
            let mut stack: Vec<Shape> = output.shapes.into_iter().map(|c| c.shape).collect();
            while let Some(shape) = stack.pop() {
                match shape {
                    Shape::Vec(shapes) => stack.extend(shapes),
                    Shape::Rect(rect) if rect.fill.a() > 0 => fills.push(rect.rect),
                    _ => {}
                }
            }
            assert!(!fills.is_empty(), "the selected row is filled");
            for rect in fills {
                for value in [rect.left(), rect.right(), rect.top(), rect.bottom()] {
                    let pixels = value * ppp;
                    assert!((pixels - pixels.round()).abs() < 0.01, "{rect:?} at {ppp}x");
                }
            }
        }
    }

    #[test]
    fn up_and_down_wrap_at_the_ends() {
        assert_eq!(step_ordinal(None, 3, Step::Next), Some(0));
        assert_eq!(step_ordinal(None, 3, Step::Previous), Some(2));
        assert_eq!(step_ordinal(Some(2), 3, Step::Next), Some(0));
        assert_eq!(step_ordinal(Some(0), 3, Step::Previous), Some(2));
        assert_eq!(step_ordinal(Some(1), 3, Step::PageDown(10)), Some(2));
        assert_eq!(step_ordinal(Some(1), 3, Step::PageUp(10)), Some(0));
        assert_eq!(step_ordinal(Some(1), 0, Step::Next), None);
        // A selection past a shrunken list's end counts from its end.
        assert_eq!(step_ordinal(Some(9), 3, Step::Previous), Some(1));
    }

    #[test]
    fn rows_count_across_sections() {
        let counts = [2, 0, 3];
        assert_eq!(ordinal(&counts, ListIndex::new(2, 1)), Some(3));
        assert_eq!(ordinal(&counts, ListIndex::new(1, 0)), None);
        assert_eq!(from_ordinal(&counts, 3), ListIndex::new(2, 1));
        assert_eq!(from_ordinal(&counts, 1), ListIndex::new(0, 1));
    }

    #[test]
    fn sections_lay_out_headers_rows_and_footers() {
        let sections = [
            ListSection::new("Fruit", 2).footer("2 items"),
            ListSection::new("Empty", 0),
            ListSection::new("", 1),
        ];
        let entries = Entries::new(&sections);
        assert_eq!(entries.len(), 5);
        assert_eq!(entries.items(), 3);
        assert_eq!(entries.at(0), Entry::Header(0));
        assert_eq!(entries.at(1), Entry::Item(ListIndex::new(0, 0)));
        assert_eq!(entries.at(3), Entry::Footer(0));
        assert_eq!(entries.at(4), Entry::Item(ListIndex::new(2, 0)));
        assert_eq!(entries.position(ListIndex::new(2, 0)), Some(4));
        assert_eq!(entries.position(ListIndex::new(1, 0)), None);
    }

    #[test]
    fn typing_jumps_to_the_next_match() {
        let names = ["Apple", "Banana", "Blueberry", "Cherry"];
        let label = |index: usize| names[index].to_owned();
        assert_eq!(type_ahead(4, None, "b", label), Some(1));
        assert_eq!(type_ahead(4, Some(1), "b", label), Some(2));
        assert_eq!(type_ahead(4, Some(2), "b", label), Some(1));
        assert_eq!(type_ahead(4, Some(1), "bl", label), Some(2));
        assert_eq!(type_ahead(4, Some(1), "bb", label), Some(2));
        assert_eq!(type_ahead(4, None, "z", label), None);
    }

    #[test]
    fn a_drop_moves_the_row_to_the_gap_it_lands_in() {
        let at = |row| ListIndex::new(0, row);
        assert_eq!(drop_move(at(1), at(1)), None);
        assert_eq!(drop_move(at(1), at(2)), None, "its own edges move nothing");
        assert_eq!(
            drop_move(at(1), at(4)),
            Some(ListMove {
                from: at(1),
                to: at(3)
            })
        );
        assert_eq!(
            drop_move(at(3), at(0)),
            Some(ListMove {
                from: at(3),
                to: at(0)
            })
        );
        assert_eq!(drop_move(at(1), ListIndex::new(1, 0)), None);
    }

    #[test]
    fn a_move_moves_the_rows_and_the_selection_with_them() {
        let at = |row| ListIndex::new(0, row);
        let mut rows = ['a', 'b', 'c', 'd'];
        let down = ListMove {
            from: at(0),
            to: at(2),
        };
        down.apply(&mut rows);
        assert_eq!(rows, ['b', 'c', 'a', 'd']);
        assert_eq!(down.remap(at(0)), at(2));
        assert_eq!(down.remap(at(2)), at(1));
        assert_eq!(down.remap(at(3)), at(3));
        let up = ListMove {
            from: at(3),
            to: at(1),
        };
        up.apply(&mut rows);
        assert_eq!(rows, ['b', 'd', 'c', 'a']);
        assert_eq!(up.remap(at(1)), at(2));
    }

    #[test]
    fn more_loads_near_the_end() {
        assert!(!wants_more(10, 100, 20));
        assert!(wants_more(80, 100, 20));
        assert!(wants_more(5, 10, 20));
    }

    #[test]
    fn a_selected_row_uses_the_active_colour() {
        let theme = Tokens::light();
        let selected = ListItemLook {
            selected: true,
            ..ListItemLook::default()
        };
        assert_eq!(row_background(&theme, selected, true), theme.list.active);
        assert_eq!(
            row_background(&theme, ListItemLook::default(), true),
            theme.list.hover
        );
        assert_eq!(
            row_background(&theme, ListItemLook::default(), false),
            Color32::TRANSPARENT
        );
    }

    #[test]
    fn a_list_lays_out_its_rows() {
        let mut state = ListState::default();
        let mut shown = Vec::new();
        crate::test_ui(|ui| {
            shown.clear();
            List::new(&mut state, 3).show(ui, |ui, row| {
                shown.push(row.index.row);
                ui.label("Row");
            });
        });
        assert_eq!(shown, vec![0, 1, 2]);
    }

    #[test]
    fn a_sectioned_list_keeps_drawing_every_row_after_measuring_them() {
        let ctx = egui::Context::default();
        let mut state = ListState::default();
        let mut drawn = 0;
        // Rows are measured on the first frame and laid out from those
        // heights after it.
        for _ in 0..3 {
            drawn = 0;
            crate::input::test_frame(&ctx, egui::RawInput::default(), |ui| {
                let sections = vec![ListSection::new("A", 3), ListSection::new("B", 2)];
                List::sectioned(&mut state, sections)
                    .max_height(300.0)
                    .show(ui, |ui, _row| {
                        drawn += 1;
                        ui.label("row");
                    });
            });
        }
        assert_eq!(drawn, 5);
    }

    #[test]
    fn list_keys_ignore_a_held_shift_or_alt() {
        let ctx = egui::Context::default();
        let mut state = ListState {
            selected: Some(ListIndex::new(0, 0)),
            ..ListState::default()
        };
        let press = |key, modifiers| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let frame = |events: Vec<egui::Event>, state: &mut ListState| {
            let mut out = None;
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            crate::input::test_frame(&ctx, input, |ui| {
                let shown = List::new(state, 3).reorderable(true).show(ui, |ui, _row| {
                    ui.label("row");
                });
                // Once: asking again would drop the filter that keeps
                // Escape and the arrows with it.
                if !shown.response.has_focus() {
                    ui.memory_mut(|memory| memory.request_focus(shown.response.id));
                }
                out = Some(shown);
            });
            out.expect("the list was shown")
        };
        frame(Vec::new(), &mut state);
        frame(Vec::new(), &mut state);
        for (key, modifiers) in [
            (Key::Enter, Modifiers::SHIFT),
            (Key::Escape, Modifiers::SHIFT),
            (Key::ArrowDown, Modifiers::SHIFT),
            (Key::End, Modifiers::ALT),
            (Key::ArrowDown, Modifiers::ALT | Modifiers::SHIFT),
        ] {
            let out = frame(vec![press(key, modifiers)], &mut state);
            assert_eq!(out.activated, None, "{key:?} {modifiers:?}");
            assert!(!out.cancelled, "{key:?} {modifiers:?}");
            assert_eq!(out.moved, None, "{key:?} {modifiers:?}");
            assert_eq!(state.selected, Some(ListIndex::new(0, 0)));
        }
        // The plain keys still act.
        frame(vec![press(Key::ArrowDown, Modifiers::NONE)], &mut state);
        assert_eq!(state.selected, Some(ListIndex::new(0, 1)));
        let out = frame(vec![press(Key::Enter, Modifiers::NONE)], &mut state);
        assert_eq!(out.activated, Some(ListIndex::new(0, 1)));
        let out = frame(vec![press(Key::ArrowUp, Modifiers::ALT)], &mut state);
        assert_eq!(out.moved.map(|moved| moved.to), Some(ListIndex::new(0, 0)));
        let out = frame(vec![press(Key::Escape, Modifiers::NONE)], &mut state);
        assert!(out.cancelled);
    }
}
