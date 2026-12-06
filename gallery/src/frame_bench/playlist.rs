//! A song list drawn as Spotifast draws its playlists, three ways, for
//! the frame bench to weigh fastframe-ui's [`Table`] against bare
//! egui_table: 400 rows of eight columns with no cell padding, an app
//! that keeps its own selection and drags rows, and cells made as
//! Spotifast's are:
//!
//! - the number, the date added and the duration (right-aligned) painted;
//! - a cover thumbnail painted at the cell's left;
//! - the title over its artist, in a Ui of the cell's own with a row for
//!   each, the artist a link;
//! - the album, a link cut short to fit;
//! - a heart and a More button, each an icon button in a Ui of its own,
//!   shown while the row is hovered;
//! - headers the app draws: a sortable `#` lit with its arrow while the
//!   list plays in its own order, titles, and a clock over the duration.
//!
//! - [`Playlist::Table`]: fastframe-ui's [`Table`], scrolling itself.
//! - [`Playlist::Page`]: the same table at full height in a page that
//!   scrolls, as Spotifast lays its song list out.
//! - [`Playlist::Bare`]: egui_table with a delegate that draws the same
//!   cells and headers, senses each row for clicks and drags and each
//!   header for clicks, and fills the hovered and selected rows.

use std::sync::LazyLock;

use eframe::egui;
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Label, Layout, Rect, RichText, Sense, Stroke, Ui,
    UiBuilder, pos2, vec2,
};
use fastframe_ui::{Column, Table, TableCell, TableDelegate, TableState};

/// Which way the playlist is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Playlist {
    Table,
    Page,
    Bare,
}

impl Playlist {
    pub(super) const ALL: [Self; 3] = [Self::Table, Self::Page, Self::Bare];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Table => "playlist table",
            Self::Page => "playlist page",
            Self::Bare => "playlist egui_table",
        }
    }
}

const ROWS: usize = 400;
const ROW_HEIGHT: f32 = 56.0;
const HEADER_HEIGHT: f32 = 46.0;
/// The selected rows, which the app keeps.
const PICKED: [usize; 2] = [5, 6];
/// The row playing.
const CURRENT: usize = 3;

/// One row's texts, made once so a frame only draws them.
struct Song {
    number: String,
    title: String,
    artist: String,
    album: String,
    added: String,
    duration: String,
    liked: bool,
}

static SONGS: LazyLock<Vec<Song>> = LazyLock::new(|| {
    (0..ROWS)
        .map(|row| Song {
            number: (row + 1).to_string(),
            title: format!("Song number {row} of the long playlist"),
            artist: format!("Artist {}", row % 37),
            album: format!("Album {} (Deluxe Edition)", row % 53),
            added: format!("{} days ago", row % 29 + 1),
            duration: format!("{}:{:02}", 2 + row % 4, row * 17 % 60),
            liked: row.is_multiple_of(5),
        })
        .collect()
});

/// The columns: (key, title, width, sortable). The title column takes
/// what the others leave.
const COLUMNS: [(&str, &str, f32, bool); 8] = [
    ("number", "#", 52.0, true),
    ("cover", "", 52.0, false),
    ("title", "Title", 220.0, true),
    ("album", "Album", 220.0, true),
    ("added", "Date added", 120.0, true),
    ("heart", "", 36.0, false),
    ("duration", "Duration", 56.0, true),
    ("more", "", 44.0, false),
];

static TABLE_COLUMNS: LazyLock<Vec<Column<'static>>> = LazyLock::new(|| {
    COLUMNS
        .iter()
        .map(|&(key, title, width, sortable)| {
            let column = Column::new(key, title).width(width).resizable(false);
            let column = if sortable { column.sortable() } else { column };
            if key == "title" {
                column.fill()
            } else {
                column
            }
        })
        .collect()
});

/// The colours the cells and headers draw in.
#[derive(Clone, Copy)]
struct Colors {
    text: Color32,
    muted: Color32,
    accent: Color32,
    cover: Color32,
}

impl Colors {
    fn of(ctx: &egui::Context) -> Self {
        let theme = fastframe_ui::tokens(ctx);
        Self {
            text: theme.foreground,
            muted: theme.muted_foreground,
            accent: theme.primary.background,
            cover: theme.muted,
        }
    }
}

fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Draws cell `column` of row `row` into `ui`, filling it, the same for
/// every way the playlist is drawn; `hovered` while the pointer is over
/// the row.
fn cell(ui: &mut Ui, row: usize, column: usize, hovered: bool, colors: Colors) {
    let song = &SONGS[row];
    let rect = ui.max_rect();
    match COLUMNS[column].0 {
        "number" => {
            let color = if row == CURRENT {
                colors.accent
            } else {
                colors.muted
            };
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                &song.number,
                regular(14.0),
                color,
            );
        }
        "cover" => {
            let cover =
                Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), vec2(40.0, 40.0));
            let painter = ui.painter();
            painter.rect_filled(cover, CornerRadius::same(4), colors.cover);
            painter.circle_stroke(cover.center(), 7.0, Stroke::new(1.5, colors.muted));
        }
        "title" => {
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(rect)
                    .layout(Layout::top_down(Align::LEFT)),
            );
            child.set_clip_rect(rect.intersect(ui.clip_rect()));
            child.spacing_mut().item_spacing = vec2(6.0, 1.0);
            child.add_space(((rect.height() - 37.0) / 2.0).max(4.0));
            child.horizontal(|ui| {
                ui.set_max_width(rect.width());
                ui.add(
                    Label::new(
                        RichText::new(&song.title)
                            .font(regular(14.5))
                            .color(colors.text),
                    )
                    .truncate(),
                );
            });
            child.horizontal(|ui| {
                ui.set_max_width(rect.width());
                ui.add(
                    Label::new(
                        RichText::new(&song.artist)
                            .font(regular(12.5))
                            .color(colors.muted),
                    )
                    .sense(Sense::click())
                    .truncate(),
                );
            });
        }
        "album" => {
            let trimmed = rect.with_max_x((rect.right() - 12.0).max(rect.left()));
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(trimmed)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            child.set_clip_rect(trimmed.intersect(ui.clip_rect()));
            child.add(
                Label::new(
                    RichText::new(&song.album)
                        .font(regular(13.0))
                        .color(colors.muted),
                )
                .sense(Sense::click())
                .truncate(),
            );
        }
        "added" => {
            ui.painter().text(
                rect.left_center(),
                Align2::LEFT_CENTER,
                &song.added,
                regular(13.0),
                colors.muted,
            );
        }
        "heart" | "more" => {
            let heart = COLUMNS[column].0 == "heart";
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(rect)
                    .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
            );
            let shown = hovered || (heart && song.liked);
            let (icon, response) = child.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
            if shown {
                let color = if response.hovered() {
                    colors.text
                } else if heart && song.liked {
                    colors.accent
                } else {
                    colors.muted
                };
                let painter = child.painter();
                if heart {
                    painter.circle_filled(icon.center(), 6.0, color);
                } else {
                    for dx in [-5.0, 0.0, 5.0] {
                        painter.circle_filled(icon.center() + vec2(dx, 0.0), 1.5, color);
                    }
                }
            }
        }
        _ => {
            ui.painter().text(
                pos2(rect.right() - 6.0, rect.center().y),
                Align2::RIGHT_CENTER,
                &song.duration,
                regular(13.0),
                colors.muted,
            );
        }
    }
}

/// The song list's sort arrow, centred on `center`.
fn sort_arrow(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    painter.add(egui::Shape::convex_polygon(
        vec![
            center + vec2(-4.0, 2.8),
            center + vec2(4.0, 2.8),
            center + vec2(0.0, -3.2),
        ],
        color,
        Stroke::NONE,
    ));
}

/// Draws column `column`'s header into `rect` with `painter`; whether it
/// drew anything. The list plays in its own order: the `#` is lit, with
/// its arrow.
fn header(painter: &egui::Painter, rect: Rect, column: usize, colors: Colors) -> bool {
    let (key, title, ..) = COLUMNS[column];
    let center_y = rect.center().y;
    match key {
        "number" => {
            painter.text(
                pos2(rect.left() + 30.0, center_y),
                Align2::CENTER_CENTER,
                "#",
                regular(12.0),
                colors.accent,
            );
            sort_arrow(painter, pos2(rect.left() + 42.0, center_y), colors.accent);
        }
        "duration" => {
            let clock = pos2(rect.left() + 30.0, center_y);
            let stroke = Stroke::new(1.5, colors.muted);
            painter.circle_stroke(clock, 6.5, stroke);
            painter.line_segment([clock, clock + vec2(0.0, -4.0)], stroke);
            painter.line_segment([clock, clock + vec2(3.0, 0.0)], stroke);
        }
        _ if title.is_empty() => return false,
        _ => {
            painter.text(
                rect.left_center(),
                Align2::LEFT_CENTER,
                title,
                regular(12.0),
                colors.muted,
            );
        }
    }
    true
}

/// Draws the playlist `which` way, filling `ui`.
pub(super) fn draw(ui: &mut Ui, which: Playlist) {
    match which {
        Playlist::Table => table(ui, false),
        Playlist::Page => {
            egui::ScrollArea::vertical()
                .id_salt("playlist page")
                .show(ui, |ui| table(ui, true));
        }
        Playlist::Bare => bare(ui),
    }
}

/// What the app hands fastframe-ui's table.
struct Songs {
    colors: Colors,
    response: Option<(usize, egui::Response)>,
}

impl TableDelegate for Songs {
    fn row_count(&self) -> usize {
        ROWS
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        self::cell(ui, cell.row, cell.column, cell.hovered, self.colors);
    }

    fn header(&mut self, ui: &mut Ui, column: usize, _key: &str) -> bool {
        self::header(ui.painter(), ui.max_rect(), column, self.colors)
    }

    fn row_label(&self, row: usize) -> Option<String> {
        Some(format!("{}, {}", SONGS[row].title, SONGS[row].artist))
    }

    fn row_response(&mut self, row: usize, response: &egui::Response) {
        self.response = Some((row, response.clone()));
    }

    fn row_drag_ghost(&mut self, _ui: &mut Ui, _rows: &fastframe_ui::TableRows) -> bool {
        true
    }

    fn is_selected(&self, row: usize) -> bool {
        PICKED.contains(&row)
    }

    fn is_current(&self, row: usize) -> bool {
        row == CURRENT
    }
}

fn table(ui: &mut Ui, page: bool) {
    let id = egui::Id::unique("playlist state");
    let mut state =
        ui.data_mut(|data| std::mem::take(data.get_temp_mut_or_default::<TableState>(id)));
    let mut songs = Songs {
        colors: Colors::of(ui.ctx()),
        response: None,
    };
    let height = if page {
        f32::INFINITY
    } else {
        ui.available_height()
    };
    Table::new(&mut state, &TABLE_COLUMNS)
        .app_selection(true)
        .drag_rows(true)
        .bordered(false)
        .row_height(ROW_HEIGHT)
        .header_height(HEADER_HEIGHT)
        .cell_padding(egui::Vec2::ZERO)
        .max_height(height)
        .show(ui, &mut songs);
    ui.data_mut(|data| data.insert_temp(id, state));
}

/// What bare egui_table is handed: the same cells and headers, rows that
/// sense clicks and drags and paint their fills as the app would, and
/// headers that sense clicks.
struct Bare {
    id: egui::Id,
    colors: Colors,
    hover: Color32,
    active: Color32,
    current: Color32,
    border: Color32,
    head: Color32,
    /// The row being drawn, and whether the pointer is over it.
    row: Option<(u64, bool)>,
    response: Option<(u64, egui::Response)>,
}

impl egui_table::TableDelegate for Bare {
    fn header_cell_ui(&mut self, ui: &mut Ui, cell: &egui_table::HeaderCellInfo) {
        let rect = ui.max_rect();
        let column = cell.col_range.start;
        ui.interact(rect, self.id.with(("header", column)), Sense::click());
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, self.head);
        painter.hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            Stroke::new(1.0, self.border),
        );
        header(painter, rect, column, self.colors);
    }

    fn row_ui(&mut self, ui: &mut Ui, row_nr: u64) {
        let rect = ui.max_rect();
        let response = ui.interact(rect, self.id.with(row_nr), Sense::click_and_drag());
        let row = row_nr as usize;
        let fill = if PICKED.contains(&row) {
            self.active
        } else if row == CURRENT {
            self.current
        } else if response.hovered() {
            self.hover
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, 6.0, fill);
        }
        self.row = Some((row_nr, response.hovered()));
        self.response = Some((row_nr, response));
    }

    fn cell_ui(&mut self, ui: &mut Ui, info: &egui_table::CellInfo) {
        let hovered = self
            .row
            .is_some_and(|(row, hovered)| row == info.row_nr && hovered);
        cell(ui, info.row_nr as usize, info.col_nr, hovered, self.colors);
    }

    fn default_row_height(&self) -> f32 {
        ROW_HEIGHT
    }
}

fn bare(ui: &mut Ui) {
    let theme = fastframe_ui::tokens(ui.ctx());
    let others: f32 = COLUMNS
        .iter()
        .filter(|column| column.0 != "title")
        .map(|column| column.2)
        .sum();
    let title = (ui.available_width() - others - 12.0).max(COLUMNS[2].2);
    let columns: Vec<egui_table::Column> = COLUMNS
        .iter()
        .map(|&(key, _, width, _)| {
            egui_table::Column::new(if key == "title" { title } else { width }).resizable(false)
        })
        .collect();
    let mut delegate = Bare {
        id: egui::Id::unique("bare rows"),
        colors: Colors::of(ui.ctx()),
        hover: theme.table.hover,
        active: theme.table.active,
        current: theme.primary.background.gamma_multiply(0.08),
        border: theme.table.row_border,
        head: theme.table.head,
        row: None,
        response: None,
    };
    egui_table::Table::new()
        .id_salt("bare playlist")
        .num_rows(ROWS as u64)
        .columns(columns)
        .headers([egui_table::HeaderRow::new(HEADER_HEIGHT)])
        .show(ui, &mut delegate);
}
