//! What a frame of Spotifast's playlist page costs, headless: a hero over
//! a song table of 40 rows 56 points tall, 5 of them on screen in a
//! window 1280 by 800, under a page that scrolls; 10 columns (number,
//! cover, title over artist, album, who added it, when, plays, a heart
//! button, duration and a More button), drawn as Spotifast draws them.
//! The same cells drawn by egui_table alone, and by fastframe-ui's `Table`
//! four ways: a Ui per cell and the buttons through its layout
//! (Spotifast's), the buttons in a Ui of their own each (Spotifast's rows
//! moving aside for a drop), the cells that only paint in
//! [`Column::painted`] columns, and every column painted, the buttons
//! placed by `Button::show_in_cell`, sensing their whole cells as the
//! child Uis do. It prints the median and 90th percentile
//! of `Context::run_ui` at rest and with the wheel turning.
//!
//! ```sh
//! cargo run --release -p fastframe-ui --example playlist_cost
//! ```

// A benchmark reports on standard output.
#![allow(clippy::print_stdout)]

use std::hint::black_box;
use std::time::Instant;

use egui::{
    Align2, Color32, Context, CornerRadius, Event, FontId, Id, RawInput, Rect, Role, Sense, Ui,
    Vec2, pos2, vec2,
};
use fastframe_ui::{
    Button, ButtonConfiguration, ButtonStyle, Column, Look, Menu, Size, Table, TableCell,
    TableDelegate, TableHeaderConfiguration, TableRowConfiguration, TableState, TableStyle,
    TableViewport, Tokens, button_styles::FramelessIcon,
};

const WARM_UP: usize = 120;
const FRAMES: usize = 1200;
const SCREEN: Vec2 = vec2(1280.0, 800.0);
const ROWS: usize = 40;
const ROW_HEIGHT: f32 = 56.0;
const HEADER_HEIGHT: f32 = 34.0;
const HEADER_GAP: f32 = 12.0;
/// The hero over the table: 5 rows show under the header at rest.
const HERO: f32 = SCREEN.y - 16.0 - HEADER_HEIGHT - HEADER_GAP - 5.0 * ROW_HEIGHT;
/// The side of a row button.
const BUTTON: f32 = 28.0;

/// The columns' keys, in Spotifast's order.
const KEYS: [&str; 10] = [
    "number", "cover", "title", "album", "added_by", "added", "plays", "heart", "duration", "more",
];
const TITLES: [&str; 10] = [
    "#",
    "",
    "Title",
    "Album",
    "Added by",
    "Date added",
    "Plays",
    "",
    "Sort by duration",
    "",
];

/// How fastframe-ui's table draws the cells.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cells {
    /// A Ui per cell, the buttons through its layout: Spotifast's.
    Uis,
    /// As `Uis`, the buttons in a Ui of their own each.
    ChildButtons,
    /// The cells that only paint in painted columns, the buttons' cells
    /// with a Ui each.
    Painted,
    /// Every column painted, the buttons placed by `Button::show_in_cell`.
    AllPainted,
}

/// A 16-point icon that needs no loader: the font atlas, as a texture an
/// app's image loader has already uploaded.
fn icon() -> egui::Image<'static> {
    egui::Image::new(egui::load::SizedTexture::new(
        egui::TextureId::default(),
        vec2(16.0, 16.0),
    ))
}

/// A song, as the table shows it.
struct Song {
    number: String,
    title: String,
    artist: String,
    album: String,
    added_by: String,
    added: String,
    plays: String,
    duration: String,
}

fn songs() -> Vec<Song> {
    (0..ROWS)
        .map(|row| Song {
            number: (row + 1).to_string(),
            title: format!("A song with a longer title {row}"),
            artist: format!("Artist {}", row % 7),
            album: format!("The album it came out on {}", row % 5),
            added_by: "carmine".to_owned(),
            added: format!("{} days ago", row % 30 + 1),
            plays: format!("{}", 1000 + row * 37),
            duration: format!("{}:{:02}", 2 + row % 3, (row * 7) % 60),
        })
        .collect()
}

/// The widths Spotifast gives its columns at this size: the title takes
/// what the rest leave.
fn widths(width: f32) -> [f32; 10] {
    let album = (width * 0.28).clamp(140.0, 360.0);
    let rest = 52.0 + 52.0 + album + 130.0 + 120.0 + 120.0 + 36.0 + 56.0 + 44.0;
    [
        52.0,
        52.0,
        (width - rest).max(120.0),
        album,
        130.0,
        120.0,
        120.0,
        36.0,
        56.0,
        44.0,
    ]
}

/// The style of a row button off hover, which would paint nothing.
struct Unpainted;

impl ButtonStyle for Unpainted {
    fn paint(&self, _ui: &Ui, _button: &ButtonConfiguration<'_>) {}

    fn fits_icon(&self) -> bool {
        true
    }
}

/// Where a row button goes: through `ui`'s layout, or at a rect as `id`.
enum Place {
    Layout,
    At(Id, Rect),
}

/// Spotifast's frameless icon button, hidden off hover.
fn row_button(ui: &mut Ui, place: Place, hovered: bool, tooltip: &str) -> egui::Response {
    let id = match place {
        Place::Layout => ui.next_auto_id(),
        Place::At(id, _) => id,
    };
    let hidden = !hovered && !ui.memory(|memory| memory.has_focus(id));
    let button = Button::icon_only(icon()).size(Size::Small).icon_size(16.0);
    let style = FramelessIcon {
        color: Color32::GRAY,
        hover: Color32::WHITE,
    };
    let button = if hidden {
        button.style(&Unpainted)
    } else {
        button.style(&style)
    };
    let response = match place {
        Place::Layout => {
            if hidden {
                ui.set_opacity(0.0);
            }
            ui.add(button)
        }
        Place::At(id, rect) => button.show_in_cell(ui, id, rect),
    };
    response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, ui.is_enabled(), tooltip));
    response.on_hover_text(tooltip)
}

/// A link-like line of text at `left`, centred on `y`, that senses
/// clicks as `id`: Spotifast's `Line::link`.
fn link(ui: &Ui, id: Id, text: &str, font: FontId, color: Color32, left: f32, y: f32) {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let rect = Rect::from_min_size(pos2(left, y - galley.size().y / 2.0), galley.size());
    let response = ui.interact(rect, id, Sense::click());
    let color = if response.hovered() {
        Color32::WHITE
    } else {
        color
    };
    ui.painter().galley(rect.min, galley, color);
}

/// A child of `ui` that centres what it holds in `rect`: Spotifast's
/// `heart_cell` and `more_cell`.
fn centred(ui: &mut Ui, rect: Rect) -> Ui {
    ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(
        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
    ))
}

/// Where a cell is and what it is named.
#[derive(Clone, Copy)]
struct At {
    column: usize,
    rect: Rect,
    id: Id,
    hovered: bool,
}

/// Draws cell `at` of `song`, as Spotifast does, into `ui`.
fn cell(ui: &mut Ui, song: &Song, at: At, cells: Cells) {
    let secondary = Color32::from_gray(170);
    let regular = FontId::proportional;
    let full = at.rect;
    let more_rect = full.with_max_x(full.left() + 36.0);
    match KEYS[at.column] {
        "number" => {
            ui.painter().text(
                full.center(),
                Align2::CENTER_CENTER,
                &song.number,
                regular(14.0),
                secondary,
            );
        }
        "cover" => {
            let cover = Rect::from_center_size(
                pos2(full.left() + 22.0, full.center().y),
                Vec2::splat(40.0),
            );
            ui.painter()
                .rect_filled(cover, CornerRadius::same(4), Color32::from_gray(60));
        }
        "title" => {
            link(
                ui,
                at.id.with(0),
                &song.title,
                regular(14.5),
                Color32::WHITE,
                full.left(),
                full.top() + 18.0,
            );
            link(
                ui,
                at.id.with(1),
                &song.artist,
                regular(12.5),
                secondary,
                full.left(),
                full.top() + 37.0,
            );
        }
        "album" => link(
            ui,
            at.id,
            &song.album,
            regular(13.0),
            secondary,
            full.left(),
            full.center().y,
        ),
        "added_by" | "added" | "plays" => {
            let text = match KEYS[at.column] {
                "added_by" => &song.added_by,
                "added" => &song.added,
                _ => &song.plays,
            };
            ui.painter().text(
                pos2(full.left(), full.center().y),
                Align2::LEFT_CENTER,
                text,
                regular(13.0),
                secondary,
            );
        }
        "duration" => {
            ui.painter().text(
                pos2(full.right() - 6.0, full.center().y),
                Align2::RIGHT_CENTER,
                &song.duration,
                regular(13.0),
                secondary,
            );
        }
        "heart" => {
            let label = "Save to Liked Songs";
            match cells {
                Cells::ChildButtons => {
                    row_button(&mut centred(ui, full), Place::Layout, at.hovered, label);
                }
                Cells::AllPainted => {
                    let place = Place::At(at.id, full);
                    row_button(ui, place, at.hovered, label);
                }
                Cells::Uis | Cells::Painted => {
                    ui.add_space((full.width() - BUTTON) / 2.0);
                    row_button(ui, Place::Layout, at.hovered, label);
                }
            }
        }
        "more" => {
            let more = match cells {
                Cells::ChildButtons => {
                    let mut child = centred(ui, more_rect);
                    row_button(&mut child, Place::Layout, at.hovered, "More")
                }
                Cells::AllPainted => {
                    row_button(ui, Place::At(at.id, more_rect), at.hovered, "More")
                }
                Cells::Uis | Cells::Painted => {
                    ui.add_space((36.0 - BUTTON) / 2.0);
                    row_button(ui, Place::Layout, at.hovered, "More")
                }
            };
            let _ = Menu::new().id(at.id.with("menu")).show(&more, |menu| {
                menu.item("Add to queue");
            });
        }
        _ => {}
    }
}

/// Spotifast's look for the song table: only a hovered row is filled,
/// the headings in the secondary colour, a line under them.
struct SongStyle;

impl TableStyle for SongStyle {
    fn paint_row(&self, row: &TableRowConfiguration<'_>) {
        if row.fixed || !row.state.hovered {
            return;
        }
        row.painter().rect_filled(
            row.row_rect,
            CornerRadius::same(6),
            Color32::from_white_alpha(12),
        );
    }

    fn paint_header(&self, header: &TableHeaderConfiguration<'_>) {
        header.paint_title(Some(Color32::from_gray(170)));
    }

    fn paint_header_divider(&self, painter: &egui::Painter, _theme: &Tokens, rect: Rect) {
        painter.hline(
            rect.x_range().shrink(8.0),
            (rect.bottom() - HEADER_GAP).max(rect.top()) - 0.5,
            egui::Stroke::new(1.0, Color32::from_gray(60)),
        );
    }

    fn paint_viewport(&self, _viewport: &TableViewport<'_>) {}
}

/// The delegate, as Spotifast's: rows are buttons named by their song,
/// the response kept for the row's own clicks.
struct SongRows<'a> {
    songs: &'a [Song],
    cells: Cells,
    response: Option<(usize, egui::Response)>,
}

impl TableDelegate for SongRows<'_> {
    fn row_count(&self) -> usize {
        self.songs.len()
    }

    fn row_label(&self, row: usize) -> Option<String> {
        let song = &self.songs[row];
        Some(format!("{}, {}", song.title, song.artist))
    }

    fn row_role(&self, _row: usize) -> Role {
        Role::Button
    }

    fn row_response(&mut self, row: usize, response: &egui::Response) {
        self.response = Some((row, response.clone()));
    }

    fn row_drag_ghost(&mut self, _ui: &mut Ui, _rows: &fastframe_ui::TableRows) -> bool {
        true
    }

    fn is_current(&self, row: usize) -> bool {
        row == 2
    }

    fn header(&mut self, ui: &mut Ui, column: usize, _key: &str) -> bool {
        let rect = ui
            .max_rect()
            .with_max_y(ui.max_rect().top() + HEADER_HEIGHT);
        let title = TITLES[column];
        if title.is_empty() {
            return false;
        }
        ui.painter().text(
            pos2(rect.left(), rect.center().y),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(12.0),
            Color32::from_gray(170),
        );
        true
    }

    fn cell(&mut self, ui: &mut Ui, info: &TableCell<'_>) {
        let hovered = self
            .response
            .as_ref()
            .is_some_and(|(row, response)| *row == info.row && response.hovered());
        let at = At {
            column: info.column,
            rect: info.rect,
            id: info.id,
            hovered,
        };
        cell(ui, &self.songs[info.row], at, self.cells);
    }
}

/// The columns, as Spotifast builds them, painted as `cells` says.
fn columns(width: f32, cells: Cells) -> Vec<Column<'static>> {
    let widths = widths(width);
    (0..10)
        .map(|at| {
            let column = Column::new(KEYS[at], TITLES[at]).width(widths[at]);
            let button = matches!(KEYS[at], "heart" | "more");
            let column = match cells {
                Cells::AllPainted => column.painted(),
                Cells::Painted if !button => column.painted(),
                _ => column,
            };
            match KEYS[at] {
                "number" | "duration" => column.resizable(false).sortable(),
                "cover" | "heart" | "more" => column.resizable(false),
                "title" => column.min_width(80.0).fill().sortable(),
                _ => column.min_width(60.0).sortable(),
            }
        })
        .collect()
}

/// The page: a hero, then the song table, in a scroll area as tall as
/// the window.
fn page(ui: &mut Ui, table: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical()
        .id_salt("page")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.add_space(HERO);
            table(ui);
        });
}

fn fastframe_page(ui: &mut Ui, songs: &[Song], state: &mut TableState, cells: Cells) {
    page(ui, |ui| {
        let columns = columns(ui.available_width(), cells);
        let mut rows = SongRows {
            songs,
            cells,
            response: None,
        };
        Table::new(state, &columns)
            .id_salt("song-table")
            .size(Size::Large)
            .header_height(HEADER_HEIGHT + HEADER_GAP)
            .row_height(ROW_HEIGHT)
            .cell_padding(Vec2::ZERO)
            .bordered(false)
            .fixed_cols_border(false)
            .max_height(f32::INFINITY)
            .app_selection(true)
            .drag_rows(true)
            .reorder_columns(true)
            .style(&SongStyle)
            .show(ui, &mut rows);
    });
}

/// The same rows on egui_table alone: a row that senses and paints its
/// hover, and the same cells, each in egui_table's Ui for it.
struct BareRows<'a> {
    songs: &'a [Song],
    hovered: Option<usize>,
}

impl egui_table::TableDelegate for BareRows<'_> {
    fn header_cell_ui(&mut self, ui: &mut Ui, cell: &egui_table::HeaderCellInfo) {
        let title = TITLES[cell.col_range.start];
        let rect = ui.max_rect();
        ui.painter().text(
            pos2(rect.left(), rect.top() + HEADER_HEIGHT / 2.0),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(12.0),
            Color32::from_gray(170),
        );
    }

    fn row_ui(&mut self, ui: &mut Ui, row_nr: u64) {
        let row = usize::try_from(row_nr).unwrap_or(usize::MAX);
        let rect = ui.max_rect();
        let response = ui.interact(rect, ui.scope_id().with("row"), Sense::click_and_drag());
        if response.hovered() {
            self.hovered = Some(row);
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), Color32::from_white_alpha(12));
        }
        let song = &self.songs[row];
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                Role::Button,
                true,
                format!("{}, {}", song.title, song.artist),
            )
        });
    }

    fn cell_ui(&mut self, ui: &mut Ui, info: &egui_table::CellInfo) {
        let row = usize::try_from(info.row_nr).unwrap_or(usize::MAX);
        let at = At {
            column: info.col_nr,
            rect: ui.max_rect(),
            id: ui.scope_id(),
            hovered: self.hovered == Some(row),
        };
        cell(ui, &self.songs[row], at, Cells::Uis);
    }

    fn default_row_height(&self) -> f32 {
        ROW_HEIGHT
    }
}

fn egui_table_page(ui: &mut Ui, songs: &[Song]) {
    page(ui, |ui| {
        let widths = widths(ui.available_width());
        let height = HEADER_HEIGHT + HEADER_GAP + ROWS as f32 * ROW_HEIGHT;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let mut table_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        let mut rows = BareRows {
            songs,
            hovered: None,
        };
        egui_table::Table::new()
            .id_salt("bare-table")
            .num_rows(ROWS as u64)
            .columns(
                widths
                    .iter()
                    .map(|&width| egui_table::Column::new(width).resizable(false))
                    .collect::<Vec<_>>(),
            )
            .headers([egui_table::HeaderRow::new(HEADER_HEIGHT + HEADER_GAP)])
            .auto_size_mode(egui_table::AutoSizeMode::Never)
            .show(&mut table_ui, &mut rows);
    });
}

/// The frame's input: the window, the time, and when `scroll` the
/// pointer over the rows turning the wheel 40 points a frame, down for
/// a second and up for the next, as Spotifast's bench does.
fn input(frame: usize, scroll: bool) -> RawInput {
    let mut events = Vec::new();
    if scroll {
        let down = (frame / 60).is_multiple_of(2);
        events.push(Event::PointerMoved(pos2(760.0, 560.0)));
        events.push(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, if down { -40.0 } else { 40.0 }),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        });
    }
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), SCREEN)),
        time: Some(frame as f64 / 60.0),
        predicted_dt: 1.0 / 60.0,
        focused: true,
        events,
        ..Default::default()
    }
}

/// The median and 90th percentile of a frame of `screen`, in
/// milliseconds, and the shapes the last one drew.
fn measure(scroll: bool, accesskit: bool, mut screen: impl FnMut(&mut Ui)) -> (f64, f64, usize) {
    let ctx = Context::default();
    fastframe_ui::set_look(&ctx, Look::fastframe().egui_visuals(true));
    ctx.set_theme(egui::Theme::Dark);
    if accesskit {
        ctx.enable_accesskit();
    }
    let mut times = Vec::with_capacity(FRAMES);
    let mut shapes = 0;
    for frame in 0..WARM_UP + FRAMES {
        let raw = input(frame, scroll);
        let start = Instant::now();
        let output = ctx.run_ui(raw, |ui| {
            egui::CentralPanel::default().show(ui, |ui| screen(ui));
        });
        let took = start.elapsed();
        shapes = black_box(output).shapes.len();
        if frame >= WARM_UP {
            times.push(took.as_secs_f64() * 1000.0);
        }
    }
    times.sort_by(f64::total_cmp);
    (times[FRAMES / 2], times[FRAMES * 9 / 10], shapes)
}

fn report(name: &str, (median, p90, shapes): (f64, f64, usize)) {
    println!("{name:<58} median {median:.3} ms  p90 {p90:.3} ms  {shapes} shapes");
}

fn main() {
    let songs = songs();
    for (access, accesskit) in [("a11y off", false), ("a11y on", true)] {
        for (motion, scroll) in [("at rest", false), ("scrolling", true)] {
            report(
                &format!("egui_table, {motion}, {access}"),
                measure(scroll, accesskit, |ui| egui_table_page(ui, &songs)),
            );
            for (name, cells) in [
                ("a Ui per cell", Cells::Uis),
                ("buttons in child Uis", Cells::ChildButtons),
                ("painted cells", Cells::Painted),
                ("all painted, show_in_cell", Cells::AllPainted),
            ] {
                let mut state = TableState::default();
                report(
                    &format!("fastframe-ui, {name}, {motion}, {access}"),
                    measure(scroll, accesskit, |ui| {
                        fastframe_page(ui, &songs, &mut state, cells);
                    }),
                );
            }
        }
    }
}
