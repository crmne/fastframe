//! A music player: a library sidebar whose header switches libraries from
//! a menu, a table of songs with badges and its filter and search attached
//! on top, and a now-playing bar laid out as players lay theirs out: the
//! song on the left, the transport over a thin progress bar in the middle,
//! the queue and the volume on the right.

use eframe::egui;
use fastframe_ui::{
    Avatar, Button, ButtonRole, Column, Icon, Input, Label, Menu, MenuItem, Picker, Rounded,
    SidebarHeader, SidebarMenuItem, Size, Slider, Table, TableState, Tag, TagColor, TextRole,
    TitleBar, Toolbar, button_styles, picker_styles, tokens,
};

use super::super::Story;
use super::super::empty::glyph;
use super::{Probe, TestApp, centred_stack, inset, padded, page_inset};

pub(crate) const APP: TestApp = TestApp {
    name: "Music",
    slug: "test-music",
    click: None,
    draw,
};

/// The player with its library menu open, for the checks and the contact
/// sheets.
pub(crate) const LIBRARIES: TestApp = TestApp {
    name: "Music, libraries",
    slug: "test-music-libraries",
    click: Some("1,204 songs"),
    draw,
};

pub(crate) const STORY: Story = Story {
    name: "Music",
    slug: "test-music",
    description: "A music player: a library sidebar, a table of songs and a now-playing bar with its transport over the progress bar.",
    show: |ui, state| super::window(ui, state, &APP),
};

/// A made-up song: title, artist, album, length in seconds, plays and
/// whether it is lossless.
type Song = (&'static str, &'static str, &'static str, u32, u32, bool);

const SONGS: [Song; 12] = [
    ("Low Tide", "The Harbour Lights", "Salt", 221, 212, true),
    ("Paper Kites", "Mira Oak", "Small Hours", 245, 188, false),
    ("North Road", "The Harbour Lights", "Salt", 178, 164, true),
    ("Glass Garden", "Echo Field", "Greenhouse", 312, 140, false),
    ("Second Wind", "Mira Oak", "Small Hours", 207, 131, false),
    ("Lantern", "Quiet Engines", "Signals", 284, 97, true),
    ("Weather Vane", "Echo Field", "Greenhouse", 183, 86, false),
    ("Undertow", "The Harbour Lights", "Salt", 259, 75, false),
    ("Long Division", "Quiet Engines", "Signals", 361, 64, true),
    ("Morning Bell", "Mira Oak", "Small Hours", 156, 51, false),
    ("Static", "Quiet Engines", "Signals", 235, 40, false),
    ("Orchard", "Echo Field", "Greenhouse", 268, 22, false),
];

/// The libraries the sidebar's header switches between: name, what it
/// holds, and its icon.
const LIBRARY_NAMES: [(&str, &str, &str); 3] = [
    ("Music", "1,204 songs", "music"),
    ("Podcasts", "38 shows", "mic"),
    ("Audiobooks", "6 books", "book"),
];

/// The songs the filter shows: all, the lossless ones, or the ones played
/// a hundred times or more.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Filter {
    All,
    Lossless,
    MostPlayed,
}

impl Filter {
    fn keeps(self, song: &Song) -> bool {
        match self {
            Self::All => true,
            Self::Lossless => song.5,
            Self::MostPlayed => song.4 >= 100,
        }
    }
}

pub(crate) struct State {
    filter: Option<Filter>,
    search: String,
    table: TableState,
    /// How far into the song, in seconds.
    position: f32,
    volume: f32,
    playlist: usize,
    library: usize,
    playing: bool,
    shuffle: bool,
    repeat: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            filter: Some(Filter::All),
            search: String::new(),
            table: TableState::default(),
            position: 84.0,
            volume: 0.7,
            playlist: 0,
            library: 0,
            playing: true,
            shuffle: false,
            repeat: true,
        }
    }
}

/// `seconds` as minutes and seconds, as players show a time.
fn clock(seconds: f32) -> String {
    let whole = seconds.max(0.0).round() as u32;
    format!("{}:{:02}", whole / 60, whole % 60)
}

/// A library's tile colour.
fn tile(ui: &egui::Ui, library: usize) -> egui::Color32 {
    let hues = tokens(ui.ctx()).hues;
    [hues.magenta, hues.blue, hues.yellow][library % 3]
}

fn draw(ui: &mut egui::Ui, state: &mut super::State, probe: &mut Probe) {
    let state = &mut state.music;
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    // The account avatar, as tall as a small button would be beside it.
    let side = tokens(ui.ctx()).shape.controls.heights[Size::Small];
    let title = TitleBar::new().title("Music").show(ui, |bar| {
        bar.right(|ui| ui.add(Avatar::new().name("Fern Post").diameter(side)))
    });
    probe.trailing_edge("title bar", title.response.rect, [&title.inner]);
    let body = ui.available_rect_before_wrap();
    let bar_height = bar_height(ui);
    let top = egui::Rect::from_min_max(body.min, egui::pos2(body.max.x, body.max.y - bar_height));
    let mut top_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(top)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    top_ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let playlist = &mut state.playlist;
    let library = &mut state.library;
    fastframe_ui::Sidebar::new("music-sidebar")
        .width(208.0)
        .show(&mut top_ui, |nav| {
            nav.header(|nav| {
                let ui = nav.ui();
                let menu = ui.scope_id().with("libraries");
                let (name, count, icon) = LIBRARY_NAMES[*library];
                let tile = tile(ui, *library);
                let icon = glyph(ui.ctx(), icon);
                let open = egui::Popup::is_id_open(ui.ctx(), menu);
                let header = nav.add_header(
                    SidebarHeader::new(name)
                        .subtitle(count)
                        .icon(icon)
                        .tile(tile)
                        .selected(open),
                );
                Menu::new()
                    .id(menu)
                    .min_width(header.rect.width().ceil())
                    .checks_on_right()
                    .show(&header, |menu| {
                        let ctx = menu.ui().ctx().clone();
                        menu.label("Libraries");
                        for (index, (name, _, icon)) in LIBRARY_NAMES.into_iter().enumerate() {
                            let item = MenuItem::new(name)
                                .icon(glyph(&ctx, icon))
                                .checked(*library == index);
                            if menu.add(item).clicked() {
                                *library = index;
                            }
                        }
                        menu.separator();
                        menu.add(MenuItem::new("New library\u{2026}").icon(glyph(&ctx, "plus")));
                    });
            });
            nav.content(|nav| {
                nav.group("Library", |nav| {
                    for (index, (name, icon)) in [
                        ("Songs", "music"),
                        ("Albums", "folder"),
                        ("Artists", "star"),
                        ("Downloaded", "download"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let item = SidebarMenuItem::new(name)
                            .icon(glyph(nav.ui().ctx(), icon))
                            .active(*playlist == index);
                        if nav.item(item).clicked() {
                            *playlist = index;
                        }
                    }
                });
                nav.group("Playlists", |nav| {
                    for (name, count) in [("Morning run", 24), ("Focus", 61), ("Kitchen", 0)] {
                        nav.item(SidebarMenuItem::new(name).badge(count));
                    }
                });
            });
        });
    top_ui.vertical(|ui| songs(ui, state, probe));
    let bar = egui::Rect::from_min_max(egui::pos2(body.min.x, top.max.y), body.max);
    let mut bar_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    now_playing(&mut bar_ui, state, probe);
}

fn songs(ui: &mut egui::Ui, state: &mut State, probe: &mut Probe) {
    let theme = tokens(ui.ctx());
    let spacing = theme.shape.spacing;
    let page = page_inset(ui);
    let filter = state.filter.unwrap_or(Filter::All);
    let query = state.search.to_lowercase();
    let shown: Vec<&Song> = SONGS
        .iter()
        .filter(|song| filter.keeps(song) && song.0.to_lowercase().contains(&query))
        .collect();
    let minutes = shown.iter().map(|song| song.3).sum::<u32>() / 60;
    padded(ui, probe, "page", egui::vec2(page, page), |ui, probe| {
        ui.spacing_mut().item_spacing.y = spacing.medium;
        let heading = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = spacing.xxsmall;
            let title = ui.add(Label::new("Songs").font(TextRole::Title2));
            let count = ui.add(
                Label::new(format!("{} songs, {minutes} minutes", shown.len()))
                    .font(TextRole::Subheadline)
                    .color(theme.muted_foreground),
            );
            probe.stack("songs heading", [title.rect, count.rect]);
        });
        let columns = [
            Column::new("title", "Title").width(200.0).fill(),
            Column::new("artist", "Artist").width(160.0),
            Column::new("album", "Album").width(130.0),
            Column::new("time", "Time").width(64.0).text_right(),
            Column::new("plays", "Plays").width(72.0).text_right(),
        ];
        // The filter and the search are the table's top.
        let table = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            Toolbar::new().attached().show(ui, |bar| {
                let view = bar.add(
                    Picker::new("filter", &mut state.filter)
                        .items([
                            (Some(Filter::All), "All"),
                            (Some(Filter::Lossless), "Lossless"),
                            (Some(Filter::MostPlayed), "Most played"),
                        ])
                        .style(&picker_styles::Segmented)
                        .small(),
                );
                bar.right(|bar| {
                    let search = bar.add(
                        Input::search(&mut state.search)
                            .placeholder("Search songs")
                            .small()
                            .width(200.0),
                    );
                    let icon = glyph(bar.ui().ctx(), "shuffle");
                    let shuffle = bar.button(
                        Button::new("Shuffle")
                            .icon(icon)
                            .style(&button_styles::Outline),
                    );
                    probe.bar("songs toolbar", [&view, &search, &shuffle]);
                });
            });
            Table::new(&mut state.table, &columns)
                .id_salt("songs")
                .attached_top(true)
                .size(Size::Small)
                .stripe(true)
                .max_height(ui.available_height())
                .show_cells(ui, shown.len(), |ui, cell| {
                    let (title, artist, album, length, plays, lossless) = *shown[cell.row];
                    match cell.column {
                        0 => {
                            cell.gap(ui, spacing.xsmall);
                            let name = cell.label(ui, title);
                            if lossless {
                                let tag = ui.add(
                                    Tag::color(TagColor::Violet, "Lossless").size(Size::XSmall),
                                );
                                probe.centred(format!("{title} and its tag"), [&name, &tag]);
                            }
                        }
                        1 => {
                            cell.label(ui, artist);
                        }
                        2 => {
                            cell.label(ui, album);
                        }
                        3 => {
                            cell.label(ui, clock(length as f32));
                        }
                        _ => {
                            cell.label(ui, plays.to_string());
                        }
                    }
                });
        });
        probe.stack("songs page", [heading.response.rect, table.response.rect]);
    });
}

/// The now-playing bar's cover art, in points: as tall as the transport
/// and the progress bar under it.
const ART: f32 = 48.0;

/// The width of the times either side of the progress bar: as wide as
/// "10:00" in the caption style, so the bar stays centred under the
/// transport.
const TIME: f32 = 40.0;

/// The bar's height: the art, or the transport over the progress bar if
/// taller, and the bar's padding above and below.
fn bar_height(ui: &egui::Ui) -> f32 {
    let theme = tokens(ui.ctx());
    let shape = &theme.shape;
    let column = shape.controls.heights[Size::Small] + shape.metrics.slider.track;
    ART.max(column) + 2.0 * shape.spacing.medium
}

fn now_playing(ui: &mut egui::Ui, state: &mut State, probe: &mut Probe) {
    let theme = tokens(ui.ctx());
    let spacing = theme.shape.spacing;
    let rect = ui.max_rect();
    ui.painter()
        .rect_filled(rect, 0.0, theme.sidebar.background);
    ui.painter().hline(
        rect.x_range(),
        rect.top() + 0.5,
        egui::Stroke::new(1.0, theme.border),
    );
    padded(
        ui,
        probe,
        "bar",
        egui::vec2(inset(ui), spacing.medium),
        |ui, probe| {
            let height = bar_height(ui) - 2.0 * spacing.medium;
            let (row, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), height),
                egui::Sense::hover(),
            );
            // The transport and the progress bar stand in the middle of the
            // bar, the song to their left and the volume to their right, as
            // in a music player.
            let middle_width = (row.width() * 0.42).clamp(320.0, 520.0).round();
            let middle = egui::Rect::from_min_size(
                egui::pos2((row.center().x - middle_width / 2.0).round(), row.top()),
                egui::vec2(middle_width, row.height()),
            );
            let side = (middle.left() - row.left() - spacing.large).max(0.0);
            let left = egui::Rect::from_min_size(row.min, egui::vec2(side, row.height()));
            let right =
                egui::Rect::from_min_max(egui::pos2(row.right() - side, row.top()), row.max);
            let mut child = |rect: egui::Rect, layout: egui::Layout| {
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
                child.set_clip_rect(rect.intersect(ui.clip_rect()));
                child
            };
            let mut left_ui = child(left, egui::Layout::left_to_right(egui::Align::Center));
            song(&mut left_ui, probe);
            let mut middle_ui = child(middle, egui::Layout::top_down(egui::Align::Center));
            transport(&mut middle_ui, state, probe);
            let mut right_ui = child(right, egui::Layout::right_to_left(egui::Align::Center));
            volume(&mut right_ui, state, probe);
        },
    );
}

/// The song playing: its cover, title and artist.
fn song(ui: &mut egui::Ui, probe: &mut Probe) {
    let theme = tokens(ui.ctx());
    let spacing = theme.shape.spacing;
    ui.spacing_mut().item_spacing.x = spacing.medium;
    let art = ui.add(
        Avatar::new()
            .placeholder(glyph(ui.ctx(), "music"))
            .diameter(ART)
            .rounded(theme.shape.radius),
    );
    let names = centred_stack(ui, |ui| {
        ui.spacing_mut().item_spacing.y = spacing.xxsmall;
        let title = ui.add(Label::new("Low Tide").font(TextRole::Headline));
        let artist = ui.add(
            Label::new("The Harbour Lights")
                .font(TextRole::Subheadline)
                .color(theme.muted_foreground),
        );
        probe.stack("now playing names", [title.rect, artist.rect]);
    });
    probe.centred("now playing song", [&art, &names.response]);
}

/// Shuffle, previous, play or pause, next and repeat, centred over the
/// progress bar with the times at its ends.
fn transport(ui: &mut egui::Ui, state: &mut State, probe: &mut Probe) {
    let theme = tokens(ui.ctx());
    let spacing = theme.shape.spacing;
    let button = theme.shape.controls.heights[Size::Small];
    let track = theme.shape.metrics.slider.track;
    let area = ui.max_rect();
    let top = (area.center().y - (button + track) / 2.0).round();
    // The transport: five square buttons a small step apart, centred.
    let gap = spacing.small;
    let width = 5.0 * button + 4.0 * gap;
    let buttons = egui::Rect::from_min_size(
        egui::pos2((area.center().x - width / 2.0).round(), top),
        egui::vec2(width, button),
    );
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(buttons)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.spacing_mut().item_spacing.x = gap;
    let ghost = |name: &'static str, label: &'static str, on: bool, ui: &egui::Ui| {
        Button::icon_only(glyph(ui.ctx(), name))
            .small()
            .style(&button_styles::Ghost)
            .rounded(Rounded::Full)
            .selected(on)
            .tooltip(label)
    };
    let shuffle = row.add(ghost("shuffle", "Shuffle", state.shuffle, &row));
    if shuffle.clicked() {
        state.shuffle = !state.shuffle;
    }
    let previous = row.add(ghost("skip-back", "Previous", false, &row));
    if previous.clicked() {
        state.position = 0.0;
    }
    let (icon, label) = if state.playing {
        ("pause", "Pause")
    } else {
        ("play", "Play")
    };
    let play = row.add(
        Button::icon_only(glyph(row.ctx(), icon))
            .role(ButtonRole::Primary)
            .small()
            .rounded(Rounded::Full)
            .tooltip(label),
    );
    if play.clicked() {
        state.playing = !state.playing;
    }
    let next = row.add(ghost("skip-forward", "Next", false, &row));
    let repeat = row.add(ghost("repeat", "Repeat", state.repeat, &row));
    if repeat.clicked() {
        state.repeat = !state.repeat;
    }
    probe.controls("transport", [&shuffle, &previous, &play, &next, &repeat]);

    // The progress bar: a thin bar whose thumb shows under the pointer,
    // the time played and the song's length at its ends.
    let length = SONGS[0].3 as f32;
    let progress = egui::Rect::from_min_max(
        egui::pos2(area.left(), buttons.bottom()),
        egui::pos2(area.right(), buttons.bottom() + track),
    );
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(progress)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.spacing_mut().item_spacing.x = spacing.small;
    let caption = |ui: &mut egui::Ui, text: String, align: egui::Align| {
        ui.allocate_ui_with_layout(
            egui::vec2(TIME, track),
            egui::Layout::left_to_right(egui::Align::Center).with_main_align(align),
            |ui| {
                ui.add(
                    Label::new(text)
                        .font(TextRole::Caption)
                        .color(theme.muted_foreground),
                )
            },
        )
        .inner
    };
    let elapsed = caption(&mut row, clock(state.position), egui::Align::Max);
    let bar = (progress.width() - 2.0 * (TIME + spacing.small)).max(0.0);
    let position = row.add_sized(
        [bar, track],
        Slider::new(&mut state.position, 0.0..=length)
            .thumb_on_hover(true)
            .label("Position"),
    );
    let total = caption(&mut row, clock(length), egui::Align::Min);
    probe.centred("progress", [&elapsed, &position, &total]);
}

/// The queue, and the volume with its speaker.
fn volume(ui: &mut egui::Ui, state: &mut State, probe: &mut Probe) {
    let theme = tokens(ui.ctx());
    let spacing = theme.shape.spacing;
    ui.spacing_mut().item_spacing.x = spacing.small;
    let track = theme.shape.metrics.slider.track;
    let volume = ui.add_sized(
        [96.0, track],
        Slider::new(&mut state.volume, 0.0..=1.0)
            .thumb_on_hover(true)
            .label("Volume"),
    );
    let speaker = ui.add(Icon::Volume.size(16.0));
    let queue = ui.add(
        Button::icon_only(glyph(ui.ctx(), "list-music"))
            .small()
            .style(&button_styles::Ghost)
            .tooltip("Queue"),
    );
    probe.centred("now playing volume", [&queue, &speaker, &volume]);
}
