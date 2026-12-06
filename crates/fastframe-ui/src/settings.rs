//! A settings window: pages in a searchable
//! sidebar, each page a column of titled groups, and each group a column
//! of rows with a title, a description and a control on the right.
//!
//! A row puts its control under its text when the page is narrow (below
//! 480 points) or when the text would get narrower than 140
//! points beside it (Spotifast and Solco wrap their setting rows the same
//! way). [`SettingItem::show`] draws one row on its own, outside the window.

use egui::{
    Align, Color32, CornerRadius, FontId, Image, Key, Layout, Rect, Response, Sense, Stroke,
    StrokeKind, TextEdit, Ui, UiBuilder, Vec2, WidgetText, pos2, vec2,
};

use crate::{
    Empty, GroupBox, ResizablePanel, ResizablePanelGroup, Sidebar, SidebarCollapsible,
    SidebarMenuItem, tokens,
};

/// A page narrower than this stacks every row's control under its text.
const STACKED_MAX_WIDTH: f32 = 480.0;
/// The narrowest a row's text may get beside its control.
const TEXT_MIN_WIDTH: f32 = 140.0;
/// The space between a row's text and its control.
const ROW_GAP: f32 = 12.0;

/// One row of a settings group: a title, a description under it, words a
/// search also finds it by, and whether it is disabled.
///
/// ```
/// use fastframe_ui::SettingItem;
///
/// let item = SettingItem::new("Dark mode")
///     .description("Switch between light and dark themes.")
///     .keywords(["theme", "appearance"]);
/// assert!(item.matches("THEME"));
/// assert!(!item.matches("font"));
/// ```
#[derive(Clone, Debug, PartialEq)]
#[must_use = "add it with `group.item(item, |ui| ...)` or `item.show(ui, |ui| ...)`"]
pub struct SettingItem {
    title: String,
    description: Option<String>,
    keywords: Vec<String>,
    disabled: bool,
    stacked: bool,
}

impl SettingItem {
    /// A row titled `title`.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            description: None,
            keywords: Vec::new(),
            disabled: false,
            stacked: false,
        }
    }

    /// Muted text under the title.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Words a search finds the row by, besides its title and description.
    pub fn keywords<S: Into<String>>(mut self, keywords: impl IntoIterator<Item = S>) -> Self {
        self.keywords = keywords.into_iter().map(Into::into).collect();
        self
    }

    /// Dims the row and its control and ignores input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Puts the control under the text even when there is room beside it,
    /// for a wide control such as a text field.
    pub fn stacked(mut self) -> Self {
        self.stacked = true;
        self
    }

    /// Whether a search for `query` finds the row: case-insensitively in
    /// its title, description or keywords. An empty query finds every row.
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        std::iter::once(&self.title)
            .chain(self.description.as_ref())
            .chain(&self.keywords)
            .any(|text| text.to_lowercase().contains(&query))
    }

    /// Draws the row on its own, outside a [`Settings`] window, as a row
    /// of a [`SettingGroupUi`] is drawn: its text on the left and
    /// `control` on the right, or under the text when the text would get
    /// narrower than 140 points beside it (or the item is
    /// [`stacked`](Self::stacked)). For an app's own settings column or a
    /// dialog. It draws no hairline above itself, and does not search:
    /// leave out rows [`matches`](Self::matches) rejects.
    ///
    /// ```
    /// # fn ui(ui: &mut egui::Ui, sounds: &mut bool) {
    /// use fastframe_ui::SettingItem;
    ///
    /// SettingItem::new("Sounds")
    ///     .description("Play a sound when a message arrives.")
    ///     .show(ui, |ui| {
    ///         ui.checkbox(sounds, "");
    ///     });
    /// # }
    /// ```
    pub fn show(self, ui: &mut Ui, control: impl FnOnce(&mut Ui)) -> Response {
        setting_row(ui, &self, false, true, Some(Box::new(control)))
    }

    /// Draws the row's text on its own, with no control, as
    /// [`SettingGroupUi::note`] does.
    pub fn show_note(self, ui: &mut Ui) -> Response {
        setting_row(ui, &self, false, true, None)
    }
}

/// A page, as the first pass over the closure saw it.
#[derive(Clone, Default)]
struct PageInfo {
    title: WidgetText,
    description: Option<WidgetText>,
    icon: Option<Image<'static>>,
    groups: Vec<GroupInfo>,
}

#[derive(Clone, Debug, Default)]
struct GroupInfo {
    title: WidgetText,
    /// Whether any of its rows matches the search.
    visible: bool,
}

impl PageInfo {
    fn visible(&self) -> bool {
        self.groups.iter().any(|group| group.visible)
    }
}

/// Which page and group are selected, and the search.
#[derive(Clone, Debug, Default)]
struct Memory {
    page: usize,
    group: Option<usize>,
    scroll_to: Option<usize>,
    query: String,
}

/// The page to show: the selected one while it has rows the search finds,
/// the first that has otherwise, and the selected one (to come back to)
/// when none has.
fn shown_page(pages: &[PageInfo], selected: usize) -> usize {
    if pages.get(selected).is_some_and(PageInfo::visible) {
        return selected;
    }
    pages.iter().position(PageInfo::visible).unwrap_or(selected)
}

enum Pass {
    /// Listing pages, groups and rows for the sidebar and the search.
    Collect,
    /// Drawing one page.
    Draw { page: usize, stacked: bool },
}

/// The pages of a [`Settings`] being shown.
pub struct SettingsUi<'u> {
    pass: Pass,
    ui: Option<&'u mut Ui>,
    query: String,
    pages: Vec<PageInfo>,
    page_index: usize,
    scroll_to: Option<usize>,
}

impl<'u> std::fmt::Debug for SettingsUi<'u> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingsUi").finish_non_exhaustive()
    }
}

/// One page being listed or drawn.
#[derive(Debug)]
pub struct SettingPageUi<'u, 'p> {
    settings: &'p mut SettingsUi<'u>,
    group_index: usize,
    /// How many of its groups are drawn so far.
    drawn: usize,
}

/// One group being listed or drawn.
pub struct SettingGroupUi<'g> {
    ui: Option<&'g mut Ui>,
    query: &'g str,
    stacked: bool,
    any: &'g mut bool,
    /// How many of its rows are drawn so far.
    rows: usize,
}

impl<'g> std::fmt::Debug for SettingGroupUi<'g> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingGroupUi").finish_non_exhaustive()
    }
}

impl<'u> SettingsUi<'u> {
    /// Adds a page titled `title` to the sidebar, with `add` listing its
    /// groups.
    pub fn page(
        &mut self,
        title: impl Into<WidgetText>,
        add: impl FnOnce(&mut SettingPageUi<'u, '_>),
    ) {
        let index = self.page_index;
        self.page_index += 1;
        match self.pass {
            Pass::Collect => {
                self.pages.push(PageInfo {
                    title: title.into(),
                    ..PageInfo::default()
                });
                add(&mut SettingPageUi {
                    settings: self,
                    group_index: 0,
                    drawn: 0,
                });
            }
            Pass::Draw { page, .. } if page == index => {
                let info = self.pages[index].clone();
                if let Some(ui) = self.ui.as_deref_mut() {
                    page_header(ui, &info);
                }
                add(&mut SettingPageUi {
                    settings: self,
                    group_index: 0,
                    drawn: 0,
                });
                // The page's margin under its last group.
                if let Some(ui) = self.ui.as_deref_mut() {
                    ui.add_space(tokens(ui.ctx()).shape.metrics.settings.page.y);
                }
            }
            Pass::Draw { .. } => {}
        }
    }
}

impl SettingPageUi<'_, '_> {
    /// Muted text under the page's title.
    pub fn description(&mut self, description: impl Into<WidgetText>) {
        if let Pass::Collect = self.settings.pass
            && let Some(page) = self.settings.pages.last_mut()
        {
            page.description = Some(description.into());
        }
    }

    /// An icon before the page's name in the sidebar.
    pub fn icon(&mut self, icon: impl Into<Image<'static>>) {
        if let Pass::Collect = self.settings.pass
            && let Some(page) = self.settings.pages.last_mut()
        {
            page.icon = Some(icon.into());
        }
    }

    /// A group titled `title` (or untitled, when empty), with `add` adding
    /// its rows. With more than one titled group, the sidebar lists the
    /// groups under the page and jumps to each.
    pub fn group(
        &mut self,
        title: impl Into<WidgetText>,
        add: impl FnOnce(&mut SettingGroupUi<'_>),
    ) {
        let index = self.group_index;
        self.group_index += 1;
        let settings = &mut *self.settings;
        let query = settings.query.clone();
        match settings.pass {
            Pass::Collect => {
                let mut any = false;
                add(&mut SettingGroupUi {
                    ui: None,
                    query: &query,
                    stacked: false,
                    any: &mut any,
                    rows: 0,
                });
                if let Some(page) = settings.pages.last_mut() {
                    page.groups.push(GroupInfo {
                        title: title.into(),
                        visible: any,
                    });
                }
            }
            Pass::Draw { page, stacked } => {
                let visible = settings.pages[page]
                    .groups
                    .get(index)
                    .is_some_and(|group| group.visible);
                let Some(ui) = settings.ui.as_deref_mut() else {
                    return;
                };
                if !visible {
                    return;
                }
                let title: WidgetText = title.into();
                let metrics = tokens(ui.ctx()).shape.metrics.settings;
                // The page's margin above the first group, the gap
                // between groups above the rest.
                let above = if self.drawn == 0 {
                    metrics.page.y
                } else {
                    metrics.group_gap
                };
                self.drawn += 1;
                let clamp = |value: f32| value.round().clamp(0.0, 127.0) as i8;
                let margin = egui::Margin {
                    left: clamp(metrics.page.x),
                    right: clamp(metrics.page.x),
                    top: clamp(above),
                    bottom: 0,
                };
                let shown = egui::Frame::new().inner_margin(margin).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let mut group = GroupBox::new().inner_padding(metrics.group.padding);
                    if !title.is_empty() {
                        group = group.title(title);
                    }
                    group.show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = metrics.row_gap;
                        let mut any = false;
                        add(&mut SettingGroupUi {
                            ui: Some(ui),
                            query: &query,
                            stacked,
                            any: &mut any,
                            rows: 0,
                        });
                    });
                });
                if settings.scroll_to == Some(index) {
                    ui.scroll_to_rect(shown.response.rect, Some(Align::TOP));
                    settings.scroll_to = None;
                }
            }
        }
    }
}

impl SettingGroupUi<'_> {
    /// A row with `item`'s text on the left and `control` on the right, or
    /// under the text when there is no room beside it. Rows the search
    /// does not find are left out, and `control` is not called for them.
    pub fn item(&mut self, item: SettingItem, control: impl FnOnce(&mut Ui)) {
        if !item.matches(self.query) {
            return;
        }
        *self.any = true;
        let first = self.rows == 0;
        if let Some(ui) = self.ui.as_deref_mut() {
            self.rows += 1;
            setting_row(ui, &item, self.stacked, first, Some(Box::new(control)));
        }
    }

    /// A row with only text, such as a note on what the group does.
    pub fn note(&mut self, item: SettingItem) {
        if !item.matches(self.query) {
            return;
        }
        *self.any = true;
        let first = self.rows == 0;
        if let Some(ui) = self.ui.as_deref_mut() {
            self.rows += 1;
            setting_row(ui, &item, self.stacked, first, None);
        }
    }
}

/// Whether a row's control fits beside its text: `width` for both, the
/// control `control` wide, with the text capped at 60 % of `width`.
pub(crate) fn side_by_side(width: f32, control: f32, stacked: bool) -> Option<f32> {
    if stacked {
        return None;
    }
    let text = (width - control - ROW_GAP).min(width * 0.6);
    (text >= TEXT_MIN_WIDTH).then_some(text)
}

type Control<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

/// One row of a group: its text and control, at least the look's row
/// height and centred in it, under a hairline when the look's rows touch
/// and it is not the `first`.
fn setting_row(
    ui: &mut Ui,
    item: &SettingItem,
    stacked: bool,
    first: bool,
    control: Option<Control<'_>>,
) -> Response {
    let theme = tokens(ui.ctx());
    let metrics = theme.shape.metrics.settings;
    if metrics.row_gap <= 0.0 && !first {
        let y = ui.cursor().top();
        let rect = ui.available_rect_before_wrap();
        ui.painter().hline(
            rect.x_range(),
            y + 0.5 / ui.pixels_per_point(),
            Stroke::new(1.0 / ui.pixels_per_point(), theme.border),
        );
    }
    let id = ui.scope_id().with(("setting-row", &item.title));
    // The control's width and height as drawn last frame: the row is laid
    // out from them, so its text and its control are centred on one
    // another. A control is the app's to draw, so it is measured as drawn.
    let [measured, control_height] = ui
        .ctx()
        .data(|data| data.get_temp::<[f32; 2]>(id))
        .unwrap_or_default();
    let width = ui.available_width();
    let gap = crate::theme::spacing(ui.ctx()).xxsmall;
    let title = || {
        egui::RichText::new(&item.title)
            .font(FontId::proportional(theme.shape.type_scale.body.size))
            .color(theme.foreground)
    };
    let description = || {
        item.description.as_ref().map(|description| {
            egui::RichText::new(description)
                .font(FontId::proportional(
                    theme.shape.type_scale.subheadline.size,
                ))
                .color(theme.muted_foreground)
        })
    };
    let texts = |ui: &mut Ui| {
        crate::derived_style::set_derived_style(
            ui,
            ("fastframe_ui::setting_texts", gap.to_bits()),
            |style| style.spacing.item_spacing.y = gap,
        );
        ui.add(
            egui::Label::new(crate::bidi::label_text(
                ui,
                title(),
                egui::TextWrapMode::Wrap,
            ))
            .wrap(),
        );
        if let Some(description) = description() {
            ui.add(
                egui::Label::new(crate::bidi::label_text(
                    ui,
                    description,
                    egui::TextWrapMode::Wrap,
                ))
                .wrap(),
            );
        }
    };
    // The text's height wrapped at `text_width`, laid out as its labels
    // lay it out (egui keeps the layouts for them), so the row is laid out
    // for the text it holds this frame.
    let text_height = |ui: &Ui, text_width: f32| {
        let height = |text: egui::RichText| {
            egui::WidgetText::from(text)
                .into_galley(
                    ui,
                    Some(egui::TextWrapMode::Wrap),
                    text_width,
                    egui::FontSelection::Default,
                )
                .size()
                .y
        };
        height(title()) + description().map_or(0.0, |description| gap + height(description))
    };
    // Rows the look sets taller than their content: text and controls
    // centred in them.
    let body_line = theme.shape.type_scale.body.line_height;
    let pad = |content: f32| {
        ((metrics.row_height - content) / 2.0)
            .max(metrics.row_padding)
            .round()
    };
    // Greys a disabled row out, in the one child the row is drawn in: a
    // scope round it would cost a child `Ui` more on every row.
    let dim = |ui: &mut Ui| {
        if item.disabled {
            ui.disable();
            ui.multiply_opacity(0.5);
        }
    };
    {
        let Some(control) = control else {
            return ui
                .vertical(|ui| {
                    dim(ui);
                    ui.set_width(width);
                    // Padded as a row of one line, as notes always were.
                    let space = pad(body_line);
                    ui.add_space(space);
                    texts(ui);
                    ui.add_space(space);
                })
                .response;
        };
        let drawn_row = match side_by_side(width, measured, stacked || item.stacked) {
            Some(text_width) => {
                let text_height = text_height(ui, text_width);
                // Both laid out at the height they have, so each is centred
                // in the row rather than started at its top; on an even
                // height, so a control of an even height centres on whole
                // pixels. The text keeps the look's row padding above and
                // below it, and the row is at least the look's height.
                let text_room = text_height + 2.0 * metrics.row_padding;
                let content = (control_height.max(text_room) / 2.0).ceil() * 2.0;
                let height = content.max(metrics.row_height);
                let above = ((height - content) / 2.0).round();
                ui.vertical(|ui| {
                    dim(ui);
                    crate::derived_style::set_derived_style(
                        ui,
                        "fastframe_ui::setting_row",
                        |style| style.spacing.item_spacing.y = 0.0,
                    );
                    ui.add_space(above);
                    let row = ui
                        .allocate_ui_with_layout(
                            vec2(width, content),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                crate::derived_style::set_derived_style(
                                    ui,
                                    "fastframe_ui::setting_row_line",
                                    |style| style.spacing.item_spacing.x = ROW_GAP,
                                );
                                ui.set_min_height(content);
                                ui.allocate_ui_with_layout(
                                    vec2(text_width, text_height),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.set_width(text_width);
                                        // Centred on its capitals, as the
                                        // control beside it centres its own.
                                        let start = crate::paint::shape_count(ui);
                                        texts(ui);
                                        let end = crate::paint::shape_count(ui);
                                        crate::paint::settle_on_capitals(ui, start..end);
                                    },
                                );
                                // The control in a box as tall as it was,
                                // centred in the row. A box the row's height
                                // would measure the row rather than the
                                // control, which then never got shorter.
                                // Its widgets centre on one another as in a
                                // horizontal `Ui`, at least the interact
                                // height tall, so the box measures them.
                                let room = ui.available_rect_before_wrap();
                                let floor = ui.spacing().interact_size.y;
                                let top = room.center().y - control_height.max(floor) / 2.0;
                                let rect = Rect::from_min_max(
                                    pos2(room.left(), top),
                                    pos2(room.right(), top + floor),
                                );
                                ui.scope_builder(
                                    UiBuilder::new()
                                        .max_rect(rect)
                                        .layout(Layout::right_to_left(Align::Center)),
                                    |ui| control(ui),
                                )
                                .response
                                .rect
                            },
                        )
                        .inner;
                    ui.add_space(height - content - above);
                    row
                })
            }
            None => ui.vertical(|ui| {
                dim(ui);
                ui.set_width(width);
                let space = pad(body_line + control_height);
                ui.add_space(space);
                texts(ui);
                ui.add_space(ROW_GAP - 2.0);
                let drawn = ui
                    .horizontal(|ui| {
                        control(ui);
                    })
                    .response
                    .rect;
                ui.add_space(space);
                drawn
            }),
        };
        let drawn = drawn_row.inner;
        // The control's size, as drawn: its row hugs it. When it changed,
        // the row was laid out for the control it had before (a new width
        // can stack it, a new height moves its centre), so egui lays the
        // frame out again with it, a second pass only in the frame it
        // changes.
        let now = [drawn.width(), drawn.height()];
        let moved = |now: f32, was: f32| (now - was).abs() > 0.5;
        if moved(now[0], measured) || moved(now[1], control_height) {
            ui.ctx().data_mut(|data| data.insert_temp(id, now));
            ui.ctx()
                .request_discard("fastframe-ui setting row control changed size");
        }
        drawn_row.response
    }
}

/// A page header's margin: the look's settings
/// [`page`](crate::metrics::SettingsMetrics::page) inset, across and down.
fn page_margin(theme: &crate::Tokens) -> egui::Margin {
    let page = theme.shape.metrics.settings.page;
    let clamp = |value: f32| value.round().clamp(0.0, 127.0) as i8;
    egui::Margin::symmetric(clamp(page.x), clamp(page.y))
}

fn page_header(ui: &mut Ui, page: &PageInfo) {
    let theme = tokens(ui.ctx());
    let shown = egui::Frame::new()
        .inner_margin(page_margin(&theme))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let space = crate::theme::spacing(ui.ctx());
            ui.spacing_mut().item_spacing.y = space.medium;
            ui.add(
                // A page's title stands a clear step above its rows'
                // titles: the second-level title, not the dialog one.
                egui::Label::new(crate::bidi::label_text(
                    ui,
                    crate::rich_text::widget_text(
                        ui,
                        page.title.clone(),
                        theme.shape.type_scale.title2.font_id(ui.ctx()),
                        theme.foreground,
                    ),
                    egui::TextWrapMode::Wrap,
                ))
                .wrap(),
            );
            if let Some(description) = &page.description {
                ui.add(
                    egui::Label::new(crate::bidi::label_text(
                        ui,
                        crate::rich_text::widget_text(
                            ui,
                            description.clone(),
                            FontId::proportional(theme.shape.type_scale.body.size),
                            theme.muted_foreground,
                        ),
                        egui::TextWrapMode::Wrap,
                    ))
                    .wrap(),
                );
            }
        });
    let rect = shown.response.rect;
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, theme.border),
    );
}

/// What a [`Settings`] did this frame.
#[derive(Debug)]
pub struct SettingsResponse {
    /// The whole settings view.
    pub response: Response,
    /// The page on display.
    pub page: usize,
    /// The search, as typed.
    pub query: String,
}

/// A settings view: a searchable list of pages beside the page on display.
///
/// The closure lists the pages, their groups and their rows. It runs twice
/// a frame, once to list them for the sidebar and the search and once to
/// draw the page on display; the controls run only in the second, and
/// only for rows on display, so a click is seen once.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, dark: &mut bool) {
/// use fastframe_ui::{SettingItem, Settings, Toggle};
///
/// Settings::new("settings").show(ui, |settings| {
///     settings.page("General", |page| {
///         page.group("Appearance", |group| {
///             group.item(
///                 SettingItem::new("Dark mode").description("Use the dark theme."),
///                 |ui| {
///                     ui.add(Toggle::without_label(dark));
///                 },
///             );
///         });
///     });
/// });
/// # }
/// ```
#[must_use = "show it with `settings.show(ui, |settings| ...)`"]
#[derive(Debug)]
pub struct Settings {
    id_salt: egui::IdSalt,
    sidebar_width: f32,
    sidebar_range: std::ops::RangeInclusive<f32>,
    placeholder: WidgetText,
}

impl Settings {
    /// A settings view with a 250-point sidebar the person can resize
    /// between 160 and 360 points.
    pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
        Self {
            id_salt: egui::IdSalt::new(id_salt),
            sidebar_width: 250.0,
            sidebar_range: 160.0..=360.0,
            placeholder: "Search".into(),
        }
    }

    /// The sidebar's width at first.
    pub fn sidebar_width(mut self, width: f32) -> Self {
        self.sidebar_width = width;
        self
    }

    /// How narrow and wide the person may drag the sidebar.
    pub fn sidebar_size_range(mut self, range: std::ops::RangeInclusive<f32>) -> Self {
        self.sidebar_range = range;
        self
    }

    /// The search field's placeholder, instead of "Search", for a
    /// translated interface.
    pub fn search_placeholder(mut self, placeholder: impl Into<WidgetText>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Shows the settings in the available space.
    pub fn show(self, ui: &mut Ui, mut add: impl FnMut(&mut SettingsUi<'_>)) -> SettingsResponse {
        let id = ui
            .make_persistent_id(self.id_salt)
            .with("fastframe-settings");
        let mut memory = ui
            .ctx()
            .data(|data| data.get_temp::<Memory>(id))
            .unwrap_or_default();

        // The first pass: what pages, groups and rows there are.
        let mut collect = SettingsUi {
            pass: Pass::Collect,
            ui: None,
            query: memory.query.clone(),
            pages: Vec::new(),
            page_index: 0,
            scroll_to: None,
        };
        add(&mut collect);
        let pages = collect.pages;
        let page = shown_page(&pages, memory.page);
        if page != memory.page {
            memory.page = page;
            memory.group = None;
        }
        let any_visible = pages.iter().any(PageInfo::visible);

        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::hover());
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        let placeholder = self.placeholder;
        ResizablePanelGroup::horizontal(id.with("split"))
            .panel(
                ResizablePanel::new()
                    .size(self.sidebar_width)
                    .size_range(self.sidebar_range.clone()),
            )
            .panel(ResizablePanel::new())
            .show(&mut child, |ui, index| {
                // The panels stack their content whatever the layout the
                // view sits in (a wrapping row would lay the page's header
                // and groups side by side, past the panel's edge).
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    settings_panel(
                        ui,
                        index,
                        &pages,
                        &mut memory,
                        &placeholder,
                        any_visible,
                        &mut add,
                    );
                });
            });
        let result = SettingsResponse {
            response,
            page: memory.page,
            query: memory.query.clone(),
        };
        ui.ctx().data_mut(|data| data.insert_temp(id, memory));
        result
    }
}

/// One of the view's two panels: the sidebar (`index` 0) or the page.
fn settings_panel(
    ui: &mut Ui,
    index: usize,
    pages: &[PageInfo],
    memory: &mut Memory,
    placeholder: &WidgetText,
    any_visible: bool,
    add: &mut impl FnMut(&mut SettingsUi<'_>),
) {
    if index == 0 {
        settings_sidebar(ui, pages, memory, placeholder);
        return;
    }
    if !any_visible {
        ui.add(
            Empty::new()
                .title("No results")
                .description("Try another search.")
                .min_height(ui.available_height()),
        );
        return;
    }
    let stacked = ui.available_width() <= STACKED_MAX_WIDTH;
    let page = memory.page;
    egui::ScrollArea::vertical()
        .id_salt(("settings-page", page))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut draw = SettingsUi {
                pass: Pass::Draw { page, stacked },
                ui: Some(ui),
                query: memory.query.clone(),
                pages: pages.to_vec(),
                page_index: 0,
                scroll_to: memory.scroll_to.take(),
            };
            add(&mut draw);
        });
}

fn settings_sidebar(
    ui: &mut Ui,
    pages: &[PageInfo],
    memory: &mut Memory,
    placeholder: &WidgetText,
) {
    let width = ui.available_width();
    Sidebar::new("settings-sidebar")
        .width(width)
        .collapsible(SidebarCollapsible::None)
        .borderless()
        .show(ui, |nav| {
            nav.header(|nav| {
                search_field(nav.ui(), &mut memory.query, placeholder);
            });
            nav.content(|nav| {
                // The pages are one menu: its rows the look's row gap
                // apart, not the gap a content leaves between groups.
                let row_gap = tokens(nav.ui().ctx()).shape.metrics.sidebar_row_gap;
                nav.ui().spacing_mut().item_spacing.y = row_gap;
                for (page_ix, page) in pages.iter().enumerate() {
                    if !page.visible() {
                        continue;
                    }
                    let titled: Vec<(usize, &GroupInfo)> = page
                        .groups
                        .iter()
                        .enumerate()
                        .filter(|(_, group)| group.visible && !group.title.is_empty())
                        .collect();
                    let visible_groups = page.groups.iter().filter(|group| group.visible).count();
                    let shown = memory.page == page_ix;
                    let mut item = SidebarMenuItem::new(page.title.clone())
                        .active(shown && (memory.group.is_none() || visible_groups == 1));
                    if let Some(icon) = page.icon.clone() {
                        item = item.icon(icon);
                    }
                    if titled.len() > 1 {
                        let item = item
                            .default_open(shown)
                            .click_to_open(!shown)
                            .click_to_toggle(shown);
                        let mut picked = None;
                        let submenu = nav.submenu(item, |nav| {
                            for &(group_ix, group) in &titled {
                                let active = shown && memory.group == Some(group_ix);
                                let item = SidebarMenuItem::new(group.title.clone()).active(active);
                                if nav.item(item).clicked() {
                                    picked = Some(group_ix);
                                }
                            }
                        });
                        if submenu.response.clicked() {
                            memory.page = page_ix;
                            memory.group = None;
                        }
                        if let Some(group_ix) = picked {
                            memory.page = page_ix;
                            memory.group = Some(group_ix);
                            memory.scroll_to = Some(group_ix);
                        }
                    } else if nav.item(item).clicked() {
                        memory.page = page_ix;
                        memory.group = None;
                    }
                }
            });
        });
}

/// The search input: a bordered 32-point field with a search icon.
/// Escape clears a query; on an empty one it lets go of the field.
fn search_field(ui: &mut Ui, query: &mut String, placeholder: &WidgetText) {
    let theme = tokens(ui.ctx());
    let height = theme.shape.controls.heights[crate::Size::Medium];
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let id = ui.scope_id().with("settings-search");
    let focused = ui.memory(|memory| memory.has_focus(id));
    let radius = theme
        .shape
        .metrics
        .settings
        .group
        .radius
        .resolve(&theme, height);
    ui.painter().rect(
        rect,
        CornerRadius::from(radius),
        theme.background,
        Stroke::new(1.0, theme.input),
        StrokeKind::Inside,
    );
    let icon = Rect::from_min_size(
        pos2(rect.left() + 10.0, rect.center().y - 7.0),
        Vec2::splat(14.0),
    );
    search_glyph(ui.painter(), icon, theme.muted_foreground);
    if focused && !query.is_empty() && ui.input(|input| input.key_pressed(Key::Escape)) {
        query.clear();
        ui.memory_mut(|memory| memory.request_focus(id));
    }
    let field = Rect::from_min_max(
        pos2(icon.right() + 8.0, rect.top()),
        pos2(rect.right() - 10.0, rect.bottom()),
    );
    // One line of the font, its capitals centred (`paint::line_rect`).
    let field = crate::paint::line_rect(
        ui.ctx(),
        field.center().y,
        &FontId::proportional(theme.shape.type_scale.body.size),
        field.x_range(),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(field)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.spacing_mut().interact_size.y = field.height();
    // Laid out as the text typed into it and `paint::line_rect` are,
    // on the line's baseline, not centred in egui's rounded row.
    child.style_mut().override_text_valign = Some(egui::Align::BOTTOM);
    let response = child.add(
        TextEdit::singleline(query)
            .id(id)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .hint_text(crate::rich_text::widget_text(
                &child,
                placeholder.clone(),
                FontId::proportional(theme.shape.type_scale.body.size),
                theme.muted_foreground,
            ))
            .text_color(theme.foreground)
            .font(FontId::proportional(theme.shape.type_scale.body.size))
            .desired_width(field.width()),
    );
    if response.has_focus() {
        crate::paint::focus_ring(ui.painter(), rect, radius, &theme);
    }
}

/// Lucide's `search`.
fn search_glyph(painter: &egui::Painter, rect: Rect, color: Color32) {
    let at = |x: f32, y: f32| {
        pos2(
            rect.left() + x / 24.0 * rect.width(),
            rect.top() + y / 24.0 * rect.height(),
        )
    };
    let stroke = Stroke::new((rect.width() / 12.0).max(1.0), color);
    painter.circle_stroke(at(11.0, 11.0), rect.width() * 8.0 / 24.0, stroke);
    painter.line_segment([at(21.0, 21.0), at(16.65, 16.65)], stroke);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(title: &str, groups: &[bool]) -> PageInfo {
        PageInfo {
            title: title.into(),
            groups: groups
                .iter()
                .map(|&visible| GroupInfo {
                    title: WidgetText::default(),
                    visible,
                })
                .collect(),
            ..PageInfo::default()
        }
    }

    /// In a look whose rows touch (fastframe's, as System Settings), a
    /// row is at least the look's row height, its text and control
    /// centred in it.
    #[test]
    fn a_row_is_at_least_the_looks_row_height() {
        let ctx = egui::Context::default();
        crate::set_look(&ctx, crate::Look::fastframe());
        let mut height = 0.0;
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                height = ui
                    .scope(|ui| {
                        setting_row(
                            ui,
                            &SettingItem::new("Sounds"),
                            false,
                            true,
                            Some(Box::new(|ui: &mut Ui| {
                                ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                            })),
                        );
                    })
                    .response
                    .rect
                    .height();
            });
            output.textures_delta.clear();
        }
        assert_eq!(height, 44.0);
    }

    /// Rows give a description room of its own: System Settings' 36 and
    /// 50 scaled to 44 and about 60 in fastframe, and a step denser in Studio,
    /// 32 for one line and about 48 for two.
    #[test]
    fn rows_give_a_description_room() {
        for (look, single, double) in [
            (crate::Look::fastframe(), 44.0, 56.0..=60.0),
            (crate::Look::studio(), 32.0, 44.0..=52.0),
        ] {
            let name = look.name().to_owned();
            let (one, two) = row_heights(look);
            assert_eq!(one, single, "{name}: {one} and {two}");
            assert!(double.contains(&two), "{name}: {one} and {two}");
        }
    }

    fn row_heights(look: crate::Look) -> (f32, f32) {
        let ctx = egui::Context::default();
        crate::set_look(&ctx, look);
        let mut heights = (0.0, 0.0);
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let control = || {
                    Some(Box::new(|ui: &mut Ui| {
                        ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                    }) as Control<'_>)
                };
                let row = |ui: &mut Ui, item: &SettingItem| {
                    ui.scope(|ui| setting_row(ui, item, false, true, control()))
                        .response
                        .rect
                        .height()
                };
                heights = (
                    row(ui, &SettingItem::new("Mute")),
                    row(
                        ui,
                        &SettingItem::new("Volume").description("How loud the output is."),
                    ),
                );
            });
            output.textures_delta.clear();
        }
        heights
    }

    #[test]
    fn a_page_sits_the_looks_page_inset_in() {
        let theme = crate::Tokens::light();
        let margin = page_margin(&theme);
        let page = theme.shape.metrics.settings.page;
        assert_eq!(f32::from(margin.left), page.x);
        assert_eq!(f32::from(margin.right), page.x);
        assert_eq!(f32::from(margin.top), page.y);
    }

    #[test]
    fn a_search_finds_titles_descriptions_and_keywords() {
        let item = SettingItem::new("Font size")
            .description("The size of text in the editor.")
            .keywords(["zoom"]);
        assert!(item.matches(""));
        assert!(item.matches("font"));
        assert!(item.matches("EDITOR"));
        assert!(item.matches(" zoom "));
        assert!(!item.matches("colour"));
    }

    #[test]
    fn the_shown_page_moves_to_one_the_search_finds() {
        let pages = [page("General", &[false]), page("Fonts", &[true, false])];
        assert_eq!(shown_page(&pages, 0), 1);
        assert_eq!(shown_page(&pages, 1), 1);
        // Nothing found: keep the selection to come back to.
        let none = [page("General", &[false]), page("Fonts", &[false])];
        assert_eq!(shown_page(&none, 1), 1);
    }

    /// A row drawn on its own, `width` wide, and its 40 by 20 control,
    /// after the frames it takes to settle.
    fn standalone_row(width: f32) -> (Rect, Rect) {
        let ctx = egui::Context::default();
        let mut rects = (Rect::NOTHING, Rect::NOTHING);
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.allocate_ui(vec2(width, 400.0), |ui| {
                    let mut control = Rect::NOTHING;
                    let row = SettingItem::new("Sounds")
                        .description("Play a sound when a message arrives.")
                        .show(ui, |ui| {
                            control = ui.allocate_exact_size(vec2(40.0, 20.0), Sense::hover()).0;
                        });
                    rects = (row.rect, control);
                });
            });
            output.textures_delta.clear();
        }
        rects
    }

    /// ZapFast lays out its own settings column with rows like the
    /// window's: the control beside the text when there is room, under it
    /// when the text would get too narrow.
    #[test]
    fn a_row_on_its_own_puts_its_control_beside_or_under_its_text() {
        let (row, control) = standalone_row(400.0);
        assert!(
            (control.right() - row.right()).abs() <= 1.0,
            "{row:?} {control:?}"
        );
        assert!(row.y_range().contains(control.center().y));
        assert!(row.height() < 2.0 * control.height() + 40.0, "{row:?}");

        let (row, control) = standalone_row(170.0);
        assert!(
            (control.left() - row.left()).abs() <= 1.0,
            "{row:?} {control:?}"
        );
        assert!(control.top() > row.top() + 20.0, "{row:?} {control:?}");
    }

    /// What a row holds in one frame: its description, and its control's
    /// size, or `None` for a control that fits itself to its room, as
    /// Spotifast's theme row does: two buttons side by side when 200
    /// points fit, stacked otherwise.
    type RowContent = (&'static str, Option<Vec2>);

    /// The row and its control drawn 400 points wide holding `contents[i]`
    /// in frame `i`, and how many passes egui ran for each frame.
    fn changing_row(contents: &[RowContent]) -> Vec<(Rect, Rect, usize)> {
        let ctx = egui::Context::default();
        contents
            .iter()
            .map(|(description, control_size)| {
                let mut drawn = (Rect::NOTHING, Rect::NOTHING, 0);
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    let pass = ui.ctx().current_pass_index() + 1;
                    ui.allocate_ui(vec2(400.0, 600.0), |ui| {
                        let mut control = Rect::NOTHING;
                        let row =
                            SettingItem::new("Theme")
                                .description(*description)
                                .show(ui, |ui| {
                                    let size = control_size.unwrap_or_else(|| {
                                        if ui.available_width() >= 200.0 {
                                            vec2(200.0, 20.0)
                                        } else {
                                            vec2(100.0, 44.0)
                                        }
                                    });
                                    control = ui.allocate_exact_size(size, Sense::hover()).0;
                                });
                        drawn = (row.rect, control, pass);
                    });
                });
                output.textures_delta.clear();
                drawn
            })
            .collect()
    }

    /// A row whose description or control changes is laid out for what it
    /// holds in the frame it changes: its height and its control's place
    /// do not jump a frame later, and a frame that changed nothing costs
    /// one pass.
    #[test]
    fn a_row_is_laid_out_for_its_content_in_the_frame_it_changes() {
        const SHORT: &str = "Follow the system.";
        const LONG: &str = "Follow the system's appearance, switching between light and \
            dark as it does, at sunset and at sunrise or whenever you change it.";
        let small = Some(vec2(40.0, 20.0));
        let tall = Some(vec2(40.0, 60.0));
        let wide = Some(vec2(300.0, 20.0));
        let sequence: Vec<RowContent> = vec![
            (SHORT, small),
            (SHORT, small),
            (SHORT, small),
            (LONG, small),
            (LONG, small),
            (LONG, tall),
            (LONG, tall),
            (SHORT, wide),
            (SHORT, wide),
            (SHORT, small),
            (SHORT, None),
            (SHORT, None),
            (LONG, None),
            (SHORT, small),
        ];
        let frames = changing_row(&sequence);
        for (index, (content, (row, control, passes))) in
            sequence.iter().zip(&frames).enumerate().skip(1)
        {
            let settled = *changing_row(&[*content; 4]).last().expect("frames");
            assert!(
                (row.min - settled.0.min).length() < 0.5
                    && (row.size() - settled.0.size()).length() < 0.5,
                "frame {index}: row {row:?} rather than {:?}",
                settled.0
            );
            assert!(
                (control.min - settled.1.min).length() < 0.5,
                "frame {index}: control {control:?} rather than {:?}",
                settled.1
            );
            if sequence[index - 1] == *content {
                assert_eq!(*passes, 1, "frame {index} changed nothing");
            }
        }
    }

    #[test]
    fn a_note_on_its_own_takes_the_width_it_is_given() {
        let mut row = Rect::NOTHING;
        crate::test_ui(|ui| {
            ui.allocate_ui(vec2(300.0, 400.0), |ui| {
                row = SettingItem::new("Version 1.0").show_note(ui).rect;
            });
        });
        assert_eq!(row.width(), 300.0);
        assert!(row.height() > 0.0);
    }

    #[test]
    fn rows_stack_when_the_text_would_get_too_narrow() {
        assert_eq!(side_by_side(600.0, 44.0, false), Some(360.0));
        assert_eq!(side_by_side(300.0, 200.0, false), None);
        assert_eq!(side_by_side(600.0, 44.0, true), None);
    }

    #[test]
    fn the_closure_lists_pages_and_draws_one() {
        let mut controls = 0;
        let mut pages_seen = 0;
        crate::test_ui(|ui| {
            ui.set_width(800.0);
            ui.set_height(500.0);
            let shown = Settings::new("settings").show(ui, |settings| {
                pages_seen += 1;
                settings.page("General", |page| {
                    page.group("Appearance", |group| {
                        group.item(SettingItem::new("Dark mode"), |_| controls += 1);
                        group.item(SettingItem::new("Compact"), |_| controls += 1);
                    });
                });
                settings.page("About", |page| {
                    page.group("", |group| {
                        group.note(SettingItem::new("Version 1.0"));
                    });
                });
            });
            assert_eq!(shown.page, 0);
        });
        // Listed once, drawn once; only the shown page's controls ran.
        assert_eq!(pages_seen, 2);
        assert_eq!(controls, 2);
    }

    #[test]
    fn the_sidebar_lists_pages_as_one_menu() {
        let ctx = egui::Context::default();
        crate::set_look(&ctx, crate::Look::shadcn());
        let mut tops = std::collections::HashMap::new();
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                Settings::new("settings").show(ui, |settings| {
                    for title in ["General", "About"] {
                        settings.page(title, |page| {
                            page.group("", |group| {
                                group.note(SettingItem::new("Version 1.0"));
                            });
                        });
                    }
                });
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
                    // The sidebar's titles, left of the page.
                    egui::Shape::Text(text) if text.pos.x < 200.0 => {
                        tops.insert(text.galley.text().to_owned(), text.pos.y);
                    }
                    _ => {}
                }
            }
        }
        // shadcn's `SidebarMenu gap-1`: the rows 4 points apart, not the
        // 24 a sidebar's content leaves between groups.
        let metrics = crate::tokens(&ctx).shape.metrics;
        assert_eq!(
            tops["About"] - tops["General"],
            metrics.sidebar_row.height + metrics.sidebar_row_gap,
            "{tops:?}"
        );
    }

    /// A setting row settles whatever its control does: one that keeps its
    /// size, one too wide to sit beside the text (stacked), one that fits
    /// itself to its room (Spotifast's theme row), and one that fills
    /// whatever room it gets. Each lays its frame out again at most while
    /// it learns its control's size, then takes one pass a frame and asks
    /// for no frame (`motion::requested_frame`) once idle.
    #[test]
    fn a_row_settles_and_then_asks_for_no_frames() {
        type Control<'a> = &'a dyn Fn(&mut Ui);
        let controls: [(&str, Control<'_>); 4] = [
            ("small", &|ui| {
                ui.allocate_exact_size(vec2(40.0, 20.0), Sense::hover());
            }),
            ("wide", &|ui| {
                ui.allocate_exact_size(vec2(300.0, 20.0), Sense::hover());
            }),
            ("fitting", &|ui| {
                let size = if ui.available_width() >= 200.0 {
                    vec2(200.0, 20.0)
                } else {
                    vec2(100.0, 44.0)
                };
                ui.allocate_exact_size(size, Sense::hover());
            }),
            ("filling", &|ui| {
                let width = ui.available_width();
                ui.allocate_exact_size(vec2(width, 20.0), Sense::hover());
            }),
        ];
        for (name, control) in controls {
            let ctx = egui::Context::default();
            let frames: Vec<(usize, Option<std::time::Duration>)> = (0..30)
                .map(|frame| {
                    let input = egui::RawInput {
                        time: Some(frame as f64 / 60.0),
                        ..Default::default()
                    };
                    let mut passes = 0;
                    let mut output = ctx.run_ui(input, |ui| {
                        passes = ui.ctx().current_pass_index() + 1;
                        ui.allocate_ui(vec2(400.0, 600.0), |ui| {
                            SettingItem::new("Theme")
                                .description("Follow the system.")
                                .show(ui, |ui| control(ui));
                        });
                    });
                    let asked = crate::motion::requested_frame(&ctx, &output).delay;
                    output.textures_delta.clear();
                    (passes, asked)
                })
                .collect();
            for (index, (passes, _)) in frames.iter().enumerate().skip(2) {
                assert_eq!(
                    *passes, 1,
                    "{name}: frame {index} laid out again: {frames:?}"
                );
            }
            for (index, (_, asked)) in frames.iter().enumerate().skip(10) {
                assert_eq!(
                    *asked, None,
                    "{name}: frame {index} asked for a frame: {frames:?}"
                );
            }
        }
    }
}
