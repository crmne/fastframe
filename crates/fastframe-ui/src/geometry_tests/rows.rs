//! Rows: a list's, a tree's, a table's, a sidebar's, a command palette's
//! and a settings group's rows are the height their metrics name, their
//! fill sits as far in from both sides, and their text is centred in them.

use egui::{Rect, Shape, Ui};

use super::{Failures, Frame, LOOKS, draw, near};
use crate::metrics::RowMetrics;
use crate::{
    Column, Command, CommandGroup, CommandItem, List, ListIndex, ListState, Look, Sidebar,
    SidebarMenuItem, Size, Table, TableState, Tree, TreeItem, TreeState,
};

/// How a row's text is measured against its row.
#[derive(Clone, Copy)]
enum Text {
    /// Drawn by the component: its capitals are centred.
    Capitals,
    /// An egui label the app adds to the row: its text box is centred, as
    /// egui centres a label in a row.
    Box,
}

/// One row of the table: a component with one row filled (selected or
/// highlighted) reading `label`.
struct Row {
    name: &'static str,
    /// Draws the component; returns its rect.
    show: fn(&mut Ui) -> Rect,
    label: &'static str,
    text: Text,
    /// The metrics it follows in a look.
    metrics: fn(&Look) -> RowMetrics,
    /// Whether the label starts at the row's padding (no icon or indent).
    padded: bool,
}

fn rows() -> Vec<Row> {
    vec![
        Row {
            name: "List",
            show: |ui| {
                let mut state = ListState::default();
                state.selected = Some(ListIndex { section: 0, row: 0 });
                List::new(&mut state, 2)
                    .label(|index| ["Apple", "Banana"][index.row].to_owned())
                    .show(ui, |ui, row| {
                        ui.label(["Apple", "Banana"][row.index.row]);
                    })
                    .response
                    .rect
            },
            label: "Apple",
            text: Text::Box,
            metrics: |look| look.light.metrics.list_row,
            padded: true,
        },
        Row {
            name: "Tree",
            show: |ui| {
                let items = [TreeItem::new("a", "Apple"), TreeItem::new("b", "Banana")];
                let mut state = TreeState::default();
                state.selected = Some("a".to_owned());
                Tree::new(&mut state, &items)
                    .chevrons(false)
                    .icons(false)
                    .indent_guides(false)
                    .show(ui)
                    .response
                    .rect
            },
            label: "Apple",
            text: Text::Box,
            metrics: |look| look.light.metrics.tree_row,
            padded: true,
        },
        Row {
            name: "Sidebar",
            show: |ui| {
                Sidebar::new("sidebar")
                    .show(ui, |sidebar| {
                        sidebar.item(SidebarMenuItem::new("Inbox").active(true));
                        sidebar.item(SidebarMenuItem::new("Drafts"));
                    })
                    .response
                    .rect
            },
            label: "Inbox",
            text: Text::Capitals,
            metrics: |look| look.light.metrics.sidebar_row,
            padded: true,
        },
        Row {
            name: "Command",
            show: |ui| {
                Command::new("palette")
                    .group(
                        CommandGroup::new("")
                            .item(CommandItem::new("Calendar"))
                            .item(CommandItem::new("Mail")),
                    )
                    .show(ui)
                    .response
                    .rect
            },
            label: "Calendar",
            text: Text::Capitals,
            metrics: |look| look.light.metrics.command_row,
            padded: true,
        },
    ]
}

/// The smallest filled rectangle around `inner`: a row's fill.
fn fill_around(frame: &Frame, inner: Rect) -> Option<Rect> {
    frame
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(rect) if rect.fill.a() > 0 => Some(rect.rect),
            _ => None,
        })
        .filter(|rect| rect.contains_rect(inner) && rect.height() < 80.0)
        .min_by(|a, b| a.area().total_cmp(&b.area()))
}

#[test]
fn rows_are_their_metrics_height_with_their_text_centred() {
    let mut failures = Failures::default();
    let mut checks = 0;
    for (look_name, look) in LOOKS {
        let look = look();
        for row in rows() {
            let metrics = (row.metrics)(&look);
            let (outer, frame) = draw(&look, 1.0, row.show);
            let what = || format!("{} row in {look_name}", row.name);
            let Some(text) = frame.text(row.label) else {
                failures.check(false, || format!("{}: no text {:?}", what(), row.label));
                continue;
            };
            let label = frame.text_rect(text);
            let Some(fill) = fill_around(&frame, label) else {
                failures.check(false, || format!("{}: no fill around its label", what()));
                continue;
            };
            checks += 1;
            failures.check(near(fill.height(), metrics.height), || {
                format!(
                    "{}: {} tall, its metrics say {}",
                    what(),
                    fill.height(),
                    metrics.height
                )
            });
            let centre = match row.text {
                Text::Capitals => frame.cap_centre(text),
                Text::Box => label.center().y,
            };
            checks += 1;
            failures.check(near(centre, fill.center().y), || {
                format!(
                    "{}: text centred at {centre:.2}, the row's middle is {:.2} ({:+.2})",
                    what(),
                    fill.center().y,
                    centre - fill.center().y
                )
            });
            let (left, right) = (fill.left() - outer.left(), outer.right() - fill.right());
            checks += 1;
            failures.check(near(left, right), || {
                format!(
                    "{}: its fill is {left} in from the left, {right} from the right",
                    what()
                )
            });
            if row.padded {
                let padding = label.left() - fill.left();
                checks += 1;
                failures.check((padding - metrics.padding.x).abs() < 1.0, || {
                    format!(
                        "{}: its text starts {padding:.2} into the row, its metrics say {}",
                        what(),
                        metrics.padding.x
                    )
                });
            }
        }
    }
    eprintln!("rows: {checks} checks");
    failures.finish("row");
}

#[test]
fn table_rows_are_their_sizes_height() {
    let mut failures = Failures::default();
    for (look_name, look) in LOOKS {
        let look = look();
        for size in super::SIZES {
            let (height, padding) = look.light.metrics.table.at(size);
            let (_, frame) = draw(&look, 1.0, |ui| {
                let columns = [Column::new("name", "Name").width(160.0)];
                let mut state = TableState::default();
                state.selection.select(0);
                Table::new(&columns)
                    .size(size)
                    .show_cells(ui, &mut state, 2, |ui, cell| {
                        cell.label(ui, ["Apple", "Banana"][cell.row]);
                    });
            });
            let what = || format!("Table row in {look_name} at {size:?}");
            let (Some(first), Some(second)) = (frame.text("Apple"), frame.text("Banana")) else {
                failures.check(false, || format!("{}: no rows", what()));
                continue;
            };
            let pitch = frame.text_rect(second).top() - frame.text_rect(first).top();
            failures.check(near(pitch, height), || {
                format!("{}: rows {pitch} apart, the metrics say {height}", what())
            });
            let label = frame.text_rect(first);
            if let Some(fill) = fill_around(&frame, label) {
                failures.check(near(fill.height(), height), || {
                    format!(
                        "{}: its fill is {} tall, not {height}",
                        what(),
                        fill.height()
                    )
                });
                failures.check(near(label.center().y, fill.center().y), || {
                    format!(
                        "{}: text box centred at {:.2}, the row's middle is {:.2}",
                        what(),
                        label.center().y,
                        fill.center().y
                    )
                });
                let inset = label.left() - fill.left();
                failures.check((inset - padding.x).abs() < 1.0, || {
                    format!(
                        "{}: text {inset:.2} into the cell, its padding is {}",
                        what(),
                        padding.x
                    )
                });
            } else {
                failures.check(false, || format!("{}: no selection fill", what()));
            }
        }
    }
    failures.finish("table row");
}

/// A [`Size`] left unused, so the import reads as the table's.
const _: Size = Size::Medium;
