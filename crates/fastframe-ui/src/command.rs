//! A command palette: a search field over a filtered list of commands, in
//! place or as a dialog opened with a shortcut, as gpui-kit's `Command`.

use std::ops::Range;

use egui::{
    Color32, CornerRadius, Frame, Id, Image, KeyboardShortcut, Order, Rect, Response, Role, Sense,
    Shadow, Stroke, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::picker::list::{self, Entry, Mark, Metrics, Row, Trailing};
use crate::{Kbd, Tokens, theme};

/// A command in a [`Command`] palette.
#[must_use = "add it to a palette with `.item(item)` or to a group"]
#[derive(Debug)]
pub struct CommandItem<'a> {
    label: String,
    icon: Option<Image<'a>>,
    shortcut: Option<KeyboardShortcut>,
    keywords: Vec<String>,
    disabled: bool,
    checked: bool,
}

impl<'a> CommandItem<'a> {
    /// A command labelled `label`.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            shortcut: None,
            keywords: Vec::new(),
            disabled: false,
            checked: false,
        }
    }

    /// An icon before the label, muted until the row is highlighted.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The shortcut that runs the command elsewhere in the app, shown in a
    /// keycap at the row's end. The palette only shows it.
    pub fn shortcut(mut self, shortcut: KeyboardShortcut) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    /// More words the search finds the command by, such as "smile" for
    /// "Search Emoji".
    pub fn keywords<S: Into<String>>(mut self, keywords: impl IntoIterator<Item = S>) -> Self {
        self.keywords.extend(keywords.into_iter().map(Into::into));
        self
    }

    /// Shows the command dimmed; it cannot be highlighted or run.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows a check at the row's end, for a command that is on. A
    /// shortcut takes the place instead.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// How well `query` finds this command, and which bytes of the label
    /// matched: the label by [`fuzzy`](list::fuzzy_match) rank, then its
    /// keywords one rank lower without a highlight.
    fn matches(&self, query: &str) -> Option<(u8, Vec<Range<usize>>)> {
        let label = list::fuzzy_match(&self.label, query);
        let keyword = self
            .keywords
            .iter()
            .filter_map(|keyword| list::fuzzy_match(keyword, query))
            .map(|(score, _)| (score + 1, Vec::new()))
            .min_by_key(|(score, _)| *score);
        match (label, keyword) {
            (Some(label), Some(keyword)) if keyword.0 < label.0 => Some(keyword),
            (Some(label), _) => Some(label),
            (None, keyword) => keyword,
        }
    }
}

/// A group of commands under a heading.
#[must_use = "add it to a palette with `.group(group)`"]
#[derive(Debug)]
pub struct CommandGroup<'a> {
    heading: Option<String>,
    items: Vec<CommandItem<'a>>,
}

impl<'a> CommandGroup<'a> {
    /// A group under `heading`.
    pub fn new(heading: impl Into<String>) -> Self {
        Self {
            heading: Some(heading.into()),
            items: Vec::new(),
        }
    }

    /// Adds a command.
    pub fn item(mut self, item: CommandItem<'a>) -> Self {
        self.items.push(item);
        self
    }

    /// Adds several commands.
    pub fn items(mut self, items: impl IntoIterator<Item = CommandItem<'a>>) -> Self {
        self.items.extend(items);
        self
    }
}

enum CommandEntry<'a> {
    Item(CommandItem<'a>),
    Group(CommandGroup<'a>),
    Separator,
}

/// Where a command sits in the palette, as gpui-kit's index path: its
/// group (the commands outside a group count as group 0 when there are
/// any) and its place in that group, as passed in, whatever the filter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CommandIndex {
    /// The group, counting the ungrouped commands as the first.
    pub group: usize,
    /// The command's place within its group.
    pub item: usize,
}

/// What a palette did this frame.
#[derive(Debug)]
pub struct CommandResponse {
    /// The palette.
    pub response: Response,
    /// The command chosen with a click or Enter.
    pub confirmed: Option<CommandIndex>,
    /// Escape was pressed with nothing typed: a dialog closes.
    pub cancelled: bool,
    /// How many commands the search matches.
    pub matched: usize,
    /// The search text.
    pub query: String,
}

/// What a palette remembers between frames.
#[derive(Clone, Debug, Default)]
struct Memory {
    query: String,
    /// The highlighted command, among the matched ones.
    highlighted: Option<usize>,
    reveal: bool,
    /// The query the highlight was chosen for.
    highlighted_for: Option<String>,
}

/// A matched command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Matched {
    pub(crate) index: CommandIndex,
    /// Which entry and which item in it.
    pub(crate) entry: usize,
    pub(crate) item: usize,
    pub(crate) ranges: Vec<Range<usize>>,
    pub(crate) disabled: bool,
}

/// A line of the filtered list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Line {
    Heading(usize),
    Separator,
    Item(usize),
}

/// A palette of commands with an optional search field that filters them
/// by fuzzy match as you type, drawing the matched letters in the theme's
/// highlight colour and ranking a group's best matches first: a prefix,
/// then a word start, then anywhere, then the letters in order.
///
/// Up and Down move the highlight, skipping disabled commands and
/// wrapping; Enter runs the highlighted command; Escape clears the search,
/// then cancels. The pointer highlights what it rests on. Show it in place
/// with [`Command::show`] or as a dialog with [`CommandDialog`].
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use egui::{Key, KeyboardShortcut, Modifiers};
/// use fastframe_ui::{Command, CommandGroup, CommandItem};
///
/// let palette = Command::new("palette")
///     .group(
///         CommandGroup::new("Suggestions")
///             .item(CommandItem::new("Calendar"))
///             .item(CommandItem::new("Search Emoji").keywords(["smile"])),
///     )
///     .separator()
///     .group(CommandGroup::new("Settings").item(
///         CommandItem::new("Profile").shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::P)),
///     ))
///     .show(ui);
/// if let Some(command) = palette.confirmed {
///     // run `command`
/// }
/// # }
/// ```
#[must_use = "show it with `command.show(ui)` or in a `CommandDialog`"]
pub struct Command<'a> {
    id_salt: egui::IdSalt,
    entries: Vec<CommandEntry<'a>>,
    placeholder: Option<String>,
    searchable: bool,
    filterable: bool,
    highlight_matches: bool,
    max_height: f32,
    width: Option<f32>,
    bordered: bool,
    empty: Option<String>,
    autofocus: bool,
    id: Option<Id>,
}

impl<'a> std::fmt::Debug for Command<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Command").finish_non_exhaustive()
    }
}

impl<'a> Command<'a> {
    /// An empty palette. `id_salt` tells it apart from other palettes in
    /// the same `Ui`.
    pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
        Self {
            id_salt: egui::IdSalt::new(id_salt),
            entries: Vec::new(),
            placeholder: None,
            searchable: true,
            filterable: true,
            highlight_matches: true,
            max_height: 300.0,
            width: None,
            bordered: true,
            empty: None,
            autofocus: false,
            id: None,
        }
    }

    /// Adds a command outside any group.
    pub fn item(mut self, item: CommandItem<'a>) -> Self {
        self.entries.push(CommandEntry::Item(item));
        self
    }

    /// Adds several commands outside any group.
    pub fn items(mut self, items: impl IntoIterator<Item = CommandItem<'a>>) -> Self {
        self.entries
            .extend(items.into_iter().map(CommandEntry::Item));
        self
    }

    /// Adds a group of commands.
    pub fn group(mut self, group: CommandGroup<'a>) -> Self {
        self.entries.push(CommandEntry::Group(group));
        self
    }

    /// Adds a line between what comes before and after, drawn only while
    /// both have matches.
    pub fn separator(mut self) -> Self {
        self.entries.push(CommandEntry::Separator);
        self
    }

    /// What the search field says while empty, instead of "Type a command
    /// or search...".
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Shows or hides the search field. Without it, the list takes focus
    /// and the arrows, Home and End move through it.
    pub fn searchable(mut self, searchable: bool) -> Self {
        self.searchable = searchable;
        self
    }

    /// Keeps the search field but stops filtering, for a palette whose
    /// commands come from a search of its own: read
    /// [`CommandResponse::query`] and pass what it finds.
    pub fn filterable(mut self, filterable: bool) -> Self {
        self.filterable = filterable;
        self
    }

    /// Draws the matched letters in the highlight colour. On by default.
    pub fn highlight_matches(mut self, highlight: bool) -> Self {
        self.highlight_matches = highlight;
        self
    }

    /// The list's greatest height before it scrolls, instead of 300 points.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = height;
        self
    }

    /// The palette's width, instead of the room it has.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Draws the border and rounding around the palette. On by default;
    /// [`CommandDialog`] turns it off, its frame being the dialog's.
    /// Without it the palette paints no surface of its own, so it takes
    /// the colour and corners of whatever holds it.
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    /// What the list says when nothing matches, instead of "No results
    /// found.".
    pub fn empty_text(mut self, text: impl Into<String>) -> Self {
        self.empty = Some(text.into());
        self
    }

    /// The commands the search matches, grouped as given, and the lines
    /// of the list showing them.
    pub(crate) fn layout(&self, query: &str) -> (Vec<Line>, Vec<Matched>) {
        let query = if self.searchable && self.filterable {
            query.trim()
        } else {
            ""
        };
        let ungrouped = self
            .entries
            .iter()
            .any(|entry| matches!(entry, CommandEntry::Item(_)));
        let mut lines = Vec::new();
        let mut matched: Vec<Matched> = Vec::new();
        let mut loose = 0;
        let mut group = 0;
        // A separator shows only between two parts that both have matches.
        let mut pending_separator = false;
        let push = |lines: &mut Vec<Line>, line: Line, pending: &mut bool| {
            if *pending {
                lines.push(Line::Separator);
                *pending = false;
            }
            lines.push(line);
        };
        for (entry_index, entry) in self.entries.iter().enumerate() {
            match entry {
                CommandEntry::Separator => pending_separator = !lines.is_empty(),
                CommandEntry::Item(item) => {
                    let row = loose;
                    loose += 1;
                    let Some((_, ranges)) = item.matches(query) else {
                        continue;
                    };
                    matched.push(Matched {
                        index: CommandIndex {
                            group: 0,
                            item: row,
                        },
                        entry: entry_index,
                        item: 0,
                        ranges,
                        disabled: item.disabled,
                    });
                    push(
                        &mut lines,
                        Line::Item(matched.len() - 1),
                        &mut pending_separator,
                    );
                }
                CommandEntry::Group(commands) => {
                    let section = group + usize::from(ungrouped);
                    group += 1;
                    let mut hits: Vec<(u8, usize, Vec<Range<usize>>)> = commands
                        .items
                        .iter()
                        .enumerate()
                        .filter_map(|(row, item)| {
                            item.matches(query)
                                .map(|(score, ranges)| (score, row, ranges))
                        })
                        .collect();
                    if hits.is_empty() {
                        continue;
                    }
                    hits.sort_by_key(|(score, row, _)| (*score, *row));
                    if commands.heading.is_some() {
                        push(
                            &mut lines,
                            Line::Heading(entry_index),
                            &mut pending_separator,
                        );
                    }
                    for (_, row, ranges) in hits {
                        matched.push(Matched {
                            index: CommandIndex {
                                group: section,
                                item: row,
                            },
                            entry: entry_index,
                            item: row,
                            ranges,
                            disabled: commands.items[row].disabled,
                        });
                        push(
                            &mut lines,
                            Line::Item(matched.len() - 1),
                            &mut pending_separator,
                        );
                    }
                }
            }
        }
        (lines, matched)
    }

    fn item_at(&self, matched: &Matched) -> Option<&CommandItem<'a>> {
        match self.entries.get(matched.entry)? {
            CommandEntry::Item(item) => Some(item),
            CommandEntry::Group(group) => group.items.get(matched.item),
            CommandEntry::Separator => None,
        }
    }

    /// Shows the palette.
    pub fn show(mut self, ui: &mut Ui) -> CommandResponse {
        // The id comes from the `Ui` the palette is added to, not the
        // frame's inner one.
        let id = self
            .id
            .unwrap_or_else(|| ui.make_persistent_id(self.id_salt));
        self.id = Some(id);
        // Top to bottom whatever the caller's layout: the palette measures
        // itself by how far it moved the cursor down.
        ui.vertical(|ui| self.show_top_down(ui)).inner
    }

    fn show_top_down(self, ui: &mut Ui) -> CommandResponse {
        let theme = theme(ui.ctx());
        let width = self.width.unwrap_or_else(|| ui.available_width());
        let corner = theme.shape.metrics.command_row.radius.resolve(&theme, 0.0);
        // Without its border the palette sits in a frame of its own (a
        // dialog's, a popover's) and paints no surface: a square fill
        // would show past that frame's rounded corners.
        let frame = if self.bordered {
            Frame::new()
                .fill(theme.popover)
                .corner_radius(CornerRadius::from(corner))
                .stroke(Stroke::new(1.0, theme.border))
        } else {
            Frame::new()
        };
        let inner_width = width - if self.bordered { 2.0 } else { 0.0 };
        let inner = frame.show(ui, |ui| {
            ui.set_width(inner_width);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            self.contents(ui)
        });
        let mut response = inner.inner;
        response.response = response.response.union(inner.response);
        response
    }

    fn contents(self, ui: &mut Ui) -> CommandResponse {
        let theme = theme(ui.ctx());
        let id = self
            .id
            .unwrap_or_else(|| ui.make_persistent_id(self.id_salt));
        let search_id = id.with("search");
        let list_id = id.with("list");
        let mut memory: Memory = ui.data(|data| data.get_temp(id)).unwrap_or_default();
        let (_, matched) = self.layout(&memory.query);
        let enabled: Vec<bool> = matched.iter().map(|matched| !matched.disabled).collect();

        // The keys, before the search field sees them.
        let focus_target = if self.searchable { search_id } else { id };
        let focused = ui.memory(|memory| memory.has_focus(focus_target));
        let mut confirm = None;
        let mut cancelled = false;
        if focused {
            if !self.searchable {
                crate::picker::menu::lock_keys(ui, id);
            }
            let keys = ui.input_mut(|input| list::take_keys(input, !self.searchable));
            if keys.step != 0 || keys.escape {
                list::hold_focus(ui);
            }
            if keys.step != 0 {
                memory.highlighted = list::step(&enabled, memory.highlighted, keys.step);
                memory.reveal = true;
            }
            if keys.home {
                memory.highlighted = list::first(&enabled);
                memory.reveal = true;
            }
            if keys.end {
                memory.highlighted = list::last(&enabled);
                memory.reveal = true;
            }
            if keys.enter {
                confirm = memory.highlighted;
            }
            if keys.escape {
                if memory.query.is_empty() {
                    cancelled = true;
                } else {
                    memory.query.clear();
                }
                ui.memory_mut(|memory| memory.request_focus(focus_target));
            }
        }

        let top = ui.cursor().min;
        if self.searchable {
            let placeholder = self
                .placeholder
                .clone()
                .unwrap_or_else(|| "Type a command or search...".to_owned());
            search_row(
                ui,
                search_id,
                &mut memory.query,
                &placeholder,
                self.autofocus,
                &theme,
            );
        }
        let (lines, matched) = self.layout(&memory.query);
        if memory.highlighted_for.as_deref() != Some(memory.query.as_str()) {
            memory.highlighted = matched.iter().position(|matched| !matched.disabled);
            memory.highlighted_for = Some(memory.query.clone());
            memory.reveal = true;
        }
        memory.highlighted = memory.highlighted.filter(|at| *at < matched.len());

        let row = theme.shape.metrics.command_row;
        let corner = row.radius.resolve(&theme, row.height);
        let item_radius = if self.bordered {
            corner - list::PADDING - 1.0
        } else {
            corner - list::PADDING
        }
        .max(0.0);
        let metrics = Metrics {
            height: row.height,
            padding_x: row.padding.x,
            gap: 8.0,
            text_size: theme.shape.text_styles.body.size,
            radius: item_radius,
            hover_fill: false,
            heading_text: theme.shape.text_styles.caption.size,
            heading_height: 28.0,
            heading_medium: true,
        };
        let mac = ui.ctx().os() == egui::os::OperatingSystem::Mac;
        let mut clicked = None;
        egui::Frame::new()
            .inner_margin(egui::Margin::same(list::PADDING as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if matched.is_empty() {
                    list::empty(
                        ui,
                        Some(self.empty.as_deref().unwrap_or("No results found.")),
                    );
                    return;
                }
                let entries: Vec<Entry<'_>> = lines
                    .iter()
                    .map(|line| match line {
                        Line::Heading(entry) => match &self.entries[*entry] {
                            CommandEntry::Group(group) => {
                                Entry::Heading(group.heading.as_deref().unwrap_or_default())
                            }
                            _ => Entry::Separator,
                        },
                        Line::Separator => Entry::Separator,
                        Line::Item(at) => {
                            let found = &matched[*at];
                            let item = self.item_at(found);
                            let label = item.map_or("", |item| item.label.as_str());
                            let trailing = match item {
                                Some(CommandItem {
                                    shortcut: Some(shortcut),
                                    ..
                                }) => Trailing::Shortcut(Kbd::format(shortcut, mac)),
                                Some(CommandItem { checked: true, .. }) => {
                                    Trailing::Mark(Mark::Check)
                                }
                                _ => Trailing::Nothing,
                            };
                            Entry::Row(Row {
                                key: found.index.group * 100_000 + found.index.item,
                                label,
                                icon: item.and_then(|item| item.icon.clone()),
                                disabled: found.disabled,
                                trailing,
                                matches: if self.highlight_matches {
                                    found.ranges.clone()
                                } else {
                                    Vec::new()
                                },
                                selected: memory.highlighted == Some(*at),
                            })
                        }
                    })
                    .collect();
                let output = list::rows(
                    ui,
                    list_id,
                    entries,
                    metrics,
                    memory.highlighted,
                    memory.reveal,
                    self.max_height,
                );
                memory.reveal = false;
                if let Some(hovered) = output.hovered
                    && ui.input(|input| input.pointer.is_moving())
                {
                    memory.highlighted = Some(hovered);
                }
                clicked = output.clicked;
            });
        let rect = Rect::from_min_max(top, pos2(ui.max_rect().right(), ui.cursor().min.y));
        // Without a search field the list itself takes focus.
        let sense = if self.searchable {
            Sense::hover()
        } else {
            Sense::focusable_noninteractive()
        };
        let response = ui.interact(rect, id, sense);
        let count = matched.len();
        response
            .widget_info(|| WidgetInfo::labeled(Role::ListBox, true, format!("{count} commands")));
        let active = memory
            .highlighted
            .and_then(|at| matched.get(at))
            .map(|found| list::row_id(list_id, found.index.group * 100_000 + found.index.item));
        ui.ctx().accesskit_node_builder(focus_target, |node| {
            if let Some(active) = active {
                node.set_active_descendant(active.accesskit_id());
            }
        });
        if !self.searchable && crate::keyboard_focused(&response) {
            crate::paint::focus_ring(
                ui.painter(),
                rect.shrink(1.0),
                theme.shape.metrics.command_row.radius.resolve(&theme, 0.0),
                &theme,
            );
        }

        let confirmed = clicked
            .or(confirm)
            .and_then(|at| matched.get(at))
            .filter(|found| !found.disabled)
            .map(|found| found.index);
        let query = memory.query.clone();
        ui.data_mut(|data| data.insert_temp(id, memory));
        CommandResponse {
            response,
            confirmed,
            cancelled,
            matched: count,
            query,
        }
    }
}

/// The search row: Lucide's search and the field, 12 points in, over a
/// hairline.
fn search_row(
    ui: &mut Ui,
    id: Id,
    query: &mut String,
    placeholder: &str,
    focus: bool,
    theme: &Tokens,
) {
    let height = theme.shape.controls.heights[crate::Size::Medium];
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let font = theme.shape.text_styles.body.font_id(ui.ctx());
    let icon = Rect::from_center_size(
        pos2(rect.left() + 12.0 + 8.0, rect.center().y),
        Vec2::splat(16.0),
    );
    list::search(ui.painter(), icon, theme.muted_foreground);
    // One line of the font, its capitals centred (`paint::line_rect`).
    let field = crate::paint::line_rect(
        ui.ctx(),
        rect.center().y,
        &font,
        egui::Rangef::new(icon.right() + 8.0, rect.right() - 12.0),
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
            .font(font.clone())
            .text_color(theme.popover_foreground)
            .hint_text(
                egui::RichText::new(placeholder)
                    .color(theme.muted_foreground)
                    .font(font),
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
}

/// What a command dialog remembers: what had focus before it opened.
#[derive(Clone, Copy, Debug, Default)]
struct DialogMemory {
    was_open: bool,
    return_focus: Option<Id>,
}

/// A [`Command`] palette in a dialog over the window, 448 points wide and
/// a tenth of the way down, as gpui-kit opens it. A shortcut opens and
/// closes it; Escape with nothing typed, a click outside or running a
/// command closes it, and focus goes back to where it was.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, open: &mut bool) {
/// use egui::{Key, KeyboardShortcut, Modifiers};
/// use fastframe_ui::{Command, CommandDialog, CommandItem};
///
/// let palette = Command::new("palette").item(CommandItem::new("New file"));
/// if let Some(response) = CommandDialog::new(open)
///     .shortcut(KeyboardShortcut::new(Modifiers::COMMAND, Key::K))
///     .show(ui.ctx(), palette)
///     && let Some(command) = response.confirmed
/// {
///     // run `command`
/// }
/// # }
/// ```
#[must_use = "show it with `dialog.show(ctx, command)`"]
#[derive(Debug)]
pub struct CommandDialog<'a> {
    open: &'a mut bool,
    shortcut: Option<KeyboardShortcut>,
    width: f32,
}

impl<'a> CommandDialog<'a> {
    /// A dialog shown while `open` is true.
    pub fn new(open: &'a mut bool) -> Self {
        Self {
            open,
            shortcut: None,
            width: 448.0,
        }
    }

    /// The shortcut that opens the dialog, and closes it again, such as
    /// Ctrl+K (Cmd+K on macOS).
    pub fn shortcut(mut self, shortcut: KeyboardShortcut) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    /// The dialog's width, instead of 448 points.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Shows `command` in the dialog while it is open, and returns what
    /// the palette did.
    pub fn show(self, ctx: &egui::Context, command: Command<'_>) -> Option<CommandResponse> {
        let id = Id::unique("fastframe-command-dialog").with(command.id_salt);
        let palette_id = id.with("palette");
        let mut memory: DialogMemory = ctx.data(|data| data.get_temp(id)).unwrap_or_default();
        if let Some(shortcut) = self.shortcut
            && ctx.input_mut(|input| input.consume_shortcut(&shortcut))
        {
            *self.open = !*self.open;
        }
        if !*self.open {
            if memory.was_open {
                if let Some(focus) = memory.return_focus {
                    ctx.memory_mut(|memory| memory.request_focus(focus));
                }
                memory = DialogMemory::default();
                ctx.data_mut(|data| data.insert_temp(id, memory));
            }
            ctx.animate_bool_with_time(id.with("enter"), false, 0.0);
            return None;
        }
        let opening = !memory.was_open;
        if opening {
            memory.return_focus = ctx.memory(|memory| memory.focused());
            memory.was_open = true;
            // A fresh palette each time it opens.
            ctx.data_mut(|data| data.remove::<Memory>(palette_id));
        }
        let theme = theme(ctx);
        let animation_time = crate::Speed::Quick.seconds_in(ctx);
        let progress = ctx.animate_bool_with_time(id.with("enter"), true, animation_time);
        if progress < 1.0 {
            ctx.request_repaint();
        }
        let screen = ctx.content_rect();
        let width = self.width.min(screen.width() - 32.0).max(0.0);
        let top = screen.top() + screen.height() / 10.0;
        let mut command = command;
        command.bordered = false;
        command.autofocus = opening;
        command.width = Some(width - 2.0);
        command.id = Some(palette_id);
        let area = egui::Area::new(id)
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.set_min_size(screen.size());
                ui.multiply_opacity(progress);
                // The backdrop: dims the window and closes on a click.
                let backdrop = ui.interact(screen, id.with("backdrop"), Sense::click());
                ui.painter()
                    .rect_filled(screen, CornerRadius::ZERO, overlay(&theme));
                let dialog = Rect::from_min_size(
                    pos2(screen.center().x - width / 2.0, top),
                    vec2(width, 0.0),
                );
                let frame = Frame::new()
                    .fill(theme.popover)
                    .stroke(Stroke::new(1.0, theme.border))
                    .corner_radius(CornerRadius::from(
                        theme.shape.metrics.command_row.radius.resolve(&theme, 0.0),
                    ))
                    .shadow(theme.dialog_shadow(Shadow {
                        offset: [0, 12],
                        blur: 28,
                        spread: 0,
                        color: Color32::from_black_alpha(40),
                    }));
                let mut child = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(
                    dialog.min,
                    vec2(width, screen.bottom() - top),
                )));
                let shown = frame.show(&mut child, |ui| command.show(ui));
                let response = shown.inner;
                let outside = backdrop.clicked()
                    && ui
                        .input(|input| input.pointer.interact_pos())
                        .is_some_and(|pos| !shown.response.rect.contains(pos));
                (response, outside)
            });
        let (response, outside) = area.inner;
        let escape = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        if response.confirmed.is_some() || response.cancelled || outside || escape {
            *self.open = false;
        }
        ctx.data_mut(|data| data.insert_temp(id, memory));
        Some(response)
    }
}

/// The dialog's backdrop: the theme's overlay colour.
fn overlay(theme: &Tokens) -> Color32 {
    theme.overlay
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette() -> Command<'static> {
        Command::new("test")
            .group(
                CommandGroup::new("Suggestions")
                    .item(CommandItem::new("Calendar"))
                    .item(CommandItem::new("Search Emoji").keywords(["smile"]))
                    .item(CommandItem::new("Calculator").disabled(true)),
            )
            .separator()
            .group(
                CommandGroup::new("Settings")
                    .item(CommandItem::new("Profile"))
                    .item(CommandItem::new("Billing")),
            )
    }

    #[test]
    fn an_empty_query_lists_every_group_with_its_separator() {
        let (lines, matched) = palette().layout("");
        assert_eq!(matched.len(), 5);
        assert_eq!(
            lines,
            vec![
                Line::Heading(0),
                Line::Item(0),
                Line::Item(1),
                Line::Item(2),
                Line::Separator,
                Line::Heading(2),
                Line::Item(3),
                Line::Item(4),
            ]
        );
        assert_eq!(matched[3].index, CommandIndex { group: 1, item: 0 });
    }

    #[test]
    fn a_query_drops_empty_groups_and_their_separator() {
        let (lines, matched) = palette().layout("cal");
        assert_eq!(lines.len(), 3);
        assert!(!lines.contains(&Line::Separator));
        assert_eq!(matched[0].ranges, vec![0..3]);
        assert!(matched[1].disabled);
    }

    #[test]
    fn keywords_find_a_command_without_a_highlight() {
        let (_, matched) = palette().layout("smile");
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].index, CommandIndex { group: 0, item: 1 });
        assert!(matched[0].ranges.is_empty());
    }

    #[test]
    fn better_matches_rise_within_their_group() {
        let command = Command::new("rank").group(
            CommandGroup::new("Files")
                .item(CommandItem::new("Open Recent"))
                .item(CommandItem::new("Recent Files")),
        );
        let (_, matched) = command.layout("rec");
        let order: Vec<usize> = matched.iter().map(|found| found.index.item).collect();
        assert_eq!(order, vec![1, 0], "a prefix beats a word start");
    }

    #[test]
    fn ungrouped_commands_are_group_zero() {
        let command = Command::new("loose")
            .item(CommandItem::new("New File"))
            .group(CommandGroup::new("More").item(CommandItem::new("Copy")));
        let (_, matched) = command.layout("");
        assert_eq!(matched[0].index, CommandIndex { group: 0, item: 0 });
        assert_eq!(matched[1].index, CommandIndex { group: 1, item: 0 });
    }

    #[test]
    fn a_palette_without_a_filter_keeps_every_command() {
        let (_, matched) = palette().filterable(false).layout("zzz");
        assert_eq!(matched.len(), 5);
    }

    #[test]
    fn enter_runs_the_first_command_and_escape_cancels() {
        let ctx = egui::Context::default();
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut results = Vec::new();
        let frames = [
            vec![],
            vec![],
            vec![key(egui::Key::Enter)],
            vec![key(egui::Key::Escape)],
        ];
        for (frame, events) in frames.into_iter().enumerate() {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let response = palette().width(380.0).show(ui);
                results.push((response.confirmed, response.cancelled));
                // Focus once: asking again would reset the field's key filter.
                if frame == 0 {
                    let search = ui
                        .make_persistent_id(egui::IdSalt::new("test"))
                        .with("search");
                    ui.memory_mut(|memory| memory.request_focus(search));
                }
            });
            output.textures_delta.clear();
        }
        assert_eq!(
            results[2],
            (Some(CommandIndex { group: 0, item: 0 }), false)
        );
        assert_eq!(results[3], (None, true));
    }

    /// Every rectangle the open palette dialog fills with its surface
    /// colour has the dialog's round corners: no square fill inside shows
    /// past them.
    #[test]
    fn the_palette_dialog_paints_no_square_corners() {
        let ctx = egui::Context::default();
        ctx.global_style_mut(|style| style.animation_time = 0.0);
        let theme = theme(&ctx);
        let mut open = true;
        let mut fills = Vec::new();
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                CommandDialog::new(&mut open).show(ui.ctx(), palette());
            });
            output.textures_delta.clear();
            fills.clear();
            fn walk(shape: &egui::Shape, out: &mut Vec<egui::epaint::RectShape>) {
                match shape {
                    egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
                    egui::Shape::Rect(rect) => out.push(rect.clone()),
                    _ => {}
                }
            }
            let mut rects = Vec::new();
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut rects);
            }
            fills.extend(
                rects
                    .iter()
                    .filter(|rect| rect.fill == theme.popover && rect.rect.width() > 100.0)
                    .map(|rect| rect.corner_radius),
            );
        }
        assert!(!fills.is_empty(), "the dialog paints its surface");
        assert!(
            fills.iter().all(|radius| radius.nw > 0),
            "square fills: {fills:?}"
        );
    }

    /// Commands without an icon start their labels in line with those
    /// that have one, in a palette where some do.
    #[test]
    fn labels_line_up_past_the_icon_column() {
        let ctx = egui::Context::default();
        let mut lefts = std::collections::HashMap::new();
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let icon = egui::Image::new(egui::ImageSource::Uri("bytes://icon".into()));
                Command::new("aligned")
                    .width(300.0)
                    .group(CommandGroup::new("Issues").item(CommandItem::new("New").icon(icon)))
                    .group(CommandGroup::new("Go to").item(CommandItem::new("Settings")))
                    .show(ui);
            });
            output.textures_delta.clear();
            let mut stack: Vec<egui::Shape> = output
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect();
            while let Some(shape) = stack.pop() {
                match shape {
                    egui::Shape::Vec(shapes) => stack.extend(shapes),
                    egui::Shape::Text(text) => {
                        lefts.insert(text.galley.text().to_owned(), text.pos.x);
                    }
                    _ => {}
                }
            }
        }
        assert_eq!(lefts.get("New"), lefts.get("Settings"), "{lefts:?}");
    }

    #[test]
    fn a_palette_in_a_horizontal_row_still_stacks_its_commands() {
        let ctx = egui::Context::default();
        let mut height = 0.0;
        // Twice: a scroll area learns its content's height on the first frame.
        for _ in 0..2 {
            crate::input::test_frame(&ctx, egui::RawInput::default(), |ui| {
                ui.horizontal(|ui| {
                    let palette = Command::new("in-row")
                        .max_height(400.0)
                        .width(300.0)
                        .group(CommandGroup::new("Tools").items(
                            ["Palette", "Terminal", "Globe", "Clock"].map(CommandItem::new),
                        ));
                    height = palette.show(ui).response.rect.height();
                });
            });
        }
        assert!(height > 100.0, "four rows stack under the field: {height}");
    }
}
