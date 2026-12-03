//! One picker, choosing one value from a set, drawn by a style, as in
//! SwiftUI.
//!
//! A [`Picker`] says what it is: the value it is bound to, its options
//! (each with a label and, as a style needs, a description, an icon or a
//! picture), its [`Size`] and [`Tint`]. A [`PickerStyle`] decides how it
//! looks and how its options are laid out: a menu that drops down from a
//! trigger, a group of radio buttons, a segmented bar, a row of picture
//! tiles, or a grid of cards. The built-in styles are in [`picker_styles`];
//! an app can write its own and set it for one picker with
//! [`Picker::style`] or for every picker in a part of the window with
//! [`UiExt::picker_style`](crate::UiExt::picker_style).
//!
//! Typed search with free text stays a separate component, the
//! [`Combobox`](crate::Combobox), as SwiftUI keeps a text field with
//! suggestions apart from its picker. It draws its trigger and list with
//! the [`picker_styles::Menu`] style's code.

use std::borrow::Cow;
use std::sync::Arc;

use egui::{
    Color32, CursorIcon, EventFilter, FontId, Galley, Image, Key, Rect, Response, Role, Sense, Ui,
    Vec2, WidgetInfo, WidgetText, vec2,
};

use crate::{ControlState, Size, Tint, Tokens, environment, paint};

pub(crate) mod list;
pub(crate) mod menu;
pub mod picker_styles;

/// An option of a [`Picker`] or a [`Combobox`](crate::Combobox): the
/// value it stands for, the label it shows and, for the styles that draw
/// them, a description, an icon or a picture.
#[must_use = "add it to a picker with `.entry(option)` or `.group(...)`"]
#[derive(Debug)]
pub struct PickerOption<'a, T> {
    pub(crate) value: T,
    pub(crate) label: WidgetText,
    pub(crate) description: Option<WidgetText>,
    pub(crate) icon: Option<Image<'a>>,
    pub(crate) picture: Option<Image<'a>>,
    pub(crate) disabled: bool,
    pub(crate) group: Option<usize>,
}

impl<'a, T> PickerOption<'a, T> {
    /// An option for `value`, labelled `label`.
    pub fn new(value: T, label: impl Into<WidgetText>) -> Self {
        Self {
            value,
            label: label.into(),
            description: None,
            icon: None,
            picture: None,
            disabled: false,
            group: None,
        }
    }

    /// Supporting text under the label, which the
    /// [`Radio`](picker_styles::Radio) and [`Cards`](picker_styles::Cards)
    /// styles show.
    pub fn description(mut self, description: impl Into<WidgetText>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// An icon before the label, tinted with the text.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// A picture of the option, which the
    /// [`Tiles`](picker_styles::Tiles) and
    /// [`PictureCards`](picker_styles::PictureCards) styles show. To paint
    /// the pictures instead, give the picker [`Picker::pictures`].
    pub fn picture(mut self, picture: impl Into<Image<'a>>) -> Self {
        self.picture = Some(picture.into());
        self
    }

    /// Shows the option dimmed and keeps it from being chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// The options of a picker or combobox and the groups they fall in.
pub(crate) struct Options<'a, T> {
    pub(crate) items: Vec<PickerOption<'a, T>>,
    pub(crate) groups: Vec<WidgetText>,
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
    pub(crate) fn push(&mut self, item: PickerOption<'a, T>) {
        self.items.push(item);
    }

    pub(crate) fn group(
        &mut self,
        heading: impl Into<WidgetText>,
        items: impl IntoIterator<Item = PickerOption<'a, T>>,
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
        filter_labels(self.items.iter().map(|item| item.label.text()), query)
    }

    /// The list entries for the `visible` options: a heading where a group
    /// starts, then its rows.
    pub(crate) fn entries<'r>(
        &'r self,
        visible: &'r [(usize, Vec<std::ops::Range<usize>>)],
        highlight_matches: bool,
        mut mark: impl FnMut(usize) -> (list::Trailing, bool),
        mut disabled: impl FnMut(usize) -> bool,
    ) -> Vec<list::Entry<'r>> {
        let mut entries = Vec::new();
        let mut group = None;
        for (index, ranges) in visible {
            let item = &self.items[*index];
            if item.group != group {
                group = item.group;
                if let Some(heading) = group.and_then(|group| self.groups.get(group)) {
                    entries.push(list::Entry::Heading(heading));
                }
            }
            let (trailing, selected) = mark(*index);
            entries.push(list::Entry::Row(list::Row {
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

/// How a [`PickerStyle`] lays a picker's options out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PickerLayout {
    /// One trigger showing the chosen option, which opens a list of all of
    /// them with search, groups and keyboard control. The style paints the
    /// trigger; the list is the picker's own.
    Menu,
    /// The options side by side, `spacing` points apart, wrapping onto
    /// more rows when `wrap` and the row runs out of room.
    Row {
        /// The gap between options, in points.
        spacing: f32,
        /// Whether the options wrap onto more rows.
        wrap: bool,
    },
    /// The options one under another, `spacing` points apart.
    Column {
        /// The gap between options, in points.
        spacing: f32,
    },
    /// Equal columns across the width, as many as fit at least `min_width`
    /// points each, `spacing` apart. The options in a row share the tallest
    /// one's height.
    Grid {
        /// The narrowest a column may be, in points.
        min_width: f32,
        /// The gap between columns and rows, in points.
        spacing: f32,
    },
}

/// What an option's picture showed, from
/// [`PickerConfiguration::paint_picture`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerPicture {
    /// The picture was painted.
    Shown,
    /// The option has a picture, not ready yet: the style shows a
    /// placeholder.
    Loading,
    /// The option has no picture.
    Missing,
}

/// Paints option `index`'s picture in a rect, for [`Picker::pictures`].
pub type PicturePainter<'a> = &'a dyn Fn(&Ui, usize, Rect) -> PickerPicture;

/// Draws a [`Picker`], like SwiftUI's `PickerStyle`.
///
/// The picker does everything else: it lays its options out as
/// [`layout`](Self::layout) says, takes their space, follows the pointer
/// and keyboard, and tells screen readers what each is. The style measures
/// and paints one option at a time from a [`PickerConfiguration`], or the
/// trigger of a [`PickerLayout::Menu`].
///
/// ```
/// use egui::{Color32, FontId, Vec2, vec2};
/// use fastframe_ui::{PickerConfiguration, PickerLayout, PickerStyle};
///
/// /// Words in a row that wash with the accent when chosen.
/// struct Chips;
///
/// impl PickerStyle for Chips {
///     fn layout(&self, _horizontal: bool) -> PickerLayout {
///         PickerLayout::Row { spacing: 8.0, wrap: true }
///     }
///
///     fn size(&self, ui: &egui::Ui, option: &PickerConfiguration<'_>) -> Vec2 {
///         option.label_galley(ui, FontId::proportional(14.0)).size() + vec2(16.0, 12.0)
///     }
///
///     fn paint(&self, ui: &egui::Ui, option: &PickerConfiguration<'_>) {
///         let theme = fastframe_ui::tokens(ui.ctx());
///         let (fill, text) = if option.state.selected || option.state.hovered {
///             (theme.accent, theme.accent_foreground)
///         } else {
///             (Color32::TRANSPARENT, theme.foreground)
///         };
///         ui.painter().rect_filled(option.rect, theme.shape.radius, fill);
///         option.paint_label(ui, FontId::proportional(14.0), text);
///         option.paint_focus_ring(ui, theme.shape.radius);
///     }
/// }
/// ```
pub trait PickerStyle: Send + Sync + std::any::Any {
    /// How the options are laid out; `horizontal` is
    /// [`Picker::horizontal`], which styles with a choice follow.
    fn layout(&self, horizontal: bool) -> PickerLayout;

    /// The size of one option, from its configuration (its `rect` is not
    /// known yet). In a [`PickerLayout::Grid`] the width is the column's,
    /// whatever this says. Not asked in a [`PickerLayout::Menu`], whose
    /// trigger is as wide as its widest option.
    fn size(&self, ui: &Ui, option: &PickerConfiguration<'_>) -> Vec2 {
        let _ = (ui, option);
        Vec2::ZERO
    }

    /// Paints one option, or a [`PickerLayout::Menu`]'s trigger.
    fn paint(&self, ui: &Ui, option: &PickerConfiguration<'_>);

    /// Paints over the options once they are all painted, such as the
    /// outline round a segmented bar.
    fn paint_group(&self, ui: &Ui, group: &PickerGroupConfiguration<'_>) {
        let _ = (ui, group);
    }

    /// The pointer to show over an option that can be chosen.
    fn cursor(&self) -> Option<CursorIcon> {
        None
    }
}

/// Everything a [`PickerStyle`] needs to measure and draw one option, or a
/// [`PickerLayout::Menu`]'s trigger.
pub struct PickerConfiguration<'a> {
    /// Where the option is. Unknown while the style measures it.
    pub rect: Rect,
    /// Its widget id, the one its [`Response`](egui::Response) carries:
    /// for registering the control with something of the app's own, such
    /// as a focus outline it draws itself.
    pub id: egui::Id,
    /// Its size.
    pub size: Size,
    /// The colour to mark the choice in, if the picker names one: see
    /// [`Self::accent`].
    pub tint: Option<Tint>,
    /// What it is doing: selected when it is the chosen option.
    pub state: ControlState,
    /// A menu's list is open (a menu's trigger only).
    pub open: bool,
    /// How far the choice has animated onto it, from 0 to 1.
    pub selection: f32,
    /// Which option it is, from 0. A menu's trigger has the chosen
    /// option's, or 0.
    pub index: usize,
    /// How many options the picker has.
    pub count: usize,
    /// The option's label. A menu's trigger has the chosen option's, after
    /// any title prefix, or the placeholder.
    pub label: &'a WidgetText,
    /// Supporting text under the label.
    pub description: Option<&'a WidgetText>,
    /// The icon before the label. A menu's trigger has the icon that
    /// replaces its chevron.
    pub icon: Option<&'a Image<'a>>,
    /// The width the option may take: its column's in a grid, the row's in
    /// a wrapping row or column, unbounded otherwise.
    pub available_width: f32,
    /// The size a picture should be drawn at, from
    /// [`Picker::picture_size`].
    pub picture_size: Vec2,
    /// A menu's trigger shows its placeholder: nothing is chosen.
    pub placeholder: bool,
    /// A menu's trigger shows its clear button in place of the chevron.
    pub clear: bool,
    picture: Option<&'a Image<'a>>,
    pictures: Option<PicturePainter<'a>>,
}

impl<'a> std::fmt::Debug for PickerConfiguration<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PickerConfiguration")
            .finish_non_exhaustive()
    }
}

impl PickerConfiguration<'_> {
    /// The colour that marks the choice: the tint's, or the theme's
    /// primary colour.
    #[must_use]
    pub fn accent(&self, theme: &Tokens) -> Color32 {
        self.tint.unwrap_or(Tint::Primary).fill(theme).background
    }

    /// Paints the option's picture filling `rect`: its
    /// [`PickerOption::picture`], else what [`Picker::pictures`] paints.
    pub fn paint_picture(&self, ui: &Ui, rect: Rect) -> PickerPicture {
        if let Some(picture) = self.picture {
            picture.clone().paint_at(ui, rect);
            PickerPicture::Shown
        } else if let Some(paint) = self.pictures {
            paint(ui, self.index, rect)
        } else {
            PickerPicture::Missing
        }
    }

    /// The label laid out on one line in `font`.
    #[must_use]
    pub fn label_galley(&self, ui: &Ui, font: FontId) -> Arc<Galley> {
        crate::bidi::reorder(self.label.clone().into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            font,
        ))
    }

    /// Paints the label in `font` and `color`, centred in the option.
    pub fn paint_label(&self, ui: &Ui, font: FontId, color: Color32) {
        let galley = self.label_galley(ui, font);
        let position = egui::pos2(
            self.rect.center().x - galley.size().x / 2.0,
            paint::text_top(ui.ctx(), self.rect.center().y, &galley),
        );
        crate::rich_text::paint(ui.painter(), position, galley, color, self.label);
    }

    /// The theme's focus ring around the option, while it has focus from the keyboard.
    pub fn paint_focus_ring(&self, ui: &Ui, radius: f32) {
        if self.state.keyboard_focused {
            paint::focus_ring(ui.painter(), self.rect, radius, &crate::tokens(ui.ctx()));
        }
    }
}

/// Everything a [`PickerStyle`] needs to paint over a whole picker, in
/// [`PickerStyle::paint_group`].
#[derive(Debug)]
pub struct PickerGroupConfiguration<'a> {
    /// Round every option.
    pub rect: Rect,
    /// Where each option is, in order.
    pub options: &'a [Rect],
    /// The options' size.
    pub size: Size,
    /// The colour to mark the choice in, if the picker names one.
    pub tint: Option<Tint>,
    /// The picker can be used.
    pub enabled: bool,
}

crate::environment::style_key!(
    /// The key of the [`PickerStyle`] set around a point, for a
    /// [`Look`](crate::Look).
    PickerStyleKey,
    PickerStyle,
    "fastframe-ui-env-picker-style"
);

/// Sets the picker style for everything `add_contents` draws.
pub(crate) fn with_style<R>(
    ui: &mut Ui,
    style: Arc<dyn PickerStyle>,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    environment::with::<PickerStyleKey, R>(ui, style, add_contents)
}

/// A picker's style: its own, or the one set around it.
type Resolved<'a> = crate::environment::Styled<'a, dyn PickerStyle>;

/// Chooses one value from a set, like SwiftUI's `Picker`. Bound to a value
/// of any type that compares and clones; the picker changes it when an
/// option is chosen.
///
/// Its style decides how it looks: [`picker_styles::Menu`] (the default),
/// [`Radio`](picker_styles::Radio), [`Segmented`](picker_styles::Segmented),
/// [`Tiles`](picker_styles::Tiles), [`Cards`](picker_styles::Cards) and
/// [`PictureCards`](picker_styles::PictureCards), or one of your own.
///
/// A menu opens with Space, Enter or the arrows, moves through its options
/// with the arrows, Home and End, jumps to an option by its first letter,
/// chooses with Enter or Space and closes with Escape. Typing on a closed
/// menu chooses the next option starting with that letter. In the other
/// styles each option takes focus, and while one has it the arrow keys
/// choose the next or previous enabled option, wrapping round.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, language: &mut Option<&'static str>) {
/// use fastframe_ui::{Picker, PickerOption, UiExt, picker_styles};
///
/// ui.add(
///     Picker::new("language", language)
///         .placeholder("Language")
///         .item(Some("rust"), "Rust")
///         .item(Some("go"), "Go")
///         .entry(PickerOption::new(Some("cobol"), "COBOL").disabled(true))
///         .searchable(true)
///         .cleanable(true),
/// );
///
/// let mut period = "week";
/// ui.add(
///     Picker::new("period", &mut period)
///         .items([("day", "Day"), ("week", "Week"), ("month", "Month")])
///         .style(&picker_styles::Segmented),
/// );
///
/// // Every picker in here, unless it picks its own style.
/// ui.picker_style(picker_styles::Radio, |ui| {
///     let mut billing = 0;
///     ui.add(Picker::new("billing", &mut billing).items([(0, "Monthly"), (1, "Yearly")]));
/// });
/// # }
/// ```
#[must_use = "add it with `ui.add(picker)`"]
pub struct Picker<'a, T> {
    id_salt: egui::IdSalt,
    value: &'a mut T,
    options: Options<'a, T>,
    style: Option<&'a (dyn PickerStyle + 'static)>,
    size: Option<Size>,
    tint: Option<Tint>,
    disabled: bool,
    horizontal: bool,
    picture_size: Vec2,
    pictures: Option<PicturePainter<'a>>,
    menu: menu::Settings<'a, T>,
}

impl<'a, T> std::fmt::Debug for Picker<'a, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picker").finish_non_exhaustive()
    }
}

impl<'a, T: PartialEq + Clone> Picker<'a, T> {
    /// A picker bound to `value`, with no options yet. `id_salt` tells it
    /// apart from other pickers in the same `Ui`.
    pub fn new(id_salt: impl egui::AsIdSalt, value: &'a mut T) -> Self {
        Self {
            id_salt: egui::IdSalt::new(id_salt),
            value,
            options: Options::default(),
            style: None,
            size: None,
            tint: None,
            disabled: false,
            horizontal: false,
            picture_size: Vec2::new(92.0, 58.0),
            pictures: None,
            menu: menu::Settings::default(),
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

    /// Adds an option built with [`PickerOption`], for a description, an
    /// icon, a picture or a disabled option.
    pub fn entry(mut self, option: PickerOption<'a, T>) -> Self {
        self.options.push(option);
        self
    }

    /// Adds a group of options under a heading, which a menu shows.
    pub fn group(
        mut self,
        heading: impl Into<WidgetText>,
        options: impl IntoIterator<Item = PickerOption<'a, T>>,
    ) -> Self {
        self.options.group(heading, options);
        self
    }

    /// Draws this picker with `style`, whatever the environment sets.
    pub fn style(mut self, style: &'a (dyn PickerStyle + 'static)) -> Self {
        self.style = Some(style);
        self
    }

    /// How large it draws. Medium unless the environment's
    /// [`control_size`](crate::UiExt::control_size) says otherwise.
    pub fn size(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// Shorthand for [`Size::Small`].
    pub fn small(self) -> Self {
        self.size(Size::Small)
    }

    /// Shorthand for [`Size::XSmall`].
    pub fn xsmall(self) -> Self {
        self.size(Size::XSmall)
    }

    /// Shorthand for [`Size::Large`].
    pub fn large(self) -> Self {
        self.size(Size::Large)
    }

    /// The colour the styles that mark the choice in a colour use, instead
    /// of the theme's primary.
    pub fn tint(mut self, tint: Tint) -> Self {
        self.tint = Some(tint);
        self
    }

    /// Shows the picker dimmed and keeps it from changing.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Lays the options out in a row, in the styles that offer both, such
    /// as [`Radio`](picker_styles::Radio).
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }

    /// The size pictures are drawn at in [`Tiles`](picker_styles::Tiles),
    /// instead of 92 by 58 points.
    pub fn picture_size(mut self, size: Vec2) -> Self {
        self.picture_size = size;
        self
    }

    /// Paints each option's picture, for options with no
    /// [`PickerOption::picture`]: called with the option's index and the
    /// rect to fill, it says whether it painted one.
    pub fn pictures(mut self, paint: PicturePainter<'a>) -> Self {
        self.pictures = Some(paint);
        self
    }

    /// What a menu's trigger says while no option holds the value, instead
    /// of "Please select".
    pub fn placeholder(mut self, placeholder: impl Into<WidgetText>) -> Self {
        self.menu.placeholder = Some(placeholder.into());
        self
    }

    /// The name assistive technology reads for a menu, instead of the
    /// placeholder.
    pub fn label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.menu.label = Some(label.into());
        self
    }

    /// Puts a search field at the top of a menu's list that filters the
    /// options as you type.
    pub fn searchable(mut self, searchable: bool) -> Self {
        self.menu.searchable = searchable;
        self
    }

    /// What the search field says while empty, instead of "Search...".
    pub fn search_placeholder(mut self, placeholder: impl Into<WidgetText>) -> Self {
        self.menu.search_placeholder = Some(placeholder.into());
        self
    }

    /// Draws the part of each option that matches the search in the
    /// theme's highlight colour.
    pub fn highlight_matches(mut self, highlight: bool) -> Self {
        self.menu.highlight_matches = highlight;
        self
    }

    /// What a menu's list says when no option matches, instead of an empty
    /// inbox.
    pub fn empty_text(mut self, text: impl Into<WidgetText>) -> Self {
        self.menu.empty = Some(text.into());
        self
    }

    /// A menu trigger's width, instead of its widest option's.
    pub fn width(mut self, width: f32) -> Self {
        self.menu.width = Some(width);
        self
    }

    /// A menu list's width, instead of the trigger's.
    pub fn menu_width(mut self, width: f32) -> Self {
        self.menu.menu_width = Some(width);
        self
    }

    /// A menu list's greatest height before it scrolls, instead of 320
    /// points.
    pub fn menu_max_height(mut self, height: f32) -> Self {
        self.menu.menu_max_height = height;
        self
    }

    /// Text before the chosen option's label in a menu's trigger, such as
    /// "Language: ".
    pub fn title_prefix(mut self, prefix: impl Into<WidgetText>) -> Self {
        self.menu.title_prefix = Some(prefix.into());
        self
    }

    /// An icon at a menu trigger's end in place of the chevron.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.menu.icon = Some(icon.into());
        self
    }

    /// The style it draws with: its own, the one set around it, or
    /// [`picker_styles::Menu`].
    fn resolved_style(&self, ctx: &egui::Context) -> Resolved<'a> {
        environment::style::<PickerStyleKey>(ctx, self.style, &picker_styles::Menu)
    }

    fn resolved_size(&self, ctx: &egui::Context) -> Size {
        self.size
            .or_else(|| environment::control_size(ctx))
            .unwrap_or_default()
    }
}

impl<T: PartialEq + Clone + Default> Picker<'_, T> {
    /// Shows a clear button in place of a menu's chevron while an option is
    /// chosen, which sets the value back to its default (`None` for an
    /// `Option`).
    pub fn cleanable(mut self, cleanable: bool) -> Self {
        self.menu.clear_to = cleanable.then(T::default);
        self
    }
}

/// The option the arrow keys move to from `from`: `delta` enabled options
/// on, wrapping round. `None` when no other option is enabled.
pub(crate) fn step_selection(
    enabled: impl Fn(usize) -> bool,
    len: usize,
    from: usize,
    delta: isize,
) -> Option<usize> {
    let len = len as isize;
    if len == 0 || delta == 0 {
        return None;
    }
    let mut index = from as isize;
    for _ in 0..len {
        index = (index + delta.signum()).rem_euclid(len);
        if enabled(index as usize) {
            return (index as usize != from).then_some(index as usize);
        }
    }
    None
}

/// Which way the pressed arrow keys move a picker's choice.
fn arrow_delta(ui: &Ui) -> isize {
    ui.input(|input| {
        let forward = input.num_presses(Key::ArrowDown) + input.num_presses(Key::ArrowRight);
        let back = input.num_presses(Key::ArrowUp) + input.num_presses(Key::ArrowLeft);
        forward as isize - back as isize
    })
}

/// The width a label may wrap at in `ui`, as a checkbox's row measures it:
/// the row's in a wrapping row, the column's in a column, unbounded in a
/// row that does not wrap.
fn wrap_width(ui: &Ui) -> f32 {
    let layout = ui.layout();
    if layout.is_horizontal() {
        if layout.main_wrap {
            ui.max_rect().width()
        } else {
            f32::INFINITY
        }
    } else {
        ui.available_width()
    }
}

impl<T: PartialEq + Clone> egui::Widget for Picker<'_, T> {
    fn ui(self, ui: &mut Ui) -> Response {
        let style = self.resolved_style(ui.ctx());
        match style.layout(self.horizontal) {
            PickerLayout::Menu => menu::show(self, ui, &*style),
            layout => self.show_inline(ui, &*style, layout),
        }
    }
}

impl<T: PartialEq + Clone> Picker<'_, T> {
    /// Draws every option where `layout` puts it.
    fn show_inline(self, ui: &mut Ui, style: &dyn PickerStyle, layout: PickerLayout) -> Response {
        let id = ui.make_persistent_id(self.id_salt);
        let size = self.resolved_size(ui.ctx());
        let group_enabled = ui.is_enabled() && !self.disabled;
        let items = &self.options.items;
        let count = items.len();
        let enabled = |index: usize| group_enabled && !items[index].disabled;
        let item_id = |index: usize| id.with(index);
        let mut selected = items.iter().position(|item| item.value == *self.value);
        let mut changed = false;

        // The arrow keys, read before drawing so the new choice paints now.
        let focused =
            (0..count).find(|&index| ui.memory(|memory| memory.has_focus(item_id(index))));
        if let Some(focused) = focused {
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    item_id(focused),
                    EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                );
            });
            if let Some(next) = step_selection(enabled, count, focused, arrow_delta(ui)) {
                ui.memory_mut(|memory| memory.request_focus(item_id(next)));
                changed |= selected != Some(next);
                selected = Some(next);
            }
        }

        let tint = self.tint;
        let configuration = |index: usize, available_width: f32| {
            let item = &items[index];
            PickerConfiguration {
                rect: Rect::NOTHING,
                id: item_id(index),
                size,
                tint,
                state: ControlState {
                    selected: selected == Some(index),
                    enabled: enabled(index),
                    ..ControlState::default()
                },
                open: false,
                selection: 0.0,
                index,
                count,
                label: &item.label,
                description: item.description.as_ref(),
                icon: item.icon.as_ref(),
                available_width,
                picture_size: self.picture_size,
                placeholder: false,
                clear: false,
                picture: item.picture.as_ref(),
                pictures: self.pictures,
            }
        };
        let cursor = style.cursor();
        let mut clicked = None;
        let mut rects = Vec::with_capacity(count);
        let mut responses: Option<Response> = None;
        // Interacts with and paints option `index` in `rect`.
        let mut show = |ui: &Ui, mut option: PickerConfiguration<'_>, rect: Rect| {
            let index = option.index;
            let sense = if option.state.enabled {
                Sense::click()
            } else {
                Sense::hover()
            };
            let response = ui.interact(rect, item_id(index), sense);
            let on = option.state.selected;
            let enabled = option.state.enabled;
            response.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, enabled, on, option.label.text())
            });
            if response.clicked() && !on {
                clicked = Some(index);
            }
            option.rect = rect;
            option.state.hovered = response.hovered();
            option.state.pressed = response.is_pointer_button_down_on();
            option.state.focused = response.has_focus();
            option.state.keyboard_focused = crate::keyboard_focused(&response);
            option.selection = ui
                .ctx()
                .animate_bool_responsive(item_id(index).with("mark"), on);
            if ui.is_rect_visible(rect) {
                style.paint(ui, &option);
            }
            let response = match cursor {
                Some(cursor) if enabled && !on => response.on_hover_cursor(cursor),
                _ => response,
            };
            rects.push(rect);
            responses = Some(match responses.take() {
                Some(all) => all | response,
                None => response,
            });
        };

        let inner = match layout {
            PickerLayout::Row { spacing, wrap } => {
                let add = |ui: &mut Ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(spacing);
                    for index in 0..count {
                        let option = configuration(index, wrap_width(ui));
                        let (_, rect) = ui.allocate_space(style.size(ui, &option));
                        show(ui, option, rect);
                    }
                };
                if wrap {
                    ui.horizontal_wrapped(add).response
                } else {
                    let height = (0..count)
                        .map(|index| style.size(ui, &configuration(index, f32::INFINITY)).y)
                        .fold(0.0, f32::max);
                    crate::paint::row(ui, height, add).response
                }
            }
            PickerLayout::Column { spacing } => {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(spacing);
                    for index in 0..count {
                        let option = configuration(index, wrap_width(ui));
                        let (_, rect) = ui.allocate_space(style.size(ui, &option));
                        show(ui, option, rect);
                    }
                })
                .response
            }
            PickerLayout::Grid { min_width, spacing } => {
                let width = ui.available_width();
                let columns = (((width + spacing) / (min_width + spacing)).floor() as usize).max(1);
                let cell = ((width - spacing * (columns as f32 - 1.0)) / columns as f32).max(1.0);
                let heights: Vec<f32> = (0..count.div_ceil(columns))
                    .map(|row| {
                        (row * columns..((row + 1) * columns).min(count))
                            .map(|index| style.size(ui, &configuration(index, cell)).y)
                            .fold(0.0, f32::max)
                    })
                    .collect();
                let height = heights.iter().sum::<f32>()
                    + spacing * (heights.len().saturating_sub(1)) as f32;
                let (area, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                let mut top = area.top();
                for (row, row_height) in heights.iter().enumerate() {
                    for column in 0..columns {
                        let index = row * columns + column;
                        if index >= count {
                            break;
                        }
                        let left = area.left() + column as f32 * (cell + spacing);
                        let rect =
                            Rect::from_min_size(egui::pos2(left, top), vec2(cell, *row_height));
                        show(ui, configuration(index, cell), rect);
                    }
                    top += row_height + spacing;
                }
                response
            }
            PickerLayout::Menu => unreachable!("a menu draws in menu::show"),
        };

        if let (Some(first), Some(last)) = (rects.first(), rects.last()) {
            style.paint_group(
                ui,
                &PickerGroupConfiguration {
                    rect: first.union(*last),
                    options: &rects,
                    size,
                    tint,
                    enabled: group_enabled,
                },
            );
        }
        if let Some(index) = clicked {
            changed |= selected != Some(index);
            selected = Some(index);
        }

        let mut response = match responses {
            Some(items) => inner | items,
            None => inner,
        };
        if changed && let Some(index) = selected {
            *self.value = self.options.items[index].value.clone();
            response.mark_changed();
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use egui::Widget as _;

    use super::*;

    #[test]
    fn arrows_step_to_the_next_enabled_option_and_wrap() {
        let enabled = [true, false, true, true];
        let on = |index: usize| enabled[index];
        assert_eq!(step_selection(on, 4, 0, 1), Some(2));
        assert_eq!(step_selection(on, 4, 3, 1), Some(0));
        assert_eq!(step_selection(on, 4, 0, -1), Some(3));
        assert_eq!(step_selection(on, 4, 2, -1), Some(0));
    }

    #[test]
    fn arrows_stay_put_when_nothing_else_is_enabled() {
        let enabled = [true, false];
        assert_eq!(step_selection(|index| enabled[index], 2, 0, 1), None);
        assert_eq!(step_selection(|_| true, 0, 0, 1), None);
        assert_eq!(step_selection(|_| true, 2, 0, 0), None);
    }

    #[test]
    fn options_filter_by_substring_and_keep_their_groups() {
        let mut options = Options::default();
        options.group(
            "Fruit",
            [
                PickerOption::new(1, "Apple"),
                PickerOption::new(2, "Banana"),
            ],
        );
        options.group("Vegetables", [PickerOption::new(3, "Aubergine")]);
        let visible = options.filter("an");
        assert_eq!(visible, vec![(1, vec![1..3, 3..5])]);
        let all = options.filter("");
        let entries = options.entries(&all, false, |_| (list::Trailing::Nothing, false), |_| false);
        let headings: Vec<&str> = entries
            .iter()
            .filter_map(|entry| match entry {
                list::Entry::Heading(text) => Some(text.text()),
                _ => None,
            })
            .collect();
        assert_eq!(headings, vec!["Fruit", "Vegetables"]);
        assert_eq!(entries.len(), 5);
    }

    #[test]
    fn a_vertical_radio_group_stacks_options_twelve_points_apart() {
        let mut height = 0.0;
        crate::test_ui(|ui| {
            let mut value = 0;
            height = Picker::new("radio", &mut value)
                .item(0, "One")
                .item(1, "Two")
                .style(&picker_styles::Radio)
                .ui(ui)
                .rect
                .height();
        });
        assert!(height >= 16.0 * 2.0 + 12.0, "{height}");
    }

    #[test]
    fn a_segmented_bar_is_as_tall_as_its_size_and_has_no_gaps() {
        let mut bar = Rect::NOTHING;
        let mut one = Rect::NOTHING;
        crate::test_ui(|ui| {
            let mut value = 0;
            bar = Picker::new("bar", &mut value)
                .items([(0, "A"), (1, "A"), (2, "A")])
                .style(&picker_styles::Segmented)
                .ui(ui)
                .rect;
            one = Picker::new("one", &mut value)
                .item(0, "A")
                .style(&picker_styles::Segmented)
                .ui(ui)
                .rect;
        });
        assert_eq!(bar.height(), 36.0);
        assert!(
            (bar.width() - 3.0 * one.width()).abs() < 0.01,
            "{bar:?} {one:?}"
        );
    }

    #[test]
    fn clicking_an_option_chooses_it() {
        let ctx = egui::Context::default();
        let mut value = 0;
        let rect = std::cell::Cell::new(Rect::NOTHING);
        let run = |events: Vec<egui::Event>, value: &mut i32| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let response = Picker::new("click", value)
                    .items([(0, "Day"), (1, "Week")])
                    .style(&picker_styles::Segmented)
                    .ui(ui);
                rect.set(response.rect);
            });
            output.textures_delta.clear();
        };
        run(vec![], &mut value);
        let at = egui::pos2(rect.get().right() - 4.0, rect.get().center().y);
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        run(vec![egui::Event::PointerMoved(at), press(true)], &mut value);
        run(vec![press(false)], &mut value);
        assert_eq!(value, 1);
    }

    #[test]
    fn a_grid_fits_as_many_columns_as_it_can() {
        let mut rect = Rect::NOTHING;
        crate::test_ui(|ui| {
            ui.set_width(316.0);
            let mut value = 0;
            rect = Picker::new("grid", &mut value)
                .items((0..4).map(|index| (index, "Skin")))
                .style(&picker_styles::PictureCards)
                .ui(ui)
                .rect;
        });
        // Two 153-point columns of two 118.5-point cards, ten apart.
        assert_eq!(rect.width(), 316.0);
        assert!(
            (rect.height() - (2.0 * 118.5 + 10.0)).abs() < 0.01,
            "{rect:?}"
        );
    }

    #[test]
    fn a_picker_takes_its_style_from_the_environment() {
        use crate::UiExt as _;
        let mut height = 0.0;
        crate::test_ui(|ui| {
            ui.picker_style(picker_styles::Segmented, |ui| {
                let mut value = 0;
                height = Picker::new("env", &mut value)
                    .items([(0, "A"), (1, "B")])
                    .ui(ui)
                    .rect
                    .height();
            });
        });
        assert_eq!(height, 36.0);
    }
}
