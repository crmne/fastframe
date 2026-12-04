//! A playlist-like table drawn three ways, for the frame bench to weigh
//! fastframe-ui's [`Table`] against bare egui_table: eight columns (a
//! number, a heart, six texts), 400 rows, painted text in every cell and
//! one painted icon, with an app that keeps its own selection and drags
//! rows, as Spotifast's song list does.
//!
//! - [`Playlist::Table`]: fastframe-ui's [`Table`], scrolling itself.
//! - [`Playlist::Page`]: the same table at full height in a page that
//!   scrolls, as Spotifast lays its song list out.
//! - [`Playlist::Bare`]: egui_table with a delegate that draws the same
//!   cells, senses each row for clicks and drags, and fills the hovered
//!   and selected rows and the lines between them.

use std::sync::LazyLock;

use eframe::egui;
use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, Ui};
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
const ROW_HEIGHT: f32 = 40.0;
const HEADER_HEIGHT: f32 = 32.0;
const PADDING: egui::Vec2 = egui::vec2(8.0, 0.0);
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
    plays: String,
    duration: String,
}

static SONGS: LazyLock<Vec<Song>> = LazyLock::new(|| {
    (0..ROWS)
        .map(|row| Song {
            number: (row + 1).to_string(),
            title: format!("Song number {row} of the long playlist"),
            artist: format!("Artist {}", row % 37),
            album: format!("Album {} (Deluxe Edition)", row % 53),
            added: format!("{} days ago", row % 29 + 1),
            plays: format!("{}", 1_000 + row * 7_919 % 100_000),
            duration: format!("{}:{:02}", 2 + row % 4, row * 17 % 60),
        })
        .collect()
});

/// The columns: (key, title, width, aligned right). The title column
/// takes what the others leave.
const COLUMNS: [(&str, &str, f32, bool); 8] = [
    ("number", "#", 48.0, false),
    ("heart", "", 36.0, false),
    ("title", "Title", 220.0, false),
    ("artist", "Artist", 160.0, false),
    ("album", "Album", 200.0, false),
    ("added", "Added", 110.0, false),
    ("plays", "Plays", 80.0, true),
    ("duration", "Time", 64.0, true),
];

static TABLE_COLUMNS: LazyLock<Vec<Column<'static>>> = LazyLock::new(|| {
    COLUMNS
        .iter()
        .map(|&(key, title, width, right)| {
            let column = Column::new(key, title).width(width).resizable(false);
            let column = if right { column.text_right() } else { column };
            if key == "title" {
                column.fill()
            } else {
                column
            }
        })
        .collect()
});

fn font() -> FontId {
    FontId::proportional(14.0)
}

/// Paints cell `column` of row `row` into `rect`, the same for every way
/// the playlist is drawn.
fn paint_cell(painter: &egui::Painter, rect: Rect, row: usize, column: usize, color: Color32) {
    let song = &SONGS[row];
    let text = match column {
        0 => &song.number,
        1 => {
            let center = rect.center();
            if row.is_multiple_of(5) {
                painter.circle_filled(center, 6.0, color);
            } else {
                painter.circle_stroke(center, 6.0, Stroke::new(1.5, color));
            }
            return;
        }
        2 => &song.title,
        3 => &song.artist,
        4 => &song.album,
        5 => &song.added,
        6 => &song.plays,
        _ => &song.duration,
    };
    let right = COLUMNS[column].3;
    let (pos, align) = if right {
        (rect.right_center(), Align2::RIGHT_CENTER)
    } else {
        (rect.left_center(), Align2::LEFT_CENTER)
    };
    painter.text(pos, align, text, font(), color);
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
    color: Color32,
    response: Option<(usize, egui::Response)>,
}

impl TableDelegate for Songs {
    fn row_count(&self) -> usize {
        ROWS
    }

    fn cell(&mut self, ui: &mut Ui, cell: &TableCell<'_>) {
        paint_cell(
            ui.painter(),
            ui.max_rect(),
            cell.row,
            cell.column,
            self.color,
        );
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
        color: fastframe_ui::tokens(ui.ctx()).foreground,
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
        .cell_padding(PADDING)
        .max_height(height)
        .show(ui, &mut songs);
    ui.data_mut(|data| data.insert_temp(id, state));
}

/// What bare egui_table is handed: the same cells, and rows that sense
/// clicks and drags and paint their fills and lines as the app would.
struct Bare {
    id: egui::Id,
    color: Color32,
    hover: Color32,
    active: Color32,
    current: Color32,
    border: Color32,
    head: Color32,
    muted: Color32,
    response: Option<(u64, egui::Response)>,
}

impl egui_table::TableDelegate for Bare {
    fn header_cell_ui(&mut self, ui: &mut Ui, cell: &egui_table::HeaderCellInfo) {
        let rect = ui.max_rect();
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, self.head);
        painter.hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            Stroke::new(1.0, self.border),
        );
        let column = cell.col_range.start;
        let (_, title, _, right) = COLUMNS[column];
        let inner = rect.shrink2(PADDING);
        let (pos, align) = if right {
            (inner.right_center(), Align2::RIGHT_CENTER)
        } else {
            (inner.left_center(), Align2::LEFT_CENTER)
        };
        painter.text(pos, align, title, font(), self.muted);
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
        let painter = ui.painter();
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(rect, 0.0, fill);
        }
        painter.hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            Stroke::new(1.0, self.border),
        );
        self.response = Some((row_nr, response));
    }

    fn cell_ui(&mut self, ui: &mut Ui, cell: &egui_table::CellInfo) {
        let rect = ui.max_rect().shrink2(PADDING);
        paint_cell(
            ui.painter(),
            rect,
            cell.row_nr as usize,
            cell.col_nr,
            self.color,
        );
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
        color: theme.foreground,
        hover: theme.table.hover,
        active: theme.table.active,
        current: theme.primary.background.gamma_multiply(0.08),
        border: theme.table.row_border,
        head: theme.table.head,
        muted: theme.muted_foreground,
        response: None,
    };
    egui_table::Table::new()
        .id_salt("bare playlist")
        .num_rows(ROWS as u64)
        .columns(columns)
        .headers([egui_table::HeaderRow::new(HEADER_HEIGHT)])
        .show(ui, &mut delegate);
}
