//! A music player: a library sidebar with playlists, a table of songs
//! with badges and its view and search attached on top, and a now-playing
//! bar with transport buttons and sliders.

use eframe::egui;
use fastframe_ui::{
    Avatar, Badge, Button, ButtonGroup, Column, Icon, Input, Label, Picker, SidebarHeader,
    SidebarMenuItem, Size, Slider, Table, TableState, Tag, TagColor, TextRole, TitleBar, Toolbar,
    picker_styles, tokens,
};

use super::super::Story;
use super::super::empty::glyph;
use super::{Probe, TestApp, centred_stack, inset, padded, page_inset};

pub(crate) const APP: TestApp = TestApp {
    name: "Music",
    slug: "test-music",
    draw,
};

pub(crate) const STORY: Story = Story {
    name: "Music",
    slug: "test-music",
    description: "A music player: a library sidebar, a table of songs and a now-playing bar with sliders.",
    show: |ui, state| super::window(ui, state, &APP),
};

/// A made-up song: title, artist, album, length and plays.
type Song = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    u32,
    bool,
);

const SONGS: [Song; 12] = [
    ("Low Tide", "The Harbour Lights", "Salt", "3:41", 212, true),
    ("Paper Kites", "Mira Oak", "Small Hours", "4:05", 188, false),
    (
        "North Road",
        "The Harbour Lights",
        "Salt",
        "2:58",
        164,
        true,
    ),
    (
        "Glass Garden",
        "Echo Field",
        "Greenhouse",
        "5:12",
        140,
        false,
    ),
    ("Second Wind", "Mira Oak", "Small Hours", "3:27", 131, false),
    ("Lantern", "Quiet Engines", "Signals", "4:44", 97, true),
    (
        "Weather Vane",
        "Echo Field",
        "Greenhouse",
        "3:03",
        86,
        false,
    ),
    ("Undertow", "The Harbour Lights", "Salt", "4:19", 75, false),
    (
        "Long Division",
        "Quiet Engines",
        "Signals",
        "6:01",
        64,
        true,
    ),
    ("Morning Bell", "Mira Oak", "Small Hours", "2:36", 51, false),
    ("Static", "Quiet Engines", "Signals", "3:55", 40, false),
    ("Orchard", "Echo Field", "Greenhouse", "4:28", 22, false),
];

pub(crate) struct State {
    view: Option<&'static str>,
    search: String,
    table: TableState,
    position: f32,
    volume: f32,
    playlist: usize,
}

impl Default for State {
    fn default() -> Self {
        Self {
            view: Some("songs"),
            search: String::new(),
            table: TableState::default(),
            position: 0.38,
            volume: 0.7,
            playlist: 0,
        }
    }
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
    // As tall as the cover art and the bar's padding above and below it.
    let bar_height = ART + 2.0 * tokens(ui.ctx()).shape.spacing.medium;
    let top = egui::Rect::from_min_max(body.min, egui::pos2(body.max.x, body.max.y - bar_height));
    let mut top_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(top)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    top_ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let playlist = &mut state.playlist;
    fastframe_ui::Sidebar::new("music-sidebar")
        .width(208.0)
        .show(&mut top_ui, |nav| {
            nav.header(|nav| {
                let tile = tokens(nav.ui().ctx()).hues.magenta;
                let icon = glyph(nav.ui().ctx(), "star");
                nav.add_header(
                    SidebarHeader::new("Music")
                        .subtitle("1,204 songs")
                        .icon(icon)
                        .tile(tile),
                );
            });
            nav.content(|nav| {
                nav.group("Library", |nav| {
                    for (index, (name, icon)) in [
                        ("Songs", "inbox"),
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
    padded(ui, probe, "page", egui::vec2(page, page), |ui, probe| {
        ui.spacing_mut().item_spacing.y = spacing.medium;
        let heading = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = spacing.xxsmall;
            let title = ui.add(Label::new("Songs").font(TextRole::Title2));
            let count = ui.add(
                Label::new("12 songs, 48 minutes")
                    .font(TextRole::Subheadline)
                    .color(theme.muted_foreground),
            );
            probe.stack("songs heading", [title.rect, count.rect]);
        });
        let query = state.search.to_lowercase();
        let shown: Vec<&Song> = SONGS
            .iter()
            .filter(|song| song.0.to_lowercase().contains(&query))
            .collect();
        let columns = [
            Column::new("title", "Title").width(200.0).fill(),
            Column::new("artist", "Artist").width(160.0),
            Column::new("album", "Album").width(130.0),
            Column::new("time", "Time").width(64.0).text_right(),
            Column::new("plays", "Plays").width(72.0).text_right(),
        ];
        // The view and the search are the table's top.
        let table = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            Toolbar::new().attached().show(ui, |bar| {
                let view = bar.add(
                    Picker::new("view", &mut state.view)
                        .items([
                            (Some("songs"), "Songs"),
                            (Some("albums"), "Albums"),
                            (Some("artists"), "Artists"),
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
                    let shuffle = bar.button(
                        Button::new("Shuffle").style(&fastframe_ui::button_styles::Outline),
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
                    let (title, artist, album, time, plays, lossless) = *shown[cell.row];
                    match cell.column {
                        0 => {
                            ui.spacing_mut().item_spacing.x = spacing.xsmall;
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
                            cell.label(ui, time);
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

/// The now-playing bar's cover art, in points: the tallest thing in it.
const ART: f32 = 48.0;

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
            // One line as tall as the art, so the right-hand group, which
            // takes the height it is offered, centres on it too.
            let width = ui.available_width();
            ui.allocate_ui_with_layout(
                egui::vec2(width, ART),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_height(ART);
                    ui.spacing_mut().item_spacing.x = spacing.medium;
                    let art = ui.add(
                        Avatar::new()
                            .placeholder(glyph(ui.ctx(), "star"))
                            .diameter(ART)
                            .rounded(theme.shape.radius),
                    );
                    let names = centred_stack(ui, |ui| {
                        ui.set_width(160.0);
                        ui.spacing_mut().item_spacing.y = spacing.xxsmall;
                        let title = ui.add(Label::new("Low Tide").font(TextRole::Headline));
                        let artist = ui.add(
                            Label::new("The Harbour Lights")
                                .font(TextRole::Subheadline)
                                .color(theme.muted_foreground),
                        );
                        probe.stack("now playing names", [title.rect, artist.rect]);
                    });
                    let transport = ui.add(
                        ButtonGroup::new()
                            .size(Size::Small)
                            .style(&fastframe_ui::button_styles::Ghost)
                            .buttons(["Previous", "Pause", "Next"].map(Button::new)),
                    );
                    let elapsed = ui.add(Label::new("1:24").font(TextRole::Caption));
                    let track = theme.shape.metrics.slider.track;
                    let position =
                        ui.add_sized([220.0, track], Slider::new(&mut state.position, 0.0..=1.0));
                    let total = ui.add(Label::new("3:41").font(TextRole::Caption));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = spacing.small;
                        let volume =
                            ui.add_sized([96.0, track], Slider::new(&mut state.volume, 0.0..=1.0));
                        let speaker = ui.add(Icon::Volume.size(16.0));
                        let queue = Badge::new().count(4).small().show(ui, |ui| {
                            ui.add(
                                Button::icon_only(glyph(ui.ctx(), "inbox"))
                                    .small()
                                    .style(&fastframe_ui::button_styles::Ghost),
                            )
                        });
                        probe.centred(
                            "now playing bar",
                            [
                                &art,
                                &names.response,
                                &transport,
                                &elapsed,
                                &position,
                                &total,
                                &queue,
                                &speaker,
                                &volume,
                            ],
                        );
                    });
                },
            );
        },
    );
}
