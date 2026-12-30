//! Assign each necessarily distinct numbered half its required number of
//! same-color cells. A complete allocation is necessary for a solution.
use super::*;

struct Half {
    block: usize,
    root: usize,
    number: usize,
    reachable: Vec<usize>,
    fixed: Vec<usize>,
}

fn reachable(b: &Board<'_>, k: usize, root: usize, n: usize) -> Vec<usize> {
    let mut distance = vec![usize::MAX; b.p.len()];
    distance[root] = 0;
    let mut q = vec![root];
    let mut head = 0;
    while head < q.len() {
        let i = q[head];
        head += 1;
        if distance[i] + 1 >= n {
            continue;
        }
        for &(j, e) in &b.p.adjacent[i] {
            if distance[j] == usize::MAX
                && b.p.gray()[j] == b.p.gray()[root]
                && b.walls[e] != Some(true)
                && b.compatible(k, j)
            {
                distance[j] = distance[i] + 1;
                q.push(j);
            }
        }
    }
    q.sort_unstable();
    q
}

pub(in crate::solver) fn find(
    b: &Board<'_>,
    budget: &mut Budget,
) -> Result<Option<Deduction>, Conflict> {
    let (_, tiles) =
        b.p.groups(|a, c, e| b.p.gray()[a] == b.p.gray()[c] && b.walls[e] != Some(true));
    for tile in tiles {
        if tile.len() < 3 {
            continue;
        }
        let mut halves = Vec::new();
        let mut seen = vec![false; b.blocks.len()];
        for &root in &tile {
            let k = b.ids[root];
            let Some(n) = b.numbers[k] else {
                continue;
            };
            if seen[k] {
                continue;
            }
            seen[k] = true;
            if !budget.spend(tile.len()) {
                return Ok(None);
            }
            let reachable = reachable(b, k, root, n);
            let fixed = b.fixed_color(k, b.p.gray()[root]);
            if reachable.len() < n || fixed.iter().any(|i| reachable.binary_search(i).is_err()) {
                return Err(Conflict::Number);
            }
            halves.push(Half {
                block: k,
                root,
                number: n,
                reachable,
                fixed,
            });
        }
        halves.sort_by_key(|h| (h.reachable.len(), h.root));
        let mut separate: Vec<Half> = Vec::new();
        for half in halves {
            if separate.iter().all(|h| {
                h.number != half.number
                    || h.reachable.binary_search(&half.root).is_err()
                    || half.reachable.binary_search(&h.root).is_err()
                    || b.separated[h.block].binary_search(&half.block).is_ok()
            }) {
                separate.push(half);
            }
        }
        let required: usize = separate.iter().map(|h| h.number).sum();
        if required > tile.len() {
            return Err(Conflict::Size);
        }
        if separate.len() < 2 || required * 2 < tile.len() {
            continue;
        }
        let slack = separate.len();
        let mut edges = Vec::new();
        let mut owners = Vec::new();
        for (i, h) in separate.iter().enumerate() {
            for &cell in &h.fixed {
                edges.push(vec![cell]);
                owners.push(i);
            }
            for _ in h.fixed.len()..h.number {
                edges.push(h.reachable.clone());
                owners.push(i);
            }
        }
        for _ in required..tile.len() {
            edges.push(tile.clone());
            owners.push(slack);
        }
        let mut matched = vec![None; b.p.len()];
        let mut order: Vec<_> = (0..edges.len()).collect();
        order.sort_by_key(|&i| (edges[i].len(), i));
        for i in order {
            match partner_matching::augment(
                i,
                &edges,
                &mut matched,
                &mut vec![false; b.p.len()],
                budget,
            ) {
                Some(true) => {}
                Some(false) => return Err(Conflict::Size),
                None => return Ok(None),
            }
        }
        let Some(components) = allocation_components(&edges, &matched, budget) else {
            return Ok(None);
        };
        let mut supports = vec![Vec::new(); b.p.len()];
        for (i, list) in edges.iter().enumerate() {
            for &j in list {
                if components[i] == components[matched[j].unwrap()] {
                    supports[j].push(owners[i]);
                }
            }
        }
        for &i in &tile {
            supports[i].sort_unstable();
            supports[i].dedup();
        }
        for &i in &tile {
            if supports[i].len() != 1 || supports[i][0] == slack {
                continue;
            }
            let owner = supports[i][0];
            let marks: Vec<_> = b.p.adjacent[i]
                .iter()
                .filter_map(|&(j, e)| {
                    if b.walls[e].is_some() || b.p.gray()[j] != b.p.gray()[i] {
                        return None;
                    }
                    if !supports[j].contains(&owner) {
                        Some((e, true))
                    } else if supports[j].len() == 1 {
                        Some((e, false))
                    } else {
                        None
                    }
                })
                .collect();
            if !marks.is_empty() {
                return Ok(Some(Deduction::new("clue_packing", marks, tile)));
            }
        }
    }
    Ok(None)
}

// Strongly connected components of the directed alternating graph. All
// allowed edges inside a component participate in some perfect allocation.
pub(super) fn allocation_components(
    edges: &[Vec<usize>],
    matched: &[Option<usize>],
    budget: &mut Budget,
) -> Option<Vec<usize>> {
    let mut graph = vec![Vec::new(); edges.len()];
    let mut reverse = vec![Vec::new(); edges.len()];
    for (i, list) in edges.iter().enumerate() {
        for &j in list {
            let other = matched[j].unwrap();
            graph[i].push(other);
            reverse[other].push(i);
        }
        if !budget.spend(list.len()) {
            return None;
        }
    }
    fn finish(i: usize, graph: &[Vec<usize>], seen: &mut [bool], order: &mut Vec<usize>) {
        if seen[i] {
            return;
        }
        seen[i] = true;
        for &j in &graph[i] {
            finish(j, graph, seen, order);
        }
        order.push(i);
    }
    let mut order = Vec::new();
    let mut seen = vec![false; edges.len()];
    for i in 0..edges.len() {
        finish(i, &graph, &mut seen, &mut order);
    }
    let mut ids = vec![usize::MAX; edges.len()];
    for i in order.into_iter().rev() {
        if ids[i] != usize::MAX {
            continue;
        }
        ids[i] = i;
        let mut q = vec![i];
        let mut head = 0;
        while head < q.len() {
            let a = q[head];
            head += 1;
            for &j in &reverse[a] {
                if ids[j] == usize::MAX {
                    ids[j] = i;
                    q.push(j);
                }
            }
        }
    }
    Some(ids)
}

#[cfg(test)]
#[test]
fn required_sizes_fill_a_color() {
    let p = super::fixtures::puzzle(
        5,
        2,
        &[
            false, false, false, false, false, true, true, true, true, true,
        ],
        &[(0, 2), (4, 3)],
    );
    let b = Board::new(&p, &[None; 13]).unwrap();
    let d = find(&b, &mut super::fixtures::budget()).unwrap().unwrap();
    assert!(d.marks.contains(&(0, false)));
}
