//! What rows sort on, and an order kept steady while the data refreshes.

use std::collections::HashMap;
use std::hash::Hash;

use super::ColumnSort;

/// What a cell sorts on, kept apart from what it shows, as TonePush's
/// tables do: a name sorts without case, a duration by its seconds rather
/// than its text, and a blank cell after every other in either direction.
#[derive(Clone, Debug, PartialEq)]
pub enum SortKey {
    /// Text, compared without case.
    Text(String),
    /// A number.
    Number(f64),
    /// Nothing: sorts last.
    Missing,
}

impl SortKey {
    /// Text compared without case.
    pub fn text(text: impl AsRef<str>) -> Self {
        Self::Text(text.as_ref().to_lowercase())
    }

    /// A number.
    #[must_use]
    pub fn number(value: f64) -> Self {
        if value.is_nan() {
            Self::Missing
        } else {
            Self::Number(value)
        }
    }

    fn rank(&self) -> u8 {
        match self {
            Self::Number(_) => 0,
            Self::Text(_) => 1,
            Self::Missing => 2,
        }
    }

    fn compare(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
            (Self::Number(a), Self::Number(b)) => a.total_cmp(b),
            _ => self.rank().cmp(&other.rank()),
        }
    }
}

/// Puts `rows` (indices of your rows) in the order `sort` asks for, by
/// each row's [`SortKey`], computing each key once. The sort is stable,
/// so rows with equal keys keep their order, and missing values stay last
/// both ways. [`ColumnSort::None`] leaves the order alone.
pub fn sort_rows(rows: &mut [usize], sort: ColumnSort, key: impl Fn(usize) -> SortKey) {
    if sort == ColumnSort::None {
        return;
    }
    let mut keyed: Vec<(SortKey, usize)> = rows.iter().map(|&row| (key(row), row)).collect();
    keyed.sort_by(|(a, _), (b, _)| {
        let missing = (a == &SortKey::Missing).cmp(&(b == &SortKey::Missing));
        if missing != std::cmp::Ordering::Equal {
            return missing;
        }
        let order = a.compare(b);
        if sort == ColumnSort::Descending {
            order.reverse()
        } else {
            order
        }
    });
    for (slot, (_, row)) in rows.iter_mut().zip(keyed) {
        *slot = row;
    }
}

/// The order rows are shown in, kept steady while the data under it
/// refreshes, as Solco's library keeps it: rows already shown stay where
/// they are, new ones join after the row they follow in the fresh order,
/// and rows that left are dropped. When the kept order differs from the
/// fresh one, the order is stale: offer **Sort again**
/// ([`Table::stale_sort`](super::Table::stale_sort)).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StableOrder<K> {
    ids: Vec<K>,
    stale: bool,
}

impl<K: Clone + Eq + Hash> StableOrder<K> {
    /// The order just sorted: shown as is.
    #[must_use]
    pub fn sorted(ids: Vec<K>) -> Self {
        Self { ids, stale: false }
    }

    /// Takes a fresh sorted order, keeping the rows already shown where
    /// they are.
    pub fn refresh(&mut self, fresh: &[K]) {
        self.ids = merge_into_shown(&self.ids, fresh);
        self.stale = self.ids.as_slice() != fresh;
    }

    /// The ids in the order shown.
    #[must_use]
    pub fn ids(&self) -> &[K] {
        &self.ids
    }

    /// How many rows there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Whether there are no rows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Whether the order shown is no longer the sorted one.
    #[must_use]
    pub fn is_stale(&self) -> bool {
        self.stale
    }
}

/// Solco's merge: the shown order, less the ids that left, with each new
/// id after the last kept id before it in the fresh order. Repeated ids
/// are matched one for one.
fn merge_into_shown<K: Clone + Eq + Hash>(shown: &[K], fresh: &[K]) -> Vec<K> {
    let mut available: HashMap<&K, usize> = HashMap::new();
    for id in fresh {
        *available.entry(id).or_default() += 1;
    }
    let mut kept_count: HashMap<&K, usize> = HashMap::new();
    let mut kept: Vec<&K> = Vec::with_capacity(fresh.len());
    for id in shown {
        if let Some(left) = available.get_mut(id)
            && *left > 0
        {
            *left -= 1;
            *kept_count.entry(id).or_default() += 1;
            kept.push(id);
        }
    }
    let mut kept_index: HashMap<(&K, usize), usize> = HashMap::new();
    let mut occurrence: HashMap<&K, usize> = HashMap::new();
    for (index, id) in kept.iter().enumerate() {
        let nth = occurrence.entry(*id).or_default();
        kept_index.insert((*id, *nth), index);
        *nth += 1;
    }
    let mut leading = Vec::new();
    let mut after: HashMap<usize, Vec<&K>> = HashMap::new();
    let mut anchor = None;
    let mut seen: HashMap<&K, usize> = HashMap::new();
    for id in fresh {
        let nth = seen.entry(id).or_default();
        let current = *nth;
        *nth += 1;
        if current < kept_count.get(id).copied().unwrap_or(0) {
            anchor = kept_index.get(&(id, current)).copied();
            continue;
        }
        match anchor {
            Some(index) => after.entry(index).or_default().push(id),
            None => leading.push(id),
        }
    }
    let mut merged: Vec<K> = Vec::with_capacity(fresh.len());
    merged.extend(leading.into_iter().cloned());
    for (index, id) in kept.into_iter().enumerate() {
        merged.push(id.clone());
        if let Some(new) = after.remove(&index) {
            merged.extend(new.into_iter().cloned());
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_keys_keep_blanks_last_both_ways() {
        let values = [Some(3.0), None, Some(1.0), Some(2.0)];
        let key = |row: usize| values[row].map_or(SortKey::Missing, SortKey::number);
        let mut rows = vec![0, 1, 2, 3];
        sort_rows(&mut rows, ColumnSort::Ascending, key);
        assert_eq!(rows, vec![2, 3, 0, 1]);
        sort_rows(&mut rows, ColumnSort::Descending, key);
        assert_eq!(rows, vec![0, 3, 2, 1]);
        let names = ["beta", "Alpha", "alpha"];
        let mut rows = vec![0, 1, 2];
        sort_rows(&mut rows, ColumnSort::Ascending, |row| {
            SortKey::text(names[row])
        });
        // Without case, and stable: Alpha stays before alpha.
        assert_eq!(rows, vec![1, 2, 0]);
    }

    #[test]
    fn a_refresh_keeps_the_rows_shown_in_place() {
        let mut order = StableOrder::sorted(vec!["a", "b", "c", "d"]);
        // c rose to the top and e arrived after it; b left.
        order.refresh(&["c", "e", "a", "d"]);
        assert_eq!(order.ids(), &["a", "c", "e", "d"]);
        assert!(order.is_stale());
        order = StableOrder::sorted(vec!["x"]);
        order.refresh(&["n", "x"]);
        assert_eq!(order.ids(), &["n", "x"]);
        assert!(!order.is_stale());
    }
}
