//! The arithmetic of a grid layout: where items may sit, what pushes what,
//! and how a layout settles. Everything here is pure, in grid cells.
//!
//! Ported from gpui-kit's `crates/base/src/grid_layout/layout.rs`
//! (Apache-2.0, see NOTICE), with `String` ids in place of GPUI's
//! `SharedString`.

use super::{GridArea, GridAxis};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cells {
    col: usize,
    row: usize,
    col_span: usize,
    row_span: usize,
}

impl Cells {
    fn of(area: &GridArea) -> Self {
        Self {
            col: area.col,
            row: area.row,
            col_span: area.col_span,
            row_span: area.row_span,
        }
    }

    fn overlaps(&self, other: &Self) -> bool {
        self.col < other.col + other.col_span
            && other.col < self.col + self.col_span
            && self.row < other.row + other.row_span
            && other.row < self.row + self.row_span
    }
}

/// How a layout responds to edits, shared by every operation here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LayoutRules {
    pub(crate) columns: usize,
    /// The direction items float toward; `None` leaves them where they are.
    pub(crate) compaction: Option<GridAxis>,
    /// Refuse a move or resize that would overlap another item instead of
    /// pushing that item away.
    pub(crate) prevent_collision: bool,
}

/// The number of rows a layout occupies.
pub(crate) fn rows(items: &[GridArea]) -> usize {
    items.iter().map(GridArea::row_end).max().unwrap_or(0)
}

/// Brings a layout into a valid state: every item fits the columns, no
/// locked items overlap, and the rest settle around them.
pub(crate) fn normalize(items: &mut [GridArea], rules: LayoutRules) {
    let columns = rules.columns.max(1);
    for item in items.iter_mut() {
        let max_col_span = item.max_col_span.unwrap_or(usize::MAX).max(1);
        let max_row_span = item.max_row_span.unwrap_or(usize::MAX).max(1);
        item.col_span = item
            .col_span
            .clamp(item.min_col_span.min(max_col_span), max_col_span);
        item.row_span = item
            .row_span
            .clamp(item.min_row_span.min(max_row_span), max_row_span);
        item.col_span = item.col_span.clamp(1, columns);
        item.row_span = item.row_span.max(1);
        if item.col_end() > columns {
            item.col = columns - item.col_span;
        }
    }
    // Locked items cannot be pushed, so settle them among themselves first.
    let locked = sorted_indices(items, rules.compaction)
        .into_iter()
        .filter(|&ix| items[ix].locked)
        .collect::<Vec<_>>();
    for (n, &ix) in locked.iter().enumerate() {
        while let Some(other) = first_collision(items, &locked[..n], Cells::of(&items[ix]), ix) {
            items[ix].row = items[other].row_end();
        }
    }
    settle(items, rules, None);
}

/// Compacts the layout, or without compaction pushes overlapping items
/// down. `priority` keeps its place: the item the person is moving.
fn settle(items: &mut [GridArea], rules: LayoutRules, priority: Option<usize>) {
    if rules.compaction.is_some() {
        compact(items, rules);
        return;
    }
    let mut placed = (0..items.len())
        .filter(|&ix| items[ix].locked)
        .collect::<Vec<_>>();
    if let Some(priority) = priority.filter(|&ix| !items[ix].locked) {
        placed.push(priority);
    }
    for ix in sorted_indices(items, None) {
        if placed.contains(&ix) {
            continue;
        }
        while let Some(other) = first_collision(items, &placed, Cells::of(&items[ix]), ix) {
            items[ix].row = items[other].row_end();
        }
        placed.push(ix);
    }
}

/// The layout `areas`, made for `from` columns, take over `columns`, for
/// display only, with locks and span limits dropped. Each area's span and
/// column scale to the narrower grid (one column stacks them, as gpui-kit's
/// `reflow`); a grid that flows horizontally flows the areas into rows in
/// reading order, and any other compacts them upward. `areas` stays as it
/// is.
pub(crate) fn reflowed(
    areas: &[GridArea],
    columns: usize,
    from: usize,
    compaction: Option<GridAxis>,
) -> Vec<GridArea> {
    let columns = columns.max(1);
    let from = from.max(1);
    let scale = |cells: usize| cells * columns / from;
    let mut reflowed = areas.to_vec();
    reflowed.sort_by_key(|area| (area.row, area.col));
    let flow = compaction == Some(GridAxis::Horizontal);
    for area in &mut reflowed {
        area.locked = false;
        area.min_col_span = 1;
        area.max_col_span = None;
        area.col_span = ((area.col_span * columns) as f32 / from as f32)
            .round()
            .clamp(1.0, columns as f32) as usize;
        area.col = if flow { 0 } else { scale(area.col) };
        if flow {
            area.row = 0;
        }
    }
    normalize(
        &mut reflowed,
        LayoutRules {
            columns,
            compaction: Some(if flow {
                GridAxis::Horizontal
            } else {
                GridAxis::Vertical
            }),
            prevent_collision: false,
        },
    );
    reflowed
}

/// Floats every unlocked item toward the compaction axis as far as the
/// others allow.
pub(crate) fn compact(items: &mut [GridArea], rules: LayoutRules) {
    let Some(axis) = rules.compaction else {
        return;
    };
    let columns = rules.columns.max(1);
    let mut placed = (0..items.len())
        .filter(|&ix| items[ix].locked)
        .collect::<Vec<_>>();
    for ix in sorted_indices(items, Some(axis)) {
        if items[ix].locked {
            continue;
        }
        compact_item(items, &placed, ix, axis, columns);
        placed.push(ix);
    }
}

fn compact_item(
    items: &mut [GridArea],
    placed: &[usize],
    ix: usize,
    axis: GridAxis,
    columns: usize,
) {
    match axis {
        GridAxis::Vertical => {
            // Start no lower than the bottom of what is placed, so a tall
            // gap closes in one step.
            let floor = placed
                .iter()
                .map(|&p| items[p].row_end())
                .max()
                .unwrap_or(0);
            items[ix].row = items[ix].row.min(floor);
            loop {
                while items[ix].row > 0 {
                    let mut probe = Cells::of(&items[ix]);
                    probe.row -= 1;
                    if first_collision(items, placed, probe, ix).is_some() {
                        break;
                    }
                    items[ix].row -= 1;
                }
                match first_collision(items, placed, Cells::of(&items[ix]), ix) {
                    Some(other) => items[ix].row = items[other].row_end(),
                    None => break,
                }
            }
        }
        GridAxis::Horizontal => loop {
            while items[ix].col > 0 {
                let mut probe = Cells::of(&items[ix]);
                probe.col -= 1;
                if first_collision(items, placed, probe, ix).is_some() {
                    break;
                }
                items[ix].col -= 1;
            }
            // Past the trailing edge, wrap to the next row.
            if items[ix].col_end() > columns {
                items[ix].col = 0;
                items[ix].row += 1;
                continue;
            }
            match first_collision(items, placed, Cells::of(&items[ix]), ix) {
                Some(other) => {
                    items[ix].col = items[other].col_end();
                    if items[ix].col_end() > columns {
                        items[ix].col = 0;
                        items[ix].row += 1;
                    }
                }
                None => break,
            }
        },
    }
}

/// Moves the item `id` to `(x, y)`, pushing what it lands on out of the
/// way, then settles. `None` when the rules refuse the move.
///
/// The move starts from `items` as they were when the gesture began, so
/// items the pointer merely passed over go back to where they were.
pub(crate) fn move_item(
    items: &[GridArea],
    id: &str,
    x: usize,
    y: usize,
    rules: LayoutRules,
) -> Option<Vec<GridArea>> {
    let ix = items.iter().position(|item| item.id == id)?;
    if items[ix].locked {
        return None;
    }
    let mut next = items.to_vec();
    let x = x.min(rules.columns.saturating_sub(next[ix].col_span));
    if rules.prevent_collision {
        let mut probe = Cells::of(&next[ix]);
        probe.col = x;
        probe.row = y;
        if any_collision(&next, probe, ix) {
            return None;
        }
    }
    Push::new(rules, next.len()).move_element(&mut next, ix, Some(x), Some(y), true);
    settle(&mut next, rules, Some(ix));
    Some(next)
}

/// Resizes the item `id` to `w` by `h` cells within its limits, pushing
/// what it grows over, then settles. `None` when the rules refuse it.
pub(crate) fn resize_item(
    items: &[GridArea],
    id: &str,
    w: usize,
    h: usize,
    rules: LayoutRules,
) -> Option<Vec<GridArea>> {
    let ix = items.iter().position(|item| item.id == id)?;
    if items[ix].locked {
        return None;
    }
    let mut next = items.to_vec();
    let (w, h) = next[ix].clamp_size(w, h, rules.columns);
    // A locked neighbour is a wall: rather than refuse the gesture, try
    // keeping the other dimension where it started.
    let start = Cells::of(&next[ix]);
    let fits = |w: usize, h: usize, next: &[GridArea]| {
        let probe = Cells {
            col_span: w,
            row_span: h,
            ..start
        };
        !next
            .iter()
            .enumerate()
            .any(|(other, item)| other != ix && item.locked && probe.overlaps(&Cells::of(item)))
    };
    let (w, h) = [(w, h), (w, start.row_span), (start.col_span, h)]
        .into_iter()
        .find(|&(w, h)| fits(w, h, &next))?;
    next[ix].col_span = w;
    next[ix].row_span = h;
    if rules.prevent_collision && any_collision(&next, Cells::of(&next[ix]), ix) {
        return None;
    }
    let mut push = Push::new(rules, next.len());
    push.moved[ix] = true;
    for other in collisions(&next, sorted_indices(&next, rules.compaction), ix) {
        let below = next[ix].row_end();
        push.move_element(&mut next, other, None, Some(below), false);
    }
    settle(&mut next, rules, Some(ix));
    Some(next)
}

/// The cascade of a move: an item that lands on others pushes them, and
/// they push what they land on in turn.
struct Push {
    rules: LayoutRules,
    moved: Vec<bool>,
}

impl Push {
    fn new(rules: LayoutRules, len: usize) -> Self {
        Self {
            rules,
            moved: vec![false; len],
        }
    }

    fn move_element(
        &mut self,
        items: &mut [GridArea],
        ix: usize,
        x: Option<usize>,
        y: Option<usize>,
        user_action: bool,
    ) {
        if items[ix].locked {
            return;
        }
        let (old_x, old_y) = (items[ix].col, items[ix].row);
        let x = x.unwrap_or(old_x);
        let y = y.unwrap_or(old_y);
        if (x, y) == (old_x, old_y) {
            return;
        }
        items[ix].col = x;
        items[ix].row = y;
        self.moved[ix] = true;
        // Moving toward the compaction direction, resolve the nearest
        // collisions last so they win the space the item left.
        let mut order = sorted_indices(items, self.rules.compaction);
        let moving_back = match self.rules.compaction {
            Some(GridAxis::Horizontal) => old_x >= x,
            _ => old_y >= y,
        };
        if moving_back {
            order.reverse();
        }
        for other in collisions(items, order, ix) {
            if self.moved[other] {
                continue;
            }
            if items[other].locked {
                self.away(items, other, ix, user_action);
            } else {
                self.away(items, ix, other, user_action);
            }
        }
    }

    /// Moves `mover` clear of `obstacle`.
    fn away(&mut self, items: &mut [GridArea], obstacle: usize, mover: usize, user_action: bool) {
        let horizontal = self.rules.compaction == Some(GridAxis::Horizontal);
        if user_action {
            // A dragged item that lands on another first tries to trade
            // places with it, when the near side of the obstacle is free.
            let (o, m) = (&items[obstacle], &items[mover]);
            let probe = Cells {
                col: if horizontal {
                    o.col.saturating_sub(m.col_span)
                } else {
                    m.col
                },
                row: if horizontal {
                    m.row
                } else {
                    o.row.saturating_sub(m.row_span)
                },
                col_span: m.col_span,
                row_span: m.row_span,
            };
            let blocker = (0..items.len()).find(|&other| {
                other != mover && other != obstacle && probe.overlaps(&Cells::of(&items[other]))
            });
            if blocker.is_none() && !probe.overlaps(&Cells::of(&items[obstacle])) {
                let (x, y) = if horizontal {
                    (Some(probe.col), None)
                } else {
                    (None, Some(probe.row))
                };
                return self.move_element(items, mover, x, y, false);
            }
        }
        let (x, y) = if horizontal {
            (Some(items[obstacle].col_end()), None)
        } else {
            (None, Some(items[obstacle].row_end()))
        };
        self.move_element(items, mover, x, y, false);
    }
}

/// Item indices in the order compaction visits them: row-major for
/// vertical layouts, column-major for horizontal ones.
pub(crate) fn sorted_indices(items: &[GridArea], compaction: Option<GridAxis>) -> Vec<usize> {
    let mut order = (0..items.len()).collect::<Vec<_>>();
    match compaction {
        Some(GridAxis::Horizontal) => order.sort_by_key(|&ix| (items[ix].col, items[ix].row)),
        _ => order.sort_by_key(|&ix| (items[ix].row, items[ix].col)),
    }
    order
}

fn first_collision(
    items: &[GridArea],
    among: &[usize],
    cells: Cells,
    skip: usize,
) -> Option<usize> {
    among
        .iter()
        .copied()
        .find(|&other| other != skip && cells.overlaps(&Cells::of(&items[other])))
}

fn any_collision(items: &[GridArea], cells: Cells, skip: usize) -> bool {
    items
        .iter()
        .enumerate()
        .any(|(other, item)| other != skip && cells.overlaps(&Cells::of(item)))
}

fn collisions(items: &[GridArea], order: Vec<usize>, ix: usize) -> Vec<usize> {
    let cells = Cells::of(&items[ix]);
    order
        .into_iter()
        .filter(|&other| other != ix && cells.overlaps(&Cells::of(&items[other])))
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn area(
        id: &str,
        col: usize,
        row: usize,
        col_span: usize,
        row_span: usize,
    ) -> GridArea {
        GridArea::new(id)
            .col(col)
            .row(row)
            .col_span(col_span)
            .row_span(row_span)
    }

    fn rules(compaction: Option<GridAxis>) -> LayoutRules {
        LayoutRules {
            columns: 12,
            compaction,
            prevent_collision: false,
        }
    }

    fn at<'a>(items: &'a [GridArea], id: &str) -> &'a GridArea {
        items.iter().find(|item| item.id == id).unwrap()
    }

    fn pos(items: &[GridArea], id: &str) -> (usize, usize) {
        let item = at(items, id);
        (item.col, item.row)
    }

    pub(crate) fn assert_no_overlaps(items: &[GridArea]) {
        for (a, first) in items.iter().enumerate() {
            for second in &items[a + 1..] {
                assert!(
                    !Cells::of(first).overlaps(&Cells::of(second)),
                    "{} overlaps {}",
                    first.id,
                    second.id
                );
            }
        }
    }

    #[test]
    fn vertical_compaction_floats_items_up() {
        let mut items = vec![
            area("a", 0, 3, 4, 2),
            area("b", 0, 9, 4, 2),
            area("c", 4, 7, 4, 1),
        ];
        compact(&mut items, rules(Some(GridAxis::Vertical)));
        assert_eq!(pos(&items, "a"), (0, 0));
        assert_eq!(pos(&items, "b"), (0, 2));
        assert_eq!(pos(&items, "c"), (4, 0));
    }

    #[test]
    fn horizontal_compaction_flows_items_into_rows() {
        let mut items = vec![
            area("a", 0, 0, 5, 1),
            area("b", 0, 0, 5, 1),
            area("c", 0, 0, 5, 1),
        ];
        normalize(&mut items, rules(Some(GridAxis::Horizontal)));
        assert_eq!(pos(&items, "a"), (0, 0));
        assert_eq!(pos(&items, "b"), (5, 0));
        assert_eq!(pos(&items, "c"), (0, 1));
    }

    #[test]
    fn compaction_flows_around_locked_items() {
        let mut items = vec![
            area("wall", 0, 0, 12, 1).locked(true),
            area("a", 0, 0, 4, 2),
        ];
        normalize(&mut items, rules(Some(GridAxis::Vertical)));
        assert_eq!(pos(&items, "wall"), (0, 0));
        assert_eq!(pos(&items, "a"), (0, 1));
    }

    #[test]
    fn normalize_fits_items_to_the_columns_and_removes_overlaps() {
        let mut items = vec![
            area("wide", 4, 0, 20, 1),
            area("a", 0, 0, 2, 1),
            area("b", 0, 0, 2, 1),
        ];
        normalize(&mut items, rules(None));
        assert_eq!(at(&items, "wide").col_span, 12);
        assert_eq!(at(&items, "wide").col, 0);
        assert_no_overlaps(&items);
    }

    #[test]
    fn reflowing_stacks_a_copy_in_reading_order() {
        let areas = vec![
            area("b", 6, 0, 6, 2),
            area("a", 0, 0, 6, 3).min_span(4, 1),
            area("c", 0, 3, 12, 1).locked(true),
        ];
        let stacked = reflowed(&areas, 1, 12, Some(GridAxis::Vertical));
        assert_eq!(pos(&stacked, "a"), (0, 0));
        assert_eq!(pos(&stacked, "b"), (0, 3));
        assert_eq!(pos(&stacked, "c"), (0, 5));
        assert!(stacked.iter().all(|area| area.col_span == 1));
        assert_eq!(at(&areas, "a").col_span, 6);
    }

    #[test]
    fn flowing_tiles_reflow_into_fewer_columns_in_reading_order() {
        let tiles: Vec<GridArea> = (0..4)
            .map(|n| area(&format!("{n}"), (n % 3) * 4, n / 3, 4, 1))
            .collect();
        let two = reflowed(&tiles, 2, 12, Some(GridAxis::Horizontal));
        assert_eq!(pos(&two, "0"), (0, 0));
        assert_eq!(pos(&two, "1"), (1, 0));
        assert_eq!(pos(&two, "2"), (0, 1));
        assert_eq!(pos(&two, "3"), (1, 1));
        let six = reflowed(&tiles, 6, 12, Some(GridAxis::Vertical));
        assert_eq!(at(&six, "1").col_span, 2);
        assert_eq!(pos(&six, "1"), (2, 0));
    }

    #[test]
    fn moving_onto_an_item_pushes_it_down() {
        let items = vec![area("a", 0, 0, 4, 2), area("b", 4, 0, 4, 2)];
        let next = move_item(&items, "a", 4, 1, rules(None)).unwrap();
        assert_eq!(pos(&next, "a"), (4, 1));
        assert_eq!(pos(&next, "b"), (4, 3));
        assert_no_overlaps(&next);
    }

    #[test]
    fn moving_up_onto_an_item_swaps_places() {
        let items = vec![area("a", 0, 0, 4, 2), area("b", 0, 2, 4, 2)];
        let next = move_item(&items, "b", 0, 0, rules(Some(GridAxis::Vertical))).unwrap();
        assert_eq!(pos(&next, "b"), (0, 0));
        assert_eq!(pos(&next, "a"), (0, 2));
    }

    #[test]
    fn moves_and_resizes_never_leave_overlaps() {
        let mut items = (0..7)
            .map(|n| area(&format!("item-{n}"), (n % 3) * 4, (n / 3) * 2, 4, 2 + n % 2))
            .collect::<Vec<_>>();
        items.push(area("wall", 5, 5, 2, 1).locked(true));
        for compaction in [None, Some(GridAxis::Vertical), Some(GridAxis::Horizontal)] {
            let rules = rules(compaction);
            let mut start = items.clone();
            normalize(&mut start, rules);
            assert_no_overlaps(&start);
            for n in 0..7 {
                let id = format!("item-{n}");
                for (x, y) in (0..12).flat_map(|x| (0..9).map(move |y| (x, y))) {
                    let next = move_item(&start, &id, x, y, rules).unwrap();
                    assert_no_overlaps(&next);
                    assert_eq!(pos(&next, "wall"), pos(&start, "wall"));
                    if let Some(next) = resize_item(&start, &id, x + 1, y + 1, rules) {
                        assert_no_overlaps(&next);
                    }
                }
            }
        }
    }

    #[test]
    fn a_move_is_clamped_to_the_columns() {
        let items = vec![area("a", 0, 0, 4, 2)];
        let next = move_item(&items, "a", 11, 0, rules(None)).unwrap();
        assert_eq!(pos(&next, "a"), (8, 0));
    }

    #[test]
    fn locked_items_neither_move_nor_get_pushed() {
        let items = vec![area("wall", 4, 0, 4, 2).locked(true), area("a", 0, 0, 4, 2)];
        assert!(move_item(&items, "wall", 0, 4, rules(None)).is_none());
        let next = move_item(&items, "a", 4, 0, rules(Some(GridAxis::Vertical))).unwrap();
        assert_eq!(pos(&next, "wall"), (4, 0));
        assert_no_overlaps(&next);
    }

    #[test]
    fn prevent_collision_refuses_overlapping_moves() {
        let items = vec![area("a", 0, 0, 4, 2), area("b", 4, 0, 4, 2)];
        let rules = LayoutRules {
            prevent_collision: true,
            ..rules(None)
        };
        assert!(move_item(&items, "a", 2, 0, rules).is_none());
        assert_eq!(
            pos(&move_item(&items, "a", 0, 3, rules).unwrap(), "a"),
            (0, 3)
        );
    }

    #[test]
    fn resize_respects_limits_and_pushes_neighbours() {
        let items = vec![
            area("a", 0, 0, 4, 2).min_span(2, 2).max_span(8, 4),
            area("b", 4, 0, 4, 2),
        ];
        let next = resize_item(&items, "a", 20, 1, rules(Some(GridAxis::Vertical))).unwrap();
        assert_eq!((at(&next, "a").col_span, at(&next, "a").row_span), (8, 2));
        assert_eq!(pos(&next, "b"), (4, 2));
        assert_no_overlaps(&next);
    }

    #[test]
    fn resize_stops_at_locked_items() {
        let items = vec![area("a", 0, 0, 4, 2), area("wall", 4, 0, 4, 2).locked(true)];
        let next = resize_item(&items, "a", 6, 3, rules(None)).unwrap();
        assert_eq!((at(&next, "a").col_span, at(&next, "a").row_span), (4, 3));
        assert_no_overlaps(&next);
    }
}
