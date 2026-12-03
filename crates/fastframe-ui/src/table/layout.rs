//! Where a table's columns go: in which order and how wide. Pure, so it is
//! tested on every platform without a window.

use std::collections::BTreeMap;

use super::Column;

/// Every column, in the order shown: the fixed ones first, then the
/// others, each in the order they were given.
pub(super) fn display_order(columns: &[Column]) -> Vec<usize> {
    let mut display: Vec<usize> = (0..columns.len()).collect();
    display.sort_by_key(|&index| !columns[index].fixed);
    display
}

/// The width of each column in `shown`, in that order: the one the user
/// dragged it to, else its own, within its limits; a [`Column::fill`]
/// column the user has not dragged takes an equal share of what is left
/// of `available`, at least its own width.
pub(super) fn column_widths(
    columns: &[Column],
    shown: &[usize],
    dragged: &BTreeMap<String, f32>,
    available: f32,
) -> Vec<f32> {
    let filling = |column: &Column| column.fill && !dragged.contains_key(&column.key);
    let mut widths: Vec<f32> = shown
        .iter()
        .map(|&index| {
            let column = &columns[index];
            column.clamp(*dragged.get(&column.key).unwrap_or(&column.width))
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn fixed_columns_come_first() {
        let columns = [
            Column::new("a", "A"),
            Column::new("b", "B").fixed(),
            Column::new("c", "C"),
        ];
        assert_eq!(display_order(&columns), vec![1, 0, 2]);
    }
}
