//! Relax each block to a one-to-one allocation of its white cells to its
//! gray cells. Every pair of cells in the same block can be matched to
//! each other in some such allocation.
use super::*;

pub(super) fn augment(
    a: usize,
    edges: &[Vec<usize>],
    matched: &mut [Option<usize>],
    seen: &mut [bool],
    budget: &mut Budget,
) -> Option<bool> {
    for &c in &edges[a] {
        if !budget.spend(1) {
            return None;
        }
        if seen[c] {
            continue;
        }
        seen[c] = true;
        if matched[c].is_none() || augment(matched[c].unwrap(), edges, matched, seen, budget)? {
            matched[c] = Some(a);
            return Some(true);
        }
    }
    Some(false)
}

pub(in crate::solver) fn find(
    b: &Board<'_>,
    budget: &mut Budget,
    cache: &shape_list::Cache,
) -> Result<Option<Deduction>, Conflict> {
    with_partial(b, budget, cache, false)
}

pub(super) fn with_partial(
    b: &Board<'_>,
    budget: &mut Budget,
    cache: &shape_list::Cache,
    partial: bool,
) -> Result<Option<Deduction>, Conflict> {
    let p = b.p;
    let (tile_ids, tiles) =
        p.groups(|a, c, e| p.gray()[a] == p.gray()[c] && b.walls[e] != Some(true));
    let mut contacts = vec![Vec::new(); tiles.len()];
    for (e, &(a, c)) in p.edges().iter().enumerate() {
        if p.gray()[a] != p.gray()[c] && b.walls[e] != Some(true) {
            contacts[tile_ids[a]].push(tile_ids[c]);
            contacts[tile_ids[c]].push(tile_ids[a]);
        }
    }
    for list in &mut contacts {
        list.sort_unstable();
        list.dedup();
    }
    let mut possible = vec![None; b.blocks.len()];
    let mut used_partial = false;
    for (k, slot) in possible.iter_mut().enumerate() {
        if let Some(list) = cache.get(b, k) {
            if list.is_empty() {
                return Err(Conflict::Shape);
            }
            if !budget.spend(list.iter().map(|c| c.cells.len()).sum()) {
                return Ok(None);
            }
            let mut cells = vec![false; p.len()];
            for candidate in list {
                for &i in &candidate.cells {
                    cells[i] = true;
                }
            }
            *slot = Some(cells);
        } else if partial {
            *slot = cache.envelope(b, k);
            used_partial |= slot.is_some();
        }
    }
    if partial && !used_partial {
        return Ok(None);
    }
    let mut edges = vec![Vec::new(); p.len()];
    let mut white = Vec::new();
    let mut gray = 0;
    for a in 0..p.len() {
        if p.gray()[a] {
            gray += 1;
            continue;
        }
        white.push(a);
        for &t in &contacts[tile_ids[a]] {
            for &c in &tiles[t] {
                if !budget.spend(1) {
                    return Ok(None);
                }
                if b.compatible(b.ids[a], c)
                    && possible[b.ids[a]].as_ref().is_none_or(|v| v[c])
                    && possible[b.ids[c]].as_ref().is_none_or(|v| v[a])
                {
                    edges[a].push(c);
                }
            }
        }
    }
    if white.len() != gray {
        return Err(Conflict::Size);
    }
    let mut matched = vec![None; p.len()];
    // Cells with few partners are easiest to allocate first.
    white.sort_by_key(|&a| (edges[a].len(), a));
    for &a in &white {
        match augment(a, &edges, &mut matched, &mut vec![false; p.len()], budget) {
            None => return Ok(None),
            Some(false) => return Err(Conflict::Size),
            Some(true) => {}
        }
    }
    // An unmatched pair can occur in a complete allocation precisely when
    // it lies on an alternating cycle through the current matched pairs.
    let mut reverse = vec![Vec::new(); p.len()];
    for &a in &white {
        for &c in &edges[a] {
            reverse[matched[c].unwrap()].push(a);
        }
    }
    for a in white {
        if !p.adjacent[a]
            .iter()
            .any(|&(c, e)| p.gray()[c] && b.walls[e].is_none())
        {
            continue;
        }
        let mut seen = vec![false; p.len()];
        let mut q = vec![a];
        seen[a] = true;
        let mut head = 0;
        while head < q.len() {
            let i = q[head];
            head += 1;
            if !budget.spend(reverse[i].len()) {
                return Ok(None);
            }
            for &j in &reverse[i] {
                if !seen[j] {
                    seen[j] = true;
                    q.push(j);
                }
            }
        }
        let supported: Vec<_> = edges[a]
            .iter()
            .copied()
            .filter(|&c| seen[matched[c].unwrap()])
            .collect();
        let mut marks = Vec::new();
        for &(c, e) in &p.adjacent[a] {
            if !p.gray()[c] || b.walls[e].is_some() {
                continue;
            }
            if !supported.contains(&c) {
                marks.push((e, true));
            } else if supported.len() == 1 {
                marks.push((e, false));
            }
        }
        if !marks.is_empty() {
            q.extend(supported);
            let mut d = Deduction::new(
                if used_partial {
                    "shape_allocation"
                } else {
                    "partner_matching"
                },
                marks,
                q,
            );
            d.partial = used_partial;
            return Ok(Some(d));
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn allocation_excludes_a_competing_partner() {
    let p = super::fixtures::puzzle(4, 1, &[false, true, false, true], &[]);
    let b = Board::new(&p, &[None; 3]).unwrap();
    let d = find(
        &b,
        &mut super::fixtures::budget(),
        &shape_list::Cache::new(&p),
    )
    .unwrap()
    .unwrap();
    assert_eq!(d.marks, vec![(0, false)]);
}
