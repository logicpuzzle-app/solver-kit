use super::*;
use crate::techniques::trial::{gate_probe as probe, Budget};
// Use a cut of an already connected group of rooms as an exhaustive
// disjunction. Every solution uses at least one exit, possibly several.
// No other exit is assumed closed just because one has been selected.
pub(super) fn explore(
    g: &Geometry<'_>,
    map: &Map,
    cells: &[u8],
    budget: &mut Budget,
    depth: usize,
    focus: &mut BTreeSet<usize>,
    excluded: &mut [bool],
) -> Option<Vec<u8>> {
    if depth == 0 || !budget.charge((cells.len() + map.routes.len()) as u64) {
        return Some(cells.to_vec());
    }
    let mut joined = Components::new(map.count);
    let mut possible = Components::new(map.count);
    let mut live = vec![];
    for (index, route) in map.routes.iter().enumerate() {
        if !compatible(cells, &route.marks) {
            continue;
        }
        if excluded[index] {
            if route.marks.iter().all(|&(i, c)| cells[i] == c) {
                return None;
            }
            continue;
        }
        let [a, b] = route.rooms;
        possible.join(a, b);
        if route.marks.iter().all(|&(i, c)| cells[i] == c) {
            joined.join(a, b);
        } else {
            live.push((index, route));
        }
    }
    let root = possible.root(map.terminals[0]);
    if map.terminals.iter().any(|&i| possible.root(i) != root) {
        return None;
    }
    let mut cuts = BTreeMap::new();
    for &i in &map.terminals {
        cuts.entry(joined.root(i)).or_insert_with(Vec::new);
    }
    if cuts.len() == 1 {
        return Some(cells.to_vec());
    }
    for (idx, r) in live {
        let [a, b] = r.rooms.map(|i| joined.root(i));
        if a != b {
            for j in [a, b] {
                if let Some(v) = cuts.get_mut(&j) {
                    v.push(idx);
                }
            }
        }
    }
    let exits = cuts.into_values().min_by_key(Vec::len).unwrap();
    let mut common: Option<Vec<u8>> = None;
    // Partition by the first satisfied route. Other exits still may
    // be used. A route excluded here does not imply any individual black.
    let mut disabled = excluded.to_vec();
    for index in exits {
        let r = &map.routes[index];
        if budget.used == budget.limit {
            return Some(cells.to_vec());
        }
        focus.extend(r.ends.iter().copied());
        let seeds: Vec<_> = r
            .marks
            .iter()
            .copied()
            .filter(|m| cells[m.0] == OPEN)
            .collect();
        let Some(next) = probe(g, cells, &seeds, budget) else {
            continue;
        };
        let outcome = explore(g, map, &next, budget, depth - 1, focus, &mut disabled);
        disabled[index] = true;
        let Some(result) = outcome else {
            continue;
        };
        if let Some(kept) = &mut common {
            for (a, b) in kept.iter_mut().zip(result) {
                if *a != b {
                    *a = OPEN;
                }
            }
            if kept == cells {
                break;
            }
        } else {
            common = Some(result);
        }
    }
    common
}
