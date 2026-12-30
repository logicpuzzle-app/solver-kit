use super::*;
use std::collections::BTreeSet;

// Place all rotations and reflections of one tile at its opposite-color contacts.
pub(in crate::solver) fn copies(
    b: &Board<'_>,
    k: usize,
    tile: &[usize],
    budget: &mut Budget,
) -> Option<Vec<Vec<usize>>> {
    let p = b.p;
    let color = p.gray()[tile[0]];
    let n = tile.len();
    let fixed = b.fixed_color(k, !color);
    let contacts: BTreeSet<_> = tile
        .iter()
        .flat_map(|&i| {
            p.adjacent[i].iter().filter_map(|&(j, e)| {
                (p.gray()[j] != color && b.walls[e] != Some(true) && b.compatible(k, j))
                    .then_some(j)
            })
        })
        .collect();
    if contacts.is_empty() {
        return Some(Vec::new());
    }
    let allowed = b.reach(k, !color, &contacts.iter().copied().collect::<Vec<_>>());
    let allowed: Vec<_> = allowed
        .into_iter()
        .filter(|&j| b.numbers[b.ids[j]].is_none_or(|m| m == n))
        .collect();
    let key = crate::polyomino::canonical(&crate::polyomino::coordinates(p.w(), tile));
    let anchors: Vec<_> = contacts.into_iter().collect();
    let partners = crate::polyomino::place(p.w(), &allowed, &fixed, &anchors, &key, |work| {
        budget.spend(work)
    })?;
    let mut result = Vec::new();
    for partner in partners {
        let mut cells = tile.to_vec();
        cells.extend(partner.cells);
        cells.sort_unstable();
        if valid(b, &cells, n) {
            result.push(cells);
        }
    }
    result.sort_unstable();
    Some(result)
}
pub(super) fn valid(b: &Board<'_>, cells: &[usize], n: usize) -> bool {
    let p = b.p;
    let allocation = b.allocation();
    if n > allocation.slack(cells[0])
        && allocation
            .forced(cells[0], n)
            .is_none_or(|required| required.iter().any(|i| cells.binary_search(i).is_err()))
    {
        return false;
    }
    if !cells.iter().all(|&i| {
        b.numbers[b.ids[i]].is_none_or(|m| m == n)
            && b.blocks[b.ids[i]]
                .iter()
                .all(|j| cells.binary_search(j).is_ok())
            && p.adjacent[i]
                .iter()
                .all(|&(j, e)| b.walls[e] != Some(true) || cells.binary_search(&j).is_err())
    }) {
        return false;
    }
    for gray in [false, true] {
        let first = *cells.iter().find(|&&i| p.gray()[i] == gray).unwrap();
        let mut q = vec![first];
        let mut head = 0;
        while head < q.len() {
            let a = q[head];
            head += 1;
            for &(j, e) in &p.adjacent[a] {
                if p.gray()[j] == gray
                    && b.walls[e] != Some(true)
                    && cells.binary_search(&j).is_ok()
                    && !q.contains(&j)
                {
                    q.push(j);
                }
            }
        }
        if q.len() != n {
            return false;
        }
    }
    true
}
#[cfg(test)]
#[test]
fn copy_domino() {
    let p = super::fixtures::puzzle(2, 2, &[false, false, true, true], &[]);
    let b = Board::new(&p, &[Some(false), None, None, None]).unwrap();
    assert_eq!(
        copies(&b, 0, &[0, 1], &mut super::fixtures::budget()).unwrap(),
        vec![vec![0, 1, 2, 3]]
    );
}

#[cfg(test)]
#[test]
fn copy_singleton_opens_contact() {
    let p = super::fixtures::puzzle(2, 1, &[false, true], &[(0, 1)]);
    let b = Board::new(&p, &[None]).unwrap();
    let d = shape_list::find(
        &b,
        &mut super::fixtures::budget(),
        &mut shape_list::Cache::new(&p),
        true,
        5,
    )
    .unwrap()
    .unwrap();
    assert_eq!(d.id, "shape_copy");
    assert_eq!(d.candidates, Some(1));
    assert_eq!(d.shape_size, Some(1));
    assert_eq!(d.marks, vec![(0, false)]);
}
