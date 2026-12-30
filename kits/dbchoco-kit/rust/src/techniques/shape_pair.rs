use super::shape_list::{common, deduction, Cache, List};
use super::*;
fn union(list: &List) -> Vec<u64> {
    let mut mask = vec![0; list[0].mask.len()];
    for candidate in list {
        for (a, &b) in mask.iter_mut().zip(&candidate.mask) {
            *a |= b;
        }
    }
    mask
}
fn overlaps(a: &[u64], b: &[u64]) -> bool {
    a.iter().zip(b).any(|(&a, &b)| a & b != 0)
}
pub(super) fn find(
    b: &Board<'_>,
    budget: &mut Budget,
    cache: &mut Cache,
    lists: &mut [(usize, List)],
    check_gaps: bool,
) -> Result<Option<Deduction>, Conflict> {
    // Propagate compatibility of complete block lists to a fixed point.
    // Lists are retained even when no edge was fixed in this pass.
    let mut unions: Vec<_> = lists.iter().map(|(_, list)| union(list)).collect();
    let neighbors: Vec<_> = if check_gaps {
        unions
            .iter()
            .map(|mask| {
                let mut expanded = mask.clone();
                for &(a, c) in b.p.edges() {
                    if mask[a / 64] & (1u64 << (a % 64)) != 0 {
                        expanded[c / 64] |= 1u64 << (c % 64);
                    }
                    if mask[c / 64] & (1u64 << (c % 64)) != 0 {
                        expanded[a / 64] |= 1u64 << (a % 64);
                    }
                }
                expanded
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut changed = true;
    while changed {
        changed = false;
        for i in 0..lists.len() {
            let k = lists[i].0;
            let mut remaining = lists[i].1.clone();
            let mut focus = b.blocks[k].clone();
            for (j, (other, choices)) in lists.iter().enumerate() {
                let check_gaps =
                    check_gaps && remaining.len() * choices.len() <= 16 && b.p.len() <= 225;
                if k == *other
                    || (!overlaps(&unions[i], &unions[j])
                        && !(check_gaps && overlaps(&neighbors[i], &unions[j])))
                {
                    continue;
                }
                let before = remaining.len();
                let mut keep = Vec::new();
                for candidate in remaining {
                    let mut supported = false;
                    for other in choices {
                        if !budget.spend(1 + candidate.mask.len()) {
                            return Ok(None);
                        }
                        if candidate.cells == other.cells {
                            supported = true;
                            break;
                        }
                        if !overlaps(&candidate.mask, &other.mask) {
                            if check_gaps {
                                if !budget.spend(2 * b.p.len()) {
                                    return Ok(None);
                                }
                                let mut combined = candidate.cells.clone();
                                combined.extend(&other.cells);
                                if !leftover_shape::balanced(b, &combined)
                                    || !leftover_shape::clues_fit(b, &combined)
                                {
                                    continue;
                                }
                            }
                            supported = true;
                            break;
                        }
                    }
                    if supported {
                        keep.push(candidate);
                    }
                }
                remaining = keep;
                if remaining.is_empty() {
                    return Err(Conflict::Shape);
                }
                if remaining.len() < before {
                    changed = true;
                    focus.extend(&b.blocks[*other]);
                    let marks = common(b, &remaining);
                    if !marks.is_empty() {
                        let d = deduction(b, k, "shape_pair", marks, focus, &remaining, false);
                        cache.store(b, k, remaining);
                        return Ok(Some(d));
                    }
                }
                if remaining.len() == 1 {
                    break;
                }
            }
            unions[i] = union(&remaining);
            cache.store(b, k, remaining.clone());
            lists[i].1 = remaining;
        }
    }
    Ok(None)
}
#[cfg(test)]
#[test]
fn remove_overlapping_placement() {
    use super::shape_list::prepare;
    let p = super::fixtures::puzzle(2, 2, &[false, false, true, true], &[]);
    let b = Board::new(&p, &[None; 4]).unwrap();
    let mut lists = vec![
        (
            0,
            vec![prepare(&p, vec![0, 2]), prepare(&p, vec![0, 1, 2, 3])],
        ),
        (1, vec![prepare(&p, vec![1, 3])]),
    ];
    let d = find(
        &b,
        &mut super::fixtures::budget(),
        &mut Cache::new(&p),
        &mut lists,
        false,
    )
    .unwrap()
    .unwrap();
    assert_eq!(d.id, "shape_pair");
    assert!(d.marks.contains(&(2, false)));
    assert!(d.marks.contains(&(0, true)));
}

#[cfg(test)]
#[test]
fn pair_cannot_leave_isolated_colors() {
    use super::shape_list::prepare;
    let p = super::fixtures::puzzle(3, 2, &[false, true, false, true, false, true], &[]);
    let b = Board::new(&p, &[None; 7]).unwrap();
    let mut lists = vec![
        (0, vec![prepare(&p, vec![0, 1])]),
        (4, vec![prepare(&p, vec![4, 5]), prepare(&p, vec![3, 4])]),
    ];
    let d = find(
        &b,
        &mut super::fixtures::budget(),
        &mut Cache::new(&p),
        &mut lists,
        true,
    )
    .unwrap()
    .unwrap();
    assert_eq!(d.id, "shape_pair");
    assert_eq!(d.candidates, Some(1));
    assert_eq!(d.shapes[0].name, Some("monomino"));
    assert!(d.marks.contains(&(2, false)));
}
