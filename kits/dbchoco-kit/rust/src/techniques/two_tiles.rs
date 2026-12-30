use super::*;
pub(in crate::solver) fn find(
    b: &Board<'_>,
    budget: &mut Budget,
) -> Result<Option<Deduction>, Conflict> {
    for k in 0..b.blocks.len() {
        for color in [false, true] {
            let required = b.fixed_color(k, color);
            if required.len() < 2 {
                continue;
            }
            // Already-connected color tiles do not require any bridge search.
            let mut q = vec![required[0]];
            let mut head = 0;
            while head < q.len() {
                let i = q[head];
                head += 1;
                for &(j, e) in &b.p.adjacent[i] {
                    if b.walls[e] == Some(false) && b.p.gray()[j] == color && !q.contains(&j) {
                        q.push(j)
                    }
                }
            }
            if q.len() == required.len() {
                continue;
            }
            if !budget.spend(b.p.edge_count()) {
                return Ok(None);
            }
            let (total, cuts, _) = bridges::cuts(
                b.p,
                required[0],
                |_, j, e| b.walls[e] != Some(true) && b.p.gray()[j] == color && b.compatible(k, j),
                |i| i32::from(required.binary_search(&i).is_ok()),
            );
            if total as usize != required.len() {
                return Err(Conflict::Partner);
            }
            let marks: Vec<_> = cuts
                .into_iter()
                .filter_map(|(e, n)| {
                    (n > 0 && n < total && b.walls[e].is_none()).then_some((e, false))
                })
                .collect();
            if !marks.is_empty() {
                return Ok(Some(Deduction::new("two_tiles", marks, required)));
            }
        }
    }
    Ok(None)
}
#[cfg(test)]
#[test]
fn connect_white_corners() {
    let p = super::fixtures::puzzle(2, 2, &[false, false, true, false], &[]);
    let b = Board::new(&p, &[None, Some(false), Some(false), None]).unwrap();
    let mut marks = find(&b, &mut super::fixtures::budget())
        .unwrap()
        .unwrap()
        .marks;
    marks.sort_unstable();
    assert_eq!(marks, vec![(0, false), (3, false)]);
}
