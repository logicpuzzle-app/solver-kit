//! Allocate required white and gray cells to distinct numbered blocks.
//! A partial geometric envelope is sufficient to restrict the matching.
use super::*;

fn distinct(b: &Board<'_>, a: usize, c: usize) -> bool {
    if b.numbers[a] != b.numbers[c] || b.separated[a].binary_search(&c).is_ok() {
        return true;
    }
    let n = b.numbers[a].unwrap();
    if (0..2).any(|color| b.counts[a][color] + b.counts[c][color] > n) {
        return true;
    }
    b.blocks[a].iter().any(|&i| {
        b.blocks[c].iter().any(|&j| {
            let distance =
                (i % b.p.w()).abs_diff(j % b.p.w()) + (i / b.p.w()).abs_diff(j / b.p.w());
            distance
                >= if b.p.gray()[i] == b.p.gray()[j] {
                    n
                } else {
                    2 * n
                }
        })
    })
}

struct Half {
    block: usize,
    size: usize,
    possible: Vec<bool>,
    required: Vec<bool>,
}

pub(super) fn find(
    b: &Board<'_>,
    cache: &mut shape_list::Cache,
    budget: &mut Budget,
) -> Result<Option<Deduction>, Conflict> {
    if b.p.len() > 225 {
        return Ok(None);
    }
    let (_, regions) = b.p.groups(|_, _, e| b.walls[e] != Some(true));
    for cells in regions {
        let mut targets: Vec<_> = cells
            .iter()
            .map(|&i| b.ids[i])
            .filter(|&k| b.numbers[k].is_some())
            .collect();
        targets.sort_unstable();
        targets.dedup();
        targets.sort_by_key(|&k| (std::cmp::Reverse(b.numbers[k]), k));
        let mut owners = Vec::new();
        for k in targets {
            if owners.iter().all(|&other| distinct(b, k, other)) {
                owners.push(k);
            }
        }
        let reserved: usize = owners.iter().map(|&k| b.numbers[k].unwrap()).sum();
        if reserved > cells.len() / 2 {
            return Err(Conflict::Size);
        }
        if owners.len() < 2 || reserved * 4 < cells.len() || reserved > 112 {
            continue;
        }
        let mut halves = Vec::new();
        for k in owners {
            let size = b.numbers[k].unwrap();
            let (possible, required) = if let Some(list) = cache.get(b, k) {
                if list.is_empty() {
                    return Err(Conflict::Shape);
                }
                if !budget.spend(list.iter().map(|c| c.cells.len()).sum()) {
                    return Ok(None);
                }
                let mut possible = vec![false; b.p.len()];
                let mut required = vec![false; b.p.len()];
                for candidate in &list {
                    for &i in &candidate.cells {
                        possible[i] = true;
                    }
                }
                for &i in &list[0].cells {
                    required[i] = list.iter().all(|c| c.cells.binary_search(&i).is_ok());
                }
                (possible, required)
            } else {
                let mut best = None;
                for color in [false, true] {
                    let fixed = b.fixed_color(k, color);
                    if fixed.is_empty() {
                        continue;
                    }
                    let region = b.reach(k, color, &fixed[..1]);
                    if best
                        .as_ref()
                        .is_none_or(|(previous, _): &(Vec<usize>, Vec<usize>)| {
                            region.len() < previous.len()
                        })
                    {
                        best = Some((region, fixed));
                    }
                }
                let (region, fixed) = best.unwrap();
                let mut local = Budget {
                    work: 0,
                    limit: budget.limit.saturating_sub(budget.work).min(30_000),
                };
                let result = shape_partial::envelope(b, k, &region, &fixed, size, &mut local);
                budget.work += local.work;
                cache.note_partial(local.exhausted() && matches!(result, Ok(None)));
                if let Some(result) = result? {
                    result
                } else {
                    // A cancelled envelope supplies no exclusions.
                    let mut possible = vec![false; b.p.len()];
                    let mut required = vec![false; b.p.len()];
                    for &i in &cells {
                        possible[i] = b.compatible(k, i);
                    }
                    for &i in &b.blocks[k] {
                        required[i] = true;
                    }
                    (possible, required)
                }
            };
            halves.push(Half {
                block: k,
                size,
                possible,
                required,
            });
        }
        let mut supports = vec![Vec::new(); b.p.len()];
        let slack = halves.len();
        for color in [false, true] {
            let available: Vec<_> = cells
                .iter()
                .copied()
                .filter(|&i| b.p.gray()[i] == color)
                .collect();
            let mut edges = Vec::new();
            let mut owners = Vec::new();
            for (owner, half) in halves.iter().enumerate() {
                let required: Vec<_> = available
                    .iter()
                    .copied()
                    .filter(|&i| half.required[i])
                    .collect();
                let possible: Vec<_> = available
                    .iter()
                    .copied()
                    .filter(|&i| half.possible[i])
                    .collect();
                if required.len() > half.size || possible.len() < half.size {
                    return Err(Conflict::Size);
                }
                for &i in &required {
                    edges.push(vec![i]);
                    owners.push(owner);
                }
                for _ in required.len()..half.size {
                    edges.push(possible.clone());
                    owners.push(owner);
                }
            }
            for _ in reserved..available.len() {
                edges.push(available.clone());
                owners.push(slack);
            }
            if edges.len() != available.len() {
                return Err(Conflict::Size);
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
            let Some(components) = clue_packing::allocation_components(&edges, &matched, budget)
            else {
                return Ok(None);
            };
            for (i, list) in edges.iter().enumerate() {
                for &j in list {
                    if components[i] == components[matched[j].unwrap()] {
                        supports[j].push(owners[i]);
                    }
                }
            }
        }
        for &i in &cells {
            supports[i].sort_unstable();
            supports[i].dedup();
        }
        let mut marks = Vec::new();
        for &i in &cells {
            for &(j, e) in &b.p.adjacent[i] {
                if i >= j || b.walls[e].is_some() {
                    continue;
                }
                if supports[i].len() == 1 && supports[i] == supports[j] && supports[i][0] != slack {
                    marks.push((e, false));
                } else if supports[i].iter().all(|owner| !supports[j].contains(owner)) {
                    marks.push((e, true));
                }
            }
        }
        // Matching support can eliminate a whole placement even when
        // its newly excluded cells are not adjacent to required cells.
        for (owner, half) in halves.iter().enumerate() {
            let Some(mut choices) = cache.get(b, half.block) else {
                continue;
            };
            let before = choices.len();
            if !budget.spend(choices.iter().map(|c| c.cells.len() + cells.len()).sum()) {
                return Ok(None);
            }
            choices.retain(|candidate| {
                candidate
                    .cells
                    .iter()
                    .all(|&i| supports[i].contains(&owner))
                    && cells.iter().all(|&i| {
                        supports[i].as_slice() != [owner]
                            || candidate.cells.binary_search(&i).is_ok()
                    })
            });
            if choices.is_empty() {
                return Err(Conflict::Shape);
            }
            if choices.len() < before {
                marks.extend(shape_list::common(b, &choices));
                cache.store(b, half.block, choices);
            }
        }
        if !marks.is_empty() {
            let focus = halves
                .iter()
                .flat_map(|half| b.blocks[half.block].iter().copied())
                .collect();
            let mut d = Deduction::new("shape_allocation", marks, focus);
            d.partial = true;
            return Ok(Some(d));
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn allocations_across_both_colors() {
    let p = super::fixtures::puzzle(
        4,
        2,
        &[false, false, false, false, true, true, true, true],
        &[(0, 1), (3, 3)],
    );
    let walls = vec![None; p.edge_count()];
    let b = Board::new(&p, &walls).unwrap();
    let c = crate::count_solutions(&p, 2, 100_000);
    assert_eq!(c.solutions, 1);
    let answer = c.first.unwrap();
    let d = find(
        &b,
        &mut shape_list::Cache::new(&p),
        &mut super::fixtures::budget(),
    )
    .unwrap()
    .unwrap();
    assert!(d.partial);
    assert!(d.marks.iter().all(|&(e, v)| answer[e] == v));
}
