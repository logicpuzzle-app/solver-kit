//! Remove a placement of a small block if it leaves no geometric fit
//! for a nearby unfinished numbered block. Its neighbor need not have
//! a complete list of shapes.
use super::*;

pub(super) fn find(
    b: &Board<'_>,
    budget: &mut Budget,
    cache: &mut shape_list::Cache,
    lists: &[(usize, shape_list::List)],
) -> Result<Option<Deduction>, Conflict> {
    let incomplete: Vec<_> = (0..b.blocks.len())
        .filter(|&k| b.numbers[k].is_some() && cache.get(b, k).is_none())
        .filter(|&k| b.boundary(k).any(|(_, _, e)| b.walls[e].is_none()))
        .collect();
    if incomplete.is_empty() || b.p.len() > 225 {
        return Ok(None);
    }
    let mut targets: Vec<_> = lists
        .iter()
        .filter(|(_, list)| (2..=8).contains(&list.len()))
        .collect();
    targets.sort_by_key(|(k, list)| (b.numbers[*k].is_none(), list.len(), *k));
    for (k, list) in targets.into_iter().take(16) {
        let mut neighbors: Vec<_> = incomplete
            .iter()
            .copied()
            .filter_map(|other| {
                let root = b.blocks[other][0];
                let distance = list
                    .iter()
                    .flat_map(|c| c.cells.iter().copied())
                    .map(|i| {
                        (i % b.p.w()).abs_diff(root % b.p.w())
                            + (i / b.p.w()).abs_diff(root / b.p.w())
                    })
                    .min()
                    .unwrap();
                (distance < b.numbers[other].unwrap() * 2).then_some((distance, other))
            })
            .collect();
        neighbors.sort_unstable();
        neighbors.truncate(4);
        if neighbors.is_empty() {
            continue;
        }
        let mut keep = Vec::new();
        for candidate in list {
            if budget.exhausted() {
                keep.push(candidate.clone());
                continue;
            }
            if !budget.spend(b.p.len() + b.p.edge_count()) {
                keep.push(candidate.clone());
                continue;
            }
            let mut walls = b.walls.to_vec();
            for &(e, value) in &candidate.marks {
                walls[e] = Some(value);
            }
            let Ok(branch) = Board::new(b.p, &walls) else {
                continue;
            };
            if branch.allocation().impossible {
                continue;
            }
            let mut valid = true;
            for &(_, other) in &neighbors {
                let root = b.blocks[other][0];
                if candidate.cells.binary_search(&root).is_ok() {
                    continue;
                }
                let other = branch.ids[root];
                let size = branch.numbers[other].unwrap();
                let mut best = None;
                for color in [false, true] {
                    let fixed = branch.fixed_color(other, color);
                    if fixed.is_empty() {
                        continue;
                    }
                    let region = branch.reach(other, color, &fixed[..1]);
                    if region.len() < size {
                        valid = false;
                        break;
                    }
                    if best
                        .as_ref()
                        .is_none_or(|(previous, _): &(Vec<usize>, Vec<usize>)| {
                            region.len() < previous.len()
                        })
                    {
                        best = Some((region, fixed));
                    }
                }
                if !valid {
                    break;
                }
                let (region, fixed) = best.unwrap();
                let mut local = Budget {
                    work: 0,
                    limit: budget.limit.saturating_sub(budget.work).min(30_000),
                };
                let result =
                    shape_partial::envelope(&branch, other, &region, &fixed, size, &mut local);
                budget.work += local.work;
                cache.note_partial(local.exhausted() && matches!(result, Ok(None)));
                if result.is_err() {
                    valid = false;
                    break;
                }
            }
            if valid {
                keep.push(candidate.clone());
            }
        }
        if keep.is_empty() {
            return Err(Conflict::Shape);
        }
        if keep.len() < list.len() {
            let marks = shape_list::common(b, &keep);
            cache.store(b, *k, keep.clone());
            if !marks.is_empty() {
                let focus = std::iter::once(*k)
                    .chain(neighbors.iter().map(|&(_, n)| n))
                    .flat_map(|k| b.blocks[k].iter().copied())
                    .collect();
                let mut d =
                    shape_list::deduction(b, *k, "shape_support", marks, focus, &keep, false);
                d.partial = true;
                return Ok(Some(d));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn a_placement_can_cut_off_a_large_number() {
    let p = super::fixtures::puzzle(
        5,
        2,
        &[
            false, false, false, false, false, true, true, true, true, true,
        ],
        &[(0, 3)],
    );
    let walls = vec![None; p.edge_count()];
    let b = Board::new(&p, &walls).unwrap();
    let list = vec![
        shape_list::prepare(&p, vec![2, 3, 7, 8]),
        shape_list::prepare(&p, vec![3, 4, 8, 9]),
    ];
    let mut cache = shape_list::Cache::new(&p);
    let d = find(&b, &mut super::fixtures::budget(), &mut cache, &[(3, list)])
        .unwrap()
        .unwrap();
    assert!(d.partial);
    let solution = crate::count_solutions(&p, 2, 100_000);
    // The useful edge is common to the retained pair with cells 3 and 4.
    assert!(d.marks.contains(&(3, false)));
    assert!(solution.first.is_some());
}
