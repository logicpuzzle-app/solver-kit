use super::*;
pub(in crate::solver) fn find(
    b: &Board<'_>,
    budget: &mut Budget,
) -> Result<Option<Deduction>, Conflict> {
    if !budget.spend(b.p.edge_count()) {
        return Ok(None);
    }
    let mut seen = vec![false; b.p.len()];
    for i in 0..b.p.len() {
        if seen[i] {
            continue;
        }
        let (total, cuts, cells) = bridges::cuts(
            b.p,
            i,
            |_, _, e| b.walls[e] != Some(true),
            |i| if b.p.gray()[i] { 1 } else { -1 },
        );
        if total != 0 {
            return Err(Conflict::Size);
        }
        for &j in &cells {
            seen[j] = true
        }
        let marks: Vec<_> = cuts
            .into_iter()
            .filter_map(|(e, n)| (n != 0 && b.walls[e].is_none()).then_some((e, false)))
            .collect();
        if !marks.is_empty() {
            return Ok(Some(Deduction::new("leftover", marks, cells)));
        }
    }
    Ok(None)
}
#[cfg(test)]
#[test]
fn unbalanced_cut_must_open() {
    let p = super::fixtures::puzzle(4, 1, &[false, false, true, true], &[]);
    let b = Board::new(&p, &[None; 3]).unwrap();
    let mut marks = find(&b, &mut super::fixtures::budget())
        .unwrap()
        .unwrap()
        .marks;
    marks.sort_unstable();
    assert_eq!(marks, vec![(0, false), (1, false), (2, false)]);
}
