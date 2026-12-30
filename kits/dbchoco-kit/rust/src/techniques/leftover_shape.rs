//! A proposed block cannot leave a region with unequal numbers of the two
//! colors. The remaining possible connections may cross future block borders.
use super::shape_list::{common, deduction, Cache, List};
use super::*;

pub(super) fn balanced(b: &Board<'_>, cells: &[usize]) -> bool {
    let mut seen = vec![false; b.p.len()];
    for &i in cells {
        seen[i] = true
    }
    for i in 0..b.p.len() {
        if seen[i] {
            continue;
        }
        let mut q = vec![i];
        seen[i] = true;
        let mut head = 0;
        let mut balance = 0;
        while head < q.len() {
            let a = q[head];
            head += 1;
            balance += if b.p.gray()[a] { 1 } else { -1 };
            for &(j, e) in &b.p.adjacent[a] {
                if !seen[j] && b.walls[e] != Some(true) {
                    seen[j] = true;
                    q.push(j)
                }
            }
        }
        if balance != 0 {
            return false;
        }
    }
    true
}
// Each remaining monochrome component must contain enough cells
// to accommodate all its distinct clue sizes.
pub(super) fn clues_fit(b: &Board<'_>, cells: &[usize]) -> bool {
    let mut seen = vec![false; b.p.len()];
    for &i in cells {
        seen[i] = true;
    }
    for root in 0..b.p.len() {
        if seen[root] {
            continue;
        }
        let mut q = vec![root];
        seen[root] = true;
        let mut head = 0;
        let mut sizes = std::collections::BTreeSet::new();
        while head < q.len() {
            let i = q[head];
            head += 1;
            if let Some(n) = b.numbers[b.ids[i]] {
                sizes.insert(n);
            }
            for &(j, e) in &b.p.adjacent[i] {
                if !seen[j] && b.p.gray()[i] == b.p.gray()[j] && b.walls[e] != Some(true) {
                    seen[j] = true;
                    q.push(j);
                }
            }
        }
        if sizes.iter().sum::<usize>() > q.len() {
            return false;
        }
    }
    true
}
pub(super) fn find(
    b: &Board<'_>,
    budget: &mut Budget,
    cache: &mut Cache,
    lists: &mut [(usize, List)],
) -> Result<Option<Deduction>, Conflict> {
    for (k, list) in lists {
        if list.len() < 2 {
            continue;
        }
        if !budget.spend(list.len() * b.p.len()) {
            return Ok(None);
        }
        let before = list.len();
        list.retain(|c| balanced(b, &c.cells));
        if list.is_empty() {
            return Err(Conflict::Size);
        }
        if list.len() < before {
            cache.store(b, *k, list.clone());
            let marks = common(b, list);
            if !marks.is_empty() {
                return Ok(Some(deduction(
                    b,
                    *k,
                    "leftover_shape",
                    marks,
                    b.blocks[*k].clone(),
                    list,
                    false,
                )));
            }
        }
        if !budget.spend(list.len() * b.p.len()) {
            return Ok(None);
        }
        let before = list.len();
        list.retain(|c| clues_fit(b, &c.cells));
        if list.is_empty() {
            return Err(Conflict::Number);
        }
        if list.len() < before {
            cache.store(b, *k, list.clone());
            let marks = common(b, list);
            if !marks.is_empty() {
                return Ok(Some(deduction(
                    b,
                    *k,
                    "leftover_clues",
                    marks,
                    b.blocks[*k].clone(),
                    list,
                    false,
                )));
            }
        }
    }
    Ok(None)
}
#[cfg(test)]
#[test]
fn block_cannot_strand_two_white_cells() {
    let p = super::fixtures::puzzle(4, 1, &[false, true, false, true], &[]);
    let b = Board::new(&p, &[None; 3]).unwrap();
    assert!(!balanced(&b, &[1, 2]));
    assert!(balanced(&b, &[0, 1]));
}

#[cfg(test)]
#[test]
fn discard_stranding_domino() {
    use super::shape_list::prepare;
    let p = super::fixtures::puzzle(4, 1, &[false, true, false, true], &[]);
    let b = Board::new(&p, &[None; 3]).unwrap();
    let mut cache = Cache::new(&p);
    let mut lists = vec![(1, vec![prepare(&p, vec![0, 1]), prepare(&p, vec![1, 2])])];
    let d = find(&b, &mut super::fixtures::budget(), &mut cache, &mut lists)
        .unwrap()
        .unwrap();
    assert_eq!(d.marks, vec![(0, false), (1, true)]);
}

#[cfg(test)]
#[test]
fn cannot_leave_a_number_without_room() {
    let p = super::fixtures::puzzle(
        4,
        2,
        &[false, false, false, false, true, true, true, true],
        &[(0, 3)],
    );
    let b = Board::new(&p, &[None; 10]).unwrap();
    assert!(!clues_fit(&b, &[1, 5]));
    assert!(clues_fit(&b, &[3, 7]));
}

#[cfg(test)]
#[test]
fn reject_a_placement_that_strands_a_clue() {
    use super::shape_list::prepare;
    let p = super::fixtures::puzzle(
        5,
        2,
        &[
            false, false, false, false, false, true, true, true, true, true,
        ],
        &[(0, 3)],
    );
    let b = Board::new(&p, &[None; 13]).unwrap();
    let mut lists = vec![(
        8,
        vec![prepare(&p, vec![2, 3, 7, 8]), prepare(&p, vec![3, 4, 8, 9])],
    )];
    let d = find(
        &b,
        &mut super::fixtures::budget(),
        &mut Cache::new(&p),
        &mut lists,
    )
    .unwrap()
    .unwrap();
    assert_eq!(d.id, "leftover_clues");
    assert!(d.marks.contains(&(3, false)));
    assert!(d.marks.contains(&(2, true)));
}
