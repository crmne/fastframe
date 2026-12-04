//! Where a table's columns and rows go: which columns show, in which
//! order and how wide, and where a drag between them would land. Pure, so
//! it is tested on every platform without a window.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use egui::Align;

use super::Column;

/// Every column, in the order shown: the fixed ones first, each group in
/// `order` (keys the user dragged into place), and columns `order` does
/// not name after those it does, in the order they were given.
pub(super) fn display_order(columns: &[Column<'_>], order: &[String]) -> Vec<usize> {
    let rank = |index: usize| {
        order
            .iter()
            .position(|key| *key == columns[index].key)
            .unwrap_or(order.len() + index)
    };
    let mut display: Vec<usize> = (0..columns.len()).collect();
    if !order.is_empty() {
        display.sort_by_key(|&index| rank(index));
    }
    display.sort_by_key(|&index| !columns[index].fixed);
    display
}

/// The columns shown in a table `width` points wide, in the order shown:
/// [`display_order`] without the columns
/// [hidden below](Column::hide_below) a wider table.
pub(super) fn shown_columns(columns: &[Column<'_>], order: &[String], width: f32) -> Vec<usize> {
    let mut shown = display_order(columns, order);
    shown.retain(|&index| columns[index].hide_below.is_none_or(|below| width >= below));
    shown
}

/// The width of each column in `shown`, in that order: the one the user
/// dragged it to, else its own, within its limits; a [`Column::fill`]
/// column the user has not dragged takes an equal share of what is left
/// of `available`, at least its own width.
pub(super) fn column_widths(
    columns: &[Column<'_>],
    shown: &[usize],
    dragged: &BTreeMap<String, f32>,
    available: f32,
) -> Vec<f32> {
    let filling = |column: &Column<'_>| column.fill && !dragged.contains_key(&*column.key);
    let mut widths: Vec<f32> = shown
        .iter()
        .map(|&index| {
            let column = &columns[index];
            column.clamp(*dragged.get(&*column.key).unwrap_or(&column.width))
        })
        .collect();
    let fills = shown
        .iter()
        .filter(|&&index| filling(&columns[index]))
        .count();
    if fills > 0 {
        let taken: f32 = shown
            .iter()
            .zip(&widths)
            .filter(|(index, _)| !filling(&columns[**index]))
            .map(|(_, width)| width)
            .sum();
        let share = ((available - taken) / fills as f32).floor();
        for (&index, width) in shown.iter().zip(&mut widths) {
            let column = &columns[index];
            if filling(column) {
                *width = column.clamp(share.max(*width));
            }
        }
    }
    widths
}

/// Widths that come to a hair over `available` (less than a point, as
/// rounding leaves widths fitted to the room) give that hair up from the
/// last column, until they sum, as the table sums them, to no more than
/// the room: egui would scroll sideways by the hair, and a sum that lands
/// either side of the room from one frame to the next shows and hides the
/// sideways bar. Widths that overflow by more scroll as they are.
pub(super) fn trim_hair(widths: &mut [f32], available: f32) {
    let Some(last) = widths.len().checked_sub(1) else {
        return;
    };
    let total = |widths: &[f32]| widths.iter().sum::<f32>();
    let over = total(widths) - available;
    if over <= 0.0 || over >= 1.0 {
        return;
    }
    widths[last] = (widths[last] - over).max(0.0);
    while total(widths) > available && widths[last] > 0.0 {
        widths[last] = widths[last].next_down();
    }
}

/// The keys of every column after the one at `from` (an index into the
/// columns given) is dropped before the shown column at `slot` of its
/// group, or after the group's last shown one when `slot` is past it.
/// `shown` is in the order shown; a column moves only among the fixed
/// columns or among the others.
pub(super) fn moved_order(
    columns: &[Column<'_>],
    order: &[String],
    shown: &[usize],
    from: usize,
    slot: usize,
) -> Vec<String> {
    let fixed = columns[from].fixed;
    let group: Vec<usize> = shown
        .iter()
        .copied()
        .filter(|&index| columns[index].fixed == fixed && index != from)
        .collect();
    let mut display = display_order(columns, order);
    display.retain(|&index| index != from);
    let at = match (group.get(slot), group.last()) {
        (Some(&before), _) => display.iter().position(|&index| index == before),
        (None, Some(&after)) => display
            .iter()
            .position(|&index| index == after)
            .map(|position| position + 1),
        (None, None) => display
            .iter()
            .position(|&index| columns[index].fixed != fixed),
    }
    .unwrap_or(display.len());
    display.insert(at, from);
    display
        .into_iter()
        .map(|index| columns[index].key.to_string())
        .collect()
}

/// Which slot of a group of columns, `lefts` and `widths` across, a
/// column dragged to `x` would take: how many of the others it is past
/// the middle of. `lefts` and `widths` leave out the dragged column.
pub(super) fn column_slot(lefts: &[f32], widths: &[f32], x: f32) -> usize {
    lefts
        .iter()
        .zip(widths)
        .filter(|(left, width)| x > **left + **width / 2.0)
        .count()
}

/// The shown column at `x`, counted from the table's left edge inside its
/// border: the first `fixed` columns stay put, the rest are scrolled
/// `scroll_x` to the left and pass under them. `lefts` and `widths` are
/// the shown columns' unscrolled places. `None` past the last column.
pub(super) fn column_at(
    x: f32,
    lefts: &[f32],
    widths: &[f32],
    fixed: usize,
    scroll_x: f32,
) -> Option<usize> {
    let within = |at: usize, x: f32| lefts[at] <= x && x < lefts[at] + widths[at];
    if let Some(at) = (0..fixed).find(|&at| within(at, x)) {
        return Some(at);
    }
    let fixed_width: f32 = widths[..fixed].iter().sum();
    if x < fixed_width {
        return None;
    }
    (fixed..lefts.len()).find(|&at| within(at, x + scroll_x))
}

/// The gap between rows a drop at `y` lands in, the first row's top at
/// `top`: 0 above the first row, `rows` below the last.
pub(super) fn insertion_index(y: f32, top: f32, row_height: f32, rows: usize) -> usize {
    if row_height <= 0.0 {
        return 0;
    }
    (((y - top) / row_height).round().max(0.0) as usize).min(rows)
}

/// The rows of a table as they scroll: how many, how tall each, and how
/// tall the room they show in.
#[derive(Clone, Copy, Debug)]
pub(super) struct RowsView {
    pub(super) rows: usize,
    pub(super) row_height: f32,
    pub(super) height: f32,
}

impl RowsView {
    /// How far to scroll the rows, from `current`, to show `asked` (cut
    /// to the rows there are) aligned `align`: at the top for
    /// `Align::Min`, the middle for `Align::Center`, the bottom for
    /// `Align::Max`, and for `None` as little as it takes, the top first
    /// when they do not all fit. Never past either end.
    pub(super) fn scroll_to(
        self,
        asked: RangeInclusive<usize>,
        align: Option<Align>,
        current: f32,
    ) -> f32 {
        let last_row = self.rows.saturating_sub(1);
        let first = (*asked.start()).min(last_row);
        let last = (*asked.end()).clamp(first, last_row);
        let top = first as f32 * self.row_height;
        let bottom = (last + 1) as f32 * self.row_height;
        let target = match align {
            Some(Align::Min) => top,
            Some(Align::Center) => (top + bottom - self.height) / 2.0,
            Some(Align::Max) => bottom - self.height,
            None if top < current || bottom - top > self.height => top,
            None if bottom > current + self.height => bottom - self.height,
            None => current,
        };
        let max = (self.rows as f32 * self.row_height - self.height).max(0.0);
        target.clamp(0.0, max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(columns: &[Column<'_>], indices: &[usize]) -> Vec<String> {
        indices
            .iter()
            .map(|&index| columns[index].key.to_string())
            .collect()
    }

    #[test]
    fn a_fill_column_takes_what_the_table_has_left() {
        let columns = [
            Column::new("id", "#").width(56.0),
            Column::new("title", "Title").width(200.0).fill(),
            Column::new("when", "When").width(80.0),
        ];
        let all = [0, 1, 2];
        let none = BTreeMap::new();
        assert_eq!(
            column_widths(&columns, &all, &none, 1000.0),
            vec![56.0, 864.0, 80.0]
        );
        // Never narrower than its own width.
        assert_eq!(
            column_widths(&columns, &all, &none, 200.0),
            vec![56.0, 200.0, 80.0]
        );
        // A width the user dragged it to stays.
        let dragged = BTreeMap::from([("title".to_owned(), 300.0)]);
        assert_eq!(
            column_widths(&columns, &all, &dragged, 1000.0),
            vec![56.0, 300.0, 80.0]
        );
        // A hidden column leaves its room to the filling one.
        assert_eq!(
            column_widths(&columns, &[0, 1], &none, 1000.0),
            vec![56.0, 944.0]
        );
    }

    #[test]
    fn fixed_columns_come_first_and_the_rest_follow_the_users_order() {
        let columns = [
            Column::new("a", "A"),
            Column::new("b", "B").fixed(),
            Column::new("c", "C"),
            Column::new("d", "D"),
        ];
        assert_eq!(display_order(&columns, &[]), vec![1, 0, 2, 3]);
        let order = ["d".to_owned(), "a".to_owned()];
        // Named columns first, then the rest as given.
        assert_eq!(display_order(&columns, &order), vec![1, 3, 0, 2]);
        // Keys of columns no longer there are ignored.
        let order = ["gone".to_owned(), "c".to_owned()];
        assert_eq!(display_order(&columns, &order), vec![1, 2, 0, 3]);
    }

    #[test]
    fn columns_hide_in_a_table_narrower_than_they_ask() {
        let columns = [
            Column::new("title", "Title"),
            Column::new("album", "Album").hide_below(700.0),
            Column::new("year", "Year").hide_below(500.0),
        ];
        assert_eq!(shown_columns(&columns, &[], 800.0), vec![0, 1, 2]);
        assert_eq!(shown_columns(&columns, &[], 700.0), vec![0, 1, 2]);
        assert_eq!(shown_columns(&columns, &[], 600.0), vec![0, 2]);
        assert_eq!(shown_columns(&columns, &[], 400.0), vec![0]);
    }

    #[test]
    fn a_dragged_column_moves_within_its_group() {
        let columns = [
            Column::new("n", "#").fixed(),
            Column::new("a", "A"),
            Column::new("b", "B"),
            Column::new("c", "C"),
        ];
        let shown = [0, 1, 2, 3];
        // A dropped before C: B, A, C.
        assert_eq!(
            moved_order(&columns, &[], &shown, 1, 1),
            vec!["n", "b", "a", "c"]
        );
        // C dropped past the end of its group stays last; dropped first,
        // it goes before A but after the fixed column.
        assert_eq!(
            moved_order(&columns, &[], &shown, 3, 2),
            vec!["n", "a", "b", "c"]
        );
        assert_eq!(
            moved_order(&columns, &[], &shown, 3, 0),
            vec!["n", "c", "a", "b"]
        );
        // A hidden column keeps its place among the others.
        let shown = [0, 1, 3];
        let order = moved_order(&columns, &[], &shown, 3, 0);
        assert_eq!(order, vec!["n", "c", "a", "b"]);
        assert_eq!(
            keys(&columns, &display_order(&columns, &order)),
            vec!["n", "c", "a", "b"]
        );
    }

    #[test]
    fn a_column_takes_the_slot_whose_middle_it_passed() {
        let lefts = [0.0, 100.0, 200.0];
        let widths = [100.0, 100.0, 100.0];
        assert_eq!(column_slot(&lefts, &widths, -10.0), 0);
        assert_eq!(column_slot(&lefts, &widths, 49.0), 0);
        assert_eq!(column_slot(&lefts, &widths, 51.0), 1);
        assert_eq!(column_slot(&lefts, &widths, 260.0), 3);
    }

    #[test]
    fn a_click_finds_its_column_with_the_fixed_ones_in_place() {
        let lefts = [0.0, 50.0, 150.0, 250.0];
        let widths = [50.0, 100.0, 100.0, 100.0];
        // Unscrolled, every column where it starts.
        assert_eq!(column_at(10.0, &lefts, &widths, 1, 0.0), Some(0));
        assert_eq!(column_at(160.0, &lefts, &widths, 1, 0.0), Some(2));
        // Past the last column: none.
        assert_eq!(column_at(400.0, &lefts, &widths, 1, 0.0), None);
        // Scrolled 120 points: the fixed column stays, and what shows
        // right of it is further along.
        assert_eq!(column_at(10.0, &lefts, &widths, 1, 120.0), Some(0));
        assert_eq!(column_at(60.0, &lefts, &widths, 1, 120.0), Some(2));
        assert_eq!(column_at(140.0, &lefts, &widths, 1, 120.0), Some(3));
        // Without fixed columns, all of them scroll.
        assert_eq!(column_at(10.0, &lefts, &widths, 0, 120.0), Some(1));
    }

    #[test]
    fn a_drop_lands_in_the_nearest_gap_between_rows() {
        assert_eq!(insertion_index(-30.0, 0.0, 30.0, 10), 0);
        assert_eq!(insertion_index(14.0, 0.0, 30.0, 10), 0);
        assert_eq!(insertion_index(16.0, 0.0, 30.0, 10), 1);
        assert_eq!(insertion_index(100.0, 40.0, 30.0, 10), 2);
        assert_eq!(insertion_index(10_000.0, 0.0, 30.0, 10), 10);
        assert_eq!(insertion_index(10.0, 0.0, 30.0, 0), 0);
    }

    /// 100 rows 20 points tall in a 200-point view: ten show at a time.
    fn view() -> RowsView {
        RowsView {
            rows: 100,
            row_height: 20.0,
            height: 200.0,
        }
    }

    #[test]
    fn scrolling_to_a_row_aligns_it_as_asked() {
        let view = view();
        assert_eq!(view.scroll_to(30..=30, Some(Align::Min), 0.0), 600.0);
        assert_eq!(view.scroll_to(30..=30, Some(Align::Max), 0.0), 420.0);
        assert_eq!(view.scroll_to(30..=30, Some(Align::Center), 0.0), 510.0);
        // Two rows above it at the top.
        assert_eq!(view.scroll_to(28..=30, Some(Align::Min), 0.0), 560.0);
    }

    #[test]
    fn scrolling_to_a_row_without_an_alignment_scrolls_as_little_as_it_takes() {
        let view = view();
        // In view already: nothing moves.
        assert_eq!(view.scroll_to(5..=5, None, 40.0), 40.0);
        // Below the view: it comes up to the bottom edge.
        assert_eq!(view.scroll_to(20..=20, None, 0.0), 220.0);
        // Above it: down to the top edge.
        assert_eq!(view.scroll_to(3..=3, None, 200.0), 60.0);
        // Taller than the view: its top.
        assert_eq!(view.scroll_to(10..=30, None, 0.0), 200.0);
    }

    #[test]
    fn widths_a_hair_over_the_room_end_on_its_edge() {
        // Thirds of a room that does not divide evenly come to a hair
        // over it, summed left to right.
        let room = 1000.1;
        let mut widths = vec![room / 3.0; 3];
        widths[2] += 0.4;
        trim_hair(&mut widths, room);
        assert!(widths.iter().sum::<f32>() <= room, "{widths:?}");
        assert!(widths.iter().sum::<f32>() > room - 0.01, "{widths:?}");
        assert_eq!(widths[0], room / 3.0);
        // A point or more over the room scrolls as it is, and widths
        // within it are left alone.
        for (widths, room) in [(vec![600.0, 401.0], 1000.0), (vec![500.0, 499.5], 1000.0)] {
            let mut trimmed = widths.clone();
            trim_hair(&mut trimmed, room);
            assert_eq!(trimmed, widths);
        }
        trim_hair(&mut [], 10.0);
    }

    #[test]
    fn scrolling_to_a_row_stops_at_the_ends() {
        let view = view();
        assert_eq!(view.scroll_to(0..=0, Some(Align::Max), 300.0), 0.0);
        assert_eq!(view.scroll_to(99..=99, Some(Align::Min), 0.0), 1800.0);
        // Rows past the end are the last.
        assert_eq!(view.scroll_to(500..=600, Some(Align::Min), 0.0), 1800.0);
        let short = RowsView { rows: 3, ..view };
        assert_eq!(short.scroll_to(2..=2, Some(Align::Min), 0.0), 0.0);
    }
}
