//! A small chain of block placements: a candidate can be excluded when
//! it makes the surviving choices of two neighboring blocks incompatible.
use super::shape_list::{common, deduction, Cache, List, Placement};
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
fn compatible(a: &Placement, b: &Placement) -> bool {
    a.cells == b.cells || !overlaps(&a.mask, &b.mask)
}

// Search only a small number of nearby complete lists, stopping at a
// single compatible selection. Even this selection must leave whole
// equal-color components and enough cells for every remaining clue.
fn joint_support(
    b: &Board<'_>,
    chosen: &mut Vec<std::rc::Rc<Placement>>,
    mut lists: Vec<List>,
    budget: &mut Budget,
) -> Option<bool> {
    if lists.is_empty() {
        if !budget.spend(b.p.len() * 2) {
            return None;
        }
        let mut cells: Vec<_> = chosen
            .iter()
            .flat_map(|c| c.cells.iter().copied())
            .collect();
        cells.sort_unstable();
        cells.dedup();
        return Some(leftover_shape::balanced(b, &cells) && leftover_shape::clues_fit(b, &cells));
    }
    let i = lists
        .iter()
        .enumerate()
        .min_by_key(|(_, list)| list.len())
        .unwrap()
        .0;
    let options = lists.swap_remove(i);
    for option in options {
        let mut remaining = Vec::new();
        for list in &lists {
            if !budget.spend(list.len() * (1 + option.mask.len())) {
                return None;
            }
            let list: List = list
                .iter()
                .filter(|candidate| compatible(&option, candidate))
                .cloned()
                .collect();
            if list.is_empty() {
                break;
            }
            remaining.push(list);
        }
        if remaining.len() != lists.len() {
            continue;
        }
        chosen.push(option);
        let found = joint_support(b, chosen, remaining, budget);
        chosen.pop();
        if found != Some(false) {
            return found;
        }
    }
    Some(false)
}

fn contradiction(
    b: &Board<'_>,
    candidate: &std::rc::Rc<Placement>,
    neighbors: &[List],
    budget: &mut Budget,
) -> Option<bool> {
    let mut lists = Vec::new();
    for list in neighbors {
        if !budget.spend(list.len() * (1 + candidate.mask.len())) {
            return None;
        }
        let remaining: List = list
            .iter()
            .filter(|c| compatible(candidate, c))
            .cloned()
            .collect();
        if remaining.is_empty() {
            return Some(true);
        }
        lists.push(remaining);
    }
    // Two passes are enough to check how the assumed placement changes
    // neighboring pairs of block choices.
    for _ in 0..2 {
        let mut changed = false;
        for i in 0..lists.len() {
            let mut remaining = lists[i].clone();
            for (j, other) in lists.iter().enumerate() {
                if i == j {
                    continue;
                }
                let before = remaining.len();
                let mut keep = Vec::new();
                for c in remaining {
                    let mut supported = false;
                    for d in other {
                        if !budget.spend(1 + c.mask.len()) {
                            return None;
                        }
                        if compatible(&c, d) {
                            supported = true;
                            break;
                        }
                    }
                    if supported {
                        keep.push(c);
                    }
                }
                if keep.is_empty() {
                    return Some(true);
                }
                changed |= keep.len() != before;
                remaining = keep;
            }
            lists[i] = remaining;
        }
        if !changed {
            break;
        }
    }
    if b.p.len() <= 225 && lists.len() >= 2 {
        lists.sort_by_key(Vec::len);
        lists.truncate(6);
        let mut local = Budget {
            work: 0,
            limit: budget.limit.saturating_sub(budget.work).min(25_000),
        };
        let result = joint_support(b, &mut vec![candidate.clone()], lists, &mut local);
        budget.work += local.work;
        if result == Some(false) {
            return Some(true);
        }
    }
    Some(false)
}

pub(super) fn find(
    b: &Board<'_>,
    budget: &mut Budget,
    cache: &mut Cache,
    lists: &[(usize, List)],
) -> Result<Option<Deduction>, Conflict> {
    let unions: Vec<_> = lists.iter().map(|(_, list)| union(list)).collect();
    let mut targets: Vec<_> = (0..lists.len())
        .filter(|&i| (2..=6).contains(&lists[i].1.len()))
        .collect();
    targets.sort_by_key(|&i| (lists[i].1.len(), lists[i].0));
    for i in targets.into_iter().take(16) {
        let (k, list) = &lists[i];
        let nearby: Vec<_> = (0..lists.len())
            .filter(|&j| i != j && lists[j].1.len() <= 64 && overlaps(&unions[i], &unions[j]))
            .take(24)
            .collect();
        if nearby.len() < 2 {
            continue;
        }
        let neighbors: Vec<_> = nearby.iter().map(|&j| lists[j].1.clone()).collect();
        let mut remaining = Vec::new();
        for candidate in list {
            match contradiction(b, candidate, &neighbors, budget) {
                Some(true) => {}
                Some(false) => remaining.push(candidate.clone()),
                None => return Ok(None),
            }
        }
        if remaining.is_empty() {
            return Err(Conflict::Shape);
        }
        if remaining.len() == list.len() {
            continue;
        }
        let marks = common(b, &remaining);
        if !marks.is_empty() {
            let focus = std::iter::once(*k)
                .chain(nearby.iter().map(|&j| lists[j].0))
                .flat_map(|k| b.blocks[k].iter().copied())
                .collect();
            let d = deduction(b, *k, "shape_chain", marks, focus, &remaining, false);
            cache.store(b, *k, remaining);
            return Ok(Some(d));
        }
    }
    Ok(None)
}

#[cfg(test)]
#[test]
fn three_domino_choices() {
    use super::shape_list::prepare;
    let p = super::fixtures::puzzle(3, 2, &[false, true, false, true, false, true], &[]);
    let b = Board::new(&p, &[None; 7]).unwrap();
    let lists = vec![
        (0, vec![prepare(&p, vec![0, 1]), prepare(&p, vec![0, 3])]),
        (2, vec![prepare(&p, vec![1, 2]), prepare(&p, vec![2, 5])]),
        (4, vec![prepare(&p, vec![1, 4]), prepare(&p, vec![4, 5])]),
    ];
    let d = find(
        &b,
        &mut super::fixtures::budget(),
        &mut Cache::new(&p),
        &lists,
    )
    .unwrap()
    .unwrap();
    assert_eq!(d.id, "shape_chain");
    assert!(d.marks.contains(&(4, false)));
    assert!(d.marks.contains(&(0, true)));
}
